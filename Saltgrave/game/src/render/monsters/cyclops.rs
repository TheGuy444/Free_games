//! The Cyclops: a hulking one-eyed giant in a hide loincloth, three times the height of a
//! tree's trunk, with a great amber eye under one heavy brow. Its boulders, the rocks and trees
//! it throws (and the dark patch on the ground where each will come down), and the torn pits
//! where it ripped trees out.
use crate::monsters::cyclops::{Boulder, Cyclops, Held, Missile, Size};
use crate::render::models::{blob, tube};
use crate::render::r3::R3;
use crate::terrain::PropKind;
use sg_engine::gfx::{shade, Color};
use sg_engine::math::{angle_vec, hash01, v2, v3, Vec2, Vec3};

const SKIN: Color = 0xa48464;
const SKIN_DARK: Color = 0x7e6248;
const HIDE: Color = 0x5a4028;
const HAIR: Color = 0x2a1e16;
const ROCK: Color = 0x847e72;
const BARK: Color = 0x5e4630;

/// A lumpy boulder of radius `rad` sitting on (or flying through) `c`'s height, turned by `spin`.
pub fn draw_rock(r: &mut R3, c: Vec3, rad: f32, seed: f32, spin: f32) {
    const N: usize = 7;
    let hgt = rad * (0.75 + seed * 0.3);
    let ang = |i: f32| i / N as f32 * std::f32::consts::TAU + seed * 5.0 + spin;
    let k = |i: usize, s: u32| 0.82 + 0.36 * hash01(i as i32, (seed * 1000.0) as i32, s);
    let base: Vec<Vec3> = (0..N).map(|i| c + v3(ang(i as f32).cos() * rad * k(i, 1), ang(i as f32).sin() * rad * k(i, 1), -0.06)).collect();
    let mid: Vec<Vec3> = (0..N)
        .map(|i| {
            let a = ang(i as f32 + 0.5);
            c + v3(a.cos() * rad * 0.8 * k(i, 2), a.sin() * rad * 0.8 * k(i, 2), hgt * 0.55)
        })
        .collect();
    let apex = c + v3((seed - 0.5) * rad * 0.3, 0.0, hgt);
    let col = shade(ROCK, 0.9 + seed * 0.2);
    for i in 0..N {
        let j = (i + 1) % N;
        r.tri(base[i], base[j], mid[i], col);
        r.tri(base[j], mid[j], mid[i], shade(col, 1.06));
        r.tri(mid[i], mid[j], apex, shade(col, 1.14));
    }
}

/// A boulder lying on an island, with a dark ring of scuffed earth round it.
pub fn draw_boulder(r: &mut R3, b: &Boulder, gz: f32) {
    let c = Vec3::from2(b.pos, gz);
    r.disc(c + v3(0.0, 0.0, 0.01), b.size.radius() * 1.15, b.size.radius() * 1.05, v2(1.0, 0.0), 0x3a3226, 90);
    // broken-into boulders shrink as you break them up
    let full = b.left as f32 / b.size.pieces() as f32;
    draw_rock(r, c, b.size.radius() * (0.6 + 0.4 * full), b.seed, 0.0);
    if b.size == Size::Big {
        // moss in the creases
        let k = b.seed * 6.0;
        r.ball(c + v3(k.cos() * b.size.radius() * 0.5, k.sin() * b.size.radius() * 0.5, b.size.radius() * 0.45), 0.05, 0x5a6a3a);
    }
}

