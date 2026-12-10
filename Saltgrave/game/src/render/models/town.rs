//! Crown Cove's town and shipyard (laid out in `cove.rs`): market stalls, the well, lamps,
//! carts, the signs and the fingerpost, the yard warehouse, the sheerlegs, the saw pit and the
//! stock bays, whose stacks follow what the Cove's stores really hold.
use super::*;
use crate::cove::{Piece, PieceKind, Place, Stock, FINGER_ARMS};
use sg_engine::math::smoothstep;

const TIMBER: Color = 0x8a6a48;
const DARK_WOOD: Color = 0x4a3422;
const BEAM: Color = 0x3a2a1c;
const ROPE: Color = 0xc8b07a;
const IRON: Color = 0x3c3e42;
const TARRED: Color = 0x1e1a18;
const STONE: Color = 0x9a958a;

fn barrel(r: &mut R3, at: Vec3, rad: f32, h: f32, col: Color) {
    r.pole(at, at + v3(0.0, 0.0, h), rad, col);
    // hoops
    if r.ppu(at) * rad > 3.0 {
        for k in [0.18f32, 0.82] {
            let z = at.z + h * k;
            r.pole(v3(at.x, at.y, z - 0.004), v3(at.x, at.y, z + 0.004), rad * 1.06, 0x2a2420);
        }
    }
    r.disc(at + v3(0.0, 0.0, h + 0.001), rad * 0.95, rad * 0.95, v2(1.0, 0.0), shade(col, 1.25), 256);
}

fn crate_box(r: &mut R3, f: &Frame, u: f32, v: f32, z: f32, s: f32, col: Color) {
    let c = [f.p(u - s, v - s, z), f.p(u + s, v - s, z), f.p(u + s, v + s, z), f.p(u - s, v + s, z)];
    let up = v3(0.0, 0.0, s * 2.0);
    r.block([c[0], c[1], c[2], c[3], c[0] + up, c[1] + up, c[2] + up, c[3] + up], col, shade(col, 1.15));
}

/// A box in a frame: u0..u1 forward, v0..v1 to starboard, z0..z1 up.
#[allow(clippy::too_many_arguments)]
fn slab(r: &mut R3, f: &Frame, (u0, u1): (f32, f32), (v0, v1): (f32, f32), (z0, z1): (f32, f32), side: Color, top: Color) {
    let c = [f.p(u0, v0, z0), f.p(u1, v0, z0), f.p(u1, v1, z0), f.p(u0, v1, z0), f.p(u0, v0, z1), f.p(u1, v0, z1), f.p(u1, v1, z1), f.p(u0, v1, z1)];
    r.block(c, side, top);
}

/// How tall a sign's post stands, and its board.
const SIGN_TOP: f32 = 0.27;
const SIGN_BOARD: f32 = 0.075;
/// A fingerpost's arms: how long, and how far apart up the post.
const ARM_LEN: f32 = 0.17;
const ARM_STEP: f32 = 0.045;

