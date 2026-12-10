//! Under the water: what a diver sees (the simulation is `crate::diving` and `crate::reef`).
//!
//! The view is drawn on its own: a water-colored background that brightens toward the
//! surface overhead, the seabed as a lit mesh round you with caustics playing over it, the
//! underside of the surface, kelp, coral and rocks scattered by hash over the bottom, the
//! oyster beds, the reef's creatures, light shafts, drifting specks and your own bubbles.
//! Everything fades into the water a few body lengths off.

use super::r3::R3;
use super::*;
use crate::reef::{Fauna, Swimmer};
use sg_engine::gfx::mix256;

/// How far you can see under water (world units), and where the murk starts.
const SEE_FAR: f32 = 7.0;
const SEE_NEAR: f32 = 0.3;
/// The seabed mesh's reach round the diver, and its grid.
const BED_R: f32 = 7.0;
const BED_STEP: f32 = 0.2;

/// Light playing on the seabed through the waves: a cheap interference of moving ripples.
fn caustic(x: f32, y: f32, t: f32) -> f32 {
    let a = (x * 4.3 + t * 1.3).sin() + (y * 3.7 - t * 1.1).sin();
    let b = ((x + y) * 3.1 + t * 0.9).sin() + ((x - y) * 3.9 - t * 1.5).sin();
    let v = (a * b * 0.25).abs();
    (1.0 - v).powi(6)
}

/// The water's color at this depth (world units below the surface) and daylight.
fn water_col(depth: f32, day: f32) -> Color {
    let c = mix(0x3a9eb0, 0x0e3f5e, smoothstep(0.0, 2.0, depth));
    shade(c, 0.25 + 0.75 * day)
}

impl Renderer {
    /// The whole frame while the diver is under.
    pub(super) fn render_under(&mut self, cv: &mut Canvas, w: &World, alpha: f32) {
        let Some(wv) = self.walk.clone() else { return };
        let cam = self.view;
        let time = self.time;
        let day = 1.0 - 0.85 * smoothstep(0.2, 0.9, self.night);
        let depth_here = -wv.pos.z;
        let haze = water_col(depth_here + 0.6, day);
        let bright = water_col(0.0, day);
        let deep = water_col(depth_here + 2.0, day);
        // the water itself: dark below, bright toward the surface, Snell's window overhead
        let (cw, ch) = (cv.w, cv.h);
        let eye_depth = -cam.eye.z;
        par_rows(&mut cv.px, cw, |sy, row| {
            for (sx, px) in row.iter_mut().enumerate() {
                let r = cam.ray(sx as f32, sy as f32);
                let elev = r.z / (r.x * r.x + r.y * r.y).sqrt().max(1e-4);
                let mut c = mix(deep, haze, smoothstep(-0.8, 0.0, elev));
                c = mix(c, bright, smoothstep(0.0, 0.9, elev));
                if elev > 0.4 {
                    // the surface overhead, rippling
                    let k = eye_depth.max(0.05) / r.z.max(1e-3);
                    let (hx, hy) = (cam.eye.x + r.x * k, cam.eye.y + r.y * k);
                    let rip = caustic(hx * 3.0, hy * 3.0, time * 0.7);
                    let win = smoothstep(0.9, 1.6, elev) * (0.3 + 0.7 * day);
                    c = mix(c, 0xd8f4f4, (win * (0.35 + 0.4 * rip)).min(0.85));
                }
                *px = c;
            }
        });
        cv.clear_depth();
        let _ = (ch, alpha);
        {
            let mut r = R3::new(cv, &cam, (haze, SEE_NEAR, SEE_FAR));
            Self::seabed(&mut r, w, wv.pos.xy(), time, day);
            Self::bed_props(&mut r, w, wv.pos.xy(), time, wv.pos.xy());
            for t in w.oysters_near(wv.pos.xy(), 5.0) {
                let p = crate::walk::tile_center(t);
                draw_oyster(&mut r, Vec3::from2(p, w.seabed_z(p) + 0.004), hash01(t.0, t.1, 0x0157), time);
            }
            for c in &w.reef.life {
                draw_fauna(&mut r, w, c, self.alpha, time);
            }
            draw_swimmer(&mut r, wv.pos, wv.facing, wv.phase, true, time);
            // your breath, bubbling up
            let fwd = angle_vec(wv.facing);
            for k in 0..6 {
                let ph = (time * 0.8 + k as f32 * 0.17).fract();
                let wob = (time * 5.0 + k as f32 * 2.0).sin() * 0.01;
                let p = wv.pos + Vec3::from2(fwd * 0.03 + v2(wob, -wob), 0.03 + ph * 0.5);
                if p.z < -0.01 {
                    r.glow(p, 0.006 + 0.004 * ph, 0xe8f8ff, 0.7 * (1.0 - ph));
                }
            }
            // light shafts slanting down from the surface
            if day > 0.3 {
                for k in 0..7 {
                    let a = k as f32 * 0.9 + (time * 0.05).sin();
                    let base = wv.pos.xy() + angle_vec(a + cam.yaw) * (1.0 + k as f32 * 0.6);
                    let sway = (time * 0.4 + k as f32).sin() * 0.15;
                    let top = Vec3::from2(base + v2(sway, 0.0), -0.01);
                    let bot = Vec3::from2(base + v2(sway + 0.3, 0.2), w.seabed_z(base).max(-2.5));
                    let side = Vec3::from2(angle_vec(cam.yaw + std::f32::consts::FRAC_PI_2) * 0.08, 0.0);
                    let alpha = (22.0 * day) as u32;
                    r.tri_glass(top - side, top + side, bot, 0xe8fbff, alpha);
                }
            }
            // specks drifting in the water round you
            for k in 0..60 {
                let h = |s: u32| hash01(k, s as i32, 0x5e7c);
                let o = v3(h(1) - 0.5, h(2) - 0.5, h(3) - 0.5) * 2.4;
                let drift = v3((time * 0.05 + h(4) * 6.0).sin() * 0.05, (time * 0.04 + h(5) * 6.0).cos() * 0.05, -(time * 0.02 + h(6)).fract() * 0.3);
                let mut p = cam.eye + cam.fwd * 1.2 + o + drift;
                p.z = p.z.min(-0.01);
                r.glow(p, 0.0035, 0xd8eef0, 0.35);
            }
        }
        self.under_grade(cv, day);
    }