/// A tree torn out of the ground: trunk from `root` toward `dir` (unit), crown at the far end,
/// roots splayed at the near one.
fn draw_torn_tree(r: &mut R3, root: Vec3, dir: Vec3, kind: Option<PropKind>, seed: f32) {
    let len = 1.0;
    let top = root + dir * len;
    r.pole(root, top, 0.05, BARK);
    // roots, clods of earth still in them
    for k in 0..5 {
        let a = seed * 4.0 + k as f32 * 1.26;
        let side = v3(a.cos(), a.sin(), 0.0);
        let tip = root - dir * 0.18 + side * 0.16;
        r.pole(root, tip, 0.018, 0x4a3828);
        if k % 2 == 0 {
            r.ball(tip, 0.035, 0x4a3a28);
        }
    }
    match kind {
        Some(PropKind::Palm) => {
            for k in 0..6 {
                let a = k as f32 * 1.05 + seed;
                let side = v3(a.cos(), a.sin(), 0.3) * 0.45;
                r.pole(top, top + side + dir * 0.1, 0.03, if k % 2 == 0 { 0x3f8a3a } else { 0x2f7032 });
            }
        }
        Some(PropKind::Pine) => {
            for k in 0..3 {
                let c = root + dir * (0.55 + k as f32 * 0.17);
                blob(r, c, 0.26 - k as f32 * 0.06, 0.2, [0x2e5a2c, 0x346632, 0x3a7038][k], seed + k as f32);
            }
        }
        _ => {
            blob(r, top, 0.32, 0.26, 0x4a8a3a, seed);
            blob(r, top - dir * 0.2 + v3(0.12, 0.0, 0.05), 0.24, 0.2, 0x3f7a34, seed + 1.0);
        }
    }
}

/// A pit of torn earth where it ripped a tree out.
pub fn draw_pit(r: &mut R3, at: Vec2, gz: f32) {
    r.disc(Vec3::from2(at, gz + 0.01), 0.2, 0.17, v2(1.0, 0.3), 0x3a2a1a, 230);
    r.disc(Vec3::from2(at, gz + 0.012), 0.12, 0.1, v2(1.0, 0.3), 0x22180e, 230);
    for k in 0..5 {
        let a = k as f32 * 1.3 + at.x * 7.0;
        r.ball(Vec3::from2(at + v2(a.cos(), a.sin()) * 0.22, gz + 0.03), 0.035, 0x4a3a28);
    }
}

/// Something it threw, in the air, and the dark patch where it's coming down (so you can run).
pub fn draw_missile(r: &mut R3, m: &Missile, gz_to: f32, gz_at: f32, kind: Option<PropKind>, alpha: f32, time: f32) {
    let s = m.frac(alpha);
    let (p, h) = m.at(alpha);
    // where it'll land: darkening as it falls
    let warn = (0.35 + 0.65 * s) as f32;
    r.disc(Vec3::from2(m.to, gz_to + 0.015), m.what.hit_r(), m.what.hit_r(), v2(1.0, 0.0), 0x401010, (120.0 * warn) as u32);
    r.disc(Vec3::from2(m.to, gz_to + 0.017), m.what.hit_r() * 0.5 * s, m.what.hit_r() * 0.5 * s, v2(1.0, 0.0), 0x701818, 150);
    let c = Vec3::from2(p, gz_at + h);
    match m.what {
        Held::Rock(size) => draw_rock(r, c, size.radius(), 0.37, time * 6.0),
        Held::Tree(_) => {
            // it tumbles end over end
            let fl = (m.to - m.from).norm();
            let a = s * 5.0 + 1.0;
            let dir = v3(fl.x * a.cos(), fl.y * a.cos(), a.sin()).norm();
            draw_torn_tree(r, c - dir * 0.5, dir, kind, 0.5);
        }
    }
}

