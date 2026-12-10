//! The kraken: a faceted head with glowing eyes off the bow, a ring of arms arching out of the
//! sea, two great arms over the deck and more gripping the rail, white water where they break.
use crate::render::models::{bezier, model, tube, Frame};
use crate::render::r3::R3;
use crate::sea::SeaFrame;
use crate::ship::HullKind;
use sg_engine::gfx::shade;
use sg_engine::math::{hash01, v2, v3, Vec2, Vec3};

/// The kraken wrapped round a ship: arms up out of the sea and over her rails, and its
/// great dome breaking the surface alongside. `reach` 0..1 is how far it has risen, `second`
/// 0..1 how far its second set of arms is up her far side and over her deck.
#[allow(clippy::too_many_arguments)]
pub fn draw_kraken(r: &mut R3, f: &Frame, sea: &SeaFrame, kind: HullKind, reach: f32, second: f32, side: f32, offset: f32, time: f32, dead: bool) {
    use std::f32::consts::TAU;
    let m = model(kind);
    let (a, c, hd) = (m.l * 0.5, m.b * 0.5, m.hd);
    // dead, it goes pale and its arms stop writhing
    let flesh = if dead { 0x9a8090 } else { 0x7a2e62 };
    let skin = if dead { 0x7a6070 } else { 0x5e2452 };
    let sucker = if dead { 0xc8b8c0 } else { 0xe0a8c8 };
    let time = if dead { 0.0 } else { time };
    let reach = reach.clamp(0.0, 1.0);
    // a level point by the ship (the kraken doesn't roll with her)
    let lv = |u: f32, v: f32, z: f32| {
        let p = f.base + f.fwd * u + f.right * v;
        Vec3::from2(p, z + crate::render::wave_z(sea, p))
    };
    let wz = |p: Vec2| crate::render::wave_z(sea, p);
    let centre = lv(0.0, 0.0, 0.0);

    // ---- the head: a great faceted mantle off her bow quarter
    let (hu, hv) = kraken_head_uv(a, c, side, offset);
    let hb = lv(hu, hv, -0.7);
    let hh = 2.9 * reach + 0.2;
    let hr = 1.25;
    let heights = [0.0f32, 0.22, 0.45, 0.62, 0.78, 0.9, 0.97, 1.0];
    let radii = [1.05f32, 1.12, 1.0, 0.92, 0.8, 0.6, 0.34, 0.0];
    const HS: usize = 11;
    let breathe = 1.0 + 0.03 * (time * 1.3).sin();
    let rings: Vec<Vec<Vec3>> = heights
        .iter()
        .zip(radii.iter())
        .enumerate()
        .map(|(k, (&h, &rr))| {
            (0..HS)
                .map(|i| {
                    let ang = i as f32 / HS as f32 * TAU + k as f32 * 0.21;
                    let j = 0.9 + 0.2 * hash01(i as i32, k as i32, 911);
                    let rad = hr * rr * j * breathe;
                    hb + v3(ang.cos() * rad, ang.sin() * rad, h * hh)
                })
                .collect()
        })
        .collect();
    for k in 0..rings.len() - 1 {
        for i in 0..HS {
            let i2 = (i + 1) % HS;
            let col = if (i + k) % 3 == 0 { shade(skin, 0.9) } else { skin };
            r.quad(rings[k][i], rings[k][i2], rings[k + 1][i2], rings[k + 1][i], col);
        }
    }
    // eyes: two slanted, glowing yellow slits under a heavy brow, turned on the ship
    if reach > 0.45 {
        let to = (centre - hb).xy();
        let e = if to.len() > 1e-3 { to.norm() } else { f.right * -side };
        let t = e.perp();
        let ez = hb.z + hh * 0.56;
        for s in [-1.0f32, 1.0] {
            let dir = (e + t * (s * 0.42)).norm();
            let c0 = Vec3::from2(hb.xy() + dir * (hr * 1.0 * breathe + 0.05), ez);
            let tt = Vec3::from2(t, 0.0) * s;
            let up = v3(0.0, 0.0, 1.0);
            let outer = c0 + tt * 0.26 + up * 0.09;
            let inner = c0 - tt * 0.17 - up * 0.06;
            let top = c0 + up * 0.095 + tt * 0.04;
            let bot = c0 - up * 0.065 + tt * 0.02;
            let glow = if dead { 0x6a5a50 } else { 0xffd23a };
            r.tri_flat(outer, top, inner, glow);
            r.tri_flat(outer, inner, bot, glow);
            if !dead {
                // slit pupil
                let pa = c0 + tt * 0.02 + up * 0.06 + Vec3::from2(dir, 0.0) * 0.01;
                let pb = c0 + tt * 0.0 - up * 0.045 + Vec3::from2(dir, 0.0) * 0.01;
                r.pole(pa, pb, 0.012, 0x1a0a08);
                r.glow(c0 + Vec3::from2(dir, 0.0) * 0.05, 0.16, 0xffc030, 0.25);
            }
            // brow ridge, angled down toward the middle
            let bo = c0 + tt * 0.26 + up * 0.16 + Vec3::from2(dir, 0.0) * 0.03;
            let bi = c0 - tt * 0.18 + up * 0.05 + Vec3::from2(dir, 0.0) * 0.06;
            r.pole(bo, bi, 0.05, shade(skin, 0.75));
        }
    }
    froth(r, hb.xy(), wz(hb.xy()), 1.8, reach, time, 0.0);

    // ---- a ring of arms breaking the surface all round her, arching up and over
    let ring: [(f32, f32, f32, bool); 8] = [
        (-0.55, 4.2, 1.9, false),
        (-0.25, 5.4, 2.4, true),
        (0.18, 4.6, 1.7, false),
        (0.62, 4.4, 2.2, true),
        (1.05, 3.6, 1.5, false),
        (-1.15, 3.8, 1.6, true),
        (2.6, 4.0, 1.8, false),
        (-2.5, 4.3, 2.0, true),
    ];
    let heading = f.fwd.y.atan2(f.fwd.x);
    for (k, &(ang, dist, ht, dives)) in ring.iter().enumerate() {
        // mirror the ring onto the kraken's side
        let ang = heading + ang * side;
        let dirv = v2(ang.cos(), ang.sin());
        let bp = f.base + dirv * dist;
        let b = Vec3::from2(bp, wz(bp) - 0.5);
        let inward = Vec3::from2(-dirv, 0.0);
        let sidew = Vec3::from2(dirv.perp(), 0.0);
        let rise = reach * (0.9 + 0.1 * (time * 1.4 + k as f32).sin());
        let wig = (time * 1.9 + k as f32 * 1.3).sin();
        let h = ht * rise;
        let p0 = b;
        let p1 = b + v3(0.0, 0.0, h * 1.25) + inward * 0.15 + sidew * (wig * 0.12);
        let (p2, p3) = if dives {
            // an arch: up out of the sea and back down into it
            (b + inward * 1.1 + v3(0.0, 0.0, h * 1.2) + sidew * (wig * 0.2), b + inward * 1.7 + sidew * (wig * 0.3) + v3(0.0, 0.0, -0.6))
        } else {
            // a hook, curling over at the top
            (b + inward * 0.85 + v3(0.0, 0.0, h * 1.15), b + inward * 0.95 + v3(0.0, 0.0, h * (0.55 + 0.1 * wig)) + sidew * (wig * 0.15))
        };
        let pts = bezier(p0, p1, p2, p3, 16);
        tube(r, &pts, 0.2, 0.035, flesh, 7, Some((sucker, inward)));
        froth(r, b.xy(), wz(b.xy()), 0.5, reach, time, k as f32);
        if dives {
            froth(r, p3.xy(), wz(p3.xy()), 0.4, reach, time, k as f32 + 0.5);
        }
    }

    // ---- two great arms arching high over her deck
    for (k, s) in [(0, -side), (1, side)] {
        let wig = (time * 1.1 + k as f32 * 2.0).sin();
        let lift = reach;
        let (from, to) = if k == 0 {
            (lv(a * 1.1, s * (c + 1.6), -0.5), f.p(a * 0.8, -s * c * 0.95, hd + 0.04))
        } else {
            (lv(a * 0.2, s * (c + 1.8), -0.5), f.p(a * 0.45, -s * c * 0.95, hd + 0.04))
        };
        let top = 2.2 + 0.5 * k as f32;
        let p1 = from + v3(0.0, 0.0, top * 1.5 * lift) + Vec3::from2(f.fwd, 0.0) * (0.3 * wig);
        let p2 = Vec3::from2(to.xy(), to.z + top * 1.3 * lift) + Vec3::from2(f.right * s, 0.0) * 0.4;
        let to = to.lerp(Vec3::from2(to.xy() + f.right * (-s * 0.6), -0.3), 1.0 - lift);
        let pts = bezier(from, p1, p2, to, 20);
        tube(r, &pts, 0.24, 0.06, flesh, 8, Some((sucker, v3(0.0, 0.0, -1.0))));
        froth(r, from.xy(), wz(from.xy()), 0.6, reach, time, 7.0 + k as f32);
    }

    // ---- arms over the rail, gripping the hull
    for i in 0..4 {
        let far = i >= 3;
        let sd = if far { -side } else { side };
        let u = -a * 0.1 + (i as f32 / 3.0) * a * 0.95 + offset * 0.2;
        let wig = (time * 2.2 + i as f32 * 1.7).sin();
        let wig2 = (time * 1.6 + i as f32 * 0.9).cos();
        let rise = reach * (0.85 + 0.15 * wig2);
        let base = lv(u, sd * (c + 0.7), -0.5);
        let up = f.p(u + wig * 0.1, sd * (c + 0.15), hd + 0.6 * rise);
        let over = f.p(u + wig * 0.18, sd * (c * (0.6 - 0.9 * rise)), hd + 0.45 * rise + 0.05);
        let tip = f.p(u + wig * 0.25 - 0.1, sd * (c * (0.3 - 1.2 * rise)), hd + 0.05 + 0.25 * rise * (1.0 + wig2));
        let pts = bezier(base, up, over, tip, 14);
        tube(r, &pts, 0.13, 0.025, flesh, 6, Some((sucker, v3(0.0, 0.0, -1.0))));
        froth(r, base.xy(), wz(base.xy()), 0.35, reach, time, 20.0 + i as f32);
    }

    // ---- the second set: thick arms up out of the sea on her far side, hauling over her
    // deck toward its head (this is what rolls her over)
    if second > 0.01 {
        let sd = -side;
        let far: [(f32, f32, f32); 5] = [(-0.75, 1.0, 0.0), (-0.3, 1.25, 1.0), (0.15, 1.15, 2.0), (0.55, 1.3, 3.0), (0.9, 1.0, 4.0)];
        for &(uk, ht, k) in far.iter() {
            let u = uk * a + offset * 0.2;
            let wig = (time * 2.6 + k * 1.9).sin();
            let wig2 = (time * 1.7 + k * 0.7).cos();
            let rise = second * (0.88 + 0.12 * wig2);
            let base = lv(u, sd * (c + 1.4 + 0.25 * (k % 2.0)), -0.6);
            // up out of the water, high over her far rail, across the deck and down the near side
            let up = lv(u + wig * 0.15, sd * (c + 0.5), hd + 1.6 * ht * rise);
            let over = f.p(u + wig * 0.2, sd * (c * (1.0 - 1.6 * rise)), hd + 0.9 * ht * rise);
            let tip = f.p(u + wig * 0.3, sd * (c * (1.0 - 2.3 * rise)), hd * (1.0 - 0.6 * rise) + 0.1 * (1.0 + wig2));
            let pts = bezier(base, up, over, tip, 16);
            tube(r, &pts, 0.2, 0.04, flesh, 7, Some((sucker, v3(0.0, 0.0, -1.0))));
            froth(r, base.xy(), wz(base.xy()), 0.55, second, time, 30.0 + k);
        }
    }
}

