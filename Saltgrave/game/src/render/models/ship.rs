//! Ships: hulls, decks, guns, rigs, sails and flags, the slip a hull grows on, the rowboat.
use super::*;

pub fn draw_ship(r: &mut R3, s: &Ship, pose: ShipPose, w: &World, sea: &SeaFrame, time: f32, helmsman: bool) {
    let m = model(s.kind);
    let (hull_c, stripe_c, deck_c, sail_c) = hull_colors(s);
    let seed = s.id as f32 * 1.37;
    let f = Frame::of(s, pose, sea);
    let keep_alpha = r.alpha;
    if let Some(t) = s.sinking {
        let prog = 1.0 - t as f32 / SINK_TICKS as f32;
        r.alpha = (((1.0 - prog * 0.85).max(0.15)) * 256.0) as u32;
    }
    let detail = lod(r, Vec3::from2(pose.pos, m.hd));
    let a = m.l * 0.5;
    let c = m.b * 0.5;
    let o = outline(a, c);
    let n = o.len();
    let hd = m.hd;
    let longboat = s.kind == HullKind::Longboat;

    // ---- hull: rings from the keel up to the rail
    let draft = hd * 0.9 + 0.06;
    let ring = |sx: f32, sy: f32, z: f32| -> Vec<Vec3> { o.iter().map(|&(u, v)| f.p(u * sx, v * sy, z)).collect() };
    let lerp_ring = |t: f32, z: f32| ring(0.94 + 0.06 * t, 0.9 + 0.1 * t, z);
    let keel = ring(0.8, 0.42, -draft);
    let wl = ring(0.94, 0.9, 0.0);
    let (z0, z1) = (hd * 0.55, hd * 0.75);
    let s0 = lerp_ring(z0 / hd, z0);
    let s1 = lerp_ring(z1 / hd, z1);
    let top = ring(1.0, 1.0, hd);
    let bulwark = if longboat { 0.025 } else { 0.05 + hd * 0.08 };
    let rail_hi = ring(1.0, 1.0, hd + bulwark);
    let inset = |u: f32, v: f32| (u * (a - 0.035) / a, v * (c - 0.035) / c);
    let rail_in: Vec<Vec3> = o
        .iter()
        .map(|&(u, v)| {
            let (iu, iv) = inset(u, v);
            f.p(iu, iv, hd + bulwark)
        })
        .collect();
    let deck_in: Vec<Vec3> = o
        .iter()
        .map(|&(u, v)| {
            let (iu, iv) = inset(u, v);
            f.p(iu, iv, hd)
        })
        .collect();
    let under = shade(hull_c, 0.55);
    // the cap rail: weathered wood, lighter than the hull paint
    let rail_c = mix(shade(deck_c, 0.72), hull_c, 0.35);
    for i in 0..n {
        let j = (i + 1) % n;
        r.quad(keel[i], keel[j], wl[j], wl[i], under);
        r.quad(wl[i], wl[j], s0[j], s0[i], hull_c);
        if longboat {
            r.quad(s0[i], s0[j], top[j], top[i], hull_c);
        } else {
            r.quad(s0[i], s0[j], s1[j], s1[i], stripe_c);
            r.quad(s1[i], s1[j], top[j], top[i], hull_c);
        }
        // bulwark: outside, inside, and the cap rail
        r.quad(top[i], top[j], rail_hi[j], rail_hi[i], hull_c);
        r.quad(deck_in[i], deck_in[j], rail_in[j], rail_in[i], shade(deck_c, 0.78));
        r.quad(rail_hi[i], rail_hi[j], rail_in[j], rail_in[i], rail_c);
    }
    // the deck
    let deck: Vec<Vec3> = deck_in.clone();
    let center = f.p(0.0, 0.0, hd);
    for i in 0..n {
        let j = (i + 1) % n;
        r.tri(center, deck[i], deck[j], deck_c);
    }
    if detail >= 1 && !longboat {
        // planking
        // planking: seams fore and aft, with staggered butt joints across each strake
        let plank = shade(deck_c, 0.72);
        let rows = if detail == 2 { 12 } else { 4 };
        for k in 1..rows {
            let t = k as f32 / rows as f32 * 2.0 - 1.0;
            let v = t * c * 0.88;
            let inside = |u: f32| half_beam(a, c, u) - 0.045 > v.abs();
            let us: Vec<f32> = (0..=32).map(|i| a - i as f32 / 32.0 * 2.0 * a * 0.985).filter(|&u| inside(u)).collect();
            if let (Some(&u0), Some(&u1)) = (us.first(), us.last()) {
                r.line(f.p(u0, v, hd + 0.003), f.p(u1, v, hd + 0.003), plank);
                if detail == 2 {
                    let step = 0.34;
                    let mut u = u1 + step * (0.3 + 0.37 * (k % 3) as f32);
                    let dv = c * 0.88 / rows as f32 * 2.0;
                    while u < u0 - 0.05 {
                        r.line(f.p(u, v, hd + 0.003), f.p(u, v + dv, hd + 0.003), shade(deck_c, 0.8));
                        u += step;
                    }
                }
            }
        }
        // timberheads: stout posts along the inside of the bulwarks
        if detail == 2 {
            let posts = ((a * 2.0) / 0.16) as i32;
            for k in 1..posts {
                let u = -a * 0.9 + k as f32 * 0.16;
                if u > a * 0.85 {
                    break;
                }
                let hb = half_beam(a, c, u) - 0.03;
                for sd in [-1.0f32, 1.0] {
                    r.pole(f.p(u, sd * hb, hd), f.p(u, sd * hb, hd + bulwark * 0.95), 0.011, shade(rail_c, 0.85));
                }
            }
        }
        // hatch
        let hz = hd + 0.025;
        let hc = [
            f.p(-a * 0.1, -c * 0.22, hd),
            f.p(-a * 0.1, c * 0.22, hd),
            f.p(-a * 0.36, c * 0.22, hd),
            f.p(-a * 0.36, -c * 0.22, hd),
            f.p(-a * 0.1, -c * 0.22, hz),
            f.p(-a * 0.1, c * 0.22, hz),
            f.p(-a * 0.36, c * 0.22, hz),
            f.p(-a * 0.36, -c * 0.22, hz),
        ];
        r.block(hc, shade(deck_c, 0.7), shade(deck_c, 0.5));
        if detail == 2 {
            // a grating over the hatch
            for k in 1..6 {
                let u = -a * (0.1 + 0.26 * k as f32 / 6.0);
                r.line(f.p(u, -c * 0.22, hz + 0.002), f.p(u, c * 0.22, hz + 0.002), shade(deck_c, 0.35));
            }
            for k in 1..5 {
                let v = -c * 0.22 + c * 0.44 * k as f32 / 5.0;
                r.line(f.p(-a * 0.1, v, hz + 0.002), f.p(-a * 0.36, v, hz + 0.002), shade(deck_c, 0.35));
            }
        }
    }
    // castle (galleons): a raised stern deck
    if m.castle {
        let cz = hd + CASTLE_H;
        let cp: [(f32, f32); 4] = [(-a * 0.42, c * 0.86), (-a * 0.98, c * 0.6), (-a * 0.98, -c * 0.6), (-a * 0.42, -c * 0.86)];
        let lo: Vec<Vec3> = cp.iter().map(|&(u, v)| f.p(u, v, hd)).collect();
        let hi: Vec<Vec3> = cp.iter().map(|&(u, v)| f.p(u, v, cz)).collect();
        r.block([lo[0], lo[1], lo[2], lo[3], hi[0], hi[1], hi[2], hi[3]], hull_c, shade(deck_c, 0.95));
        // its rail
        for i in 0..3 {
            let (u0, v0) = cp[i];
            let (u1, v1) = cp[i + 1];
            r.quad(f.p(u0, v0, cz), f.p(u1, v1, cz), f.p(u1, v1, cz + 0.05), f.p(u0, v0, cz + 0.05), rail_c);
        }
        // stern windows
        r.glow(f.p(-a * 0.99, 0.0, hd + CASTLE_H * 0.5), 0.03, 0xffd27a, 0.9);
        // a ladder up from the main deck
        if detail == 2 {
            for k in 0..4 {
                let t = k as f32 / 4.0;
                r.line(f.p(-a * 0.42 + 0.06 - t * 0.06, -0.08, hd + t * CASTLE_H), f.p(-a * 0.42 + 0.06 - t * 0.06, 0.08, hd + t * CASTLE_H), 0x4a3220);
            }
        }
    }
    // battle damage: holes, stove planks, smashed rail, scorch and fire
    if !s.damage.scars.is_empty() || s.damage.fire > 0.0 || s.hull_ratio() < 0.25 {
        super::scars::draw_hull_scars(r, &f, s, &m, bulwark, detail, hull_c, deck_c, time);
    }
    // bow wave
    let speed = s.speed_now.min(1.2);
    if speed > 0.2 && s.sinking.is_none() {
        let bow = f.w(a * 1.0, 0.0);
        r.disc(v3(bow.x, bow.y, 0.012), 0.12 + 0.1 * speed, 0.08 + 0.06 * speed, f.fwd, 0xf0f6f6, 140);
    }

    let (coat, sash) = coats(s.faction);
    let (hu, hz) = helm_spot(s.kind);
    let crew_n = ((s.crew / s.spec().crew.max(1.0)).clamp(0.0, 1.0) * 6.0).ceil() as usize;

    // ---- longboat: oars and rowers
    if longboat {
        let ph = (time * 5.0 + seed).sin();
        for side in [-1.0f32, 1.0] {
            let o0 = f.p(ph * 0.08, side * c * 0.8, hd + 0.02);
            let o1 = f.p(ph * 0.25 - 0.05, side * c * 2.7, -0.02);
            r.pole(o0, o1, 0.012, 0x8a6a42);
        }
        if detail >= 1 && s.sinking.is_none() {
            figure(r, &f, 0.05, 0.0, hd * 0.3, (-1.0, 0.0), 0xd8d0bc, sash, false, 0.75, time + seed);
            figure(r, &f, hu, 0.0, hz, (1.0, 0.0), coat, sash, true, 1.0, time + seed * 2.0);
        }
        r.alpha = keep_alpha;
        return;
    }

    // ---- guns along both rails
    let guns = s.spec().guns as usize;
    if detail == 2 && guns > 0 {
        let iron = 0x2b2b2e;
        for side in [-1.0f32, 1.0] {
            for k in 0..guns {
                let t = (k as f32 + 0.5) / guns as f32;
                let u = a * 0.45 - t * a * (0.45 + if m.castle { 0.35 } else { 0.5 });
                let hb = half_beam(a, c, u) - 0.035;
                let (w0, w1) = (0.04, 0.035);
                let vin = side * (hb - 0.1);
                let vout = side * (hb - 0.02);
                let lo = 0.0;
                let hi = 0.045;
                let pts = [
                    f.p(u - w0, vin, hd + lo),
                    f.p(u + w0, vin, hd + lo),
                    f.p(u + w0, vout, hd + lo),
                    f.p(u - w0, vout, hd + lo),
                    f.p(u - w1, vin, hd + hi),
                    f.p(u + w1, vin, hd + hi),
                    f.p(u + w1, vout, hd + hi),
                    f.p(u - w1, vout, hd + hi),
                ];
                r.block(pts, 0x5a3f26, 0x6a4a2e);
                // trucks (little wheels) on the carriage
                for (du, dv) in [(-1.0f32, 0.25f32), (1.0, 0.25), (-1.0, 0.8), (1.0, 0.8)] {
                    let v = vin + (vout - vin) * dv;
                    r.pole(f.p(u + du * w0, v, hd + 0.016), f.p(u + du * (w0 + 0.008), v, hd + 0.016), 0.017, 0x3a2818);
                }
                // the barrel, with a swell at the muzzle
                // the barrel, thick at the breech, with a swell at the muzzle
                r.pole(f.p(u, side * (hb - 0.14), hd + 0.06), f.p(u, side * (hb - 0.06), hd + 0.064), 0.023, iron);
                r.pole(f.p(u, side * (hb - 0.06), hd + 0.064), f.p(u, side * (hb + 0.07), hd + bulwark * 0.8), 0.018, iron);
                r.pole(f.p(u, side * (hb + 0.04), hd + bulwark * 0.76), f.p(u, side * (hb + 0.075), hd + bulwark * 0.8), 0.022, iron);
                r.ball(f.p(u, side * (hb - 0.15), hd + 0.06), 0.012, iron);
            }
        }
    }

    // ---- rig
    let wv = w.sea.wind.vec();
    let cosr = f.fwd.dot(wv);
    let lee = if f.right.dot(wv) >= 0.0 { 1.0 } else { -1.0 };
    let sail_lvl = s.sail;
    let dmg = s.sail_ratio();
    let sail_col = mix(sail_c, 0x8f8370, (1.0 - dmg) * 0.55);
    let mast_c: Color = 0x5a3f26;
    let rope: Color = 0x2a2018;

    // bowsprit
    let bs_tip = f.p(a + 0.45, 0.0, hd + 0.22);
    r.pole(f.p(a * 0.8, 0.0, hd + 0.04), bs_tip, 0.022, mast_c);

    let tallest = m.masts.iter().enumerate().max_by(|x, y| x.1 .1.partial_cmp(&y.1 .1).unwrap()).map(|x| x.0).unwrap_or(0);
    let mut prev_top: Option<Vec3> = None;
    for (mi, &(mu, mh, rig)) in m.masts.iter().enumerate() {
        let foot = f.p(mu, 0.0, hd);
        let mtop = f.p(mu, 0.0, hd + mh);
        let mr = 0.02 + mh * 0.008;
        r.pole(foot, mtop, mr, mast_c);
        // stays: forestay to the bowsprit, then mast to mast
        if detail >= 1 {
            match prev_top {
                None => r.line(f.p(mu, 0.0, hd + mh * 0.92), bs_tip, rope),
                Some(p) => r.line(f.p(mu, 0.0, hd + mh * 0.85), p, rope),
            }
            prev_top = Some(f.p(mu, 0.0, hd + mh * 0.8));
        }
        // shrouds down to the rails, with ratlines to climb
        if detail >= 1 {
            let top_z = hd + mh * 0.72;
            for side in [-1.0f32, 1.0] {
                let chain_u = [mu - 0.06, mu - 0.17, mu - 0.28];
                let feet: Vec<(f32, f32)> = chain_u.iter().map(|&u| (u, side * (half_beam(a, c, u) + 0.03))).collect();
                let head = f.p(mu, side * mr, top_z);
                for &(u, v) in &feet {
                    r.line(f.p(u, v, hd + bulwark), head, rope);
                }
                if detail == 2 {
                    let rungs = ((mh * 0.72 / 0.07) as i32).min(24);
                    for k in 1..rungs {
                        let t = k as f32 / rungs as f32;
                        let at = |u: f32, v: f32| -> Vec3 {
                            let b = f.p(u, v, hd + bulwark);
                            b + (head - b) * t
                        };
                        let (u0, v0) = feet[0];
                        let (u2, v2) = feet[2];
                        r.line(at(u0, v0), at(u2, v2), shade(rope, 1.3));
                    }
                }
            }
        }
        match rig {
            Rig::Gaff => {
                // furled, the boom is sheeted in amidships
                let gamma = if sail_lvl == 0 { 4.0f32.to_radians() } else { (12.0 + 63.0 * (1.0 + cosr) * 0.5f32).to_radians() };
                let boom_dir = -f.fwd * gamma.cos() + f.right * (lee * gamma.sin());
                // ...and never reaches back over the helm, where it would sweep the helmsman
                let boom_len = ((mu + a) * 0.92 + 0.15).min((mu - hu - 0.05).max(0.3) / gamma.cos().max(0.2));
                let mw = f.w(mu, 0.0);
                let bw = mw + boom_dir * boom_len;
                // the boom rides just over head height, below the eye line from the helm, so it
                // crosses the deck ahead of you instead of slicing along the horizon
                let z_lo = hd + BOOM_Z;
                let z_hi = hd + mh * if sail_lvl == 2 { 0.93 } else { 0.6 };
                let height_k = 0.55 + 0.45 * dmg;
                let z_hi = z_lo + (z_hi - z_lo) * height_k;
                let gw = mw + boom_dir * (boom_len * 0.78);
                let p_lo = f.sw(mw, z_lo);
                let p_hi = f.sw(mw, z_hi);
                let p_boom = f.sw(bw, z_lo);
                let p_gaff = f.sw(gw, z_hi - 0.15);
                r.pole(p_lo, p_boom, BOOM_R, mast_c);
                if sail_lvl > 0 {
                    // a little belly to leeward
                    let bulge = wv * (0.12 * dmg);
                    let mid_lo = f.sw(mw + boom_dir * (boom_len * 0.5) + bulge, z_lo + 0.02);
                    let mid_hi = f.sw(mw + boom_dir * (boom_len * 0.42) + bulge, (z_hi + z_hi - 0.15) * 0.5);
                    r.quad(p_lo, p_hi, mid_hi, mid_lo, sail_col);
                    r.quad(mid_lo, mid_hi, p_gaff, p_boom, shade(sail_col, 0.95));
                    if detail >= 1 && dmg < 0.999 {
                        super::scars::draw_sail_scars(
                            r,
                            [p_hi, p_gaff, p_boom, p_lo],
                            &s.damage.scars,
                            mi as u8,
                            (0.0, 1.0),
                            dmg,
                            sail_col,
                            s.id * 7 + mi as u32,
                            time,
                        );
                    }
                    r.pole(p_hi, p_gaff, BOOM_R * 0.8, mast_c);
                    if detail >= 1 {
                        r.line(p_gaff, p_boom, shade(sail_col, 0.75));
                    }
                } else {
                    // furled along the boom
                    r.pole(p_lo + v3(0.0, 0.0, BOOM_R + 0.012), p_boom + v3(0.0, 0.0, BOOM_R + 0.012), 0.04, shade(sail_col, 0.85));
                }
            }
            Rig::Square(tiers) => {
                let beta = (1.0 - cosr) * 0.5 * 0.55 * lee;
                let yard = f.right * beta.cos() + f.fwd * beta.sin();
                let width = m.b * 1.55;
                let belly = wv * 0.2;
                // fighting top
                if detail >= 1 {
                    let tz = hd + mh * 0.66;
                    let tq = |du: f32, dv: f32, z: f32| f.p(mu + du, dv, z);
                    let s2 = 0.11;
                    r.block(
                        [
                            tq(-s2, -s2, tz),
                            tq(s2, -s2, tz),
                            tq(s2, s2, tz),
                            tq(-s2, s2, tz),
                            tq(-s2, -s2, tz + 0.02),
                            tq(s2, -s2, tz + 0.02),
                            tq(s2, s2, tz + 0.02),
                            tq(-s2, s2, tz + 0.02),
                        ],
                        mast_c,
                        shade(mast_c, 1.15),
                    );
                }
                for k in 0..tiers {
                    let zt = hd + mh * (0.95 - 0.3 * k as f32);
                    let full_h = mh * 0.27;
                    let hgt = match sail_lvl {
                        2 => full_h,
                        1 => full_h * 0.5,
                        _ => 0.0,
                    } * (0.6 + 0.4 * dmg);
                    let wk = width * (1.0 + 0.08 * k as f32);
                    let mc = f.w(mu, 0.0);
                    let l = mc - yard * (wk * 0.5);
                    let rr = mc + yard * (wk * 0.5);
                    let yl = f.sw(l, zt);
                    let yr = f.sw(rr, zt);
                    r.pole(yl, yr, 0.016, mast_c);
                    if hgt <= 0.0 {
                        r.pole(yl - v3(0.0, 0.0, 0.03), yr - v3(0.0, 0.0, 0.03), 0.035, shade(sail_col, 0.85));
                        continue;
                    }
                    let zb = zt - hgt;
                    let mt = f.sw(mc + belly * 0.4, zt);
                    let mb = f.sw(mc + belly, zb + hgt * 0.15);
                    let bl = f.sw(l + belly * 0.5, zb);
                    let br = f.sw(rr + belly * 0.5, zb);
                    r.quad(yl, mt, mb, bl, sail_col);
                    r.quad(mt, yr, br, mb, shade(sail_col, 0.95));
                    if detail >= 1 && dmg < 0.999 {
                        let band = (k as f32 / tiers as f32, (k + 1) as f32 / tiers as f32);
                        super::scars::draw_sail_scars(
                            r,
                            [yl, yr, br, bl],
                            &s.damage.scars,
                            mi as u8,
                            band,
                            dmg,
                            sail_col,
                            s.id * 7 + mi as u32 * 3 + k as u32,
                            time,
                        );
                    }
                    if detail >= 1 {
                        let edge = if s.faction == Faction::Pirate { 0x8a8580 } else { shade(sail_col, 0.7) };
                        r.line(bl, mb, edge);
                        r.line(mb, br, edge);
                        // sheets down to the rail
                        if k + 1 == tiers && detail == 2 {
                            r.line(bl, f.p(mu - 0.35, -c, hd + bulwark), rope);
                            r.line(br, f.p(mu - 0.35, c, hd + bulwark), rope);
                        }
                    }
                }
            }
        }
        if mi == tallest {
            draw_flag(r, mtop, flag_color(s), wv, time + seed);
        }
    }
    // the jib, from the bowsprit to the foremast
    if m.jib && sail_lvl > 0 {
        let (mu, mh, _) = m.masts[0];
        let tip = f.p(a + 0.4, 0.0, hd + 0.2);
        let head = f.p(mu, 0.0, hd + mh * if sail_lvl == 2 { 0.82 } else { 0.55 });
        let clew = f.p(mu + (a - mu) * 0.25, lee * c * (0.6 + 0.4 * (1.0 + cosr) * 0.5), hd + 0.16);
        r.tri(tip, head, clew, shade(sail_col, 0.97));
    }
    // a stay aft to the taffrail
    if detail >= 1 {
        if let Some(p) = prev_top {
            r.line(p, f.p(-a * 0.95, 0.0, hd + bulwark), rope);
        }
    }

    // ---- the helm and the people
    if detail >= 1 && s.sinking.is_none() {
        // wheel on its pedestal, turning as she comes round
        let spin = pose.angle * 3.0;
        let wu = hu + 0.02;
        let wz = hz + WHEEL_HUB;
        // the wheel's housing: a stout box on the deck
        let bx = |du: f32, dv: f32, dz: f32| f.p(wu + du, dv, hz + dz);
        r.block(
            [
                bx(-0.03, -0.035, 0.0),
                bx(0.03, -0.035, 0.0),
                bx(0.03, 0.035, 0.0),
                bx(-0.03, 0.035, 0.0),
                bx(-0.025, -0.03, 0.07),
                bx(0.025, -0.03, 0.07),
                bx(0.025, 0.03, 0.07),
                bx(-0.025, 0.03, 0.07),
            ],
            0x4a3220,
            0x5a3c26,
        );
        let rim = WHEEL_RIM;
        let wheel_c = 0x6a4424;
        let at = |ang: f32, rad: f32| f.p(wu + 0.012, ang.cos() * rad, wz + ang.sin() * rad);
        for k in 0..12 {
            let a0 = spin + k as f32 / 12.0 * std::f32::consts::TAU;
            let a1 = spin + (k + 1) as f32 / 12.0 * std::f32::consts::TAU;
            r.pole(at(a0, rim), at(a1, rim), 0.009, wheel_c);
        }
        if detail >= 1 {
            // eight spokes, each running out past the rim to a turned handle
            for k in 0..8 {
                let ang = spin + k as f32 / 8.0 * std::f32::consts::TAU;
                r.pole(at(ang, 0.0), at(ang, rim + 0.022), 0.0055, wheel_c);
                if detail == 2 {
                    r.ball(at(ang, rim + 0.024), 0.008, shade(wheel_c, 1.15));
                }
            }
        }
        r.ball(at(0.0, 0.0), 0.016, 0x3a2414);
        // the captain at the helm, hands on the spokes (unless you've gone ashore)
        if helmsman {
            if crate::render::fishing::captain_angling(s, w).is_some() {
                crate::render::fishing::draw_captain_fishing(r, &f, sea, s, w, coat, sash, time + seed);
            } else if s.id == w.player && w.voyage.station != crate::voyage::Station::Helm {
                // you've left the wheel: the mate has it
                figure(r, &f, hu - HELM_STAND, 0.0, hz, (1.0, 0.0), 0x5a4a38, sash, false, 1.0, time + seed);
            } else {
                figure(r, &f, hu - HELM_STAND, 0.0, hz, (1.0, 0.0), coat, sash, true, 1.0, time + seed);
            }
        }
        if s.id == w.player && !longboat {
            draw_chart_table(r, &f, s.kind, w.voyage.course.is_some());
            draw_capstan(r, &f, s.kind, w.at_anchor(s.id), a);
        }
        // a lantern on a post at the bow rail, lit in foul weather and after dark
        let lit = w.sea.force_at(pose.pos) >= 7.0 || w.sea.storm_k(pose.pos) > 0.15 || w.night_k() > 0.3;
        {
            let lu = a * 0.5;
            let lvv = half_beam(a, c, lu) - 0.05;
            let top = hd + bulwark + 0.2;
            r.pole(f.p(lu, lvv, hd), f.p(lu, lvv, top), 0.012, 0x3a2818);
            r.pole(f.p(lu, lvv, top), f.p(lu, lvv - 0.06, top), 0.008, 0x2a2a2a);
            let lc = f.p(lu, lvv - 0.06, top - 0.06);
            let q = 0.026;
            let glass = if lit { 0xffe08a } else { 0x8a8068 };
            let box8 = [
                lc + v3(-q, -q, -q),
                lc + v3(q, -q, -q),
                lc + v3(q, q, -q),
                lc + v3(-q, q, -q),
                lc + v3(-q, -q, q),
                lc + v3(q, -q, q),
                lc + v3(q, q, q),
                lc + v3(-q, q, q),
            ];
            r.block(box8, glass, 0x2a2a2a);
            r.ball(lc + v3(0.0, 0.0, q + 0.012), 0.016, 0x2a2a2a);
            if lit {
                r.glow(lc, 0.2, 0xffb040, 0.3);
                r.glow(lc, 0.07, 0xfff0c0, 0.7);
            }
        }
        // the crew about the deck; with a monster on her, every hand crouched at a gun
        let stations = w.monster_on(s.id) && guns > 0;
        let fishing = w.fishery.anchored(s.id).copied();
        if let (Some(an), false) = (fishing, stations) {
            // at anchor over a shoal: hands at the rails with their lines over
            crate::render::fishing::draw_crew_fishing(r, &f, sea, s, w, &an, time, sash, detail);
        } else if detail == 2 && stations {
            for (k, side) in [1.0f32, -1.0, 1.0, -1.0, 1.0, -1.0].into_iter().enumerate().take(crew_n) {
                let g = (k / 2).min(guns.saturating_sub(1));
                let t = (g as f32 + 0.5) / guns as f32;
                let u = a * 0.45 - t * a * (0.45 + if m.castle { 0.35 } else { 0.5 });
                let hb = half_beam(a, c, u) - 0.035;
                let shirt = [0xd8d0bc, 0xb8b0a0, 0x8a7a68, 0xc8c0a8][(k + s.id as usize) % 4];
                figure_pose(
                    r,
                    &f,
                    u - 0.06,
                    side * (hb - 0.19),
                    hd,
                    (0.25, side),
                    shirt,
                    sash,
                    false,
                    0.95,
                    time * 2.3 + seed + k as f32 * 1.7,
                    0.0,
                    0.0,
                    0.45,
                );
            }
        } else if detail == 2 {
            let mut spots: Vec<(f32, f32, (f32, f32))> = Vec::new();
            for &(mu, _, _) in m.masts.iter() {
                spots.push((mu - 0.16, c * 0.4, (0.0, -1.0)));
                spots.push((mu + 0.12, -c * 0.45, (0.3, 1.0)));
            }
            spots.push((a * 0.62, 0.05, (1.0, 0.0)));
            spots.push((-a * 0.2, -c * 0.6, (0.0, -1.0)));
            for (k, &(u, v, face)) in spots.iter().take(crew_n).enumerate() {
                let shirt = [0xd8d0bc, 0xb8b0a0, 0x8a7a68, 0xc8c0a8][(k + s.id as usize) % 4];
                figure(r, &f, u, v, hd, face, shirt, sash, false, 1.0, time * 1.3 + seed + k as f32 * 1.7);
            }
        }
        // your named shipmates, and a mutiny coming aft
        crate::render::crew::draw_on_deck(r, &f, s, w, time);
    }
    r.alpha = keep_alpha;
}

