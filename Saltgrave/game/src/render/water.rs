//! The sea and the ground under it, shaded per pixel (at half resolution, smoothed up), and the
//! near sea as a faceted swell mesh built from the same wave field the ships float on.
use super::*;

/// Swells are drawn (and ships ride them) at this fraction of the simulated height: a full
/// storm sea at true scale buries the deck camera in crests.
pub const WAVE_VIS: f32 = 0.6;
/// The drawn sea surface's height at a point (what the swell mesh shows there).
pub fn wave_z(sea: &SeaFrame, p: Vec2) -> f32 {
    let ws = sea.sample(p);
    (ws.swell + ws.chop * 0.45) * WAVE_VIS
}

/// The near sea's swell mesh for this frame.
pub(super) struct WaveMesh {
    n: usize,
    origin: Vec2,
    s: f32,
    h: Vec<f32>,
    col: Vec<Color>,
    wet: Vec<bool>,
    /// The tallest a crest stands in this patch (for light through the crests).
    peak: f32,
}

impl Renderer {
    /// The sea and sky, shaded per pixel at half the frame's resolution (they're soft; the
    /// models over them stay sharp), then smoothly blown up.
    pub(super) fn terrain(&mut self, cv: &mut Canvas, w: &World, sea: &SeaFrame, haze: Color) {
        let k = if cv.w >= SCREEN_W * 2 { 2 } else { 1 };
        let roll = self.view.roll;
        if k == 1 && roll.abs() < 1e-4 {
            let view = self.view;
            self.terrain_at(cv, &view, w, sea, haze);
            self.plane_depth(cv);
            return;
        }
        // Sea and sky are shaded a row at a time, which needs a level horizon: draw them with
        // the view's roll taken out, on a canvas big enough to cover the turned frame, then
        // turn them back as they're smoothly blown up to the full frame.
        let (sr, cr) = roll.sin_cos();
        let (fw, fh) = (cv.w as f32, cv.h as f32);
        let lw = ((fw * cr + fh * sr.abs()) / k as f32).ceil() as i32 + 2;
        let lh = ((fw * sr.abs() + fh * cr) / k as f32).ceil() as i32 + 2;
        let mut lo = std::mem::replace(&mut self.scratch, Canvas::new(1, 1));
        if lo.w != lw || lo.h != lh {
            lo = Canvas::new(lw, lh);
        }
        let mut view = self.view.level().scaled(1.0 / k as f32);
        view.cx = lw as f32 * 0.5;
        view.cy = lh as f32 * 0.5;
        self.terrain_at(&mut lo, &view, w, sea, haze);
        let src = &lo.px;
        let cw = cv.w;
        let (cx, cy) = (self.view.cx * cw as f32 / self.sw, self.view.cy * cv.h as f32 / self.sh);
        let (lcx, lcy) = (view.cx, view.cy);
        let inv = 1.0 / k as f32;
        par_rows(&mut cv.px, cw, |sy, row| {
            // a full-frame pixel's offset from the centre, turned into the level picture
            let dy = sy as f32 + 0.5 - cy;
            for (sx, px) in row.iter_mut().enumerate() {
                let dx = sx as f32 + 0.5 - cx;
                let fx = (lcx + (dx * cr + dy * sr) * inv - 0.5).clamp(0.0, (lw - 1) as f32);
                let fy = (lcy + (dy * cr - dx * sr) * inv - 0.5).clamp(0.0, (lh - 1) as f32);
                let (x0, y0) = (fx as i32, fy as i32);
                let (x1, y1) = ((x0 + 1).min(lw - 1), (y0 + 1).min(lh - 1));
                let tx = ((fx - x0 as f32) * 256.0) as u32;
                let ty = ((fy - y0 as f32) * 256.0) as u32;
                let top = sg_engine::gfx::mix256(src[(y0 * lw + x0) as usize], src[(y0 * lw + x1) as usize], tx);
                let bot = sg_engine::gfx::mix256(src[(y1 * lw + x0) as usize], src[(y1 * lw + x1) as usize], tx);
                *px = sg_engine::gfx::mix256(top, bot, ty);
            }
        });
        self.scratch = lo;
        self.plane_depth(cv);
    }

