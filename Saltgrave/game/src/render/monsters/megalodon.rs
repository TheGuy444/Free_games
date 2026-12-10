//! The Megalodon: a shark the length of a sloop. Cruising and circling, a great grey back awash
//! and a fin as tall as a man cutting the water; breaching alongside its prey, the whole fore
//! part of it up out of the sea, pitched up, jaws wide on rows of white teeth. Dead, it rolls
//! belly up and sinks away in a cloud of blood. Also: blood slicks on the water.
use super::kraken::froth;
use crate::blood::Slick;
use crate::monsters::megalodon::{Megalodon, MEG_LEN};
use crate::render::r3::R3;
use crate::sea::SeaFrame;
use sg_engine::gfx::{mix, shade};
use sg_engine::math::{angle_vec, lerp_angle, v2, v3, Vec3};

const BACK: u32 = 0x4b5763;
const BELLY: u32 = 0xd8d6cc;
const PALE: u32 = 0x9aa0a4;
const MOUTH: u32 = 0x5a1418;
const TOOTH: u32 = 0xf4f0e0;
const BLOOD: u32 = 0x6a0a0e;

/// Half-width of its body `t` of the way from nose (0) to tail (1).
fn girth(t: f32) -> f32 {
    let w = if t < 0.3 { (t / 0.3).powf(0.55) } else { 1.0 - ((t - 0.3) / 0.7).powf(1.3) * 0.88 };
    0.44 * w.max(0.04)
}