/// A flag on a pole top at `at`, streaming downwind.
pub fn draw_flag(r: &mut R3, at: Vec3, colors: (Color, Color), wind: Vec2, time: f32) {
    let len = 0.5;
    let hgt = 0.22;
    let pts: Vec<(Vec3, Vec3)> = (0..=4)
        .map(|k| {
            let t = k as f32 / 4.0;
            let wave = (time * 6.0 - t * 4.0).sin() * 0.07 * t;
            let p = wind * (len * t) + wind.perp() * wave;
            (v3(at.x + p.x, at.y + p.y, at.z), v3(at.x + p.x, at.y + p.y, at.z - hgt))
        })
        .collect();
    for k in 0..4 {
        let col = if k % 2 == 0 { colors.0 } else { shade(colors.0, 0.88) };
        let (a, b) = pts[k];
        let (c, d) = pts[k + 1];
        r.quad(a, c, d, b, col);
    }
    let (m, mb) = pts[2];
    r.ball((m + mb) * 0.5, 0.045, colors.1);
    r.pole(v3(at.x, at.y, at.z + 0.05), v3(at.x, at.y, at.z - hgt - 0.06), 0.012, 0x3a2a1a);
}

/// The slipway on the quay: a cradle of timbers, and on it whatever hull is being built,
/// as far as she's got (`progress` 0..1; `None` is an empty slip).
pub fn draw_slip(r: &mut R3, at: Vec2, gz: f32, angle: f32, build: Option<(HullKind, f32)>, time: f32) {
    let flat = Frame::flat(Vec3::from2(at, gz), angle);
    // the ways: two long timbers on blocks, running down toward the water
    for side in [-1.0f32, 1.0] {
        r.pole(flat.p(-1.6, side * 0.22, 0.04), flat.p(1.6, side * 0.22, 0.04), 0.03, 0x6a4a2e);
        for k in -3..=3 {
            let u = k as f32 * 0.5;
            let c = [
                flat.p(u - 0.06, side * 0.22 - 0.06, -0.02),
                flat.p(u + 0.06, side * 0.22 - 0.06, -0.02),
                flat.p(u + 0.06, side * 0.22 + 0.06, -0.02),
                flat.p(u - 0.06, side * 0.22 + 0.06, -0.02),
            ];
            let t = [c[0] + v3(0.0, 0.0, 0.05), c[1] + v3(0.0, 0.0, 0.05), c[2] + v3(0.0, 0.0, 0.05), c[3] + v3(0.0, 0.0, 0.05)];
            r.block([c[0], c[1], c[2], c[3], t[0], t[1], t[2], t[3]], 0x5a3f26, 0x6a4a2e);
        }
    }
    let Some((kind, p)) = build else { return };
    let m = model(kind);
    let (a, c, hd) = (m.l * 0.5, m.b * 0.5, m.hd);
    let draft = hd * 0.9 + 0.06;
    // she sits on the cradle with her keel on the ways
    let f = Frame::flat(Vec3::from2(at, gz + draft + 0.08), angle);
    let fresh = 0xc89a64;
    let o = outline(a, c);
    let ring = |sx: f32, sy: f32, z: f32| -> Vec<Vec3> { o.iter().map(|&(u, v)| f.p(u * sx, v * sy, z)).collect() };
    // shores: timbers from the quay propping her bilges on both sides
    if p >= 0.2 {
        for side in [-1.0f32, 1.0] {
            for k in -1..=1 {
                let u = k as f32 * a * 0.55;
                let hb = half_beam(a, c, u);
                let top = f.p(u * 0.94, side * hb * 0.7, -draft * 0.45);
                let foot = Vec3::from2(flat.w(u, side * (hb + 0.35)), gz);
                r.pole(foot, top, 0.016, 0x6a4a2e);
            }
        }
    }
    // keel blocks under her
    for k in -2..=2 {
        let u = k as f32 * a * 0.35;
        r.pole(Vec3::from2(flat.w(u, 0.0), gz), f.p(u, 0.0, -draft), 0.035, 0x5a3f26);
    }
    // keel, laid bow-ward as the first timbers come in
    let kp = (p / 0.12).min(1.0);
    r.pole(f.p(-a * 0.8, 0.0, -draft), f.p(-a * 0.8 + a * 1.6 * kp.max(0.05), 0.0, -draft), 0.035, fresh);
    if p >= 0.12 {
        // stem and sternpost
        r.pole(f.p(a * 0.8, 0.0, -draft), f.p(a * 0.97, 0.0, hd * 0.4), 0.03, fresh);
        r.pole(f.p(a * 0.97, 0.0, hd * 0.4), f.p(a, 0.0, hd + 0.04), 0.028, fresh);
        r.pole(f.p(-a * 0.8, 0.0, -draft), f.p(-a, 0.0, hd + 0.04), 0.03, fresh);
    }
    // ribs, stern to bow
    let n = ((m.l / 0.22) as i32).max(6);
    for k in 1..n {
        let t = k as f32 / n as f32;
        if p < 0.12 + 0.43 * t {
            break;
        }
        let u = -a * 0.95 + t * a * 1.9;
        let hb = half_beam(a, c, u);
        for side in [-1.0f32, 1.0] {
            let p0 = f.p(u * 0.8, 0.0, -draft);
            let p1 = f.p(u * 0.94, side * hb * 0.86, 0.0);
            let p2 = f.p(u, side * hb, hd + 0.02);
            r.pole(p0, p1, 0.014, fresh);
            r.pole(p1, p2, 0.013, fresh);
        }
    }
    // planking, strake by strake from the keel up
    if p >= 0.55 {
        let zs = [-draft, -draft * 0.5, 0.0, hd * 0.35, hd * 0.7, hd];
        let sc = [(0.8, 0.42), (0.88, 0.7), (0.94, 0.9), (0.96, 0.94), (0.98, 0.97), (1.0, 1.0)];
        let rings: Vec<Vec<Vec3>> = (0..6).map(|j| ring(sc[j].0, sc[j].1, zs[j])).collect();
        let strakes = (((p - 0.55) / 0.3) * 5.0).floor().min(5.0) as usize;
        for j in 0..strakes {
            for i in 0..o.len() {
                let k = (i + 1) % o.len();
                r.quad(rings[j][i], rings[j][k], rings[j + 1][k], rings[j + 1][i], shade(fresh, 0.92 - j as f32 * 0.03));
            }
        }
    }
    // deck, then masts
    if p >= 0.85 {
        let deck = ring(0.97, 0.95, hd);
        let center = f.p(0.0, 0.0, hd);
        for i in 0..deck.len() {
            r.tri(center, deck[i], deck[(i + 1) % deck.len()], 0xd0aa74);
        }
    }
    if p >= 0.93 {
        for &(mu, mh, _) in m.masts.iter() {
            r.pole(f.p(mu, 0.0, hd), f.p(mu, 0.0, hd + mh * 0.8), 0.03, fresh);
        }
    }
    // scaffolding along her sides while she's building
    if p < 0.95 {
        for side in [-1.0f32, 1.0] {
            for k in -1..=1 {
                let u = k as f32 * a * 0.6;
                let v = side * (half_beam(a, c, u) + 0.2);
                let foot = Vec3::from2(flat.w(u, v), gz);
                r.pole(foot, foot + v3(0.0, 0.0, draft + hd + 0.25), 0.012, 0x7a5a36);
            }
            let z = gz + draft + hd * 0.5;
            r.quad(
                Vec3::from2(flat.w(-a * 0.7, side * (c + 0.14)), z),
                Vec3::from2(flat.w(a * 0.7, side * (c + 0.14)), z),
                Vec3::from2(flat.w(a * 0.7, side * (c + 0.28)), z),
                Vec3::from2(flat.w(-a * 0.7, side * (c + 0.28)), z),
                0x8a6a42,
            );
        }
        // a curl of smoke from the steam box
        let puff = (time * 0.6).fract();
        r.glow(Vec3::from2(flat.w(-a - 0.4, c + 0.3), gz + 0.15 + puff * 0.5), 0.06 + puff * 0.08, 0xd8d8d0, 0.35 * (1.0 - puff));
    }
}