    /// How far a pixel's ray runs to sea level, along the view (infinite for the sky).
    #[inline]
    pub(super) fn plane_at(cam: &Camera, sx: f32, sy: f32) -> f32 {
        let dz = cam.ray(sx, sy).z;
        if dz >= -1e-4 {
            f32::INFINITY
        } else {
            -cam.eye.z / dz
        }
    }

    /// The water's depth for every pixel of the frame, so land below sea level and things
    /// behind it stay hidden.
    fn plane_depth(&self, cv: &mut Canvas) {
        let cam = self.view.scaled(cv.w as f32 / self.sw);
        par_rows_of(&mut cv.zbuf, cv.w, |sy, zrow| {
            for (sx, z) in zrow.iter_mut().enumerate() {
                *z = Self::plane_at(&cam, sx as f32 + 0.5, sy as f32 + 0.5);
            }
        });
    }

    /// The near sea as real faceted swells (heights from the same wave field the ships float
    /// on), colored from the shaded sea plane beneath each vertex. Only worth it in a seaway.
    pub(super) fn wave_prepare(&self, cv: &Canvas, w: &World, sea: &SeaFrame) -> Option<WaveMesh> {
        let (n_cells, cell) = self.settings.quality.swell_mesh();
        #[allow(non_snake_case)]
        let (N, S) = (n_cells, cell);
        let cam = &self.view;
        let hf = v2(cam.fwd.x, cam.fwd.y);
        let dir = if hf.len() > 1e-3 { hf.norm() } else { v2(0.0, -1.0) };
        let half = N as f32 * S * 0.5;
        let centre = cam.eye.xy() + dir * (half * 0.7);
        let amp = sea.sea.heights_at(centre).0.max(sea.sea.heights_at(cam.eye.xy()).0) + sea.sea.heights_at(centre).1 * 0.5;
        // whirlpools and rogue waves stand out of even a flat sea
        let amp = if sea.extra { amp.max(0.3) } else { amp };
        if amp < 0.09 {
            return None;
        }
        let origin = v2(((centre.x - half) / S).floor() * S, ((centre.y - half) / S).floor() * S);
        let caps = smoothstep(4.0, 9.0, sea.sea.force_at(centre));
        let n1 = N + 1;
        let mut h = vec![0.0f32; n1 * n1];
        let mut col = vec![0u32; n1 * n1];
        let mut wet = vec![false; n1 * n1];
        let k = cv.w as f32 / self.sw;
        for j in 0..n1 {
            for i in 0..n1 {
                let p = origin + v2(i as f32 * S, j as f32 * S);
                let e = ((i as f32 / N as f32 - 0.5).abs().max((j as f32 / N as f32 - 0.5).abs())) * 2.0;
                let fade = 1.0 - smoothstep(0.62, 0.97, e);
                let idx = j * n1 + i;
                let dry = w.terrain.height_at(p) > -0.03;
                wet[idx] = !dry;
                let z = if dry { 0.0 } else { wave_z(sea, p) * fade };
                h[idx] = z;
                // the sea plane's own color here (currents, lanes, foam, fog and all)
                let v = cam.view(v3(p.x, p.y, 0.0));
                let mut c = if v.z > cam.near {
                    let sx = ((cam.cx + cam.f * v.x / v.z) * k) as i32;
                    let sy = ((cam.cy - cam.f * v.y / v.z) * k) as i32;
                    if sx >= 0 && sy >= 0 && sx < cv.w && sy < cv.h {
                        cv.px[(sy * cv.w + sx) as usize]
                    } else {
                        0x163a5a
                    }
                } else {
                    0x163a5a
                };
                // breaking crests
                let crest = z / (amp * 0.5 * WAVE_VIS + 1e-3);
                if crest > 0.5 && caps > 0.0 {
                    let n = self.noise_at(p.x * 2.1 + self.time * 0.3, p.y * 2.1);
                    c = mix(c, 0xe6f0f0, (((crest - 0.5) * 1.8).min(0.85) * caps * (0.55 + n * 0.6)).min(0.9));
                }
                col[idx] = c;
            }
        }
        Some(WaveMesh { n: N, origin, s: S, h, col, wet, peak: amp * 0.5 * WAVE_VIS })
    }

