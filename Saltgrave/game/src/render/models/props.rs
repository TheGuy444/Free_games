//! Things on land and floating: houses, the store, trees, piers, plots, forage, wrecks, crates.
use super::*;

/// The outward normal and the along-wall direction of a house face (0 = south, 1 = east,
/// 2 = north, 3 = west) and the wall's half-depth and half-width.
pub(crate) fn face_frame(face: u8, w: f32, d: f32) -> (Vec2, Vec2, f32, f32) {
    match face & 3 {
        0 => (v2(0.0, 1.0), v2(1.0, 0.0), d * 0.5, w * 0.5),
        1 => (v2(1.0, 0.0), v2(0.0, -1.0), w * 0.5, d * 0.5),
        2 => (v2(0.0, -1.0), v2(-1.0, 0.0), d * 0.5, w * 0.5),
        _ => (v2(-1.0, 0.0), v2(0.0, 1.0), w * 0.5, d * 0.5),
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn house(r: &mut R3, c: Vec2, w: f32, d: f32, h: f32, wall: Color, roof: Color, face: u8, z0: f32) {
    let (x0, x1) = (c.x - w * 0.5, c.x + w * 0.5);
    let (y0, y1) = (c.y - d * 0.5, c.y + d * 0.5);
    r.aabb(v3(x0, y0, z0 - 0.2), v3(x1, y1, z0 + h), wall, shade(wall, 1.1));
    // door and lit windows on the front
    let (n, t, depth, half) = face_frame(face, w, d);
    let f0 = c + n * (depth + 0.004);
    let q = |a: f32, z: f32| Vec3::from2(f0 + t * a, z);
    let door_h = 0.2_f32.min(h * 0.6);
    r.quad(q(-0.06, z0), q(0.06, z0), q(0.06, z0 + door_h), q(-0.06, z0 + door_h), 0x4a3020);
    let win = (half * 0.55).min(0.35);
    for k in [-win, win] {
        let wz = z0 + h * 0.62;
        let s = 0.045;
        r.tri_flat(q(k - s, wz - s), q(k + s, wz - s), q(k + s, wz + s), 0xffd98a);
        r.tri_flat(q(k - s, wz - s), q(k + s, wz + s), q(k - s, wz + s), 0xffd98a);
    }
    // gable roof along the longer side
    let rz = z0 + h;
    let o = 0.06;
    if w >= d {
        let rh = d * 0.45;
        let ym = c.y;
        r.quad(v3(x0 - o, y0 - o, rz), v3(x1 + o, y0 - o, rz), v3(x1 + o, ym, rz + rh), v3(x0 - o, ym, rz + rh), roof);
        r.quad(v3(x0 - o, ym, rz + rh), v3(x1 + o, ym, rz + rh), v3(x1 + o, y1 + o, rz), v3(x0 - o, y1 + o, rz), roof);
        for x in [x0, x1] {
            r.tri(v3(x, y0, rz), v3(x, y1, rz), v3(x, ym, rz + rh), shade(wall, 0.9));
        }
        if w > 0.9 {
            r.aabb(v3(x1 - 0.2, ym + 0.03, rz), v3(x1 - 0.1, ym + 0.13, rz + rh + 0.1), 0x7a6a5a, 0x3a3030);
        }
    } else {
        let rh = w * 0.45;
        let xm = c.x;
        r.quad(v3(x0 - o, y0 - o, rz), v3(xm, y0 - o, rz + rh), v3(xm, y1 + o, rz + rh), v3(x0 - o, y1 + o, rz), roof);
        r.quad(v3(xm, y0 - o, rz + rh), v3(x1 + o, y0 - o, rz), v3(x1 + o, y1 + o, rz), v3(xm, y1 + o, rz + rh), roof);
        for y in [y0, y1] {
            r.tri(v3(x0, y, rz), v3(x1, y, rz), v3(xm, y, rz + rh), shade(wall, 0.9));
        }
    }
}

/// The dockside store: a house with a painted sign over the door, and barrels and crates
/// stacked outside waiting to go aboard.
pub(crate) fn store(r: &mut R3, c: Vec2, w: f32, d: f32, face: u8, roof: Color, z0: f32) {
    house(r, c, w, d, 0.62, 0xe8dcc0, roof, face, z0);
    let (n, t, depth, half) = face_frame(face, w, d);
    let front = c + n * depth;
    // sign on a bracket over the door
    let sb = front + n * 0.12;
    let sz = z0 + 0.42;
    r.pole(Vec3::from2(front, sz + 0.06), Vec3::from2(sb, sz + 0.06), 0.008, 0x3a2a1a);
    let sq = |a: f32, z: f32| Vec3::from2(sb + t * a, z);
    r.quad(sq(-0.12, sz - 0.06), sq(0.12, sz - 0.06), sq(0.12, sz + 0.05), sq(-0.12, sz + 0.05), roof);
    r.quad(sq(-0.08, sz - 0.03), sq(0.08, sz - 0.03), sq(0.08, sz + 0.02), sq(-0.08, sz + 0.02), 0xf4ecd8);
    // barrels and crates either side of the door
    for (k, a) in [(0, -half * 0.7), (1, half * 0.72), (2, half * 0.5)] {
        let p = front + n * 0.15 + t * a;
        if k == 1 {
            r.aabb(v3(p.x - 0.07, p.y - 0.07, z0), v3(p.x + 0.07, p.y + 0.07, z0 + 0.14), 0x9a6a3a, 0xc49058);
        } else {
            r.pole(Vec3::from2(p, z0), Vec3::from2(p, z0 + 0.12), 0.05, 0x7a5434);
        }
    }
}

pub fn draw_prop(r: &mut R3, p: &Prop, gz: f32, time: f32) {
    let (x, y) = (p.pos.x, p.pos.y);
    let seed = hash01((x * 10.0) as i32, (y * 10.0) as i32, 5);
    let near = lod(r, v3(x, y, gz)) == 2;
    // a tree the camera stands under shows only its trunk, so leaves never fill the view
    let under = r.cam.eye.xy().dist(p.pos) < 0.62 && r.cam.eye.z < gz + 1.4;
    if under {
        match p.kind {
            PropKind::Palm | PropKind::Oak | PropKind::Pine => {
                r.pole(v3(x, y, gz - 0.05), v3(x, y, gz + 0.5), 0.06, 0x5e4630);
                return;
            }
            _ => {}
        }
    }
    match p.kind {
        PropKind::Palm => {
            let lean = v2(seed - 0.5, hash01((x * 10.0) as i32, (y * 7.0) as i32, 9) - 0.5) * 0.5;
            let base = v3(x, y, gz - 0.05);
            let sway = (time * 1.3 + seed * 6.0).sin() * 0.03;
            let mid = Vec3::from2(p.pos + lean * 0.4, gz + 0.6);
            let topw = p.pos + lean + v2(sway, -sway);
            let top = Vec3::from2(topw, gz + 1.15);
            r.pole(base, mid, 0.055, 0x7a5a36);
            r.pole(mid, top, 0.045, 0x86653e);
            for k in 0..7 {
                let ang = k as f32 / 7.0 * std::f32::consts::TAU + seed * 3.0;
                let dir = v2(ang.cos(), ang.sin());
                let tip = Vec3::from2(topw + dir * 0.62, gz + 0.86 + sway);
                let midp = Vec3::from2(topw + dir * 0.32, gz + 1.17);
                let side = dir.perp() * 0.11;
                let col = if k % 2 == 0 { 0x3f8a3a } else { 0x2f7032 };
                r.tri(top, Vec3::from2(topw + dir * 0.3 + side, gz + 1.1), midp, col);
                r.tri(top, Vec3::from2(topw + dir * 0.3 - side, gz + 1.1), midp, shade(col, 0.92));
                r.tri(midp, Vec3::from2(topw + dir * 0.3 + side, gz + 1.1), tip, col);
                r.tri(midp, Vec3::from2(topw + dir * 0.3 - side, gz + 1.1), tip, shade(col, 0.92));
            }
            if near {
                for k in 0..3 {
                    let a = k as f32 * 2.1 + seed;
                    r.ball(Vec3::from2(topw + v2(a.cos(), a.sin()) * 0.06, gz + 1.08), 0.035, 0x5a3a1c);
                }
            }
        }
        PropKind::Oak => {
            // a stout trunk forking into a round, lumpy crown of three leaf clumps
            let base = v3(x, y, gz - 0.05);
            let fork = v3(x, y, gz + 0.45);
            r.pole(base, fork, 0.07, 0x5e4630);
            let sway = (time * 0.9 + seed * 5.0).sin() * 0.015;
            for k in 0..3 {
                let a = seed * 6.0 + k as f32 * 2.1;
                let c = v3(x + a.cos() * 0.22 + sway, y + a.sin() * 0.22, gz + 0.78 + (k as f32 * 0.07));
                r.pole(fork, c, 0.035, 0x5e4630);
                let col = [0x3f7a34, 0x4a8a3a, 0x356c2e][k];
                blob(r, c, 0.36 - k as f32 * 0.03, 0.28, col, seed + k as f32);
            }
            blob(r, v3(x + sway, y, gz + 1.02), 0.3, 0.24, 0x4c9040, seed * 2.0);
        }
        PropKind::Pine => {
            r.pole(v3(x, y, gz - 0.05), v3(x, y, gz + 0.45), 0.05, 0x5a3f26);
            for k in 0..3 {
                let z = gz + 0.3 + k as f32 * 0.32;
                let rad = 0.55 - k as f32 * 0.13;
                let apex = v3(x, y, z + 0.6);
                const N: usize = 6;
                let ring: Vec<Vec3> = (0..N)
                    .map(|i| {
                        let a = i as f32 / N as f32 * std::f32::consts::TAU + seed * 2.0 + k as f32;
                        v3(x + a.cos() * rad, y + a.sin() * rad, z)
                    })
                    .collect();
                let col = if k == 1 { 0x2f5e3a } else { 0x285233 };
                for i in 0..N {
                    r.tri(apex, ring[i], ring[(i + 1) % N], col);
                }
            }
        }
        PropKind::Shrub => {
            // two or three low leafy humps; gorse flowers yellow on the northern heath
            let col = [0x4a6e34, 0x56783a, 0x5e6a3a][(seed * 3.0) as usize % 3];
            for k in 0..3 {
                let a = seed * 6.0 + k as f32 * 2.3;
                let c = v3(x + a.cos() * 0.14, y + a.sin() * 0.14, gz + 0.12);
                blob(r, c, 0.2 - k as f32 * 0.03, 0.16, shade(col, 0.92 + k as f32 * 0.06), seed + k as f32);
            }
            if near && seed > 0.6 {
                for k in 0..4 {
                    let a = seed * 9.0 + k as f32 * 1.6;
                    r.ball(v3(x + a.cos() * 0.16, y + a.sin() * 0.16, gz + 0.22), 0.03, 0xe0c040);
                }
            }
        }
        PropKind::Reeds => {
            // a clump of thin stalks, a few with brown seed heads, swaying in the wind
            let sway = (time * 1.6 + seed * 6.0).sin() * 0.04;
            for k in 0..7 {
                let a = seed * 7.0 + k as f32 * 0.9;
                let rr = 0.05 + 0.14 * hash01(k, (x * 10.0) as i32, 13);
                let foot = v3(x + a.cos() * rr, y + a.sin() * rr, gz - 0.04);
                let tall = 0.45 + 0.25 * hash01(k, (y * 10.0) as i32, 14);
                let tip = v3(foot.x + sway, foot.y, gz + tall);
                r.pole(foot, tip, 0.012, if k % 2 == 0 { 0x7a8a4a } else { 0x8a9a5a });
                if k % 3 == 0 {
                    r.pole(tip, v3(tip.x, tip.y, tip.z + 0.1), 0.022, 0x6a4a2a);
                }
            }
        }
        PropKind::Cactus => {
            let col = 0x5a8a4a;
            let hgt = 0.55 + seed * 0.35;
            r.pole(v3(x, y, gz - 0.05), v3(x, y, gz + hgt), 0.07, col);
            r.ball(v3(x, y, gz + hgt), 0.07, shade(col, 1.08));
            for k in 0..2 {
                let side = if k == 0 { 1.0 } else { -1.0 };
                let a = seed * 4.0;
                let d = v2(a.cos(), a.sin()) * side;
                let z0 = gz + hgt * (0.35 + 0.15 * k as f32);
                let elbow = v3(x + d.x * 0.16, y + d.y * 0.16, z0);
                let up = v3(elbow.x, elbow.y, z0 + 0.22);
                r.pole(v3(x, y, z0), elbow, 0.045, col);
                r.pole(elbow, up, 0.045, col);
                r.ball(up, 0.045, shade(col, 1.08));
            }
        }
        PropKind::Rock => {
            let rad = 0.25 + seed * 0.3;
            let hgt = rad * (0.6 + hash01((x * 3.0) as i32, (y * 3.0) as i32, 11) * 0.6);
            const N: usize = 6;
            let base: Vec<Vec3> = (0..N)
                .map(|i| {
                    let a = i as f32 / N as f32 * std::f32::consts::TAU + seed * 5.0;
                    let k = 0.8 + 0.4 * hash01(i as i32, (x * 10.0) as i32, 3);
                    v3(x + a.cos() * rad * k, y + a.sin() * rad * k, gz - 0.08)
                })
                .collect();
            let midr: Vec<Vec3> = (0..N)
                .map(|i| {
                    let a = (i as f32 + 0.5) / N as f32 * std::f32::consts::TAU + seed * 5.0;
                    v3(x + a.cos() * rad * 0.62, y + a.sin() * rad * 0.62, gz + hgt * 0.6)
                })
                .collect();
            let apex = v3(x + (seed - 0.5) * rad * 0.4, y, gz + hgt);
            let col = 0x8a8478;
            for i in 0..N {
                let j = (i + 1) % N;
                r.tri(base[i], base[j], midr[i], col);
                r.tri(base[j], midr[j], midr[i], shade(col, 1.05));
                r.tri(midr[i], midr[j], apex, shade(col, 1.12));
            }
        }
        PropKind::House { w, d, h, wall, roof, face } => house(r, p.pos, w, d, h, wall, roof, face, gz + 0.05),
        PropKind::Store { w, d, face, roof } => store(r, p.pos, w, d, face, roof, gz + 0.05),
        PropKind::Lighthouse => {
            const N: usize = 8;
            let segs = 5;
            for k in 0..segs {
                let z0 = gz + k as f32 * 0.5;
                let r0 = 0.45 - k as f32 * 0.05;
                let r1 = r0 - 0.05;
                let col = if k % 2 == 0 { 0xf0ede4 } else { 0xb8342c };
                for i in 0..N {
                    let a0 = i as f32 / N as f32 * std::f32::consts::TAU;
                    let a1 = (i + 1) as f32 / N as f32 * std::f32::consts::TAU;
                    r.quad(
                        v3(x + a0.cos() * r0, y + a0.sin() * r0, z0),
                        v3(x + a1.cos() * r0, y + a1.sin() * r0, z0),
                        v3(x + a1.cos() * r1, y + a1.sin() * r1, z0 + 0.5),
                        v3(x + a0.cos() * r1, y + a0.sin() * r1, z0 + 0.5),
                        col,
                    );
                }
            }
            let lz = gz + 2.75;
            let pulse = 0.5 + 0.5 * (time * 2.0).sin();
            r.ball(v3(x, y, lz), 0.2, 0xffe9a0);
            r.glow(v3(x, y, lz), 0.6, 0xfff0b0, 0.12 + 0.12 * pulse);
            let apex = v3(x, y, gz + 3.15);
            for i in 0..N {
                let a0 = i as f32 / N as f32 * std::f32::consts::TAU;
                let a1 = (i + 1) as f32 / N as f32 * std::f32::consts::TAU;
                r.tri(apex, v3(x + a0.cos() * 0.3, y + a0.sin() * 0.3, gz + 2.92), v3(x + a1.cos() * 0.3, y + a1.sin() * 0.3, gz + 2.92), 0x3a3a3a);
            }
        }
        PropKind::Buoy { red } => {
            let bob = (time * 2.4 + seed * 9.0).sin() * 0.04;
            let col = if red { 0xc0392b } else { 0x2e8b57 };
            r.disc(v3(x, y, 0.01), 0.16, 0.16, v2(1.0, 0.0), 0xe8f0f0, 110);
            r.pole(v3(x, y, bob - 0.1), v3(x, y, bob + 0.12), 0.11, col);
            r.pole(v3(x, y, bob + 0.12), v3(x, y, bob + 0.42), 0.03, shade(col, 0.8));
            let blink = 0.7 + 0.3 * (time * 3.0 + seed).sin().abs();
            r.ball(v3(x, y, bob + 0.45), 0.045, if red { 0xff7a6a } else { 0x7aff9a });
            r.glow(v3(x, y, bob + 0.45), 0.12, if red { 0xff7a6a } else { 0x7aff9a }, 0.25 * blink);
        }
        PropKind::Pier { len, dir } => {
            let dv = dir.vec();
            let side = dv.perp() * 0.26;
            let a = p.pos;
            let b = p.pos + dv * len;
            let (zl, zh) = (0.08, 0.14);
            let c = [a - side, b - side, b + side, a + side];
            r.block(
                [
                    Vec3::from2(c[0], zl),
                    Vec3::from2(c[1], zl),
                    Vec3::from2(c[2], zl),
                    Vec3::from2(c[3], zl),
                    Vec3::from2(c[0], zh),
                    Vec3::from2(c[1], zh),
                    Vec3::from2(c[2], zh),
                    Vec3::from2(c[3], zh),
                ],
                0x7a5a36,
                0x9a7448,
            );
            for k in 0..=(len as i32) {
                for sd in [-1.0f32, 1.0] {
                    let pp = a + dv * k as f32 + side * (sd * 1.1);
                    r.pole(Vec3::from2(pp, -0.4), Vec3::from2(pp, zh + 0.08), 0.025, 0x3a2818);
                }
            }
            let steps = (len * 12.0) as i32;
            for k in 1..steps {
                let m = a + dv * (len * k as f32 / steps as f32);
                r.line(Vec3::from2(m - side, zh + 0.002), Vec3::from2(m + side, zh + 0.002), 0x7a5a36);
            }
        }
    }
}

/// A farm plot: a bed edged with branches and stones, and the crop at its stage of growth.
pub fn draw_plot(r: &mut R3, at: Vec2, gz: f32, growth: Option<f32>, compost: u8) {
    let hw = 0.2;
    let z = gz + 0.012;
    let soil = if compost > 0 { 0x4a3220 } else { 0x6a4a30 };
    r.quad(v3(at.x - hw, at.y - hw, z), v3(at.x + hw, at.y - hw, z), v3(at.x + hw, at.y + hw, z), v3(at.x - hw, at.y + hw, z), soil);
    // furrows
    for k in 0..4 {
        let y = at.y - hw + 0.05 + k as f32 * 0.1;
        r.line(v3(at.x - hw + 0.02, y, z + 0.002), v3(at.x + hw - 0.02, y, z + 0.002), shade(soil, 0.7));
    }
    // edging: branches along the sides, stones at the corners
    for (a, b) in [((-hw, -hw), (hw, -hw)), ((hw, -hw), (hw, hw)), ((hw, hw), (-hw, hw)), ((-hw, hw), (-hw, -hw))] {
        r.pole(v3(at.x + a.0, at.y + a.1, z + 0.01), v3(at.x + b.0, at.y + b.1, z + 0.01), 0.01, 0x7a5434);
    }
    for (dx, dy) in [(-hw, -hw), (hw, -hw), (hw, hw), (-hw, hw)] {
        blob(r, v3(at.x + dx, at.y + dy, z + 0.01), 0.022, 0.016, 0x9a968c, dx + dy);
    }
    let Some(g) = growth else { return };
    for k in 0..9 {
        let p = v2(at.x - 0.12 + (k % 3) as f32 * 0.12, at.y - 0.12 + (k / 3) as f32 * 0.12);
        if g < 0.25 {
            // sprouts
            let h = 0.01 + g * 0.1;
            r.tri(v3(p.x - 0.01, p.y, z), v3(p.x + 0.01, p.y, z), v3(p.x, p.y, z + h), 0x7ac04a);
        } else {
            let s = (g * 0.06).min(0.05);
            blob(r, v3(p.x, p.y, z + s * 0.6), s, s * 0.7, 0x4f9a3a, k as f32);
            if g >= 1.0 {
                // ripe: gourds and roots showing
                r.ball(v3(p.x + 0.02, p.y + 0.015, z + 0.02), 0.022, 0xe08a2a);
            }
        }
    }
}

/// A felled tree's stump, with a few chips about it.
pub fn draw_stump(r: &mut R3, at: Vec2, gz: f32) {
    r.pole(Vec3::from2(at, gz - 0.05), Vec3::from2(at, gz + 0.07), 0.07, 0x5e4630);
    r.disc(Vec3::from2(at, gz + 0.072), 0.06, 0.06, v2(1.0, 0.0), 0xd8b880, 256);
}

/// A branch or a stone lying in the grass.
/// The streaks of ore in a rock that's a vein (`mining::ORES`): glints of colour standing
/// proud of its faces, sized to the rock `draw_prop` drew.
pub fn draw_vein(r: &mut R3, p: &Prop, gz: f32, col: u32) {
    let (x, y) = (p.pos.x, p.pos.y);
    let seed = hash01((x * 10.0) as i32, (y * 10.0) as i32, 5);
    let rad = 0.25 + seed * 0.3;
    let hgt = rad * (0.6 + hash01((x * 3.0) as i32, (y * 3.0) as i32, 11) * 0.6);
    for k in 0..5 {
        let a = k as f32 * 1.3 + seed * 5.0;
        let d = rad * (0.45 + 0.1 * (k % 2) as f32);
        let z = gz + hgt * (0.25 + 0.12 * k as f32);
        r.ball(v3(x + a.cos() * d, y + a.sin() * d, z), 0.035 + 0.01 * (k % 3) as f32, if k % 2 == 0 { col } else { shade(col, 1.2) });
    }
}

/// The fruit still hanging on a fruit tree: red apples round an oak's crown, coconuts under a
/// palm's fronds (matching `draw_prop`'s shapes).
pub fn draw_fruit(r: &mut R3, p: &Prop, gz: f32, fruit: crate::forage::Thing, left: u8) {
    let (x, y) = (p.pos.x, p.pos.y);
    let seed = hash01((x * 10.0) as i32, (y * 10.0) as i32, 5);
    if fruit == crate::forage::Thing::Apple {
        for k in 0..left as usize {
            let a = seed * 6.0 + k as f32 * 1.7 + 0.4;
            let c = k % 3;
            let ca = seed * 6.0 + c as f32 * 2.1;
            let centre = v2(x + ca.cos() * 0.22, y + ca.sin() * 0.22);
            let at = centre + v2(a.cos(), a.sin()) * 0.3;
            r.ball(Vec3::from2(at, gz + 0.66 + c as f32 * 0.07 + (k % 2) as f32 * 0.08), 0.045, 0xd0302a);
        }
    } else {
        let lean = v2(seed - 0.5, hash01((x * 10.0) as i32, (y * 7.0) as i32, 9) - 0.5) * 0.5;
        let topw = p.pos + lean;
        for k in 0..left as usize {
            let a = k as f32 * 1.6 + seed;
            r.ball(Vec3::from2(topw + v2(a.cos(), a.sin()) * 0.08, gz + 1.04), 0.05, 0x6a4a2a);
        }
    }
}

pub fn draw_forage(r: &mut R3, f: &crate::forage::Forage, gz: f32) {
    use crate::forage::Thing;
    let d = angle_vec(f.angle);
    match f.thing {
        Thing::Branch => {
            let half = d * (0.12 * f.size);
            let a = Vec3::from2(f.pos - half, gz + 0.01);
            let b = Vec3::from2(f.pos + half, gz + 0.012);
            r.pole(a, b, 0.008, 0x7a5434);
            // a twig off one side
            let m = Vec3::from2(f.pos + half * 0.3, gz + 0.011);
            let tw = Vec3::from2(f.pos + half * 0.65 + d.perp() * 0.05, gz + 0.012);
            r.pole(m, tw, 0.005, 0x6a4a2e);
            r.ball(tw, 0.012, 0x4c8a3c);
        }
        Thing::Stone => {
            blob(r, Vec3::from2(f.pos, gz + 0.008), 0.035 * f.size, 0.025 * f.size, 0x9a968c, f.angle);
        }
        Thing::Berries | Thing::Limes => {
            // a round bush; red berries (or green-gold limes on a darker, glossier bush) on it
            // unless picked clean
            let lime = f.thing == Thing::Limes;
            let (leaf, leaf2, fruit, fr) = if lime { (0x2e6a30, 0x387a36, 0xb8e04a, 0.02) } else { (0x3e7a34, 0x4a8a3c, 0xc0304a, 0.014) };
            let c = Vec3::from2(f.pos, gz + 0.07 * f.size);
            blob(r, c, 0.1 * f.size, 0.08 * f.size, leaf, f.angle);
            blob(r, c + v3(0.06, 0.03, -0.02), 0.07 * f.size, 0.06 * f.size, leaf2, f.angle + 1.0);
            if f.gone_until.is_none() {
                for k in 0..6 {
                    let a = f.angle + k as f32 * 1.05;
                    let o = v2(a.cos(), a.sin()) * 0.085 * f.size;
                    r.ball(Vec3::from2(f.pos + o, gz + (0.06 + 0.03 * (k % 2) as f32) * f.size), fr, fruit);
                }
            }
        }
        Thing::Grass => {
            // a clump of tall, pale seed-headed grass, a head taller than the turf round it
            for k in 0..7 {
                let a = f.angle + k as f32 * 0.9;
                let o = v2(a.cos(), a.sin()) * (0.012 + 0.008 * (k % 3) as f32);
                let base = Vec3::from2(f.pos + o, gz);
                let tip = Vec3::from2(f.pos + o * 2.6, gz + (0.1 + 0.025 * (k % 3) as f32) * f.size);
                let side = v3(-o.y, o.x, 0.0) * 0.45;
                r.tri(base - side, base + side, tip, [0x9ac25a, 0xb0c86a, 0x86ad4c][k % 3]);
            }
            r.ball(Vec3::from2(f.pos + v2(f.angle.cos(), f.angle.sin()) * 0.03, gz + 0.12 * f.size), 0.01, 0xd8d098);
        }
        _ => {}
    }
}

/// A wreck: a broken keel and ribs standing out of the water, a snapped mast, foam.
pub fn draw_wreck(r: &mut R3, w: &Wreck, time: f32) {
    let seed = hash01((w.pos.x * 10.0) as i32, (w.pos.y * 10.0) as i32, 77);
    let fwd = angle_vec(seed * std::f32::consts::TAU);
    let side = fwd.perp();
    let at = |u: f32, v: f32, z: f32| Vec3::from2(w.pos + fwd * u + side * v, z);
    r.disc(at(0.0, 0.0, 0.01), 1.0, 0.55, fwd, 0x0a1a28, 90);
    let wood = 0x4a3420;
    r.pole(at(-0.9, 0.0, -0.06), at(0.8, 0.0, 0.05), 0.04, wood);
    for k in 0..7 {
        let u = -0.75 + k as f32 * 0.24;
        let broken = hash01(k, (seed * 1000.0) as i32, 3);
        for sd in [-1.0f32, 1.0] {
            let h = if broken > 0.6 && sd > 0.0 { 0.12 } else { 0.32 + broken * 0.15 };
            let b = at(u, 0.0, -0.04);
            let m = at(u, sd * 0.36, 0.02);
            let t = at(u + 0.03, sd * (0.36 + h * 0.1), h);
            r.pole(b, m, 0.025, wood);
            r.pole(m, t, 0.022, shade(wood, 1.1));
        }
    }
    r.pole(at(0.1, 0.1, -0.02), at(0.55, -0.35, 1.05), 0.04, shade(wood, 0.9));
    r.pole(at(-0.4, -0.2, 0.0), at(-0.55, 0.25, 0.6), 0.03, shade(wood, 0.9));
    r.line(at(0.55, -0.35, 1.05), at(0.95, -0.6, 0.05), 0x2a2018);
    for k in 0..3 {
        let t = (time * 0.8 + k as f32 * 0.33).fract();
        r.ball(at(k as f32 * 0.3 - 0.3, 0.1, t * 0.4), 0.02 + 0.01 * (1.0 - t), 0xdff4ff);
    }
}

pub fn draw_crate(r: &mut R3, c: &Crate, time: f32) {
    let bob = (time * 2.0 + c.seed as f32 * 0.001).sin() * 0.04;
    let s = 0.17;
    r.disc(Vec3::from2(c.pos, 0.01), 0.3, 0.3, v2(1.0, 0.0), 0xe0f0f0, 90);
    r.aabb(v3(c.pos.x - s, c.pos.y - s, bob - 0.08), v3(c.pos.x + s, c.pos.y + s, bob + 0.2), 0x9a6a3a, 0xc49058);
    r.line(v3(c.pos.x - s, c.pos.y - s, bob + 0.202), v3(c.pos.x + s, c.pos.y + s, bob + 0.202), 0x6a4424);
    r.line(v3(c.pos.x + s, c.pos.y - s, bob + 0.202), v3(c.pos.x - s, c.pos.y + s, bob + 0.202), 0x6a4424);
}

pub fn draw_cove(r: &mut R3, at: Vec2, gz: f32, color: Color, fort: bool, wind: Vec2, time: f32) {
    if fort {
        let c = at + v2(0.6, 0.6);
        let (wall, top) = (0x8a8478, 0xa29c8e);
        r.aabb(v3(c.x - 0.7, c.y - 0.7, gz - 0.2), v3(c.x + 0.7, c.y + 0.7, gz + 0.55), wall, top);
        for k in 0..4 {
            let px = c.x - 0.6 + k as f32 * 0.4;
            for py in [c.y - 0.62, c.y + 0.62] {
                r.aabb(v3(px - 0.08, py - 0.08, gz + 0.55), v3(px + 0.08, py + 0.08, gz + 0.72), wall, top);
            }
        }
        r.pole(Vec3::from2(c + v2(0.5, 0.5), gz + 0.6), Vec3::from2(c + v2(1.0, 0.9), gz + 0.66), 0.06, 0x222222);
    }
    r.pole(Vec3::from2(at, gz - 0.05), Vec3::from2(at, gz + 1.95), 0.03, 0x4a3420);
    draw_flag(r, Vec3::from2(at, gz + 1.9), (color, 0xffffff), wind, time);
}

/// Your cove while it's contested after you died (`respawn.rs`): the colours struck to
/// half-mast in white, and a signal fire burning on the pole for anyone at sea to see.
pub fn draw_contested_cove(r: &mut R3, at: Vec2, gz: f32, wind: Vec2, time: f32) {
    r.pole(Vec3::from2(at, gz - 0.05), Vec3::from2(at, gz + 2.3), 0.035, 0x4a3420);
    draw_flag(r, Vec3::from2(at, gz + 1.25), (crate::respawn::CONTESTED_COLOR, 0xc8c0b0), wind, time);
    // the brazier at the masthead
    let top = Vec3::from2(at, gz + 2.35);
    let flick = 0.75 + 0.25 * (time * 9.0).sin() * (time * 5.3).cos();
    r.ball(top, 0.12, 0xffb040);
    r.glow(top, 0.9, 0xff6a30, 0.45 * flick);
    r.glow(top, 2.2, 0xff4020, 0.18 * flick);
}

/// A crop field on your cove: a tilled strip with rows of the crop, tall and in its colour
/// when ripe, gone brown when it's rotting in the field.
pub fn draw_field(r: &mut R3, at: Vec2, gz: f32, growth: Option<f32>, crop: Color, rotting: bool) {
    let (hw, hd) = (0.6, 0.4);
    let z = gz + 0.012;
    let soil = 0x5a3e26;
    r.quad(v3(at.x - hw, at.y - hd, z), v3(at.x + hw, at.y - hd, z), v3(at.x + hw, at.y + hd, z), v3(at.x - hw, at.y + hd, z), soil);
    // a split-rail fence round it
    let corners = [(-hw, -hd), (hw, -hd), (hw, hd), (-hw, hd)];
    for k in 0..4 {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        r.pole(v3(at.x + a.0, at.y + a.1, z + 0.05), v3(at.x + b.0, at.y + b.1, z + 0.05), 0.008, 0x8a6a44);
        r.pole(v3(at.x + a.0, at.y + a.1, z), v3(at.x + a.0, at.y + a.1, z + 0.08), 0.01, 0x6a4a2e);
    }
    let rows = 6;
    for k in 0..rows {
        let y = at.y - hd + 0.07 + k as f32 * (2.0 * hd - 0.14) / (rows - 1) as f32;
        r.line(v3(at.x - hw + 0.04, y, z + 0.002), v3(at.x + hw - 0.04, y, z + 0.002), shade(soil, 0.7));
        let Some(g) = growth else { continue };
        let leaf = if rotting {
            0x7a6a3a
        } else if g >= 1.0 {
            crop
        } else {
            mix(0x6ab040, 0x4f9a3a, g)
        };
        for j in 0..9 {
            let x = at.x - hw + 0.08 + j as f32 * (2.0 * hw - 0.16) / 8.0;
            let h = 0.015 + g.min(1.0) * 0.09;
            r.tri(v3(x - 0.02, y, z), v3(x + 0.02, y, z), v3(x, y, z + h), leaf);
        }
    }
}

/// A crafting station (`crafting::Station`) standing on the ground.
pub fn draw_station(r: &mut R3, st: crate::crafting::Station, at: Vec2, gz: f32, time: f32) {
    use crate::crafting::Station;
    let z = gz;
    let box_ = |r: &mut R3, c: Vec2, hw: f32, hd: f32, z0: f32, z1: f32, side: Color| {
        r.aabb(v3(c.x - hw, c.y - hd, z0), v3(c.x + hw, c.y + hd, z1), side, shade(side, 1.15));
    };
    match st {
        Station::Hand => {}
        Station::Smith => {
            // a timber bench with tools on it, and a stone anvil on a stump beside it
            box_(r, at + v2(-0.06, 0.0), 0.12, 0.05, z + 0.07, z + 0.085, 0x8a6238);
            for (dx, dy) in [(-0.16, -0.04), (0.04, -0.04), (-0.16, 0.04), (0.04, 0.04)] {
                r.pole(v3(at.x + dx, at.y + dy, z), v3(at.x + dx, at.y + dy, z + 0.07), 0.008, 0x6a4a2a);
            }
            r.pole(v3(at.x - 0.12, at.y, z + 0.09), v3(at.x - 0.02, at.y + 0.02, z + 0.09), 0.006, 0x8a8f98);
            r.pole(Vec3::from2(at + v2(0.13, 0.0), z), Vec3::from2(at + v2(0.13, 0.0), z + 0.06), 0.035, 0x5e4630);
            box_(r, at + v2(0.13, 0.0), 0.045, 0.022, z + 0.06, z + 0.09, 0x4a4e56);
            r.tri(v3(at.x + 0.175, at.y - 0.02, z + 0.09), v3(at.x + 0.175, at.y + 0.02, z + 0.09), v3(at.x + 0.22, at.y, z + 0.085), 0x4a4e56);
        }
        Station::Tannery => {
            // a frame with a hide stretched on it, and a pit beside it
            let (a, b) = (at + v2(-0.12, 0.0), at + v2(0.06, 0.0));
            for p in [a, b] {
                r.pole(Vec3::from2(p, z), Vec3::from2(p, z + 0.17), 0.008, 0x7a5434);
            }
            r.pole(Vec3::from2(a, z + 0.17), Vec3::from2(b, z + 0.17), 0.007, 0x7a5434);
            r.pole(Vec3::from2(a, z + 0.03), Vec3::from2(b, z + 0.03), 0.007, 0x7a5434);
            r.quad(
                Vec3::from2(a + v2(0.015, 0.0), z + 0.04),
                Vec3::from2(b - v2(0.015, 0.0), z + 0.04),
                Vec3::from2(b - v2(0.025, 0.0), z + 0.16),
                Vec3::from2(a + v2(0.025, 0.0), z + 0.16),
                0xa07a52,
            );
            r.disc(Vec3::from2(at + v2(0.15, 0.06), z + 0.005), 0.06, 0.05, v2(1.0, 0.0), 0x5a4a2a, 256);
            r.disc(Vec3::from2(at + v2(0.15, 0.06), z + 0.007), 0.045, 0.035, v2(1.0, 0.0), 0x6a5a30, 256);
        }
        Station::Forge => {
            // a stone furnace with a chimney, glowing at its mouth, and a bellows
            box_(r, at, 0.1, 0.08, z, z + 0.11, 0x8a847a);
            box_(r, at + v2(0.04, 0.03), 0.03, 0.03, z + 0.11, z + 0.22, 0x7a746a);
            let flick = 0.7 + 0.3 * (time * 9.0).sin().abs();
            r.glow(v3(at.x, at.y - 0.085, z + 0.05), 0.04, 0xff8a2a, flick);
            r.ball(v3(at.x, at.y - 0.082, z + 0.045), 0.018, 0xffb050);
            r.tri(v3(at.x - 0.16, at.y - 0.03, z + 0.03), v3(at.x - 0.16, at.y + 0.03, z + 0.03), v3(at.x - 0.1, at.y, z + 0.06), 0x7a5434);
        }
    }
}
