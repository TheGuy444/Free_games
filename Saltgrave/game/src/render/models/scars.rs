//! Battle damage drawn on a hull: shot holes, breaches, stove planks, smashed rail, sucker
//! marks, scorched deck, holed and tattered canvas, and fire. What's drawn comes from the
//! ship's [`Damage`](crate::damage::Damage) record and how badly she's hurt overall.

use super::*;
use crate::damage::{Scar, ScarKind};

/// Raw, freshly split timber.
const SPLINTER: Color = 0xcfa66c;
const SPLINTER_DARK: Color = 0x8a6a40;
/// The black inside of a hole.
const VOID: Color = 0x0e0a07;

fn h(seed: u32, k: u32) -> f32 {
    hash01(seed as i32, k as i32, 0x3c41)
}

/// A jagged, star-shaped patch, fanned from its middle so it can be ragged and still fill.
fn star(r: &mut R3, mid: Vec3, rim: &[Vec3], col: Color) {
    for i in 0..rim.len() {
        r.tri(mid, rim[i], rim[(i + 1) % rim.len()], col);
    }
}

/// The hull's outer skin at (u along the keel, z up), a hair proud of the planking.
struct Skin {
    a: f32,
    c: f32,
    hd: f32,
}

impl Skin {
    fn v(&self, u: f32, z: f32, out: f32) -> f32 {
        let u = u.clamp(-self.a * 0.97, self.a * 0.97);
        let t = (z / self.hd).clamp(0.0, 1.0);
        half_beam(self.a, self.c, u) * (0.9 + 0.1 * t) + out
    }
    fn at(&self, f: &Frame, u: f32, z: f32, side: f32, out: f32) -> Vec3 {
        f.p(u, side * self.v(u, z, out), z)
    }
}