    pub(super) fn wave_draw(&self, cv: &mut Canvas, m: &WaveMesh) {
        // the plane hides nothing the swells don't: clear its depth (land keeps its own)
        let pcam = self.view.scaled(cv.w as f32 / self.sw);
        par_rows_of(&mut cv.zbuf, cv.w, |sy, zrow| {
            for (sx, z) in zrow.iter_mut().enumerate() {
                if *z == Self::plane_at(&pcam, sx as f32 + 0.5, sy as f32 + 0.5) {
                    *z = f32::INFINITY;
                }
            }
        });
        let cam = self.view;
        let sun = super::weather::SUN;
        let n1 = m.n + 1;
        let hgt = |i: usize, j: usize| m.h[j.min(m.n) * n1 + i.min(m.n)];
        // every vertex lit on its own, from the slope of the swell round it (not each facet's
        // own tilt), so the swells roll smoothly instead of reading as flat-cut facets
        let mut vc = vec![0u32; n1 * n1];
        let eye = cam.eye;
        for j in 0..n1 {
            for i in 0..n1 {
                let idx = j * n1 + i;
                if !m.wet[idx] {
                    vc[idx] = m.col[idx];
                    continue;
                }
                let (il, ir) = (i.saturating_sub(1), (i + 1).min(m.n));
                let (jd, ju) = (j.saturating_sub(1), (j + 1).min(m.n));
                let gx = (hgt(ir, j) - hgt(il, j)) / (m.s * (ir - il).max(1) as f32);
                let gy = (hgt(i, ju) - hgt(i, jd)) / (m.s * (ju - jd).max(1) as f32);
                let nrm = v3(-gx, -gy, 1.0).norm();
                let nd = nrm.dot(sun);
                // flat water keeps the plane's color exactly; slopes catch light or fall dark
                let lit = (1.0 + (nd - sun.z) * 2.6).clamp(0.5, 1.5);
                let mut c = shade(m.col[idx], lit);
                // a crest standing up between you and the sky glows green-blue: light through
                // the thin water at its top
                let p = v3(m.origin.x + i as f32 * m.s, m.origin.y + j as f32 * m.s, m.h[idx]);
                let to_eye = (eye - p).norm();
                let back = (1.0 - nrm.dot(to_eye)).max(0.0);
                let crest = (m.h[idx] / (m.peak + 1e-3)).clamp(0.0, 1.0);
                c = mix(c, 0x3f9a9a, (crest * back * 1.4).min(0.38) * (1.0 - self.night * 0.8));
                // the sun (or moon) glinting off the slopes that tilt it back at you
                if self.sun_k > 0.0 {
                    let g = self.glint(p.xy(), v2(gx, gy) * (1.0 / 1.6), eye, super::weather::SUN_SKY, self.sun_k);
                    if g > 0.02 {
                        c = mix(c, 0xfff4d8, (g * 0.5).min(0.6));
                    }
                }
                vc[idx] = c;
            }
        }
        let mut r = r3::R3::new(cv, &cam, (self.haze_c, 1.0e4, 2.0e4));
        let at = |i: usize, j: usize| v3(m.origin.x + i as f32 * m.s, m.origin.y + j as f32 * m.s, m.h[j * n1 + i]);
        for j in 0..m.n {
            for i in 0..m.n {
                let ids = [j * n1 + i, j * n1 + i + 1, (j + 1) * n1 + i + 1, (j + 1) * n1 + i];
                if !ids.iter().any(|&k| m.wet[k]) {
                    continue;
                }
                let p = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                // alternate the diagonal for a less regular pattern
                let tris = if (i + j) % 2 == 0 { [[0, 1, 2], [0, 2, 3]] } else { [[0, 1, 3], [1, 2, 3]] };
                for t in tris {
                    r.tri_shaded(p[t[0]], p[t[1]], p[t[2]], [vc[ids[t[0]]], vc[ids[t[1]]], vc[ids[t[2]]]]);
                }
            }
        }
        drop(r);
        // beyond the swells, the plane's depth again (so far hulls still sit in the water)
        par_rows_of(&mut cv.zbuf, cv.w, |sy, zrow| {
            for (sx, z) in zrow.iter_mut().enumerate() {
                if z.is_infinite() {
                    *z = Self::plane_at(&pcam, sx as f32 + 0.5, sy as f32 + 0.5);
                }
            }
        });
    }