/// Your boat, drawn up on the beach while you're ashore.
pub fn draw_rowboat(r: &mut R3, at: Vec2, gz: f32, angle: f32) {
    let f = Frame::flat(Vec3::from2(at, gz + 0.02), angle);
    let (a, c) = (0.3, 0.1);
    let top: Vec<Vec3> = [(a, 0.0), (a * 0.4, c), (-a, c * 0.8), (-a, -c * 0.8), (a * 0.4, -c)].iter().map(|&(u, v)| f.p(u, v, 0.07)).collect();
    let bot: Vec<Vec3> =
        [(a * 0.85, 0.0), (a * 0.4, c * 0.55), (-a * 0.9, c * 0.5), (-a * 0.9, -c * 0.5), (a * 0.4, -c * 0.55)].iter().map(|&(u, v)| f.p(u, v, 0.0)).collect();
    for i in 0..5 {
        let j = (i + 1) % 5;
        r.quad(bot[i], bot[j], top[j], top[i], 0x6b4a2e);
    }
    r.poly(
        &[f.p(a * 0.3, 0.0, 0.03), f.p(a * 0.3, c * 0.6, 0.03), f.p(-a * 0.85, c * 0.55, 0.03), f.p(-a * 0.85, -c * 0.55, 0.03), f.p(a * 0.3, -c * 0.6, 0.03)],
        0xb48d5c,
    );
    r.pole(f.p(0.0, -c * 0.8, 0.07), f.p(0.0, c * 0.8, 0.07), 0.008, 0x8a6a42);
    r.pole(f.p(-0.05, c, 0.06), f.p(0.2, c + 0.12, 0.0), 0.006, 0x8a6a42);
}