/// Where a sign's name goes (above its board, or at the tip of each fingerpost arm), for the
/// labels drawn over the 3D view: (world point, place, and for an arm the post it's on).
pub fn sign_spots(pc: &Piece, gz: f32) -> Vec<(Vec3, Place, Option<Vec3>)> {
    match pc.kind {
        PieceKind::Sign(place) => vec![(Vec3::from2(pc.pos, gz + SIGN_TOP + 0.05), place, None)],
        PieceKind::Fingerpost(arms) => FINGER_ARMS
            .iter()
            .zip(arms)
            .enumerate()
            .map(|(k, (&place, a))| {
                let z = gz + SIGN_TOP + 0.04 - k as f32 * ARM_STEP;
                (Vec3::from2(pc.pos + sg_engine::math::angle_vec(a) * ARM_LEN, z), place, Some(Vec3::from2(pc.pos, z)))
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// One piece of a hub town. `fill` is how full the Cove's stores are for it (a stock bay's
/// goods, or the stores overall for the warehouse); `hull` is what stands on a privateer slip.
#[allow(clippy::too_many_arguments)]
pub fn draw_piece(r: &mut R3, pc: &Piece, gz: f32, fill: f32, hull: Option<(HullKind, f32)>, night: f32, time: f32) {
    let at = pc.pos;
    // a level frame at sea level: heights below are absolute
    let f = Frame::flat(Vec3::from2(at, 0.0), pc.angle);
    let near = lod(r, v3(at.x, at.y, gz)) == 2;
    let seed = hash01((at.x * 10.0) as i32, (at.y * 10.0) as i32, 0x41);
    match pc.kind {
        PieceKind::Warehouse { w, d } => {
            // the long side runs along the shore: the frame's v axis
            let (hu, hv) = (d * 0.5, w * 0.5);
            let z0 = gz + 0.02;
            let hgt = 0.62;
            let base = [f.p(-hu, -hv, z0 - 0.2), f.p(hu, -hv, z0 - 0.2), f.p(hu, hv, z0 - 0.2), f.p(-hu, hv, z0 - 0.2)];
            let up = v3(0.0, 0.0, hgt + 0.2);
            r.block([base[0], base[1], base[2], base[3], base[0] + up, base[1] + up, base[2] + up, base[3] + up], TIMBER, TIMBER);
            // weatherboarding lines
            if near {
                for k in 1..6 {
                    let z = z0 + hgt * k as f32 / 6.0;
                    r.line(f.p(hu + 0.003, -hv, z), f.p(hu + 0.003, hv, z), shade(TIMBER, 0.75));
                }
            }
            // a pitched slate roof along its length
            let rz = z0 + hgt;
            let rh = d * 0.42;
            let o = 0.06;
            let roof = 0x4a4e56;
            r.quad(f.p(-hu - o, -hv - o, rz), f.p(-hu - o, hv + o, rz), f.p(0.0, hv + o, rz + rh), f.p(0.0, -hv - o, rz + rh), roof);
            r.quad(f.p(0.0, -hv - o, rz + rh), f.p(0.0, hv + o, rz + rh), f.p(hu + o, hv + o, rz), f.p(hu + o, -hv - o, rz), shade(roof, 1.08));
            for v in [-hv, hv] {
                r.tri(f.p(-hu, v, rz), f.p(hu, v, rz), f.p(0.0, v, rz + rh), shade(TIMBER, 0.9));
            }
            // the loading doors (seaward face, u+), the loft door over them and its hoist
            let fu = hu + 0.006;
            r.quad(f.p(fu, -0.16, z0), f.p(fu, 0.16, z0), f.p(fu, 0.16, z0 + 0.3), f.p(fu, -0.16, z0 + 0.3), 0x2a1e14);
            r.quad(f.p(fu, -0.17, z0 + 0.3), f.p(fu, 0.17, z0 + 0.3), f.p(fu, 0.17, z0 + 0.32), f.p(fu, -0.17, z0 + 0.32), BEAM);
            r.quad(f.p(fu, -0.08, z0 + 0.4), f.p(fu, 0.08, z0 + 0.4), f.p(fu, 0.08, z0 + 0.57), f.p(fu, -0.08, z0 + 0.57), 0x2a1e14);
            r.pole(f.p(hu - 0.05, 0.0, rz + rh * 0.6), f.p(hu + 0.2, 0.0, rz + rh * 0.6), 0.014, BEAM);
            let sway = (time * 0.9).sin() * 0.01;
            r.line(f.p(hu + 0.18, 0.0, rz + rh * 0.6), f.p(hu + 0.18 + sway, 0.0, z0 + 0.35), ROPE);
            r.ball(f.p(hu + 0.18 + sway, 0.0, z0 + 0.35), 0.012, DARK_WOOD);
            // a painted Crown board over the doors
            r.quad(f.p(fu, -0.25, z0 + 0.34), f.p(fu, 0.25, z0 + 0.34), f.p(fu, 0.25, z0 + 0.39), f.p(fu, -0.25, z0 + 0.39), 0xe8dcc0);
            // goods waiting at the door: as many as the stores hold
            let n = (fill * 8.0).round() as i32;
            for k in 0..n {
                let v = -hv * 0.8 + (k % 4) as f32 * 0.11 + if k % 4 >= 2 { 0.36 } else { 0.0 };
                let u = hu + 0.1 + (k / 4) as f32 * 0.09;
                if k % 3 == 0 {
                    barrel(r, f.p(u, v.clamp(-hv, hv), gz), 0.035, 0.08, 0x7a5434);
                } else {
                    crate_box(r, &f, u, v.clamp(-hv, hv), gz, 0.035, if k % 2 == 0 { 0x9a6a3a } else { 0xb4844e });
                }
            }
        }
        PieceKind::Stall { awning } => {
            // a counter, four posts and a striped awning sloping toward the customers (u+)
            let (hu, hv) = (0.12, 0.2);
            let z = gz + 0.08;
            let c = [f.p(-hu, -hv, gz), f.p(hu, -hv, gz), f.p(hu, hv, gz), f.p(-hu, hv, gz)];
            let top = v3(0.0, 0.0, 0.08);
            r.block([c[0], c[1], c[2], c[3], c[0] + top, c[1] + top, c[2] + top, c[3] + top], 0x7a5434, 0x9a7048);
            for (u, v) in [(-hu, -hv), (hu, -hv), (hu, hv), (-hu, hv)] {
                let tall = if u < 0.0 { 0.24 } else { 0.19 };
                r.pole(f.p(u, v, gz), f.p(u, v, gz + tall), 0.008, DARK_WOOD);
            }
            for k in 0..4 {
                let v0 = -hv - 0.02 + k as f32 * (hv * 2.0 + 0.04) / 4.0;
                let v1 = v0 + (hv * 2.0 + 0.04) / 4.0;
                let col = if k % 2 == 0 { awning } else { 0xf0e8d8 };
                r.quad(f.p(-hu - 0.03, v0, gz + 0.245), f.p(-hu - 0.03, v1, gz + 0.245), f.p(hu + 0.07, v1, gz + 0.18), f.p(hu + 0.07, v0, gz + 0.18), col);
            }
            // wares on the counter
            if near {
                let wares = [0xd84a3a, 0xe8c040, 0x6aa04a, 0xc8a070, 0x9ab0c0, 0x8a4a8a];
                for k in 0..6 {
                    let v = -hv * 0.8 + k as f32 * hv * 0.32;
                    let u = if k % 2 == 0 { 0.04 } else { -0.03 };
                    r.ball(f.p(u, v, z + 0.012), 0.016, wares[(k + (seed * 6.0) as usize) % 6]);
                }
                // and a basket at the side
                barrel(r, f.p(hu + 0.06, hv + 0.05, gz), 0.03, 0.04, 0xb08850);
            }
        }
        PieceKind::Well => {
            const N: usize = 8;
            let ring: Vec<(f32, f32)> = (0..N).map(|i| (i as f32 / N as f32 * std::f32::consts::TAU).sin_cos()).collect();
            for i in 0..N {
                let j = (i + 1) % N;
                let (a, b) = (ring[i], ring[j]);
                let o = |s: (f32, f32), rr: f32, z: f32| v3(at.x + s.0 * rr, at.y + s.1 * rr, z);
                r.quad(o(a, 0.11, gz - 0.02), o(b, 0.11, gz - 0.02), o(b, 0.11, gz + 0.07), o(a, 0.11, gz + 0.07), STONE);
                r.quad(o(a, 0.11, gz + 0.07), o(b, 0.11, gz + 0.07), o(b, 0.08, gz + 0.07), o(a, 0.08, gz + 0.07), shade(STONE, 1.12));
            }
            r.disc(v3(at.x, at.y, gz + 0.04), 0.08, 0.08, v2(1.0, 0.0), 0x1a2a34, 256);
            for v in [-0.1f32, 0.1] {
                r.pole(f.p(0.0, v, gz + 0.07), f.p(0.0, v, gz + 0.26), 0.01, DARK_WOOD);
            }
            r.pole(f.p(0.0, -0.11, gz + 0.22), f.p(0.0, 0.11, gz + 0.22), 0.012, DARK_WOOD);
            r.quad(f.p(-0.1, -0.13, gz + 0.26), f.p(-0.1, 0.13, gz + 0.26), f.p(0.0, 0.13, gz + 0.32), f.p(0.0, -0.13, gz + 0.32), 0x6a3a2a);
            r.quad(f.p(0.0, -0.13, gz + 0.32), f.p(0.0, 0.13, gz + 0.32), f.p(0.1, 0.13, gz + 0.26), f.p(0.1, -0.13, gz + 0.26), 0x6a3a2a);
            r.line(f.p(0.0, 0.0, gz + 0.22), f.p(0.0, 0.0, gz + 0.12), ROPE);
            barrel(r, f.p(0.0, 0.0, gz + 0.1), 0.018, 0.025, 0x7a5434);
        }
        PieceKind::Lamp => {
            r.pole(v3(at.x, at.y, gz - 0.02), v3(at.x, at.y, gz + 0.27), 0.009, 0x2a2826);
            let l = v3(at.x, at.y, gz + 0.29);
            r.aabb(l - v3(0.018, 0.018, 0.022), l + v3(0.018, 0.018, 0.02), 0x2a2826, 0x2a2826);
            let lit = night > 0.2;
            r.ball(l, 0.014, if lit { 0xfff0b0 } else { 0x8a8470 });
            if lit {
                r.glow(l, 0.1, 0xffc860, 0.35 * smoothstep(0.2, 0.6, night));
            }
        }
        PieceKind::Cart => {
            let z = gz + 0.06;
            let (hu, hv) = (0.11, 0.07);
            let c = [f.p(-hu, -hv, z), f.p(hu, -hv, z), f.p(hu, hv, z), f.p(-hu, hv, z)];
            let up = v3(0.0, 0.0, 0.035);
            r.block([c[0], c[1], c[2], c[3], c[0] + up, c[1] + up, c[2] + up, c[3] + up], 0x7a5434, 0x8a6440);
            for v in [-hv - 0.012, hv + 0.012] {
                // a spoked wheel as an octagon
                let pts: Vec<Vec3> = (0..8)
                    .map(|i| {
                        let a = i as f32 / 8.0 * std::f32::consts::TAU;
                        f.p(a.cos() * 0.05, v, gz + 0.05 + a.sin() * 0.05)
                    })
                    .collect();
                r.poly(&pts, DARK_WOOD);
            }
            for v in [-hv * 0.7, hv * 0.7] {
                r.pole(f.p(hu, v, z + 0.01), f.p(hu + 0.13, v, gz + 0.02), 0.006, DARK_WOOD);
            }
            if seed > 0.3 {
                crate_box(r, &f, -0.04, 0.0, z + 0.035, 0.03, 0xa27040);
                barrel(r, f.p(0.05, 0.02, z + 0.035), 0.025, 0.05, 0x7a5434);
            }
        }
        PieceKind::Goods => {
            let n = 2 + (seed * 3.0) as i32;
            for k in 0..n {
                let a = k as f32 * 2.2 + seed * 5.0;
                let o = v2(a.cos(), a.sin()) * 0.07;
                if k % 2 == 0 {
                    barrel(r, Vec3::from2(at + o, gz - 0.01), 0.035, 0.085, 0x7a5434);
                } else {
                    crate_box(r, &f, o.x, o.y, gz, 0.035, 0xa27040);
                }
            }
            if seed > 0.5 {
                crate_box(r, &f, 0.0, 0.0, gz + 0.085, 0.03, 0xb4844e);
            }
        }
        PieceKind::Sign(place) => {
            // a post, and a board across it painted in the place's color with a dark frame
            r.pole(v3(at.x, at.y, gz - 0.02), v3(at.x, at.y, gz + SIGN_TOP + 0.01), 0.008, DARK_WOOD);
            let (z0, z1) = (gz + SIGN_TOP - SIGN_BOARD, gz + SIGN_TOP);
            slab(r, &f, (-0.006, 0.006), (-0.085, 0.085), (z0 - 0.006, z1 + 0.006), BEAM, BEAM);
            slab(r, &f, (-0.009, 0.009), (-0.075, 0.075), (z0, z1), place.color(), shade(place.color(), 1.15));
        }
        PieceKind::Fingerpost(arms) => {
            r.pole(v3(at.x, at.y, gz - 0.02), v3(at.x, at.y, gz + SIGN_TOP + 0.06), 0.009, DARK_WOOD);
            r.ball(v3(at.x, at.y, gz + SIGN_TOP + 0.065), 0.012, BEAM);
            for (k, (&place, a)) in FINGER_ARMS.iter().zip(arms).enumerate() {
                let af = Frame::flat(Vec3::from2(at, 0.0), a);
                let z1 = gz + SIGN_TOP + 0.04 - k as f32 * ARM_STEP;
                let z0 = z1 - 0.032;
                slab(r, &af, (0.01, ARM_LEN), (-0.005, 0.005), (z0, z1), place.color(), shade(place.color(), 1.15));
                // the pointed end
                r.quad(
                    af.p(ARM_LEN, -0.005, z0),
                    af.p(ARM_LEN + 0.025, -0.005, (z0 + z1) * 0.5),
                    af.p(ARM_LEN + 0.025, 0.005, (z0 + z1) * 0.5),
                    af.p(ARM_LEN, 0.005, z1),
                    place.color(),
                );
                r.quad(
                    af.p(ARM_LEN, -0.005, z1),
                    af.p(ARM_LEN + 0.025, -0.005, (z0 + z1) * 0.5),
                    af.p(ARM_LEN, -0.005, z0),
                    af.p(ARM_LEN, -0.005, z0),
                    place.color(),
                );
                r.quad(
                    af.p(ARM_LEN, 0.005, z1),
                    af.p(ARM_LEN + 0.025, 0.005, (z0 + z1) * 0.5),
                    af.p(ARM_LEN, 0.005, z0),
                    af.p(ARM_LEN, 0.005, z0),
                    place.color(),
                );
            }
        }
        PieceKind::Bollard => {
            r.pole(v3(at.x, at.y, gz - 0.02), v3(at.x, at.y, gz + 0.06), 0.022, 0x2a2826);
            r.ball(v3(at.x, at.y, gz + 0.065), 0.024, 0x34302c);
        }
        PieceKind::Crane => {
            // sheerlegs: two spars spread on the quay, leaning out over the ways, guyed back
            let head = f.p(0.0, 0.0, gz + 1.05);
            for v in [-0.32f32, 0.32] {
                r.pole(f.p(0.0, v, gz), head, 0.016, 0x7a5a3a);
            }
            r.pole(f.p(0.0, -0.2, gz + 0.35), f.p(0.0, 0.2, gz + 0.35), 0.01, 0x7a5a3a);
            // the backstay to a post inland, the tackle down to a timber in the slings
            let swing = (time * 0.6 + seed * 4.0).sin() * 0.04;
            let load_z = gz + 0.45 + (time * 0.2).sin().abs() * 0.25;
            let hook = head + v3(swing, 0.0, 0.0);
            r.line(head, v3(hook.x, hook.y, load_z + 0.05), ROPE);
            r.ball(v3(hook.x, hook.y, load_z + 0.06), 0.014, IRON);
            let tv = f.right * 0.22;
            r.pole(Vec3::from2(hook.xy() - tv, load_z), Vec3::from2(hook.xy() + tv, load_z), 0.022, 0xc89a64);
            r.line(v3(hook.x, hook.y, load_z + 0.05), Vec3::from2(hook.xy() - tv * 0.6, load_z), ROPE);
            r.line(v3(hook.x, hook.y, load_z + 0.05), Vec3::from2(hook.xy() + tv * 0.6, load_z), ROPE);
            r.pole(f.p(0.0, -0.5, gz - 0.02), f.p(0.0, -0.5, gz + 0.12), 0.015, DARK_WOOD);
            r.line(head, f.p(0.0, -0.5, gz + 0.1), ROPE);
        }
        PieceKind::SawPit => {
            // an open shed: four posts and a plank roof over a log on trestles
            let (hu, hv) = (0.26, 0.34);
            for (u, v) in [(-hu, -hv), (hu, -hv), (hu, hv), (-hu, hv)] {
                r.pole(f.p(u, v, gz), f.p(u, v, gz + if u < 0.0 { 0.34 } else { 0.28 }), 0.012, DARK_WOOD);
            }
            r.quad(
                f.p(-hu - 0.04, -hv - 0.04, gz + 0.345),
                f.p(-hu - 0.04, hv + 0.04, gz + 0.345),
                f.p(hu + 0.05, hv + 0.04, gz + 0.275),
                f.p(hu + 0.05, -hv - 0.04, gz + 0.275),
                0x6a5038,
            );
            r.disc(v3(at.x, at.y, gz + 0.005), 0.22, 0.16, f.right, 0xd8c08a, 200);
            for v in [-0.2f32, 0.2] {
                r.pole(f.p(-0.05, v, gz), f.p(0.0, v, gz + 0.09), 0.008, DARK_WOOD);
                r.pole(f.p(0.05, v, gz), f.p(0.0, v, gz + 0.09), 0.008, DARK_WOOD);
            }
            r.pole(f.p(0.0, -0.3, gz + 0.11), f.p(0.0, 0.3, gz + 0.11), 0.035, 0x8a6a48);
            // the long saw, top-man and pit-man working it
            let s = (time * 4.0).sin() * 0.03;
            r.line(f.p(0.0, 0.05, gz + 0.32 + s), f.p(0.0, 0.05, gz + 0.02 + s), 0xb0b4b8);
            r.disc(v3(at.x, at.y, gz + 0.012) + Vec3::from2(f.right * 0.15, 0.0), 0.08, 0.05, f.right, 0xe8d8a8, 220);
        }
        PieceKind::YardGround => {
            // trodden earth and sawdust under the stock yard's block of bays
            r.disc(Vec3::from2(at, gz + 0.003), 2.4, 1.25, f.right, 0x9a8460, 220);
            if near {
                for i in 0..6 {
                    let o = v2(hash01(i, 1, (seed * 99.0) as u32) - 0.5, hash01(i, 2, (seed * 99.0) as u32) - 0.5);
                    let p = at + f.right * (o.x * 3.6) + f.fwd * (o.y * 1.6);
                    r.disc(Vec3::from2(p, gz + 0.005), 0.18, 0.12, f.fwd, 0xd8c08a, 160);
                }
            }
        }
        PieceKind::Bay(stock) => draw_bay(r, &f, gz, stock, fill, near, seed, time),
        PieceKind::Slip(_) => {
            // the yard's trodden earth under the ways
            r.disc(Vec3::from2(at, gz + 0.004), 2.0, 0.75, f.fwd, 0x9a8460, 220);
            draw_slip(r, at, gz, pc.angle, hull, time);
            // a privateer's letter-of-marque pennant on a staff at the head of the ways
            let fp = f.p(-1.9, 0.45, gz);
            r.pole(fp, fp + v3(0.0, 0.0, 0.6), 0.008, 0xd8d0c0);
            let wave = (time * 3.4 + seed * 4.0).sin() * 0.03;
            let top = fp + v3(0.0, 0.0, 0.6);
            r.tri(top, top + Vec3::from2(f.right * 0.24 + f.fwd * wave, -0.04), top + v3(0.0, 0.0, -0.09), 0xb8342c);
            r.tri(top + v3(0.0, 0.0, -0.09), top + Vec3::from2(f.right * 0.24 + f.fwd * wave, -0.04), top + v3(0.0, 0.0, -0.12), 0xf0ede4);
        }
    }
}

/// Scale of the shipyard's stock bays (each laid out in a unit frame, then grown to this).
const BAY: f32 = 1.7;

/// A stock bay's frame: (u along the slip, v across, z up from the ground), scaled by `BAY`.
struct Bf<'a> {
    f: &'a Frame,
    gz: f32,
}
impl Bf<'_> {
    fn p(&self, u: f32, v: f32, z: f32) -> Vec3 {
        self.f.p(u * BAY, v * BAY, self.gz + z * BAY)
    }
}

/// A shipyard stock bay: a bed of trodden earth, two bearers on it and as much of its goods
/// as the stores hold. Nearly empty, the Crown's red "wanted" pennant flies over it.
#[allow(clippy::too_many_arguments)]
fn draw_bay(r: &mut R3, f: &Frame, gz: f32, stock: Stock, fill: f32, near: bool, seed: f32, time: f32) {
    let b = Bf { f, gz };
    let k = BAY;
    let (hu, hv) = (0.22, 0.27);
    r.disc(b.p(0.0, 0.0, 0.004), hu * k * 1.5, hv * k * 1.3, f.right, 0x9a8460, 230);
    for u in [-hu * 0.6, hu * 0.6] {
        r.pole(b.p(u, -hv, 0.01), b.p(u, hv, 0.01), 0.012 * k, DARK_WOOD);
    }
    let fill = fill.clamp(0.0, 1.0);
    match stock {
        Stock::Timber => {
            // logs below, sawn planks on top as the pile grows
            let n = (fill * 22.0).round() as i32;
            for i in 0..n {
                let layer = i / 5;
                let j = i % 5;
                let u = -hu + 0.045 + j as f32 * (hu * 2.0 - 0.09) / 4.0 + (layer % 2) as f32 * 0.02;
                if layer < 3 {
                    let z = 0.035 + layer as f32 * 0.045;
                    let col = if (i + layer) % 3 == 0 { 0x6a4a30 } else { 0x9a7048 };
                    r.pole(b.p(u, -hv, z), b.p(u, hv, z), 0.022 * k, col);
                    if near {
                        // the sawn ends, pale
                        r.pole(b.p(u, hv - 0.004, z), b.p(u, hv + 0.002, z), 0.02 * k, 0xd8b888);
                    }
                } else {
                    let z = 0.035 + 2.0 * 0.045 + 0.025 + (layer - 3) as f32 * 0.02;
                    let lo = b.p(u - 0.02, -hv, z);
                    let c = [lo, b.p(u + 0.02, -hv, z), b.p(u + 0.02, hv, z), b.p(u - 0.02, hv, z)];
                    let up = v3(0.0, 0.0, 0.012 * k);
                    r.block([c[0], c[1], c[2], c[3], c[0] + up, c[1] + up, c[2] + up, c[3] + up], 0xc89a64, 0xd8aa74);
                }
            }
        }
        Stock::Cordage => {
            // a rack with coils hung on it, and coils stacked below
            for v in [-hv * 0.8, hv * 0.8] {
                r.pole(b.p(-hu * 0.6, v, 0.0), b.p(-hu * 0.6, v, 0.2), 0.009 * k, DARK_WOOD);
            }
            r.pole(b.p(-hu * 0.6, -hv * 0.85, 0.19), b.p(-hu * 0.6, hv * 0.85, 0.19), 0.008 * k, DARK_WOOD);
            let n = (fill * 12.0).round() as i32;
            for i in 0..n {
                if i < 4 {
                    let v = -hv * 0.6 + i as f32 * hv * 0.4;
                    r.pole(b.p(-hu * 0.6 + 0.01, v, 0.1), b.p(-hu * 0.6 + 0.01, v, 0.18), 0.035 * k, ROPE);
                } else {
                    let j = i - 4;
                    let u = hu * 0.25 + (j % 2) as f32 * 0.09 - 0.04;
                    let v = -hv * 0.6 + ((j / 2) % 3) as f32 * 0.16;
                    let z = 0.02 + (j / 6) as f32 * 0.035;
                    r.pole(b.p(u, v, z), b.p(u, v, z + 0.03), 0.045 * k, if j % 2 == 0 { ROPE } else { 0xb09a64 });
                }
            }
        }
        Stock::Sailcloth => {
            // a lean-to keeps the bolts dry
            for v in [-hv, hv] {
                r.pole(b.p(-hu, v, 0.0), b.p(-hu, v, 0.26), 0.009 * k, DARK_WOOD);
                r.pole(b.p(hu, v, 0.0), b.p(hu, v, 0.18), 0.009 * k, DARK_WOOD);
            }
            r.quad(
                b.p(-hu - 0.03, -hv - 0.03, 0.26),
                b.p(-hu - 0.03, hv + 0.03, 0.26),
                b.p(hu + 0.04, hv + 0.03, 0.18),
                b.p(hu + 0.04, -hv - 0.03, 0.18),
                0x7a6a52,
            );
            let n = (fill * 12.0).round() as i32;
            for i in 0..n {
                let layer = i / 4;
                let j = i % 4;
                let u = -hu + 0.07 + j as f32 * 0.1;
                let z = 0.045 + layer as f32 * 0.05;
                r.pole(b.p(u, -hv * 0.85, z), b.p(u, hv * 0.85, z), 0.027 * k, if (i + layer) % 2 == 0 { 0xf0e8d4 } else { 0xe4dcc4 });
            }
        }
        Stock::Ironwork => {
            // bar iron in a stack, a gun or two on skids, and a pyramid of shot
            let n = (fill * 16.0).round() as i32;
            for i in 0..n.min(8) {
                let layer = i / 4;
                let j = i % 4;
                let u = -hu + 0.04 + j as f32 * 0.035;
                let z = 0.03 + layer as f32 * 0.02;
                let c = [b.p(u, -hv * 0.8, z), b.p(u + 0.016, -hv * 0.8, z), b.p(u + 0.016, hv * 0.8, z), b.p(u, hv * 0.8, z)];
                let up = v3(0.0, 0.0, 0.016 * k);
                r.block([c[0], c[1], c[2], c[3], c[0] + up, c[1] + up, c[2] + up, c[3] + up], IRON, shade(IRON, 1.3));
            }
            let guns = ((n - 8).max(0) as f32 / 3.0).ceil().min(2.0) as i32;
            for g in 0..guns {
                let u = hu * 0.1 + g as f32 * 0.08;
                r.pole(b.p(u, -hv * 0.7, 0.04), b.p(u, hv * 0.5, 0.045), 0.025 * k, 0x23252a);
                r.ball(b.p(u, -hv * 0.75, 0.04), 0.022 * k, 0x23252a);
            }
            let shot = (n - 14).max(0) * 3;
            let mut i = 0;
            'pyr: for layer in 0..3 {
                let side = 3 - layer;
                for x in 0..side {
                    for y in 0..side {
                        if i >= shot {
                            break 'pyr;
                        }
                        let off = layer as f32 * 0.012;
                        r.ball(
                            b.p(hu * 0.65 - 0.04 + x as f32 * 0.024 + off, hv * 0.55 + y as f32 * 0.024 + off - 0.02, 0.012 + layer as f32 * 0.02),
                            0.012 * k,
                            0x2a2c30,
                        );
                        i += 1;
                    }
                }
            }
        }
        Stock::Tar => {
            let n = (fill * 12.0).round() as i32;
            for i in 0..n {
                let layer = i / 9;
                let j = i % 9;
                let u = -hu * 0.66 + (j % 3) as f32 * hu * 0.66;
                let v = -hv * 0.66 + (j / 3) as f32 * hv * 0.66;
                barrel(r, b.p(u, v, 0.02 + layer as f32 * 0.1), 0.045 * k, 0.1 * k, TARRED);
            }
            if fill > 0.1 && near {
                r.disc(b.p(hu * 0.8, hv * 0.9, 0.004), 0.06 * k, 0.04 * k, f.fwd, 0x141210, 200);
            }
        }
        Stock::Powder => {
            // a low stone wall round three sides
            for (a0, a1) in [((-hu, -hv), (hu, -hv)), ((-hu, -hv), (-hu, hv)), ((-hu, hv), (hu, hv))] {
                let (p0, p1) = (b.p(a0.0, a0.1, -0.02), b.p(a1.0, a1.1, -0.02));
                let dz = v3(0.0, 0.0, 0.09 * k);
                let s = Vec3::from2((p1 - p0).xy().norm().perp() * (0.02 * k), 0.0);
                r.block([p0 - s, p1 - s, p1 + s, p0 + s, p0 - s + dz, p1 - s + dz, p1 + s + dz, p0 + s + dz], STONE, shade(STONE, 1.1));
            }
            let n = (fill * 10.0).round() as i32;
            for i in 0..n {
                let layer = i / 6;
                let j = i % 6;
                let u = -hu * 0.55 + (j % 3) as f32 * hu * 0.5;
                let v = -hv * 0.45 + (j / 3) as f32 * hv * 0.6;
                let z = layer as f32 * 0.065;
                barrel(r, b.p(u, v, z), 0.03 * k, 0.065 * k, 0x6a4a2e);
                if near {
                    let at = b.p(u, v, z + 0.032);
                    r.pole(at - v3(0.0, 0.0, 0.005 * k), at + v3(0.0, 0.0, 0.005 * k), 0.032 * k, 0xa82a22);
                }
            }
        }
        Stock::Victuals => {
            // sacks heaped at one end, casks at the other
            let n = (fill * 14.0).round() as i32;
            for i in 0..n {
                let j = i / 2;
                if i % 2 == 0 {
                    let u = -hu * 0.6 + (j % 3) as f32 * 0.08;
                    let v = -hv * 0.6 + ((j / 3) % 2) as f32 * 0.12;
                    let z = 0.03 + (j / 6) as f32 * 0.04;
                    blob(r, b.p(u, v, z), 0.045 * k, 0.04 * k, if j % 3 == 0 { 0xc8b088 } else { 0xb8a07a }, seed + j as f32);
                } else {
                    let u = -hu * 0.5 + (j % 3) as f32 * 0.09;
                    let v = hv * 0.45;
                    let z = (j / 3) as f32 * 0.075;
                    barrel(r, b.p(u, v, z), 0.035 * k, 0.075 * k, 0x8a5e36);
                }
            }
        }
    }
    // a slate on a post says what the bay is for; a bare bay flies the Crown's "wanted" pennant
    if near {
        let sp = b.p(hu + 0.06, -hv - 0.02, 0.0);
        r.pole(sp, sp + v3(0.0, 0.0, 0.15 * k), 0.006 * k, DARK_WOOD);
        let s0 = sp + v3(0.0, 0.0, 0.11 * k);
        let w = Vec3::from2(f.right * (0.05 * k), 0.0);
        let col = match stock {
            Stock::Timber => 0x9a7048,
            Stock::Cordage => ROPE,
            Stock::Sailcloth => 0xf0e8d4,
            Stock::Ironwork => 0x5a5e66,
            Stock::Tar => TARRED,
            Stock::Powder => 0xa82a22,
            Stock::Victuals => 0x6aa04a,
        };
        r.quad(s0 - w, s0 + w, s0 + w + v3(0.0, 0.0, 0.05 * k), s0 - w + v3(0.0, 0.0, 0.05 * k), col);
    }
    if fill < 0.25 {
        let fp = b.p(-hu - 0.04, hv + 0.04, 0.0);
        let top = fp + v3(0.0, 0.0, 0.38 * k);
        r.pole(fp, top, 0.006 * k, 0xd8d0c0);
        let wave = (time * 4.0 + seed * 5.0).sin() * 0.025 * k;
        r.tri(top, top + Vec3::from2(f.fwd * (0.16 * k) + f.right * wave, -0.03 * k), top + v3(0.0, 0.0, -0.07 * k), 0xd02a20);
        r.tri(top, top + v3(0.0, 0.0, -0.07 * k), top + Vec3::from2(f.fwd * (0.16 * k) + f.right * wave, -0.03 * k), 0xd02a20);
    }
}