    pub(super) fn terrain_at(&self, cv: &mut Canvas, cam: &Camera, w: &World, sea: &SeaFrame, haze: Color) {
        let time = self.time;
        let pc = w.player_ship().map(|s| s.center()).unwrap_or(self.cam);
        let vision = w.vision();
        let in_hub = w.player == 0;
        let storm_c = w.storm.pos;
        let storm_r = w.storm.r;
        let cw = cv.w;
        let sky = super::weather::Sky::new(self, w, haze);
        let (fog_near, fog_far) = (self.fog_near, self.fog_far);
        // every row's ray meets sea level at one depth: a straight line across the water
        let rows: Vec<Option<f32>> = (0..cv.h)
            .map(|sy| {
                let b = -(sy as f32 + 0.5 - cam.cy) / cam.f;
                let dz = cam.fwd.z + cam.up.z * b;
                if dz >= -1e-4 {
                    None
                } else {
                    Some(-cam.eye.z / dz)
                }
            })
            .collect();
        const LSTEP: i32 = 8;
        par_rows(&mut cv.px, cw, |sy, row| {
            let b = -(sy as f32 + 0.5 - cam.cy) / cam.f;
            let Some(t) = rows[sy as usize] else {
                // sky, per pixel: clouds drift over it
                for (sx, px) in row.iter_mut().enumerate() {
                    let a = (sx as f32 + 0.5 - cam.cx) / cam.f;
                    let dir = cam.fwd + cam.up * b + cam.right * a;
                    *px = self.sky_at(dir, &sky);
                }
                return;
            };
            let base = cam.eye + (cam.fwd + cam.up * b) * t;
            let a0 = (0.5 - cam.cx) / cam.f;
            let start = v2(base.x + cam.right.x * t * a0, base.y + cam.right.y * t * a0);
            let dp = v2(cam.right.x, cam.right.y) * (t / cam.f);
            let fog_k = smoothstep(fog_near, fog_far, t);
            if fog_k > 0.985 {
                row.fill(haze);
                return;
            }
            // Fresnel: water seen at a glancing angle mirrors the sky, looked straight down
            // into it shows its own depths. The reflection is soft (the surface is never still),
            // so the sky is sampled at a few points along the row and blended between.
            let ray = cam.fwd + cam.up * b;
            let cos_i = (-ray.z / ray.len()).clamp(0.0, 1.0);
            let fres = {
                let g = 1.0 - cos_i;
                let g2 = g * g;
                0.02 + 0.98 * g2 * g2
            };
            const RN: usize = 8;
            let mut refl = [0u32; RN + 1];
            if fres > 0.02 {
                for (k, rc) in refl.iter_mut().enumerate() {
                    let a = (k as f32 / RN as f32 * cw as f32 - cam.cx) / cam.f;
                    let mut dir = ray + cam.right * a;
                    dir.z = -dir.z;
                    *rc = self.sky_at(dir, &sky);
                }
            }
            // distant rows: wave detail is finer than a pixel, so shade every 2nd or 4th pixel
            let stride: i32 = if t < 16.0 {
                1
            } else if t < 60.0 {
                2
            } else {
                4
            };
            let dps = dp * stride as f32;
            let mut waves = sea.row(start, dps);
            let lstep = (LSTEP / stride).max(1);
            let mut la = sea.local(start);
            let mut lb = sea.local(start + dps * lstep as f32);
            let mut i = 0;
            let mut sx = 0;
            while sx < cw {
                let p = start + dp * sx as f32;
                let (wx, wy) = (p.x, p.y);
                let k = i % lstep;
                if k == 0 && i > 0 {
                    la = lb;
                    lb = sea.local(p + dps * lstep as f32);
                }
                let c = if wx < 0.0 || wy < 0.0 || wx >= MAP as f32 || wy >= MAP as f32 {
                    let n = self.noise_at(wx * 0.7 + time * 0.1, wy * 0.7);
                    shade(0x1a3a58, 0.85 + n * 0.25)
                } else {
                    let sky_c = if fres > 0.02 {
                        let f = sx as f32 / cw as f32 * RN as f32;
                        let k0 = (f as usize).min(RN - 1);
                        (mix(refl[k0], refl[k0 + 1], f - k0 as f32), fres)
                    } else {
                        (0, 0.0)
                    };
                    self.ground_color(w, sea, &waves, &la, &lb, k as f32 / lstep as f32, p, time, sky_c)
                };
                waves.step();
                let mut c = c;
                // beyond your lookout's eye: a little haze (ships out there aren't shown)
                if !in_hub {
                    let d = p.dist(pc);
                    if d > vision - 1.5 {
                        c = mix(c, mix(shade(c, 0.7), haze, 0.4), smoothstep(vision - 1.5, vision + 3.0, d) * 0.4);
                    }
                }
                // storm shadow
                let ds = p.dist(storm_c);
                if ds < storm_r + 3.0 {
                    let k = 1.0 - smoothstep(storm_r - 4.0, storm_r + 3.0, ds);
                    c = mix(c, 0x1a2228, k * 0.45);
                }
                let c = mix(c, haze, fog_k);
                for j in sx..(sx + stride).min(cw) {
                    row[j as usize] = c;
                }
                sx += stride;
                i += 1;
            }
        });
    }