    /// The seabed round the diver: sand, rock and weed, lit by the slope with caustics on it.
    fn seabed(r: &mut R3, w: &World, c: Vec2, time: f32, day: f32) {
        let n = (BED_R / BED_STEP) as i32;
        let (gx, gy) = ((c.x / BED_STEP).floor() as i32, (c.y / BED_STEP).floor() as i32);
        let z_at = |x: i32, y: i32| w.terrain.height_at(v2(x as f32 * BED_STEP, y as f32 * BED_STEP)) * LAND_Z;
        let light = super::weather::SUN * (1.0 / super::weather::SUN.len());
        // corner heights once
        let side = (2 * n + 2) as usize;
        let mut zs = vec![0.0f32; side * side];
        for j in 0..side {
            for i in 0..side {
                zs[j * side + i] = z_at(gx - n + i as i32, gy - n + j as i32);
            }
        }
        for j in 0..side - 1 {
            for i in 0..side - 1 {
                let (x, y) = (gx - n + i as i32, gy - n + j as i32);
                let p0 = v2(x as f32 * BED_STEP, y as f32 * BED_STEP);
                if p0.dist(c) > BED_R {
                    continue;
                }
                let z = [zs[j * side + i], zs[j * side + i + 1], zs[(j + 1) * side + i + 1], zs[(j + 1) * side + i]];
                let wp = [
                    Vec3::from2(p0, z[0]),
                    Vec3::from2(p0 + v2(BED_STEP, 0.0), z[1]),
                    Vec3::from2(p0 + v2(BED_STEP, BED_STEP), z[2]),
                    Vec3::from2(p0 + v2(0.0, BED_STEP), z[3]),
                ];
                let gxs = (z[1] + z[2] - z[0] - z[3]) * 0.5 / BED_STEP;
                let gys = (z[3] + z[2] - z[0] - z[1]) * 0.5 / BED_STEP;
                let nrm = v3(-gxs, -gys, 1.0);
                let slope = 1.0 - 1.0 / nrm.len();
                let lit = (nrm.dot(light) / nrm.len()).max(0.0);
                let zc = (z[0] + z[2]) * 0.5;
                // sand on the flats, rock on the slopes, weed in patches
                let h = 0.5 + 0.35 * (fbm(x as f32 * 0.31, y as f32 * 0.31, 2, 91) - 0.5) + 0.12 * (hash01(x, y, 0x5ea) - 0.5);
                let weed = fbm(x as f32 * 0.07, y as f32 * 0.07, 2, 77) > 0.62;
                let mut col = if slope > 0.25 {
                    mix(0x8a8676, 0x5e5e58, h)
                } else if weed {
                    mix(0x4e7a3a, 0x3a6a42, h)
                } else {
                    mix(0xd8c898, 0xc0ae82, h)
                };
                if zc > 0.0 {
                    col = mix(col, 0x7a7a5a, 0.3);
                }
                let depth = (-zc).max(0.0);
                let cau = caustic(p0.x, p0.y, time) * (1.0 - smoothstep(0.0, 1.6, depth)) * day;
                let k = (0.45 + 0.6 * lit) * (1.0 - 0.35 * smoothstep(0.0, 2.0, depth)) + 0.5 * cau;
                let col = shade(col, k * (0.35 + 0.65 * day));
                // the bed takes on the water's color
                let col = mix(col, water_col(depth, day), 0.25 + 0.2 * smoothstep(0.0, 2.0, depth));
                r.tri_flat(wp[0], wp[1], wp[2], col);
                r.tri_flat(wp[0], wp[2], wp[3], col);
            }
        }
    }

