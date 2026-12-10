//! The atmosphere pass over a finished world frame (the HUD is drawn after it, untouched):
//!
//! - **Bloom.** What's bright (the sun, its road on the water, foam, lanterns, lightning)
//!   bleeds a soft glow into what's round it, from a blurred quarter-size copy of the frame.
//! - **Sun shafts.** With the sun in or near the picture, that glow is smeared out from the sun
//!   along the view, so light seems to pour past masts, clouds and hills.
//! - **A filmic grade.** A gentle S-curve with a soft shoulder (highlights roll off instead of
//!   clipping), a little color drained out, cool blue-green shadows and warm highlights, and
//!   corners that fall away: a moody, weathered northern look rather than a bright cartoon.
//!
//! Scaled by the "atmosphere" setting (0 leaves the frame alone). All of it is std only and
//! split across cores like the rest of the renderer.

use super::*;

/// The quarter-size bloom buffer, kept between frames to save the allocation.
#[derive(Default)]
pub struct Post {
    w: i32,
    h: i32,
    /// Bright parts of the frame, blurred (linear 0..1 per channel).
    glow: Vec<[f32; 3]>,
    tmp: Vec<[f32; 3]>,
    shafts: Vec<[f32; 3]>,
}

/// Bloom: where it starts (luma 0..1), how soft the knee is, and how strong it comes back.
const BLOOM_LO: f32 = 0.62;
const BLOOM_KNEE: f32 = 0.25;
const BLOOM_K: f32 = 0.42;
/// Sun shafts: samples along each ray toward the sun, how far they reach (fraction of the way
/// to the sun), how they fade, and how strong they come back.
const SHAFT_N: usize = 20;
const SHAFT_REACH: f32 = 0.7;
const SHAFT_DECAY: f32 = 0.93;
const SHAFT_K: f32 = 0.5;

#[inline]
fn unpack(c: u32) -> [f32; 3] {
    [((c >> 16) & 0xff) as f32 / 255.0, ((c >> 8) & 0xff) as f32 / 255.0, (c & 0xff) as f32 / 255.0]
}

/// The tone curve for one channel (0..1 in, 0..1 out): a gentle S for contrast, with the
/// midtones sunk a little so the light reads as low and northern.
fn tone(x: f32) -> f32 {
    let s = x + 0.5 * x * (1.0 - x) * (x - 0.5);
    s.clamp(0.0, 1.0).powf(1.1)
}

impl Post {
    fn ensure(&mut self, w: i32, h: i32) {
        if self.w != w || self.h != h {
            self.w = w;
            self.h = h;
            let n = (w * h) as usize;
            self.glow = vec![[0.0; 3]; n];
            self.tmp = vec![[0.0; 3]; n];
            self.shafts = vec![[0.0; 3]; n];
        }
    }

    /// One pass of a box blur of radius `r` along x (or y), from `src` into `dst`.
    fn blur(src: &[[f32; 3]], dst: &mut [[f32; 3]], w: i32, h: i32, r: i32, along_x: bool) {
        let (n, lines) = if along_x { (w, h) } else { (h, w) };
        let at = |line: i32, i: i32| -> usize {
            let i = i.clamp(0, n - 1);
            if along_x {
                (line * w + i) as usize
            } else {
                (i * w + line) as usize
            }
        };
        let k = 1.0 / (2 * r + 1) as f32;
        for line in 0..lines {
            let mut acc = [0.0f32; 3];
            for i in -r..=r {
                let c = src[at(line, i)];
                acc[0] += c[0];
                acc[1] += c[1];
                acc[2] += c[2];
            }
            for i in 0..n {
                dst[at(line, i)] = [acc[0] * k, acc[1] * k, acc[2] * k];
                let (out, inn) = (src[at(line, i - r)], src[at(line, i + r + 1)]);
                acc[0] += inn[0] - out[0];
                acc[1] += inn[1] - out[1];
                acc[2] += inn[2] - out[2];
            }
        }
    }
}