/// The giant itself. `at` is its feet on the ground, `heading` the way it faces (0 north,
/// clockwise), `moving` whether it's striding this tick. `tree_kind` is the kind of the tree
/// in its hands, if it holds one.
pub fn draw_cyclops(r: &mut R3, c: &Cyclops, at: Vec3, heading: f32, moving: bool, tree_kind: Option<PropKind>, time: f32) {
    let fwd2 = angle_vec(heading);
    let fwd = v3(fwd2.x, fwd2.y, 0.0);
    let side = v3(-fwd2.y, fwd2.x, 0.0);
    let up = v3(0.0, 0.0, 1.0);
    let dead = c.dead();
    let time = if dead { 0.0 } else { time };
    // leaning back as it heaves at a tree, or toppling over dead / lying there as it wakes
    let (pump_lean, hands_tree) = match c.heave() {
        Some((_, f)) => ((f * std::f32::consts::PI).sin() * 0.35, true),
        None => (0.0, false),
    };
    // (it heaves back as it pulls, wakes up off its back, and dies falling on its face)
    let tilt = pump_lean - c.fallen() * 1.45 + (1.0 - c.risen()) * 1.35;
    let (ct, st) = (tilt.cos(), tilt.sin());
    // a point on its body: forward, sideways, up from its feet, tilted back by `tilt`
    let pt = |f: f32, s: f32, z: f32| -> Vec3 {
        let f2 = f * ct - z * st;
        let z2 = f * st + z * ct;
        at + fwd * f2 + side * s + up * (z2 + tilt.abs().min(1.45) * 0.08)
    };
    let skin = if dead { 0x8a7a6a } else { SKIN };
    let skin_d = if dead { 0x6a5e52 } else { SKIN_DARK };
    let breathe = 1.0 + 0.02 * (time * 1.6).sin();

    // its shadow
    r.disc(at + v3(0.0, 0.0, 0.01), 0.36, 0.3, fwd2, 0x1a1610, 110);

    // ---- legs
    let stride = if moving { (time * 5.0).sin() } else { 0.0 };
    for (k, sgn) in [(0, -1.0f32), (1, 1.0)] {
        let swing = stride * sgn * 0.14;
        // its right foot comes up to stamp
        let lift = if k == 1 { c.foot() } else { 0.0 };
        let hip = pt(0.0, sgn * 0.13, 0.62);
        let knee = pt(0.06 + swing * 0.5 + lift * 0.22, sgn * 0.15, 0.32 + lift * 0.22);
        let foot = pt(swing + lift * 0.12, sgn * 0.16, 0.04 + lift * 0.32);
        tube(r, &[hip, knee], 0.085, 0.07, skin, 6, None);
        tube(r, &[knee, foot], 0.07, 0.055, skin_d, 6, None);
        // a great flat foot
        let toe = foot + fwd * 0.12;
        r.block(
            [
                foot - side * 0.06 - fwd * 0.05 - up * 0.04,
                toe - side * 0.07 - up * 0.04,
                toe + side * 0.07 - up * 0.04,
                foot + side * 0.06 - fwd * 0.05 - up * 0.04,
                foot - side * 0.05 - fwd * 0.04 + up * 0.04,
                toe - side * 0.06 + up * 0.01,
                toe + side * 0.06 + up * 0.01,
                foot + side * 0.05 - fwd * 0.04 + up * 0.04,
            ],
            skin_d,
            skin,
        );
    }

    // ---- the body: a lathe of rings, wide at the shoulders, a gut, a hide loincloth
    let rings: [(f32, f32, f32); 7] =
        [(0.55, 0.17, 0.14), (0.7, 0.2, 0.18), (0.86, 0.23, 0.2), (1.0, 0.24, 0.18), (1.12, 0.27, 0.16), (1.22, 0.22, 0.13), (1.28, 0.08, 0.07)];
    const N: usize = 9;
    let ring_pts: Vec<Vec<Vec3>> = rings
        .iter()
        .map(|&(z, rs, rf)| {
            (0..N)
                .map(|i| {
                    let a = i as f32 / N as f32 * std::f32::consts::TAU;
                    // the gut sticks out in front
                    let gut = if (0.7..=0.9).contains(&z) && a.cos() > 0.3 { 0.05 * a.cos() } else { 0.0 };
                    pt(a.cos() * (rf + gut) * breathe, a.sin() * rs * breathe, z)
                })
                .collect()
        })
        .collect();
    for k in 0..ring_pts.len() - 1 {
        for i in 0..N {
            let j = (i + 1) % N;
            let col = if k == 0 {
                HIDE
            } else if (i + k) % 3 == 0 {
                shade(skin, 0.93)
            } else {
                skin
            };
            r.quad(ring_pts[k][i], ring_pts[k][j], ring_pts[k + 1][j], ring_pts[k + 1][i], col);
        }
    }
    // the loincloth's flaps
    for (f, s) in [(0.16f32, 0.0f32), (-0.15, 0.0), (0.0, 0.18), (0.0, -0.18)] {
        let a = pt(f, s, 0.62);
        let w = if s == 0.0 { side * 0.1 } else { fwd * 0.09 };
        let lo = pt(f * 1.15, s * 1.1, 0.4);
        r.tri(a - w, a + w, lo, shade(HIDE, 1.1));
    }
    // a belt of rope
    r.pole(pt(0.15, -0.12, 0.66), pt(0.15, 0.12, 0.66), 0.018, 0x6a5a3a);

    // ---- the head: a heavy brow, one great eye, a wide mouth, a few tufts of hair
    let hc = pt(0.02, 0.0, 1.4);
    let head: Vec<Vec3> = (0..N)
        .map(|i| {
            let a = i as f32 / N as f32 * std::f32::consts::TAU;
            hc + fwd * (a.cos() * 0.12) + side * (a.sin() * 0.13)
        })
        .collect();
    let crown = pt(0.0, 0.0, 1.55);
    let chin = pt(0.06, 0.0, 1.27);
    for i in 0..N {
        let j = (i + 1) % N;
        r.tri(head[i], head[j], crown, skin);
        r.tri(head[j], head[i], chin, skin_d);
    }
    let face = pt(0.13, 0.0, 1.42);
    // the eye: white, an amber iris that follows you, a black pupil; shut when it's dead
    if dead {
        r.pole(face - side * 0.05, face + side * 0.05, 0.01, 0x3a2a1e);
    } else {
        r.ball(face, 0.058, 0xf2ecd8);
        let look = (time * 0.7).sin() * 0.012;
        let iris = face + fwd * 0.03 + side * look;
        r.ball(iris, 0.032, 0xd09a2a);
        r.ball(iris + fwd * 0.015, 0.016, 0x101010);
        r.glow(iris, 0.06, 0xffc040, 0.15);
    }
    // brow
    r.pole(pt(0.13, -0.08, 1.5), pt(0.15, 0.0, 1.48), 0.024, skin_d);
    r.pole(pt(0.15, 0.0, 1.48), pt(0.13, 0.08, 1.5), 0.024, skin_d);
    // mouth, open in a roar while it throws or stamps
    let roar = matches!(c.act, crate::monsters::cyclops::Act::Windup(_) | crate::monsters::cyclops::Act::Stomp(_));
    if roar {
        r.ball(pt(0.12, 0.0, 1.31), 0.035, 0x2a0c08);
        r.ball(pt(0.13, -0.025, 1.33), 0.01, 0xe8e0c8);
        r.ball(pt(0.13, 0.025, 1.33), 0.01, 0xe8e0c8);
    } else {
        r.pole(pt(0.12, -0.05, 1.32), pt(0.12, 0.05, 1.32), 0.008, 0x3a2216);
    }
    for k in 0..5 {
        let s = (k as f32 - 2.0) * 0.04;
        r.pole(pt(-0.02, s, 1.53), pt(-0.06, s * 1.4, 1.6), 0.014, HAIR);
    }
    // ears
    for sgn in [-1.0f32, 1.0] {
        r.ball(pt(0.0, sgn * 0.135, 1.42), 0.03, skin_d);
    }

    // ---- arms: down at its sides, round a tree trunk, carrying, or right up over its head
    let raise = c.raise();
    let a = raise * std::f32::consts::PI * 0.95;
    let mut hands = Vec::new();
    for sgn in [-1.0f32, 1.0] {
        let sh = pt(0.0, sgn * 0.27, 1.17);
        let (elbow, hand) = if hands_tree {
            // round the trunk in front of it, pulling
            (pt(0.18, sgn * 0.26, 0.85), pt(0.3, sgn * 0.07, 0.62))
        } else {
            let swing = if moving && raise == 0.0 { (time * 5.0).sin() * sgn * 0.1 } else { 0.0 };
            let l = 0.32;
            let hw = 0.27 - 0.15 * raise;
            let e = pt(a.sin() * l * 0.8 + swing, sgn * (hw + 0.04), 1.17 - a.cos() * l);
            let h = pt(a.sin() * l * 1.6 + swing * 1.5, sgn * hw, 1.17 - a.cos() * l * 2.0 + (1.0 - raise) * 0.08);
            (e, h)
        };
        tube(r, &[sh, elbow], 0.075, 0.06, skin, 6, None);
        tube(r, &[elbow, hand], 0.06, 0.05, skin_d, 6, None);
        r.ball(hand, 0.06, skin_d);
        hands.push(hand);
    }
    // ---- what it holds
    if let Some(h) = c.held {
        let mid = (hands[0] + hands[1]) * 0.5;
        match h {
            Held::Rock(size) => draw_rock(r, mid + up * (size.radius() * 0.6 * raise.min(1.0)) - up * (size.radius() * 0.4), size.radius(), 0.37, 0.0),
            Held::Tree(_) => {
                // slung back over its shoulder, crown behind, ready to swing
                let dir = (up * (0.4 + raise * 0.6) - fwd * (0.9 - raise * 0.3)).norm();
                draw_torn_tree(r, mid, dir, tree_kind, 0.5);
            }
        }
    }
    // clods and dust while it heaves itself up out of the ground
    if c.risen() < 1.0 {
        for k in 0..6 {
            let ang = k as f32 * 1.05 + time;
            let p = at + v3(ang.cos() * 0.35, ang.sin() * 0.35, 0.05 + ((time * 3.0 + k as f32).sin() * 0.5 + 0.5) * 0.2);
            r.ball(p, 0.04, 0x5a4630);
        }
    }
}

