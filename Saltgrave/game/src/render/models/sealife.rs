//! Whales, dolphins and sharks (the simulation is `crate::sealife`).
use super::*;
use crate::sealife::{Creature, Kind};
use sg_engine::math::lerp_angle;

/// One creature as it is this frame (`alpha` is how far into the tick).
pub fn draw_creature(r: &mut R3, c: &Creature, sea: &SeaFrame, alpha: f32, time: f32) {
    let p = c.prev + (c.pos - c.prev) * alpha;
    let h = lerp_angle(c.prev_heading, c.heading, alpha);
    let fwd = angle_vec(h);
    let wz = crate::render::wave_z(sea, p);
    let seed = (c.seed % 1000) as f32 * 0.01;
    match c.kind {
        Kind::Whale => draw_whale(r, p, fwd, wz, c.surfaced(), c.blow(), time, seed),
        Kind::Dolphin => draw_dolphin(r, p, fwd, wz, (c.phase + alpha / 11.0).fract(), time),
        Kind::Shark => draw_shark(r, p, fwd, wz, time, seed),
    }
}

/// A great whale's back rolling through the surface: a long dark hump, a small fin, the
/// flukes coming up as it sounds; and the blow, a column of spray, as it first comes up.
fn draw_whale(r: &mut R3, p: Vec2, fwd: Vec2, wz: f32, up: f32, blow: f32, time: f32, seed: f32) {
    let side = fwd.perp();
    let back = 0x3a4652;
    let belly = 0x8a96a0;
    if up > 0.02 {
        let z = wz - 0.3 + 0.32 * up;
        // the body: rings along its length, widest a third back from the head
        let n = 9;
        let len = 1.8;
        let ring = |i: usize| -> (Vec2, f32) {
            let t = i as f32 / (n - 1) as f32;
            let w = (t * std::f32::consts::PI).sin().powf(0.6) * 0.3 * (1.0 - t * 0.35) + 0.02;
            (p + fwd * (len * 0.4 - t * len), w)
        };
        let sides = 7;
        let mut prev: Option<Vec<Vec3>> = None;
        for i in 0..n {
            let (c, w) = ring(i);
            let pts: Vec<Vec3> = (0..sides)
                .map(|k| {
                    let a = k as f32 / sides as f32 * std::f32::consts::TAU;
                    let o = side * (a.cos() * w);
                    Vec3::from2(c + o, z + a.sin() * w * 0.7)
                })
                .collect();
            if let Some(q) = &prev {
                for k in 0..sides {
                    let k2 = (k + 1) % sides;
                    let col = if (k + sides / 4) % sides > sides / 2 { belly } else { back };
                    r.quad(q[k], q[k2], pts[k2], pts[k], col);
                }
            }
            prev = Some(pts);
        }
        // the little dorsal fin two thirds back
        let (fc, fw) = ring(5);
        let fz = z + fw * 0.7;
        r.tri(Vec3::from2(fc + fwd * 0.1, fz), Vec3::from2(fc - fwd * 0.12, fz), Vec3::from2(fc - fwd * 0.15, fz + 0.1), back);
        // flukes lifting as it goes under
        let (tc, _) = ring(n - 1);
        let lift = (1.0 - up) * 0.45 + 0.05;
        let tail = Vec3::from2(tc - fwd * 0.15, z + lift);
        for s in [-1.0f32, 1.0] {
            r.tri(Vec3::from2(tc, z + 0.03), tail + Vec3::from2(side * (0.4 * s) - fwd * 0.08, 0.0), tail, back);
        }
        // white water along its flanks
        r.disc(Vec3::from2(p, wz + 0.03), 1.1, 0.35, fwd, 0xe8f2f2, (45.0 * up) as u32);
    }
    if blow > 0.0 {
        let hole = p + fwd * 0.5;
        for k in 0..8 {
            let ph = (time * 0.7 + k as f32 * 0.125 + seed).fract();
            let ht = 0.15 + 0.8 * blow * ph;
            let spread = 0.05 + 0.2 * ph;
            let o = angle_vec(k as f32 * 2.4 + seed) * spread;
            r.glow(Vec3::from2(hole + o, wz + ht), 0.09 + 0.1 * ph, 0xf4f8fa, 0.55 * blow * (1.0 - ph * 0.6));
        }
    }
}

/// A dolphin, arcing up out of the water and back in.
fn draw_dolphin(r: &mut R3, p: Vec2, fwd: Vec2, wz: f32, phase: f32, time: f32) {
    let _ = time;
    // out of the water for the middle of the leap
    let leap = (phase * std::f32::consts::PI).sin();
    let z = wz - 0.05 + leap * 0.16;
    let pitch = (0.5 - phase) * 1.4;
    let dir = Vec3::from2(fwd * pitch.cos(), pitch.sin());
    let side = Vec3::from2(fwd.perp(), 0.0);
    let c = Vec3::from2(p, z);
    let (body, belly) = (0x5a6a78, 0xc8d0d4);
    let nose = c + dir * 0.13;
    let tail = c - dir * 0.12;
    let up = dir.cross(side).norm() * -1.0;
    let up = if up.z < 0.0 { up * -1.0 } else { up };
    let w = 0.035;
    let top = c + up * w;
    let bot = c - up * w;
    for s in [-1.0f32, 1.0] {
        let sd = side * (w * s);
        r.tri(nose, top, c + sd, body);
        r.tri(nose, bot, c + sd, belly);
        r.tri(tail, top, c + sd, body);
        r.tri(tail, bot, c + sd, belly);
        // flukes
        r.tri(tail, tail - dir * 0.04 + side * (0.05 * s), tail + dir * 0.02, body);
        // flippers
        r.tri(c + dir * 0.04 + sd, c + dir * 0.01 + side * (0.06 * s) - up * 0.02, c + sd, body);
    }
    // beak and dorsal fin
    r.tri(nose, nose + dir * 0.03, nose - up * 0.012, body);
    r.tri(top - dir * 0.01, top - dir * 0.065, top - dir * 0.06 + up * 0.05, body);
    if leap < 0.35 {
        r.disc(Vec3::from2(p, wz + 0.03), 0.14, 0.07, fwd, 0xf4f8fa, 90);
    }
}

/// A shark's fin cutting the water, the shadow of its body under it.
fn draw_shark(r: &mut R3, p: Vec2, fwd: Vec2, wz: f32, time: f32, seed: f32) {
    let bob = (time * 2.0 + seed).sin() * 0.02;
    let base = Vec3::from2(p, wz + bob);
    let f = Vec3::from2(fwd, 0.0);
    let col = 0x4a5560;
    r.tri(base + f * 0.05, base - f * 0.05, base - f * 0.07 + v3(0.0, 0.0, 0.1), col);
    r.tri(base - f * 0.14, base - f * 0.19, base - f * 0.21 + v3(0.0, 0.0, 0.05), shade(col, 0.85));
    // the dark of its body just under the surface, and the ripple off the fin
    r.disc(Vec3::from2(p - fwd * 0.07, wz - 0.01), 0.22, 0.06, fwd, 0x1a242c, 80);
    r.disc(Vec3::from2(p - fwd * 0.05, wz + 0.02), 0.12, 0.035, fwd, 0xe8f2f2, 70);
}