/// Where the kraken's head shows, in ship coordinates (along, across): off her bow quarter.
pub fn kraken_head_uv(half_len: f32, half_beam: f32, side: f32, offset: f32) -> (f32, f32) {
    (half_len + 3.4 + offset * 0.6, side * (half_beam + 1.3))
}

/// White water churned up where an arm breaks the surface.
pub(crate) fn froth(r: &mut R3, at: Vec2, z0: f32, size: f32, reach: f32, time: f32, seed: f32) {
    if reach < 0.05 {
        return;
    }
    let pulse = 0.85 + 0.15 * (time * 3.0 + seed * 2.1).sin();
    let rr = size * (0.6 + 0.5 * reach) * pulse;
    r.disc(Vec3::from2(at, z0 + 0.05), rr, rr, v2(1.0, 0.0), 0xeef6f6, (115.0 * reach) as u32);
    r.disc(Vec3::from2(at, z0 + 0.07), rr * 0.55, rr * 0.55, v2(0.0, 1.0), 0xffffff, (150.0 * reach) as u32);
    // spray flung up and falling back
    for k in 0..5 {
        let ph = (time * 0.9 + seed * 0.37 + k as f32 * 0.21).fract();
        let ang = seed * 3.1 + k as f32 * 1.26;
        let o = v2(ang.cos(), ang.sin()) * (rr * (0.3 + 0.6 * ph));
        let z = z0 + 0.05 + (ph * (1.0 - ph)) * 1.6 * size * reach;
        r.glow(Vec3::from2(at + o, z), (0.05 + 0.045 * size) * (1.0 - ph * 0.5), 0xf4f8fa, 0.6 * (1.0 - ph * 0.7));
    }
}