    /// Kelp, coral and rocks, scattered over the seabed by hash so they stay put.
    fn bed_props(r: &mut R3, w: &World, c: Vec2, time: f32, diver: Vec2) {
        let step = 0.3;
        let n = (6.0 / step) as i32;
        let (gx, gy) = ((c.x / step).floor() as i32, (c.y / step).floor() as i32);
        for dy in -n..=n {
            for dx in -n..=n {
                let (x, y) = (gx + dx, gy + dy);
                let h = hash01(x, y, 0xbed);
                if h > 0.22 {
                    continue;
                }
                let p = v2((x as f32 + hash01(x, y, 0xbe1)) * step, (y as f32 + hash01(x, y, 0xbe2)) * step);
                if p.dist(c) > 6.0 {
                    continue;
                }
                let depth = w.water_depth(p);
                if depth < 0.08 {
                    continue;
                }
                let bed = w.seabed_z(p);
                let seed = hash01(x, y, 0xbe3);
                if h < 0.09 && depth > 0.15 {
                    draw_kelp(r, Vec3::from2(p, bed), (-bed).min(0.9) * (0.5 + 0.5 * seed), seed, time);
                } else if h < 0.17 && depth < 0.9 {
                    draw_coral(r, Vec3::from2(p, bed), seed);
                } else {
                    // a boulder or two, never right where you're swimming
                    if p.dist(diver) > 0.3 {
                        let s = 0.02 + 0.04 * seed;
                        r.ball(Vec3::from2(p, bed + s * 0.5), s, mix(0x6a6a62, 0x7a7466, seed));
                        if seed > 0.5 {
                            r.ball(Vec3::from2(p + angle_vec(seed * 20.0) * s * 1.2, bed + s * 0.3), s * 0.6, 0x5e5e58);
                        }
                    }
                }
            }
        }
    }

    /// Murk at the edges and a cool cast over everything.
    fn under_grade(&self, cv: &mut Canvas, day: f32) {
        let (w, h) = (cv.w, cv.h);
        let (cx, cy) = (w as f32 * 0.5, h as f32 * 0.5);
        let inv = 1.0 / (cx * cx + cy * cy);
        let tint = shade(0x0a3048, 0.4 + 0.6 * day);
        par_rows(&mut cv.px, w, |sy, row| {
            let dy = sy as f32 - cy;
            for (sx, px) in row.iter_mut().enumerate() {
                let dx = sx as f32 - cx;
                let d2 = (dx * dx + dy * dy) * inv;
                let k = (40.0 + 150.0 * d2 * d2) as u32;
                *px = mix256(*px, tint, k.min(200));
            }
        });
    }
}