/// The chart table beside your wheel, a chart spread on it (a course pricked out in red once
/// one is set).
fn draw_chart_table(r: &mut R3, f: &Frame, kind: HullKind, course: bool) {
    let (u, v) = crate::deck::chart_uv(kind);
    let Some(z) = deck_at(kind, u, v) else { return };
    let top = z + 0.075;
    let (hu, hv) = (0.045, 0.035);
    let leg = 0x4a3220;
    for (du, dv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let (lu, lv) = (u + du * (hu - 0.008), v + dv * (hv - 0.008));
        r.pole(f.p(lu, lv, z), f.p(lu, lv, top), 0.005, leg);
    }
    let p = |du: f32, dv: f32, dz: f32| f.p(u + du, v + dv, top + dz);
    r.block(
        [p(-hu, -hv, 0.0), p(hu, -hv, 0.0), p(hu, hv, 0.0), p(-hu, hv, 0.0), p(-hu, -hv, 0.01), p(hu, -hv, 0.01), p(hu, hv, 0.01), p(-hu, hv, 0.01)],
        0x5a3c26,
        0x6a4a2e,
    );
    // the chart, a little smaller than the table top, and its course
    let (cu, cv) = (hu - 0.008, hv - 0.006);
    let q = |du: f32, dv: f32| f.p(u + du, v + dv, top + 0.0115);
    r.tri(q(-cu, -cv), q(cu, -cv), q(cu, cv), 0xe8dcb4);
    r.tri(q(-cu, -cv), q(cu, cv), q(-cu, cv), 0xe8dcb4);
    r.tri(q(-cu * 0.3, -cv * 0.6), q(cu * 0.2, -cv * 0.3), q(-cu * 0.1, cv * 0.5), 0x7a9a6a);
    if course {
        r.line(q(-cu * 0.7, cv * 0.6), q(cu * 0.7, -cv * 0.5), 0xb02020);
    }
}

