//! The sea serpent: a long pale body rolling through the black water in humps, a crest of
//! dark spines down its back, cold green lights along its flanks; reared up, an S of neck and
//! a long wedge of a head with its jaws open and its eyes glowing.
use super::kraken::froth;
use crate::monsters::serpent::{Phase, Serpent};
use crate::render::models::tube;
use crate::render::r3::R3;
use crate::sea::SeaFrame;
use sg_engine::gfx::{mix, shade};
use sg_engine::math::{angle_vec, lerp_angle, v3, Vec2, Vec3};

const SKIN: u32 = 0x7f9c8a;
const BELLY: u32 = 0xd4dcc0;
const SPINE: u32 = 0x2c4a40;
const LIGHTS: u32 = 0xa8ffe0;
const EYE: u32 = 0xd8ff70;
/// Body length in segments, and each segment's length (world units, ~10 m each).
const SEGS: usize = 26;
const SEG: f32 = 0.27;

/// The serpent as it is this frame. `prey` is where the ship it's hunting is (drawn), `alpha`
/// how far into the tick.
pub fn draw_serpent(r: &mut R3, sp: &Serpent, prey: Option<Vec2>, sea: &SeaFrame, alpha: f32, time: f32) {
    let dead = sp.dead();
    let skin = if dead { 0xb8bcb0 } else { SKIN };
    let time = if dead { time * 0.1 } else { time };
    let head = sp.prev + (sp.pos - sp.prev) * alpha;
    let heading = lerp_angle(sp.prev_heading, sp.heading, alpha);
    let shown = sp.shown();
    let rear = sp.rear();
    let wz = |p: Vec2| crate::render::wave_z(sea, p);
    let buck = sp.bucking();
    if buck > 0.01 && !dead {
        // bucking up under a keel: a great arch of its back bursting up out of the sea, through
        // where her bottom is, with white water heaving up all round
        let fwd = angle_vec(heading);
        let k = (buck * std::f32::consts::PI * 0.5).sin();
        let span = 2.6;
        let a = head - fwd * span;
        let b = head + fwd * span;
        let a3 = Vec3::from2(a, wz(a) - 0.6);
        let b3 = Vec3::from2(b, wz(b) - 0.6);
        let top = 0.4 + 1.9 * k;
        let p1 = a3 + Vec3::from2(fwd, 0.0) * 0.9 + v3(0.0, 0.0, top * 1.3);
        let p2 = b3 - Vec3::from2(fwd, 0.0) * 0.9 + v3(0.0, 0.0, top * 1.3);
        let arch = crate::render::models::bezier(a3, p1, p2, b3, 18);
        tube(r, &arch, 0.42, 0.3, skin, 9, Some((BELLY, v3(0.0, 0.0, -1.0))));
        spines(r, &arch, 0.4, time, dead);
        flank_lights(r, &arch, 0.38, time, dead, 2);
        froth(r, a, wz(a), 1.3, 1.0, time, 11.0);
        froth(r, b, wz(b), 1.3, 1.0, time, 12.0);
        froth(r, head, wz(head), 2.4, k, time, 13.0);
        return;
    }
    if matches!(sp.phase, Phase::Running(_)) && !dead {
        // racing in under the water: a long pale shape and a hard wake standing up over it
        let fwd = angle_vec(heading);
        for i in 0..6 {
            let p = head - fwd * (i as f32 * 0.6);
            let w = Vec3::from2(p, wz(p) + 0.04);
            r.disc(w, 0.45 + i as f32 * 0.18, 0.22 + i as f32 * 0.05, fwd, 0xeef6f6, (150 - i * 20) as u32);
        }
        let ghost = Vec3::from2(head - fwd * 1.5, wz(head) - 0.12);
        r.disc(ghost, 1.8, 0.3, fwd, 0x6f8f86, 70);
        return;
    }
    if shown <= 0.01 && rear <= 0.01 {
        // only a wake where it swims under
        let w = Vec3::from2(head, wz(head) + 0.04);
        r.disc(w, 0.5, 0.25, angle_vec(heading), 0xdfeeee, 40);
        return;
    }
    // how hard the body curls while it circles (1/radius, toward its prey)
    let curl = match (sp.phase, prey) {
        (Phase::Surfacing(_) | Phase::Stalking(_) | Phase::Sounding(_), Some(c)) => sp.spin / c.dist(head).max(2.0),
        _ => 0.0,
    };

    // ---- the neck and head, reared up off her beam
    let (spine0, h0) = if rear > 0.01 {
        // where the neck comes out of the water: out from the ship, behind the head
        let out = angle_vec(heading + std::f32::consts::PI);
        let striking = matches!(sp.phase, Phase::Striking(_));
        let sway = (time * 1.6).sin() * 0.18 * (1.0 - if striking { 1.0 } else { 0.0 });
        let base = head + out * 2.4;
        let base3 = Vec3::from2(base, wz(base) - 0.25);
        let lunge = if striking { 0.35 } else { 0.0 };
        let hx = head + angle_vec(heading) * lunge + angle_vec(heading + std::f32::consts::FRAC_PI_2) * sway;
        let hz = 0.6 + 0.75 * rear - lunge * 0.4 + (time * 2.1).sin() * 0.05;
        let head3 = Vec3::from2(hx, hz);
        // an S of neck: up out of the sea, back, then forward to the head
        let p1 = base3 + v3(0.0, 0.0, 1.6 * rear) + Vec3::from2(out, 0.0) * 0.3;
        let p2 = head3 + Vec3::from2(out, 0.0) * 0.9 + v3(0.0, 0.0, 0.6 * rear);
        let neck = crate::render::models::bezier(base3, p1, p2, head3, 14);
        tube(r, &neck, 0.28, 0.2, skin, 8, None);
        spines(r, &neck, 0.26, time, dead);
        flank_lights(r, &neck, 0.24, time, dead, 0);
        draw_head(r, head3, angle_vec(heading), rear, striking, dead, time);
        froth(r, base, wz(base), 0.9, 1.0, time, 3.0);
        (base, heading + std::f32::consts::PI)
    } else {
        (head, heading + std::f32::consts::PI)
    };

    // ---- the body, rolling astern of it in humps, curling round as it circles
    let mut pts = Vec::with_capacity(SEGS + 1);
    let mut p = spine0;
    let mut h = h0;
    for i in 0..=SEGS {
        let s = i as f32 / SEGS as f32;
        // humps travel back along it as it swims
        let hump = ((s * 9.0 - time * 2.4).sin() * 0.5 + 0.12) * (1.0 - s * 0.4);
        let z = if dead { 0.12 } else { wz(p) - 0.35 + (hump + 0.2) * 0.9 * shown - (1.0 - shown) * 0.8 };
        pts.push(Vec3::from2(p, z));
        let wig = (s * 7.0 - time * 1.8).sin() * 0.07;
        h -= curl * SEG + wig;
        p += angle_vec(h) * SEG;
    }
    if rear <= 0.01 {
        // the head, low along the surface, leading the body
        let hz = if dead { 0.14 } else { wz(head) + 0.05 * shown };
        draw_head(r, Vec3::from2(head, hz), angle_vec(heading), 0.0, false, dead, time);
    }
    tube(r, &pts, 0.28, 0.05, skin, 8, Some((if dead { 0xe8e8dc } else { BELLY }, v3(0.0, 0.0, -1.0))));
    spines(r, &pts, 0.26, time, dead);
    flank_lights(r, &pts, 0.26, time, dead, 1);
    // tail fluke
    if let (Some(&a), Some(&b)) = (pts.get(SEGS - 1), pts.last()) {
        let d = (b - a).norm();
        let side = Vec3::from2(v3(d.x, d.y, 0.0).xy().perp(), 0.0);
        r.tri(b, b + d * 0.5 + side * 0.35, b + d * 0.2, SPINE);
        r.tri(b, b + d * 0.5 - side * 0.35, b + d * 0.2, SPINE);
    }
    // white water where the humps break the surface
    if !dead && shown > 0.3 {
        for (i, q) in pts.iter().enumerate().step_by(3) {
            let z0 = wz(q.xy());
            if (q.z - z0).abs() < 0.12 {
                froth(r, q.xy(), z0, 0.35, shown, time, i as f32);
            }
        }
    }
}