/// You, swimming: stretched out, legs kicking, arms sweeping; or upright treading water at the
/// surface.
pub fn draw_swimmer(r: &mut R3, at: Vec3, facing: f32, phase: f32, under: bool, time: f32) {
    let fwd = angle_vec(facing);
    let side = fwd.perp();
    let (coat, skin, hair, legs) = (0x24508f, 0xd8a47a, 0x3a2a1c, 0x3a3a48);
    if under {
        // horizontal: head forward, kicking legs behind
        let c = at + v3(0.0, 0.0, 0.0);
        let f3 = Vec3::from2(fwd, 0.0);
        let s3 = Vec3::from2(side, 0.0);
        let up = v3(0.0, 0.0, 1.0);
        let kick = (phase * 1.3 + time * 5.0).sin();
        let torso_a = c + f3 * 0.04;
        let torso_b = c - f3 * 0.04;
        r.pole(torso_b, torso_a, 0.025, coat);
        r.ball(torso_a + f3 * 0.035 + up * 0.005, 0.02, skin);
        r.ball(torso_a + f3 * 0.03 + up * 0.016, 0.014, hair);
        for s in [-1.0f32, 1.0] {
            let hip = torso_b + s3 * (0.012 * s);
            let knee = hip - f3 * 0.045 + up * (0.012 * kick * s);
            let foot = knee - f3 * 0.04 + up * (0.02 * kick * s);
            r.pole(hip, knee, 0.009, legs);
            r.pole(knee, foot, 0.008, legs);
            let sweep = (time * 2.5).sin() * 0.5 + 0.5;
            let sh = torso_a + s3 * (0.022 * s);
            let hand = sh + f3 * (0.02 + 0.04 * (1.0 - sweep)) + s3 * (0.05 * sweep * s);
            r.pole(sh, hand, 0.007, coat);
            r.ball(hand, 0.007, skin);
        }
    } else {
        // treading water: head and shoulders out
        let c = at;
        r.pole(c, c + v3(0.0, 0.0, 0.11), 0.026, coat);
        r.ball(c + v3(0.0, 0.0, 0.14), 0.021, skin);
        r.ball(c + v3(0.0, 0.0, 0.152) - Vec3::from2(fwd * 0.006, 0.0), 0.016, hair);
        for s in [-1.0f32, 1.0] {
            let sweep = (time * 3.0 + s).sin();
            let sh = c + v3(0.0, 0.0, 0.1) + Vec3::from2(side * (0.025 * s), 0.0);
            let hand = sh + Vec3::from2(side * (0.06 * s) + fwd * (0.03 * sweep), -0.03);
            r.pole(sh, hand, 0.008, coat);
        }
    }
}

/// A strand of kelp swaying from the seabed toward the light.
fn draw_kelp(r: &mut R3, base: Vec3, height: f32, seed: f32, time: f32) {
    let segs = 6;
    let mut prev = base;
    for k in 1..=segs {
        let t = k as f32 / segs as f32;
        let sway = (time * 0.9 + seed * 9.0 + t * 2.5).sin() * 0.05 * t;
        let p = base + v3(sway, sway * 0.6, height * t);
        let w = 0.018 * (1.0 - t * 0.5);
        let col = mix(0x5a7a2a, 0x8a9a3a, t);
        let off = v3(w, 0.0, 0.0);
        r.quad(prev - off, prev + off, p + off, p - off, col);
        // a leaf off each joint
        if k < segs {
            let s = if k % 2 == 0 { 1.0 } else { -1.0 };
            r.tri(p, p + v3(0.05 * s, 0.02, 0.03), p + v3(0.0, 0.0, 0.05), 0x7a8a32);
        }
        prev = p;
    }
}

/// A clump of coral: branching fingers or a brain-coral dome, in reef colors.
fn draw_coral(r: &mut R3, base: Vec3, seed: f32) {
    let cols = [0xe0705a, 0xe8b04a, 0xb060a0, 0xf0d0b0, 0x60a0a0];
    let col = cols[((seed * 97.0) as usize) % cols.len()];
    if seed < 0.4 {
        r.ball(base + v3(0.0, 0.0, 0.02), 0.035 + seed * 0.05, col);
    } else {
        for k in 0..5 {
            let a = k as f32 * 1.3 + seed * 7.0;
            let o = angle_vec(a) * 0.02;
            let tip = base + v3(o.x * 2.0, o.y * 2.0, 0.05 + 0.03 * ((k as f32 + seed * 5.0).sin() * 0.5 + 0.5));
            r.pole(base + v3(o.x, o.y, 0.0), tip, 0.007, col);
            r.ball(tip, 0.009, shade(col, 1.15));
        }
    }
}