    /// The ground or sea at `p` as seen from above; `sky` is the sky mirrored in the water there
    /// and how much of it shows (Fresnel).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn ground_color(
        &self,
        w: &World,
        sea: &SeaFrame,
        waves: &RowWaves,
        la: &Local,
        lb: &Local,
        lt: f32,
        p: Vec2,
        time: f32,
        sky: (Color, f32),
    ) -> Color {
        let t = &w.terrain;
        let h = t.height_at(p);
        if h > 0.0 {
            // land, hill-shaded
            let e = 0.35;
            let gx = t.height_at(v2(p.x + e, p.y)) - t.height_at(v2(p.x - e, p.y));
            let gy = t.height_at(v2(p.x, p.y + e)) - t.height_at(v2(p.x, p.y - e));
            let light = 1.0 + (-gx * 0.8 - gy * 0.4) * 1.6;
            // (wet sand, dry sand, low green, high green, rock) by biome
            let (s0, s1, g0, g1, g2, rock) = palette(t.biome_at(p));
            let base = if h < 0.06 {
                mix(s0, s1, h / 0.06)
            } else if h < 0.14 {
                mix(s1, g0, (h - 0.06) / 0.08)
            } else if h < 0.7 {
                mix(g1, g2, (h - 0.14) / 0.56)
            } else {
                mix(g2, rock, smoothstep(0.7, 0.85, h))
            };
            let base = zone_ground(t, p, base);
            let n = self.noise_at(p.x * 3.0, p.y * 3.0);
            return shade(base, light.clamp(0.6, 1.35) * (0.93 + n * 0.14));
        }
        let depth = -h;
        let sd = t.sd_at(p);
        // a cold northern sea: green-teal over the shallows, slate-teal in the deep
        let mut c = if depth > 0.36 { mix(0x22546a, 0x10303f, smoothstep(0.36, 0.85, depth)) } else { mix(0x58b3a2, 0x2a7383, smoothstep(0.0, 0.36, depth)) };
        // the sea surface: swell bands, chop, gust patches and breaking crests
        let loc = Local::lerp(la, lb, lt);
        let mut ws = waves.sample(loc.swell_scale, loc.chop_scale);
        ws.gust = loc.gust;
        // freak weather: a whirlpool's funnel, a rogue wave's crest and the hole before it
        let fx = if sea.extra { w.sea.extra(p, sea.t) } else { Default::default() };
        ws.h += fx.h;
        ws.swell += fx.h;
        ws.grad += fx.grad;
        let (sw_h, ch_h) = (loc.swell_h, loc.chop_h);
        // lit slopes (light from the south-west) and darker troughs
        let lit = -(ws.grad.x * -0.32 + ws.grad.y * 0.95) * 2.4;
        c = shade(c, (1.0 + lit + ws.h * 1.4).clamp(0.6, 1.45));
        // swell crests catch the light as long lines; troughs go dark
        if sw_h > 0.015 {
            let ph = ws.swell / (sw_h * 0.5);
            let vis = smoothstep(0.015, 0.12, sw_h);
            let crest = smoothstep(0.35, 0.95, ph);
            let trough = smoothstep(-0.3, -0.95, ph);
            c = mix(c, 0x3f8496, crest * 0.42 * vis);
            c = mix(c, 0x08202a, trough * 0.3 * vis);
        }
        // cat's paws: a gust darkens and roughens the water before it reaches you
        let g = ws.gust;
        c = mix(c, 0x0f2a44, ((g - 0.55) * 0.9).clamp(0.0, 0.28));
        // fine ripples, rougher in the chop
        let n1 = self.noise_at(p.x * 2.4 + time * 0.35, p.y * 2.4 - time * 0.2);
        let n2 = self.noise_at(p.y * 3.1 - time * 0.3 + 40.0, p.x * 3.1 + 17.0);
        let rough = (ch_h * 9.0).clamp(0.1, 0.7);
        c = shade(c, 1.0 + (n1 - 0.5) * 0.18 * rough);
        // the sky mirrored at a glancing angle: more of it on the crests tilted toward you,
        // less in the troughs (whitecaps and foam, laid on after, keep their own color)
        if sky.1 > 0.0 {
            let tilt = (1.0 + ws.h * 2.0).clamp(0.6, 1.3);
            c = mix(c, sky.0, (sky.1 * 0.8 * tilt).min(0.8));
        }
        // whitecaps where wave crests break: needs wind, more in gusts and against currents
        let f = loc.force;
        let caps = smoothstep(3.0, 7.5, f);
        if caps > 0.0 && ch_h > 0.004 {
            let crest = ws.chop / (ch_h * 0.5) + ws.swell / (sw_h * 0.5 + 0.02) * 0.35;
            let foam = n1 * n2 + (crest - 0.6) * 0.5;
            if foam > 0.5 - caps * 0.12 {
                c = mix(c, 0xeef8f8, ((foam - 0.5 + caps * 0.12) * 4.0).min(0.85) * caps);
            }
            // gale streaks: foam blown into lines along the wind
            if f > 7.0 {
                let wv = w.sea.wind.vec();
                let across = p.dot(wv.perp());
                let streak = self.noise_at(across * 4.0, p.dot(wv) * 0.25 - time * 0.4);
                if streak > 0.62 {
                    c = mix(c, 0xdfeeee, ((streak - 0.62) * 2.5).min(0.4) * smoothstep(7.0, 9.0, f));
                }
            }
        }
        // freak weather: dark water in a whirlpool's throat, a squall's shadow, the hole before a
        // rogue wave; white water on its breaking crest and in the whirlpool's turning arms
        if fx.dark > 0.0 {
            c = mix(c, 0x06121e, fx.dark.min(0.9));
        }
        if fx.foam > 0.02 {
            let n = self.noise_at(p.x * 3.3 - time * 0.5, p.y * 3.3 + time * 0.4);
            c = mix(c, 0xf0f8f8, (fx.foam * (0.55 + 0.7 * n)).min(0.92));
        }
        // sunlight glinting off the slopes that tilt it back at you: a glitter path to the sun
        let g = self.glitter(p, ws.grad, self.view.eye, self.sun_k);
        if g > 0.02 {
            c = mix(c, 0xfff4d8, g.min(0.9));
        }
        // and by night, a cold path to the moon
        if self.moon_k > 0.0 {
            let g = self.glint(p, ws.grad, self.view.eye, super::weather::MOON_SKY, self.moon_k * 0.9);
            if g > 0.02 {
                c = mix(c, 0xf4f8ff, g.min(0.95));
            }
        }
        // the Storm Wall: surf breaking over the shoals
        if t.biome_at(p) == crate::terrain::BIOME_BREAKERS {
            let surf = self.noise_at(p.x * 1.7 - time * 0.9, p.y * 1.7 + time * 0.6);
            c = mix(c, 0xeef6f6, (0.25 + surf * 0.6).min(0.8) * smoothstep(-0.3, -0.05, h));
            c = mix(c, 0x1a2228, 0.25);
        }
        // shoreline foam
        if depth < 0.08 {
            let k = 1.0 - depth / 0.08;
            let wave = 0.5 + 0.5 * ((time * 1.8 + (p.x + p.y) * 1.7 + n1 * 5.0 + ws.swell * 30.0).sin());
            c = mix(c, 0xf2f6f0, k * k * (0.35 + 0.5 * wave));
        }
        // currents: drifting streaks
        let (tx, ty) = (p.x as i32, p.y as i32);
        if in_bounds(tx, ty) && t.current[(ty * MAP + tx) as usize] != 0 {
            let cu = &t.currents[t.current[(ty * MAP + tx) as usize] as usize - 1];
            let dir = (cu.b - cu.a).norm();
            let along = p.dot(dir);
            let across = p.dot(dir.perp());
            let dist = polyline_dist(p, &[cu.a, cu.b]);
            let edge = 1.0 - smoothstep(0.9, 1.9, dist);
            let s = (along * 0.7 - time * 1.4 + self.noise_at(across * 3.0, 3.0) * 4.0).rem_euclid(1.0);
            if s < 0.2 && self.noise_at(across * 5.0, along * 0.15) > 0.38 {
                c = mix(c, 0xd8f2f8, 0.6 * edge * (1.0 - s / 0.2));
            }
            c = mix(c, 0x3a82b4, 0.28 * edge);
        }
        // Crown waters border: dashed gold line
        if sd.abs() < 0.9 {
            let fine = self.sd_smooth(w, p);
            let cc = t.center();
            let arc = (p.y - cc.y).atan2(p.x - cc.x) * t.atlas.spec.crown_r;
            if fine.abs() < 0.09 && (arc * 0.45).rem_euclid(1.0) < 0.55 {
                c = mix(c, 0xffd866, 0.9);
            } else if fine.abs() < 0.3 {
                c = mix(c, 0xf3c75a, 0.12 * (1.0 - fine.abs() / 0.3));
            }
        }
        // the lane: faint channel markings
        if in_bounds(tx, ty) && t.lane[(ty * MAP + tx) as usize] {
            for l in &t.atlas.lanes {
                let d = polyline_dist(p, &l.path);
                if (d - 2.05).abs() < 0.08 {
                    c = mix(c, 0xe6e0c8, 0.35);
                }
            }
        }
        c
    }

    pub(super) fn sd_smooth(&self, w: &World, p: Vec2) -> f32 {
        let _ = v3;
        // bilinear over tile centers
        let t = &w.terrain;
        let fx = p.x - 0.5;
        let fy = p.y - 0.5;
        let x0 = fx.floor() as i32;
        let y0 = fy.floor() as i32;
        let g = |x: i32, y: i32| t.crown_sd[((y.clamp(0, MAP - 1)) * MAP + x.clamp(0, MAP - 1)) as usize];
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;
        let a = g(x0, y0) + (g(x0 + 1, y0) - g(x0, y0)) * tx;
        let b = g(x0, y0 + 1) + (g(x0 + 1, y0 + 1) - g(x0, y0 + 1)) * tx;
        a + (b - a) * ty
    }
}