/// A row of dark spines down its back.
fn spines(r: &mut R3, pts: &[Vec3], rad: f32, time: f32, dead: bool) {
    let n = pts.len();
    for i in (1..n.saturating_sub(2)).step_by(2) {
        let t = i as f32 / n as f32;
        let d = (pts[i + 1] - pts[i]).norm();
        let up = if dead { v3(0.0, 0.0, -1.0) } else { v3(0.0, 0.0, 1.0) };
        let rr = rad * (1.0 - t * 0.7);
        let base = pts[i] + up * (rr * 0.85);
        let flex = if dead { 0.0 } else { (time * 3.0 + i as f32).sin() * 0.03 };
        let tip = base + up * (0.32 * (1.0 - t * 0.6)) - d * (0.14 - flex);
        r.tri(base - d * 0.12, base + d * 0.12, tip, SPINE);
    }
}

/// Cold lights down its flanks, pulsing (they shine through the dark of night).
fn flank_lights(r: &mut R3, pts: &[Vec3], rad: f32, time: f32, dead: bool, seed: usize) {
    if dead {
        return;
    }
    let n = pts.len();
    for i in (2..n.saturating_sub(1)).step_by(3) {
        let t = i as f32 / n as f32;
        let d = (pts[i + 1] - pts[i - 1]).norm();
        let side = Vec3::from2(d.xy().perp().norm(), 0.0);
        let rr = rad * (1.0 - t * 0.7);
        let pulse = 0.55 + 0.45 * (time * 2.5 - i as f32 * 0.5 + seed as f32).sin();
        for s in [-1.0f32, 1.0] {
            let p = pts[i] + side * (rr * 0.95 * s) + v3(0.0, 0.0, rr * 0.15);
            r.ball(p, 0.06, mix(0x5a8a7a, LIGHTS, pulse));
            r.glow(p, 0.18, LIGHTS, 0.3 * pulse);
        }
    }
}