/// An oyster lying on the sand, its shell a little open.
fn draw_oyster(r: &mut R3, at: Vec3, seed: f32, time: f32) {
    let a = angle_vec(seed * 6.28);
    let s = a.perp();
    let sz = 0.022;
    let pts: Vec<Vec3> = (0..7)
        .map(|k| {
            let t = k as f32 / 7.0 * std::f32::consts::TAU;
            at + Vec3::from2(a * (t.cos() * sz) + s * (t.sin() * sz * 0.75), 0.0)
        })
        .collect();
    let top = at + v3(0.0, 0.0, 0.012);
    for k in 0..7 {
        r.tri(pts[k], pts[(k + 1) % 7], top, if k % 2 == 0 { 0x8a7e6a } else { 0x9a8e78 });
    }
    // a glint inside now and then
    let g = ((time * 0.7 + seed * 11.0).sin() * 0.5 + 0.5).powi(8);
    if g > 0.1 {
        r.glow(top + v3(0.0, 0.0, 0.004), 0.006, 0xfff8f0, g * 0.8);
    }
}

/// One reef creature as it is this frame.
fn draw_fauna(r: &mut R3, w: &World, c: &Swimmer, alpha: f32, time: f32) {
    let p = c.prev + (c.pos - c.prev) * alpha;
    let h = lerp_angle(c.prev_heading, c.heading, alpha);
    let fwd = angle_vec(h);
    let side = fwd.perp();
    let bed = w.seabed_z(p);
    let z = (bed + (0.0 - bed) * c.lift).min(-0.02);
    let at = Vec3::from2(p, z);
    let f3 = Vec3::from2(fwd, 0.0);
    let s3 = Vec3::from2(side, 0.0);
    let up = v3(0.0, 0.0, 1.0);
    let ph = c.phase * std::f32::consts::TAU + time * 3.0;
    let seed = (c.seed % 1000) as f32 * 0.001;
    match c.kind {
        Fauna::ReefFish => {
            let cols = [0xf0c040, 0x50a0e0, 0xf07040, 0xe8e8f0];
            fish(r, at, f3, s3, 0.028, 0.012, cols[(c.seed % 4) as usize], 0xfff0c0, ph * 3.0);
        }
        Fauna::Grouper => fish(r, at + up * 0.03, f3, s3, 0.11, 0.04, 0x7a6a4a, 0xb0a07a, ph),
        Fauna::Crab => {
            let b = at + up * 0.01;
            r.ball(b, 0.016, 0xc84a2a);
            for s in [-1.0f32, 1.0] {
                for k in 0..3 {
                    let o = f3 * ((k as f32 - 1.0) * 0.01) + s3 * (0.016 * s);
                    let leg = b + o + s3 * (0.012 * s) - up * 0.01 + f3 * ((ph * 4.0 + k as f32).sin() * 0.003);
                    r.pole(b + o, leg, 0.002, 0xa83a22);
                }
                let claw = b + f3 * 0.024 + s3 * (0.012 * s);
                r.ball(claw, 0.007, 0xd85a3a);
            }
        }
        Fauna::Octopus => {
            let b = at + up * 0.03;
            let col = mix(0xa8584a, 0x8a6a5a, (time * 0.3 + seed * 6.0).sin() * 0.5 + 0.5);
            r.ball(b, 0.028, col);
            for k in 0..8 {
                let a = k as f32 / 8.0 * std::f32::consts::TAU + h;
                let o = angle_vec(a);
                let mut prev = b - up * 0.012;
                for j in 1..=3 {
                    let t = j as f32 / 3.0;
                    let curl = (ph + k as f32 + t * 3.0).sin() * 0.012;
                    let q = b + Vec3::from2(o * (0.025 + 0.03 * t) + o.perp() * curl, -0.025 - 0.005 * t);
                    r.pole(prev, q, 0.005 * (1.2 - t), col);
                    prev = q;
                }
            }
            r.ball(b + f3 * 0.018 + s3 * 0.01 + up * 0.005, 0.004, 0x1a1a1a);
            r.ball(b + f3 * 0.018 - s3 * 0.01 + up * 0.005, 0.004, 0x1a1a1a);
        }
        Fauna::Eel => {
            // its head and neck out of a rock, swaying
            let rock = at;
            r.aabb(rock - v3(0.05, 0.05, 0.01), rock + v3(0.05, 0.05, 0.05), 0x5e5e56, 0x707066);
            let mut prev = rock + f3 * 0.04 + up * 0.03;
            for j in 1..=5 {
                let t = j as f32 / 5.0;
                let sw = (ph * 0.7 + t * 2.0).sin() * 0.01;
                let q = rock + f3 * (0.04 + 0.06 * t) + s3 * sw + up * (0.03 + 0.02 * t);
                r.pole(prev, q, 0.012, 0x5a6a2a);
                prev = q;
            }
            r.ball(prev + f3 * 0.008, 0.012, 0x6a7a32);
        }
        Fauna::Ray => {
            let b = at + up * 0.015;
            let flap = (ph).sin() * 0.02;
            let nose = b + f3 * 0.06;
            let tail = b - f3 * 0.07;
            for s in [-1.0f32, 1.0] {
                let wing = b + s3 * (0.08 * s) + up * flap - f3 * 0.01;
                r.tri(nose, wing, tail, 0x6a6a5a);
            }
            r.pole(tail, tail - f3 * 0.1 + up * (flap * 0.5), 0.003, 0x5a5a4a);
        }
        Fauna::Turtle => {
            let b = at;
            let col = 0x5a6a3a;
            let pts: Vec<Vec3> = (0..8)
                .map(|k| {
                    let t = k as f32 / 8.0 * std::f32::consts::TAU;
                    b + f3 * (t.cos() * 0.06) + s3 * (t.sin() * 0.045)
                })
                .collect();
            let top = b + up * 0.03;
            for k in 0..8 {
                r.tri(pts[k], pts[(k + 1) % 8], top, if k % 2 == 0 { col } else { 0x6a7a42 });
            }
            r.ball(b + f3 * 0.075 + up * 0.005, 0.016, 0x8a9a6a);
            let stroke = ph.sin();
            for s in [-1.0f32, 1.0] {
                let sh = b + f3 * 0.03 + s3 * (0.04 * s);
                r.tri(sh, sh + s3 * (0.06 * s) - f3 * (0.02 + 0.02 * stroke) + up * (0.02 * stroke), sh - f3 * 0.02, 0x8a9a6a);
                let hip = b - f3 * 0.04 + s3 * (0.03 * s);
                r.tri(hip, hip + s3 * (0.025 * s) - f3 * 0.02, hip - f3 * 0.015, 0x8a9a6a);
            }
        }
        Fauna::Jellyfish => {
            let pulse = 1.0 + 0.15 * (ph * 0.8).sin();
            let b = at;
            let keep = r.alpha;
            r.alpha = 150;
            r.ball(b, 0.022 * pulse, 0xe0b0e8);
            r.alpha = keep;
            r.glow(b, 0.03, 0xf0d0ff, 0.3);
            for k in 0..6 {
                let a = k as f32 / 6.0 * std::f32::consts::TAU;
                let o = angle_vec(a) * 0.012;
                let mut prev = b + Vec3::from2(o, -0.005);
                for j in 1..=3 {
                    let sw = (time * 2.0 + k as f32 + j as f32).sin() * 0.006;
                    let q = b + Vec3::from2(o + v2(sw, -sw), -0.02 * j as f32);
                    r.line(prev, q, 0xe8c8f0);
                    prev = q;
                }
            }
        }
        Fauna::Shark => {
            fish(r, at, f3, s3, 0.2, 0.035, 0x6a7680, 0xc8d0d4, ph * 0.6);
            // dorsal fin and pectorals
            let top = at + up * 0.03;
            r.tri(top + f3 * 0.03, top - f3 * 0.04, top - f3 * 0.05 + up * 0.06, 0x5a6670);
            for s in [-1.0f32, 1.0] {
                let p0 = at + f3 * 0.03 - up * 0.01;
                r.tri(p0, p0 - f3 * 0.04, p0 - f3 * 0.06 + s3 * (0.07 * s) - up * 0.02, 0x5a6670);
            }
        }
    }
}

/// A fish: a lens-shaped body with a tail beating side to side.
#[allow(clippy::too_many_arguments)]
fn fish(r: &mut R3, at: Vec3, f3: Vec3, s3: Vec3, len: f32, ht: f32, back: Color, belly: Color, ph: f32) {
    let up = v3(0.0, 0.0, 1.0);
    let beat = ph.sin();
    let nose = at + f3 * (len * 0.5);
    let mid = at;
    let tail = at - f3 * (len * 0.35) + s3 * (beat * len * 0.06);
    let wid = len * 0.12;
    let top = mid + up * ht;
    let bot = mid - up * ht * 0.8;
    for s in [-1.0f32, 1.0] {
        let sd = mid + s3 * (wid * s);
        r.tri(nose, top, sd, back);
        r.tri(nose, sd, bot, belly);
        r.tri(tail, top, sd, back);
        r.tri(tail, sd, bot, belly);
    }
    let fin = tail - f3 * (len * 0.18) + s3 * (beat * len * 0.12);
    r.tri(tail, fin + up * (ht * 0.9), fin - up * (ht * 0.9), back);
}