/// A ragged ring of points round (u, z) on the skin.
fn ragged(f: &Frame, sk: &Skin, u: f32, z: f32, side: f32, rad: f32, jag: f32, seed: u32, salt: u32, out: f32) -> Vec<Vec3> {
    const N: u32 = 9;
    (0..N)
        .map(|k| {
            let th = k as f32 / N as f32 * std::f32::consts::TAU + h(seed, salt + 40) * 0.6;
            let rr = rad * (1.0 - jag * 0.5 + jag * h(seed, salt + k));
            sk.at(f, u + th.cos() * rr, z + th.sin() * rr * 0.8, side, out)
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_hull_scars(r: &mut R3, f: &Frame, s: &Ship, m: &Model, bulwark: f32, detail: u8, hull_c: Color, deck_c: Color, time: f32) {
    let a = m.l * 0.5;
    let c = m.b * 0.5;
    let hd = m.hd;
    let sk = Skin { a, c, hd };
    for sc in &s.damage.scars {
        let u = sc.u * a;
        let seed = sc.seed;
        match sc.kind {
            ScarKind::Hole | ScarKind::Breach => {
                let big = sc.kind == ScarKind::Breach;
                if detail == 0 && !big {
                    // far off, just the black mark
                    let z = sc.z * hd;
                    let rim = ragged(f, &sk, u, z, sc.side, sc.size, 0.3, seed, 0, 0.01);
                    star(r, sk.at(f, u, z, sc.side, 0.01), &rim, VOID);
                    continue;
                }
                let z = (sc.z * hd).clamp(sc.size * 0.5, hd - sc.size * 0.3);
                let jag = if big { 0.9 } else { 0.5 };
                // a ring of torn, pale planking round the hole...
                let ring = ragged(f, &sk, u, z, sc.side, sc.size * 1.5, jag, seed, 0, 0.007);
                star(r, sk.at(f, u, z, sc.side, 0.007), &ring, SPLINTER);
                // ...and the black of the hold through it
                let hole = ragged(f, &sk, u, z, sc.side, sc.size, jag, seed, 20, 0.011);
                star(r, sk.at(f, u, z, sc.side, 0.011), &hole, VOID);
                if detail == 2 {
                    // splinters standing out of the edge
                    let n = if big { 7 } else { 4 };
                    for k in 0..n {
                        let th = h(seed, 60 + k) * std::f32::consts::TAU;
                        let rr = sc.size * (1.0 + 0.3 * h(seed, 70 + k));
                        let (du, dz) = (th.cos() * rr, th.sin() * rr * 0.8);
                        let root = sk.at(f, u + du, z + dz, sc.side, 0.009);
                        let len = sc.size * (0.4 + 0.8 * h(seed, 80 + k)) * if big { 1.6 } else { 1.0 };
                        let tip = sk.at(f, u + du * 1.25, z + dz * 1.25, sc.side, 0.009 + len);
                        if big {
                            r.pole(root, tip, 0.006, SPLINTER);
                        } else {
                            r.line(root, tip, SPLINTER);
                        }
                    }
                }
                if big && sc.z > 0.0 {
                    // a breach stove in from above: the strake over it is broken too
                    r.line(
                        sk.at(f, u - sc.size * 2.0, z + sc.size * 1.1, sc.side, 0.012),
                        sk.at(f, u + sc.size * 1.6, z + sc.size * 0.9, sc.side, 0.012),
                        SPLINTER_DARK,
                    );
                }
            }
            ScarKind::Stove => {
                // crushed, sprung planks: a dark dent with split seams across it
                let z = (sc.z * hd).clamp(sc.size * 0.6, hd - sc.size * 0.4);
                let dent = ragged(f, &sk, u, z, sc.side, sc.size * 1.3, 0.35, seed, 0, 0.007);
                star(r, sk.at(f, u, z, sc.side, 0.007), &dent, shade(hull_c, 0.42));
                if detail >= 1 {
                    for k in 0..4u32 {
                        let dz = (k as f32 - 1.5) * sc.size * 0.5;
                        let w = sc.size * (1.1 + 0.6 * h(seed, 10 + k));
                        let du = (h(seed, 20 + k) - 0.5) * sc.size * 0.6;
                        let col = if k % 2 == 0 { SPLINTER } else { VOID };
                        r.line(
                            sk.at(f, u + du - w, z + dz, sc.side, 0.012),
                            sk.at(f, u + du + w, z + dz + (h(seed, 30 + k) - 0.5) * sc.size * 0.3, sc.side, 0.012),
                            col,
                        );
                    }
                }
            }
            ScarKind::Rail => {
                // a stretch of bulwark smashed down to stumps, the cap rail snapped
                let w = sc.size;
                let n = 5u32;
                let top = hd + bulwark;
                for k in 0..n {
                    let t0 = k as f32 / n as f32;
                    let t1 = (k + 1) as f32 / n as f32;
                    let (u0, u1) = (u - w + 2.0 * w * t0, u - w + 2.0 * w * t1);
                    // how far down each bit is broken
                    let d0 = top - bulwark * (0.35 + 0.6 * h(seed, k));
                    let d1 = top - bulwark * (0.35 + 0.6 * h(seed, k + 1));
                    for (out, col) in [(0.006, VOID), (-0.04, shade(deck_c, 0.35))] {
                        r.quad(
                            sk.at(f, u0, d0, sc.side, out),
                            sk.at(f, u1, d1, sc.side, out),
                            sk.at(f, u1, top + 0.012, sc.side, out),
                            sk.at(f, u0, top + 0.012, sc.side, out),
                            col,
                        );
                    }
                    if detail >= 1 {
                        r.line(sk.at(f, u0, d0, sc.side, 0.008), sk.at(f, u1, d1, sc.side, 0.008), SPLINTER);
                    }
                }
                if detail >= 1 {
                    // the broken ends of the cap rail, sprung up and out
                    for (end, dir) in [(u - w, -1.0f32), (u + w, 1.0)] {
                        let root = sk.at(f, end, top, sc.side, -0.015);
                        let tip = sk.at(f, end - dir * w * 0.45, top + bulwark * 0.5, sc.side, 0.03);
                        r.pole(root, tip, 0.008, SPLINTER);
                    }
                }
            }
            ScarKind::Sucker => {
                // a curve of round sucker marks with a crushed welt beside them
                let z = (sc.z * hd).clamp(0.05, hd - 0.03);
                for k in 0..5u32 {
                    let t = k as f32 / 4.0 - 0.5;
                    let su = u + t * sc.size * 3.0;
                    let sz = z + (t * t - 0.08) * sc.size * 2.5;
                    let rad = sc.size * (0.32 - 0.12 * t.abs());
                    let ring = ragged(f, &sk, su, sz, sc.side, rad, 0.15, seed, k * 10, 0.007);
                    star(r, sk.at(f, su, sz, sc.side, 0.007), &ring, 0xc8a0a0);
                    let core = ragged(f, &sk, su, sz, sc.side, rad * 0.5, 0.1, seed, k * 10 + 5, 0.01);
                    star(r, sk.at(f, su, sz, sc.side, 0.01), &core, 0x4a2428);
                }
                if detail >= 1 {
                    r.line(
                        sk.at(f, u - sc.size * 1.6, z - sc.size * 0.7, sc.side, 0.011),
                        sk.at(f, u + sc.size * 1.6, z - sc.size * 0.6, sc.side, 0.011),
                        shade(hull_c, 0.35),
                    );
                }
            }
            ScarKind::Scorch => {
                // a blackened patch on deck
                let v = (h(seed, 1) - 0.5) * c * 0.9;
                let rim: Vec<Vec3> = (0..8u32)
                    .map(|k| {
                        let th = k as f32 / 8.0 * std::f32::consts::TAU;
                        let rr = sc.size * (0.6 + 0.7 * h(seed, 10 + k));
                        f.p(u + th.cos() * rr, v + th.sin() * rr * 0.8, hd + 0.004)
                    })
                    .collect();
                star(r, f.p(u, v, hd + 0.004), &rim, 0x1e1a16);
            }
            ScarKind::Sail => {}
        }
    }

    // fire: flames licking up from the worst of it
    let w = s.wounds();
    if w.fire > 0.02 && s.sinking.is_none() {
        let spots: Vec<(f32, f32, f32)> = s
            .damage
            .scars
            .iter()
            .rev()
            .filter(|x| matches!(x.kind, ScarKind::Scorch | ScarKind::Hole | ScarKind::Breach | ScarKind::Stove))
            .take(1 + (w.fire * 2.5) as usize)
            .map(|x| {
                let u = x.u * a;
                if x.kind == ScarKind::Scorch {
                    (u, (h(x.seed, 1) - 0.5) * c * 0.9, hd)
                } else {
                    (u, x.side * (half_beam(a, c, u) - 0.08), hd)
                }
            })
            .collect();
        let spots = if spots.is_empty() { vec![(-a * 0.1, 0.0, hd)] } else { spots };
        for (k, &(u, v, z)) in spots.iter().enumerate() {
            let fl = 0.6 + 0.4 * (time * 13.0 + k as f32 * 2.1).sin() * (time * 7.3 + k as f32).cos();
            let hgt = (0.08 + 0.12 * w.fire) * fl;
            let base = f.p(u, v, z + 0.01);
            r.glow(base + v3(0.0, 0.0, hgt * 0.5), 0.12 + 0.12 * w.fire, 0xff8a20, 0.35 * fl);
            for j in 0..3 {
                let ph = time * 9.0 + j as f32 * 2.0 + k as f32;
                let du = (j as f32 - 1.0) * 0.03;
                let tip = f.p(u + du + ph.sin() * 0.015, v + ph.cos() * 0.015, z + hgt * (0.7 + 0.3 * ((ph * 1.7).sin() * 0.5 + 0.5)));
                let l = f.p(u + du - 0.025, v, z + 0.01);
                let rr = f.p(u + du + 0.025, v, z + 0.01);
                r.tri_flat(l, rr, tip, if j == 1 { 0xffd060 } else { 0xff7a18 });
            }
        }
    }
}

/// Holes, rips and tatters on one sail. `corners` are head-luff, head-leech, foot-leech,
/// foot-luff; `band` picks the slice of the mast's canvas this sail covers (0..1 down the
/// mast), so a square rig's tiers share the mast's scars.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_sail_scars(r: &mut R3, corners: [Vec3; 4], scars: &[Scar], mast: u8, band: (f32, f32), ratio: f32, sail_c: Color, seed: u32, time: f32) {
    let [hl, hr, fr, fl] = corners;
    let at = |s: f32, t: f32| -> Vec3 {
        let top = hl + (hr - hl) * s;
        let bot = fl + (fr - fl) * s;
        top + (bot - top) * t
    };
    let width = (hr - hl).len().max(0.05);
    let height = (fl - hl).len().max(0.05);
    let n = (hr - hl).cross(fl - hl);
    let n = if n.len() > 1e-6 { n * (1.0 / n.len()) } else { v3(0.0, 0.0, 1.0) };
    let hole_c = mix(sail_c, 0x1a1612, 0.8);
    let edge_c = mix(sail_c, 0x5a4a38, 0.55);
    for sc in scars.iter().filter(|x| x.kind == ScarKind::Sail && x.mast == mast) {
        if sc.z < band.0 || sc.z >= band.1 {
            continue;
        }
        let t = (sc.z - band.0) / (band.1 - band.0).max(1e-3);
        let s = (sc.u * 0.5 + 0.5).clamp(0.12, 0.88);
        let t = t.clamp(0.12, 0.85);
        let (rs, rt) = ((sc.size / width).min(0.3), (sc.size / height).min(0.35));
        for side in [1.0f32, -1.0] {
            let off = n * (0.004 * side);
            let rim: Vec<Vec3> = (0..8u32)
                .map(|k| {
                    let th = k as f32 / 8.0 * std::f32::consts::TAU;
                    let rr = 0.65 + 0.6 * h(sc.seed, k);
                    at(s + th.cos() * rs * rr, t + th.sin() * rt * rr) + off
                })
                .collect();
            star(r, at(s, t) + off, &rim, hole_c);
        }
        if sc.size > 0.15 {
            // a long rip: a flap of canvas hanging loose and flogging in the wind
            let flog = (time * 6.0 + sc.seed as f32 * 0.001).sin() * 0.4;
            let a0 = at(s - rs, t + rt * 0.3);
            let a1 = at(s + rs, t + rt * 0.3);
            let tip = at(s + flog * rs, (t + rt * 2.4).min(1.0)) + n * (0.04 * flog);
            r.tri(a0, a1, tip, edge_c);
        }
    }
    // shot to rags: strips hanging from the foot
    if ratio < 0.55 {
        let strips = ((0.55 - ratio) / 0.55 * 7.0).ceil() as u32;
        for k in 0..strips {
            let s0 = (k as f32 + 0.2 + 0.5 * h(seed, k)) / strips as f32;
            let s1 = (s0 + 0.06).min(1.0);
            let len = height * (0.12 + 0.2 * h(seed, k + 50));
            let sw = (time * 5.0 + k as f32 * 1.3).sin() * len * 0.25;
            let p0 = at(s0, 1.0);
            let p1 = at(s1, 1.0);
            let tip = (p0 + p1) * 0.5 - v3(0.0, 0.0, len) + n * sw;
            r.tri(p0, p1, tip, edge_c);
        }
    }
}