/// The capstan the anchor cable comes in on, at the bow, and the cable out through the hawse
/// and down into the sea while she rides to her anchor.
fn draw_capstan(r: &mut R3, f: &Frame, kind: HullKind, anchored: bool, a: f32) {
    let (u, v) = crate::deck::capstan_uv(kind);
    let Some(z) = deck_at(kind, u, v) else { return };
    let wood = 0x5a3c26;
    r.pole(f.p(u, v, z), f.p(u, v, z + 0.07), 0.028, wood);
    r.ball(f.p(u, v, z + 0.075), 0.022, 0x6a4a2e);
    // the bars, for hands to heave on
    for k in 0..4 {
        let ang = k as f32 * std::f32::consts::FRAC_PI_4 * 2.0 + 0.4;
        let (cu, cv) = (ang.cos() * 0.065, ang.sin() * 0.065);
        r.pole(f.p(u, v, z + 0.06), f.p(u + cu, v + cv, z + 0.06), 0.004, 0x7a5a36);
    }
    if anchored {
        let hawse = f.p(a * 0.92, 0.04, z * 0.8);
        r.pole(f.p(u, v, z + 0.03), f.p(a * 0.86, 0.04, z + 0.02), 0.006, 0x8a7a5a);
        r.pole(f.p(a * 0.86, 0.04, z + 0.02), hawse, 0.006, 0x8a7a5a);
        r.pole(hawse, f.p(a * 1.35, 0.1, -0.35), 0.006, 0x7a6a4a);
    }
}