/// The Megalodon as it is this frame (`alpha` is how far into the tick).
pub fn draw_megalodon(r: &mut R3, m: &Megalodon, sea: &SeaFrame, alpha: f32, time: f32) {
    let p = m.prev + (m.pos - m.prev) * alpha;
    let heading = lerp_angle(m.prev_heading, m.heading, alpha);
    let fwd = angle_vec(heading);
    let wz = crate::render::wave_z(sea, p);
    let dead = m.dead();
    let death = m.death();
    let breach = m.breach();
    let shown = m.shown();
    let seed = (m.seed % 1000) as f32 * 0.01;
    // how deep its midline lies, and how far its nose is pitched up
    let (mid_z, pitch, roll) = if dead {
        let gone = 1.0 - death;
        (wz - 0.12 - gone * gone * 1.4, 0.0, std::f32::consts::PI * (gone * 4.0).min(1.0))
    } else {
        let swim = (time * 1.3 + seed).sin() * 0.03;
        (wz - 0.3 - (1.0 - shown) * 0.7 + breach * 1.0 + swim, breach * 0.75, 0.0)
    };
    let back = if dead { mix(PALE, BACK, death) } else { BACK };
    let belly = if dead { mix(PALE, BELLY, death) } else { BELLY };
    // its axis: nose ahead and up when it breaches
    let dir = v3(fwd.x * pitch.cos(), fwd.y * pitch.cos(), pitch.sin());
    let side0 = v3(-fwd.y, fwd.x, 0.0);
    let up0 = dir.cross(side0).norm();
    let (side, up) = (side0 * roll.cos() + up0 * roll.sin(), up0 * roll.cos() - side0 * roll.sin());
    let mid = Vec3::from2(p, mid_z);
    let nose = mid + dir * (MEG_LEN * 0.4);
    let at = |t: f32| nose - dir * (t * MEG_LEN);
    // the body: rings nose to tail, back above and belly below
    let rings = 11;
    let sides = 8;
    let wag = |t: f32| side * ((time * 2.6 + seed).sin() * 0.12 * t * t * if dead { 0.1 } else { 1.0 });
    let mut prev: Option<Vec<Vec3>> = None;
    for i in 0..rings {
        let t = i as f32 / (rings - 1) as f32 * 0.92;
        let c = at(t) + wag(t);
        let w = girth(t);
        let pts: Vec<Vec3> = (0..sides)
            .map(|k| {
                let a = k as f32 / sides as f32 * std::f32::consts::TAU;
                c + side * (a.cos() * w) + up * (a.sin() * w * 0.82)
            })
            .collect();
        if let Some(q) = &prev {
            for k in 0..sides {
                let k2 = (k + 1) % sides;
                // the top half of the ring is its dark back, the bottom its pale belly
                let a = (k as f32 + 0.5) / sides as f32 * std::f32::consts::TAU;
                let col = if a.sin() > -0.15 { back } else { belly };
                r.quad(q[k], q[k2], pts[k2], pts[k], col);
            }
        }
        prev = Some(pts);
    }
    // the great dorsal fin
    let fb = at(0.33) + up * (girth(0.33) * 0.8);
    r.tri(fb + dir * 0.28, fb - dir * 0.22, fb - dir * 0.36 + up * 0.62, shade(back, 0.9));
    r.tri(fb - dir * 0.22, fb + dir * 0.28, fb - dir * 0.36 + up * 0.62, shade(back, 0.75));
    // a second, small one near the tail
    let f2 = at(0.78) + up * (girth(0.78) * 0.8);
    r.tri(f2 + dir * 0.08, f2 - dir * 0.06, f2 - dir * 0.1 + up * 0.14, back);
    // pectoral fins, swept back and down
    for s in [-1.0f32, 1.0] {
        let root = at(0.3) + side * (s * girth(0.3) * 0.8) - up * (girth(0.3) * 0.4);
        r.tri(root + dir * 0.18, root - dir * 0.12, root + side * (s * 0.55) - dir * 0.38 - up * 0.18, shade(back, 0.85));
    }
    // the tail: a tall crescent, the upper lobe longer, sweeping side to side
    let tb = at(0.92) + wag(1.0);
    let sweep = side * ((time * 2.6 + seed - 0.6).sin() * 0.18 * if dead { 0.1 } else { 1.0 });
    r.tri(tb + dir * 0.1, tb - dir * 0.28 + up * 0.62 + sweep, tb - dir * 0.05, back);
    r.tri(tb + dir * 0.06, tb - dir * 0.18 - up * 0.38 + sweep, tb - dir * 0.04, shade(back, 0.8));
    // eyes, small and black
    for s in [-1.0f32, 1.0] {
        r.ball(at(0.09) + side * (s * girth(0.09) * 0.92) + up * (girth(0.09) * 0.25), 0.03, 0x0c0c10);
    }
    // the jaws: open wide as it breaches, rows of teeth
    if breach > 0.05 {
        let gape = breach;
        let hinge = at(0.16) - up * (girth(0.16) * 0.35);
        let tip = nose - up * 0.06;
        let low = tip - up * (0.45 * gape) - dir * (0.12 * gape);
        let w = girth(0.12) * 0.95;
        // the inside of the mouth
        r.tri(hinge + side * w, tip, low, MOUTH);
        r.tri(hinge - side * w, low, tip, MOUTH);
        r.tri(hinge + side * w, hinge - side * w, low, shade(MOUTH, 0.7));
        // the lower jaw
        r.tri(low + side * (w * 0.7), low - side * (w * 0.7), hinge - up * 0.06, belly);
        // teeth round both jaws
        for k in 0..7 {
            let u = k as f32 / 6.0;
            for s in [-1.0f32, 1.0] {
                let edge = |a: Vec3, b: Vec3| a + (b - a) * u;
                let t_up = edge(tip, hinge + side * (s * w));
                r.tri(t_up + dir * 0.03, t_up - dir * 0.03, t_up - up * 0.09, TOOTH);
                let t_lo = edge(low, hinge + side * (s * w) - up * 0.05);
                r.tri(t_lo + dir * 0.03, t_lo - dir * 0.03, t_lo + up * 0.08, TOOTH);
            }
        }
        // white water bursting up all round it
        froth(r, p, wz, 1.6, breach, time, seed);
    }
    // the fin cutting the water: a bow wave off it and a wake behind
    let moving = m.prev.dist(m.pos) > 0.02;
    if !dead && shown > 0.3 && moving {
        let fin = v2(fb.x, fb.y);
        r.disc(Vec3::from2(fin + fwd * 0.2, wz + 0.03), 0.35, 0.12, fwd, 0xe8f2f2, (90.0 * shown) as u32);
        r.disc(Vec3::from2(fin - fwd * 1.2, wz + 0.02), 1.1, 0.25, fwd, 0xe8f2f2, (40.0 * shown) as u32);
    }
    // its bulk as a shadow just under the surface
    if !dead {
        r.disc(Vec3::from2(p, wz - 0.02), MEG_LEN * 0.55, 0.45, fwd, 0x101820, (70.0 * shown.max(0.3)) as u32);
    } else {
        r.disc(Vec3::from2(p, wz + 0.02), 2.4, 2.0, v2(1.0, 0.0), BLOOD, (120.0 * death) as u32);
    }
}

/// A slick of blood on the water: a dark red stain, spreading as it ages and fading as it thins.
pub fn draw_slick(r: &mut R3, s: &Slick, sea: &SeaFrame, now: f32) {
    let age = (now - s.born as f32).max(0.0);
    let spread = 1.0 + (age / 120.0).min(1.0) * 0.4;
    let size = ((0.45 + 0.35 * s.amount.sqrt()) * spread).min(9.0);
    let alpha = (35.0 + s.amount * 14.0).min(150.0) as u32;
    let wz = crate::render::wave_z(sea, s.pos);
    let k = s.seed as f32 * 0.0001;
    let along = angle_vec(k);
    r.disc(Vec3::from2(s.pos, wz + 0.025), size, size * 0.75, along, BLOOD, alpha);
    // a couple of lobes, so it isn't a perfect oval
    for i in 0..2 {
        let a = k * 3.7 + i as f32 * 2.4;
        let o = angle_vec(a) * (size * 0.55);
        r.disc(Vec3::from2(s.pos + o, wz + 0.027), size * 0.5, size * 0.38, angle_vec(a + 1.0), shade(BLOOD, 0.85), alpha * 2 / 3);
    }
}