/// The Cyclops-eye headdress on a captain standing at `at` facing `facing`: a leather band
/// round the hat, a fringe of plaited grass, and the great amber eye staring out in front.
pub fn draw_headdress(r: &mut R3, at: Vec3, facing: f32, time: f32) {
    let h = crate::render::models::PERSON_H;
    let fwd = angle_vec(facing);
    let side = v2(-fwd.y, fwd.x);
    let band_z = at.z + h * 0.97;
    let p = |f: f32, s: f32, z: f32| Vec3::from2(at.xy() + fwd * f + side * s, z);
    // the band, a ring of leather
    const N: usize = 8;
    let ring: Vec<Vec3> = (0..N)
        .map(|i| {
            let a = i as f32 / N as f32 * std::f32::consts::TAU;
            p(a.cos() * 0.03, a.sin() * 0.03, band_z)
        })
        .collect();
    for i in 0..N {
        r.pole(ring[i], ring[(i + 1) % N], 0.005, 0x6a4a2a);
    }
    // grass fringe hanging round the back and sides
    for i in 1..N {
        let a = i as f32 / N as f32 * std::f32::consts::TAU;
        let sway = (time * 2.0 + i as f32).sin() * 0.002;
        r.pole(ring[i], p(a.cos() * 0.036 + sway, a.sin() * 0.036, band_z - 0.03), 0.003, 0x8a9a4a);
    }
    // the eye, set in a leather boss over the brow, looking about
    let boss = p(0.033, 0.0, band_z + 0.012);
    r.ball(boss, 0.019, 0x5a3c22);
    let eye = p(0.04, 0.0, band_z + 0.013);
    r.ball(eye, 0.014, 0xf2ecd8);
    let look = (time * 0.8).sin() * 0.003;
    let iris = Vec3::from2(eye.xy() + fwd * 0.006 + side * look, eye.z);
    r.ball(iris, 0.008, 0xd09a2a);
    r.ball(Vec3::from2(iris.xy() + fwd * 0.003, iris.z), 0.004, 0x101010);
    r.glow(iris, 0.02, 0xffc040, 0.25);
}