/// Its head: a long wedge of a skull with a ridge of horn back over the eyes, the jaws hinged
/// open when it rears (and wide when it strikes), and two glowing eyes.
fn draw_head(r: &mut R3, at: Vec3, fwd: Vec2, rear: f32, striking: bool, dead: bool, time: f32) {
    let f = Vec3::from2(fwd, 0.0);
    let side = Vec3::from2(fwd.perp(), 0.0);
    let up = v3(0.0, 0.0, 1.0);
    let skin = if dead { 0xb8bcb0 } else { SKIN };
    let gape = if dead {
        0.05
    } else if striking {
        0.85
    } else {
        rear * (0.35 + 0.15 * (time * 3.0).sin())
    };
    // the skull: back of the head, brow, snout
    let back = at - f * 0.35;
    let brow = at + f * 0.15 + up * 0.18;
    let snout = at + f * 0.85 + up * 0.04;
    let w = 0.2;
    let top = [back + side * w + up * 0.12, back - side * w + up * 0.12, brow - side * w * 0.8, brow + side * w * 0.8];
    r.quad(top[0], top[1], top[2], top[3], skin);
    r.tri(top[3], top[2], snout + up * 0.05, shade(skin, 1.08));
    for s in [-1.0f32, 1.0] {
        let sd = side * s;
        r.tri(back + sd * w + up * 0.12, brow + sd * w * 0.8, at + sd * w * 0.9 - up * 0.08, shade(skin, 0.9));
        r.tri(brow + sd * w * 0.8, snout + up * 0.05, at + sd * w * 0.9 - up * 0.08, shade(skin, 0.95));
        // swept-back horns over the eyes
        let hb = brow + sd * (w * 0.7) + up * 0.02;
        r.pole(hb, hb - f * 0.55 + up * 0.28 + sd * 0.12, 0.035, SPINE);
        // the eyes
        let eye = at + f * 0.2 + sd * (w * 0.82) + up * 0.08;
        if dead {
            r.ball(eye, 0.04, 0x5a5a50);
        } else {
            r.ball(eye, 0.05, EYE);
            r.glow(eye, 0.2, EYE, 0.35);
        }
    }
    // the lower jaw, hinged down by `gape`, with fangs up the rim
    let hinge = at - f * 0.15 - up * 0.08;
    let jaw_dir = (f * (1.0 - gape * 0.4) - up * gape).norm();
    let chin = hinge + jaw_dir * 0.95;
    let jw = w * 0.8;
    r.tri(hinge + side * jw, hinge - side * jw, chin, shade(BELLY, 0.85));
    if gape > 0.1 {
        // the dark of its mouth
        r.tri(hinge + side * jw, hinge - side * jw, snout - up * 0.02, 0x2a1014);
        r.tri(hinge + side * jw * 0.9, chin, snout - up * 0.02, 0x3a1418);
        r.tri(hinge - side * jw * 0.9, chin, snout - up * 0.02, 0x3a1418);
        for k in 0..4 {
            let t = 0.25 + k as f32 * 0.2;
            for s in [-1.0f32, 1.0] {
                let top_t = (at + side * (s * jw * (1.0 - t * 0.6))).lerp(snout, t) - up * 0.03;
                r.tri(top_t - f * 0.03, top_t + f * 0.03, top_t - up * 0.13, 0xf0ecdc);
                let bot = (hinge + side * (s * jw * (1.0 - t * 0.6))).lerp(chin, t);
                r.tri(bot - f * 0.03, bot + f * 0.03, bot + (up * 0.1 + jaw_dir.cross(side) * 0.0), 0xf0ecdc);
            }
        }
    }
}