impl Renderer {
    /// The atmosphere pass: bloom, sun shafts, the filmic grade and the vignette.
    pub(super) fn atmosphere(&mut self, cv: &mut Canvas) {
        let k = self.settings.atmosphere.clamp(0.0, 1.0);
        if k < 0.01 {
            return;
        }
        let (fw, fh) = (cv.w, cv.h);
        let q = if fw >= 960 { 4 } else { 2 };
        let (w, h) = (fw / q, fh / q);
        if w < 4 || h < 4 {
            return;
        }
        let mut post = std::mem::take(&mut self.post);
        post.ensure(w, h);
        // bright pass, averaged down to a quarter
        let src = &cv.px;
        par_rows_of(&mut post.glow, w, |y, row| {
            for (x, out) in row.iter_mut().enumerate() {
                let x = x as i32;
                let mut acc = [0.0f32; 3];
                for yy in 0..q {
                    let row = ((y * q + yy) * fw) as usize;
                    for xx in 0..q {
                        let c = unpack(src[row + (x * q + xx) as usize]);
                        acc[0] += c[0];
                        acc[1] += c[1];
                        acc[2] += c[2];
                    }
                }
                let inv = 1.0 / (q * q) as f32;
                let c = [acc[0] * inv, acc[1] * inv, acc[2] * inv];
                let l = c[0] * 0.3 + c[1] * 0.55 + c[2] * 0.15;
                let t = ((l - BLOOM_LO) / BLOOM_KNEE).clamp(0.0, 1.0);
                let m = t * t * (3.0 - 2.0 * t) * (l - BLOOM_LO * 0.6).max(0.0) / l.max(1e-3);
                *out = [c[0] * m, c[1] * m, c[2] * m];
            }
        });
        // sun shafts: march from each pixel toward the sun through the bright pass
        let sun_screen = if self.sun_k > 0.02 {
            let cam = self.view.scaled(w as f32 / self.sw);
            let far = cam.eye + super::weather::SUN_SKY.norm() * 1000.0;
            let v = cam.view(far);
            if v.z > 0.0 {
                let s = cam.to_screen3(far);
                // fade as it leaves the picture
                let out = ((s.x / w as f32 - 0.5).abs().max((s.y / h as f32 - 0.5).abs()) - 0.5).max(0.0);
                let fade = (1.0 - out * 2.5).max(0.0) * self.sun_k;
                (fade > 0.02).then_some((s, fade))
            } else {
                None
            }
        } else {
            None
        };
        if let Some((s, fade)) = sun_screen {
            let warm = [1.0, 0.86, 0.62];
            let Post { glow, shafts, .. } = &mut post;
            let glow = &*glow;
            par_rows_of(shafts, w, |y, row| {
                for (x, out) in row.iter_mut().enumerate() {
                    let (mut px, mut py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let (dx, dy) = ((s.x - px) * SHAFT_REACH / SHAFT_N as f32, (s.y - py) * SHAFT_REACH / SHAFT_N as f32);
                    let mut acc = 0.0f32;
                    let mut wgt = 1.0;
                    for _ in 0..SHAFT_N {
                        px += dx;
                        py += dy;
                        let (ix, iy) = (px as i32, py as i32);
                        if ix < 0 || iy < 0 || ix >= w || iy >= h {
                            break;
                        }
                        let c = glow[(iy * w + ix) as usize];
                        acc += (c[0] * 0.3 + c[1] * 0.55 + c[2] * 0.15) * wgt;
                        wgt *= SHAFT_DECAY;
                    }
                    let v = acc / SHAFT_N as f32 * fade * SHAFT_K;
                    *out = [v * warm[0], v * warm[1], v * warm[2]];
                }
            });
        }
        // blur the bloom (two box passes each way read as a soft Gaussian)
        let r = (w / 80).max(2);
        {
            let Post { glow, tmp, .. } = &mut post;
            for _ in 0..2 {
                Post::blur(glow, tmp, w, h, r, true);
                Post::blur(tmp, glow, w, h, r, false);
            }
        }
        if sun_screen.is_some() {
            let Post { shafts, tmp, .. } = &mut post;
            Post::blur(shafts, tmp, w, h, 2, true);
            Post::blur(tmp, shafts, w, h, 2, false);
        }
        // bloom and shafts together, as light (0..1) screened over the frame
        let bloom = BLOOM_K * k;
        {
            let Post { glow, shafts, .. } = &mut post;
            let with_shafts = sun_screen.is_some();
            for (g, s) in glow.iter_mut().zip(shafts.iter()) {
                for i in 0..3 {
                    let a = g[i] * bloom;
                    let b = if with_shafts { s[i] * k } else { 0.0 };
                    g[i] = (1.0 - (1.0 - a) * (1.0 - b)).clamp(0.0, 1.0);
                }
            }
        }
        // the grade as lookup tables per channel: tone curve, then a cool toe and a warm top
        let mut lut = [[0u8; 256]; 3];
        for i in 0..256 {
            let x = i as f32 / 255.0;
            let y = tone(x);
            // split tone: shadows lean blue-green, highlights lean warm
            let sh = (1.0 - y).powi(3);
            let hi = y * y;
            let tint = [-0.028 * sh + 0.03 * hi, 0.008 * sh + 0.012 * hi, 0.035 * sh - 0.035 * hi];
            for ch in 0..3 {
                let v = x + (y + tint[ch] - x) * k;
                lut[ch][i] = (v * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
        // how much color is drained out, and how far the corners fall away (less when a storm
        // or the night has already darkened them)
        let desat = (0.14 * k * 256.0) as i32;
        let vig = 0.32 * k * (1.0 - 0.5 * self.storm.max(self.night));
        let (cx, cy) = (fw as f32 * 0.5, fh as f32 * 0.5);
        let inv_r2 = 1.0 / (cx * cx + cy * cy);
        // per column: where it falls in the quarter buffer, and its share of the vignette
        let qf = q as f32;
        let cols: Vec<(usize, usize, u32, f32)> = (0..fw)
            .map(|sx| {
                let gx = ((sx as f32 + 0.5) / qf - 0.5).clamp(0.0, (w - 1) as f32);
                let x0 = gx as usize;
                let x1 = (x0 + 1).min(w as usize - 1);
                let dx = sx as f32 - cx;
                (x0, x1, ((gx - x0 as f32) * 256.0) as u32, dx * dx * inv_r2)
            })
            .collect();
        let glow = &post.glow;
        par_rows(&mut cv.px, fw, |sy, row| {
            // this row's light, blended between the two quarter rows round it (0..256)
            let gy = ((sy as f32 + 0.5) / qf - 0.5).clamp(0.0, (h - 1) as f32);
            let y0 = gy as i32;
            let y1 = (y0 + 1).min(h - 1);
            let ty = gy - y0 as f32;
            let (r0, r1) = (&glow[(y0 * w) as usize..((y0 + 1) * w) as usize], &glow[(y1 * w) as usize..((y1 + 1) * w) as usize]);
            let line: Vec<[u32; 3]> = r0
                .iter()
                .zip(r1.iter())
                .map(|(a, b)| {
                    let l = |i: usize| ((a[i] + (b[i] - a[i]) * ty) * 256.0) as u32;
                    [l(0), l(1), l(2)]
                })
                .collect();
            let dy = sy as f32 - cy;
            let dy2 = dy * dy * inv_r2;
            for (px, &(x0, x1, tx, dx2)) in row.iter_mut().zip(cols.iter()) {
                let (a, b) = (line[x0], line[x1]);
                let c = *px;
                let mut ch = [(c >> 16) & 0xff, (c >> 8) & 0xff, c & 0xff];
                // light screened on: never past white
                for i in 0..3 {
                    let g = (a[i] * (256 - tx) + b[i] * tx) >> 8;
                    ch[i] += ((255 - ch[i]) * g.min(256)) >> 8;
                }
                let l = ((ch[0] * 77 + ch[1] * 141 + ch[2] * 38) >> 8) as i32;
                let d2 = dx2 + dy2;
                let v = ((1.0 - vig * d2 * d2.sqrt()) * 256.0) as i32;
                let mut out = 0u32;
                for i in 0..3 {
                    let x = ch[i] as i32;
                    let x = ((x + (((l - x) * desat) >> 8)) * v) >> 8;
                    out |= (lut[i][x.clamp(0, 255) as usize] as u32) << (16 - 8 * i);
                }
                *px = out;
            }
        });
        self.post = post;
    }
}
