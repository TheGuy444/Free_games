//! How fishing looks: a shoal's boiling water, fish leaping and gulls wheeling over it; a ship
//! riding to her anchor with the crew at the rails, rods out and floats bobbing; and the
//! captain with a rod of their own over the quarter. The simulation side is `crate::fishing`.

use crate::fishing::{Anchor, FishingSpot, Rod, Shoal, MAX_LINES, SCATTER_TICKS};
use crate::render::models::{figure_pose, half_beam, helm_spot, model, Frame, PERSON_H};
use crate::render::r3::R3;
use crate::render::wave_z;
use crate::sea::SeaFrame;
use crate::ship::Ship;
use crate::world::World;
use sg_engine::gfx::{shade, Color};
use sg_engine::math::{smoothstep, v2, v3, Vec2, Vec3};

/// A cheap repeatable 0..1 hash of a float.
fn hash01(x: f32) -> f32 {
    ((x * 12.9898).sin() * 43_758.547).fract().abs()
}

const GULL: Color = 0xf2f2ee;
const GULL_BACK: Color = 0xb8bec4;
const WINGTIP: Color = 0x1e1e22;
const BEAK: Color = 0xe8b830;
const FISH: Color = 0xc8d4dc;
const ROD: Color = 0x5a3c20;
const LINE: Color = 0xe8e8e0;
const FLOAT_RED: Color = 0xd83020;

/// A shoal: dark rippling water, white flecks where fish break the surface, a fish leaping
/// now and then, and gulls circling over it (they spiral up and away as it goes down).
/// `now` is the simulation tick plus how far through it we are.
pub fn draw_shoal(r: &mut R3, sea: &SeaFrame, s: &FishingSpot, time: f32, now: f32) {
    use std::f32::consts::TAU;
    let seed = s.id as f32 * 7.31;
    // the gulls gather as it gets going; scatter as it goes
    let gather = smoothstep(0.0, 12.0, now - s.born as f32);
    let scatter = s.scatter.map(|t| 1.0 - t as f32 / SCATTER_TICKS as f32).unwrap_or(0.0);
    let water = 1.0 - scatter;
    let rich = (s.stock as f32 / s.max_stock.max(1) as f32).max(0.25);
    let at = |p: Vec2, dz: f32| Vec3::from2(p, wave_z(sea, p) + dz);

    // ---- the water: a dark patch, ruffled, with white flecks breaking it
    if water > 0.0 {
        r.disc(at(s.pos, 0.02), 1.7, 1.4, v2(1.0, 0.0), 0x0c2a3a, (70.0 * water * gather) as u32);
        let flecks = (18.0 * rich) as usize + 4;
        for k in 0..flecks {
            let h = hash01(k as f32 * 3.7 + seed);
            let ph = (time * (0.9 + h) + h * 5.0).fract();
            let ang = hash01(k as f32 * 1.3 + seed) * TAU + (time * 0.2 + ph).floor() * 2.1;
            let rad = 0.2 + 1.3 * hash01(k as f32 * 5.1 + (time * (0.9 + h) + h * 5.0).floor());
            let p = s.pos + v2(ang.cos(), ang.sin()) * rad;
            let a = (1.0 - (ph * 2.0 - 1.0).abs()) * water * gather;
            let sz = 0.04 + 0.07 * ph;
            r.disc(at(p, 0.025), sz * 1.4, sz, v2(ang.cos(), ang.sin()), 0xeef6f8, (200.0 * a) as u32);
        }
        // fish leaping clear
        let n = match s.kind {
            Shoal::Mackerel => 4,
            Shoal::Tuna => 3,
            Shoal::Swordfish => 2,
        };
        let size = match s.kind {
            Shoal::Mackerel => 0.05,
            Shoal::Tuna => 0.09,
            Shoal::Swordfish => 0.13,
        };
        for k in 0..n {
            let h = hash01(k as f32 * 9.1 + seed);
            let cyc = time * 0.45 + h * 3.0;
            let ph = cyc.fract();
            if ph > 0.3 {
                continue;
            }
            let t = ph / 0.3;
            let lap = cyc.floor();
            let ang = hash01(lap * 1.7 + k as f32 + seed) * TAU;
            let start = s.pos + v2(ang.cos(), ang.sin()) * (0.3 + hash01(lap + seed * 0.3) * 1.0);
            let dir = v2((ang + 1.4).cos(), (ang + 1.4).sin());
            let p = start + dir * (t * size * 6.0);
            let z = (t * std::f32::consts::PI).sin() * size * 3.5;
            let pitch = (0.5 - t) * 2.2;
            draw_fish(r, at(p, z), dir, pitch, size, time * 20.0);
            if t < 0.12 || t > 0.88 {
                r.disc(at(p, 0.025), size * 1.6, size * 1.2, dir, 0xffffff, (190.0 * water) as u32);
            }
        }
    }

    // ---- the gulls, wheeling round over it
    let gulls = match s.kind {
        Shoal::Mackerel => 7,
        Shoal::Tuna => 6,
        Shoal::Swordfish => 5,
    };
    let shown = ((gulls as f32 * gather).ceil() as usize).min(gulls);
    for k in 0..shown {
        let h1 = hash01(k as f32 * 2.3 + seed);
        let h2 = hash01(k as f32 * 4.9 + seed + 1.0);
        let dirn = if k % 3 == 2 { -1.0 } else { 1.0 };
        let w = (0.45 + 0.35 * h1) * dirn;
        let ang = time * w + h2 * TAU;
        let rad = (1.0 + 1.3 * h2) * (1.0 + 4.0 * scatter);
        let mut z = 1.0 + 0.9 * h1 + 0.12 * (time * 0.7 + k as f32).sin() + 3.5 * scatter;
        // now and then one stoops to the water and climbs back
        let dive = (time * 0.23 + h1 * 7.0).fract();
        if scatter == 0.0 && dive < 0.12 {
            z *= 1.0 - 0.8 * (dive / 0.12 * std::f32::consts::PI).sin();
        }
        let p = s.pos + v2(ang.cos(), ang.sin()) * rad;
        let head = v2(-ang.sin(), ang.cos()) * dirn;
        // mostly gliding, a few beats now and then
        let beat = ((time * 0.8 + h2 * 9.0).sin() * 3.0).clamp(0.0, 1.0);
        let flap = (time * 9.0 + k as f32 * 1.7).sin() * beat;
        let bank = -0.35 * dirn;
        let keep = r.alpha;
        r.alpha = ((1.0 - scatter * scatter) * keep as f32) as u32;
        draw_gull(r, v3(p.x, p.y, wave_z(sea, s.pos) * 0.3 + z), head, flap, bank);
        r.alpha = keep;
    }
}

/// A gull, wings spread: body, head and yellow beak, grey back, black wingtips. `flap` -1..1,
/// `bank` tips the wings (radians, + = right wing down). Far off they're drawn a few times
/// life size so a flock reads from a long way away (the gulls are how you find a shoal);
/// close by, nearer life size, so one wheeling past your head doesn't fill the view.
pub fn draw_gull(r: &mut R3, p: Vec3, head: Vec2, flap: f32, bank: f32) {
    let k = ((r.cam.eye - p).len() / 5.0).clamp(1.0, 2.4);
    let fwd = v3(head.x, head.y, 0.0);
    let side = v3(-head.y, head.x, 0.0);
    let up = v3(0.0, 0.0, 1.0);
    let wing = |sgn: f32, span: f32, lift: f32| -> Vec3 {
        let tilt = bank * sgn;
        p + side * (sgn * span * k) + up * (lift * k - tilt * span)
    };
    // body and head
    r.ball(p, 0.022 * k, GULL);
    r.ball(p - fwd * (0.028 * k), 0.016 * k, GULL);
    let hd = p + fwd * (0.034 * k) + up * (0.008 * k);
    r.ball(hd, 0.014 * k, GULL);
    r.pole(hd + fwd * (0.01 * k), hd + fwd * (0.03 * k) - up * (0.004 * k), 0.003 * k, BEAK);
    // tail
    r.tri(p - fwd * (0.03 * k) + side * (0.012 * k), p - fwd * (0.03 * k) - side * (0.012 * k), p - fwd * (0.065 * k), GULL);
    // wings: an inner panel to the wrist, an outer one to the black tip
    for sgn in [-1.0f32, 1.0] {
        let root_f = p + fwd * (0.014 * k) + side * (sgn * 0.012 * k);
        let root_b = p - fwd * (0.014 * k) + side * (sgn * 0.012 * k);
        let wrist = wing(sgn, 0.09, 0.02 + flap * 0.045);
        let wrist_b = wrist - fwd * (0.03 * k);
        let tip = wing(sgn, 0.17, 0.03 + flap * 0.11) - fwd * (0.03 * k);
        r.quad(root_f, wrist, wrist_b, root_b, GULL_BACK);
        let mid = wrist.lerp(tip, 0.55);
        let mid_b = wrist_b.lerp(tip, 0.55);
        r.quad(wrist, mid, mid_b, wrist_b, shade(GULL_BACK, 1.05));
        r.tri(mid, tip, mid_b, WINGTIP);
    }
}

/// A fish: a silver body and tail, swimming along `dir`, nose tipped up by `pitch`.
fn draw_fish(r: &mut R3, p: Vec3, dir: Vec2, pitch: f32, size: f32, wiggle: f32) {
    let f = v3(dir.x * pitch.cos(), dir.y * pitch.cos(), pitch.sin());
    let side = v3(-dir.y, dir.x, 0.0);
    let up = f.cross(side);
    let nose = p + f * size;
    let tail = p - f * size;
    let belly = p - up * (size * 0.3);
    let back = p + up * (size * 0.35);
    let w = side * (size * 0.18);
    r.tri(nose, back + w, tail, FISH);
    r.tri(nose, back - w, tail, shade(FISH, 0.9));
    r.tri(nose, belly + w, tail, shade(FISH, 1.15));
    r.tri(nose, belly - w, tail, shade(FISH, 1.05));
    let sw = side * (wiggle.sin() * size * 0.25);
    r.tri(tail, tail - f * (size * 0.5) + up * (size * 0.35) + sw, tail - f * (size * 0.5) - up * (size * 0.35) + sw, shade(FISH, 0.8));
}

/// A float on the water: red below, white on top. `under` 0..1 is how far it's pulled down.
fn draw_float(r: &mut R3, p: Vec3, under: f32) {
    let p = p - v3(0.0, 0.0, 0.03 * under);
    r.ball(p, 0.011, FLOAT_RED);
    r.ball(p + v3(0.0, 0.0, 0.009), 0.007, 0xf4f4f0);
}

/// Where the captain stands when fishing: at the starboard quarter rail, facing out over it.
/// (u along the keel, v to starboard, deck height, facing). None while at the helm.
pub fn captain_angling(s: &Ship, w: &World) -> Option<(f32, f32, f32, (f32, f32))> {
    if s.id != w.player || w.fishery.anchored(s.id).is_none() || w.fishery.rod == Rod::Stowed {
        return None;
    }
    let m = model(s.kind);
    let (a, c) = (m.l * 0.5, m.b * 0.5);
    let (hu, hz) = helm_spot(s.kind);
    // beside the wheel, aft of where the boom ends
    let u = hu - 0.02;
    Some((u, half_beam(a, c, u) - 0.11, hz, (0.0, 1.0)))
}

/// A rod held at `hand`, out over the rail along `out` (frame direction), its line running
/// down to a float on the water. `strain` 0..1 bends the tip down (a fish on), `fish` hangs
/// one off the end (just landed).
#[allow(clippy::too_many_arguments)]
fn draw_rod(r: &mut R3, f: &Frame, sea: &SeaFrame, u: f32, v: f32, z: f32, out: f32, len: f32, sway: f32, strain: f32, fish: Option<f32>, time: f32) {
    let hand = f.p(u + 0.01, v + out * 0.05, z + PERSON_H * 0.42);
    let butt = f.p(u - 0.005, v - out * 0.02, z + PERSON_H * 0.3);
    let tip_lift = 0.32 * len * (1.0 - 0.6 * strain);
    let tip = f.p(u + sway, v + out * len, z + PERSON_H * 0.42 + tip_lift);
    let mid = hand.lerp(tip, 0.5) + v3(0.0, 0.0, 0.03 * len * (1.0 - strain) - 0.02 * strain);
    r.pole(butt, hand, 0.006, ROD);
    r.pole(hand, mid, 0.0045, ROD);
    r.pole(mid, tip, 0.003, shade(ROD, 1.2));
    if let Some(t) = fish {
        // a fish swinging up out of the water on the line
        let hang = tip - v3(0.0, 0.0, 0.14 + 0.05 * (1.0 - t));
        r.line(tip, hang, LINE);
        let dir = v2((time * 9.0).sin(), (time * 7.0).cos());
        let dir = if dir.len() > 0.01 { dir * (1.0 / dir.len()) } else { v2(1.0, 0.0) };
        draw_fish(r, hang - v3(0.0, 0.0, 0.045), dir, -1.3, 0.045, time * 25.0);
        return;
    }
    let wp = f.p(u + sway * 1.5, v + out * (len + 0.22), 0.0);
    let wp = Vec3::from2(wp.xy(), wave_z(sea, wp.xy()));
    let bob = (time * 2.3 + u * 13.0).sin() * 0.006;
    r.line(tip, wp + v3(0.0, 0.0, bob + 0.01), LINE);
    draw_float(r, wp + v3(0.0, 0.0, bob), strain);
    if strain > 0.5 {
        // the float's gone under: rings of white where it went
        let ph = (time * 3.0).fract();
        r.glow(wp + v3(0.0, 0.0, 0.01), 0.03 + 0.06 * ph, 0xffffff, 0.8 * (1.0 - ph));
    }
}

/// The crew at the rails with their lines over, and the anchor cable from the bow.
#[allow(clippy::too_many_arguments)]
pub fn draw_crew_fishing(r: &mut R3, f: &Frame, sea: &SeaFrame, s: &Ship, w: &World, an: &Anchor, time: f32, sash: Color, detail: u8) {
    let m = model(s.kind);
    let (a, c, hd) = (m.l * 0.5, m.b * 0.5, m.hd);
    // the anchor cable, out from the bow and down into the sea
    let hawse = f.p(a * 0.9, 0.03, hd);
    let reach = (an.down as f32 / crate::fishing::ANCHOR_TICKS as f32).min(1.0);
    let sea_at = f.p(a * (1.0 + 0.5 * reach), 0.0, 0.0);
    let sea_at = Vec3::from2(sea_at.xy(), wave_z(sea, sea_at.xy()) - 0.05);
    r.pole(hawse, sea_at, 0.008, 0x3a3026);
    if detail < 2 {
        return;
    }
    let seed = s.id as f32 * 1.37;
    for k in 0..an.lines.min(MAX_LINES) {
        let side = if k % 2 == 0 { 1.0f32 } else { -1.0 };
        let u = a * 0.4 - (k / 2) as f32 * a * 0.45;
        let v = side * (half_beam(a, c, u) - 0.1);
        let shirt = [0xd8d0bc, 0xb8b0a0, 0x8a7a68, 0xc8c0a8][(k + s.id as usize) % 4];
        let t = time * 1.3 + seed + k as f32 * 1.7;
        figure_pose(r, f, u, v, hd, (0.0, side), shirt, sash, false, 1.0, t, 0.0, 0.0, 0.12);
        let since = w.tick.saturating_sub(w.fishery.hauled[k]);
        let fresh = w.fishery.hauled[k] > 0 && since <= 1;
        let sway = (time * 0.7 + k as f32 * 2.1).sin() * 0.04;
        draw_rod(r, f, sea, u, v, hd, side, 0.42, sway, if fresh { 0.6 } else { 0.0 }, fresh.then_some(since as f32), time);
    }
}

/// The captain at the quarter rail with a rod (instead of at the helm).
pub fn draw_captain_fishing(r: &mut R3, f: &Frame, sea: &SeaFrame, s: &Ship, w: &World, coat: Color, sash: Color, time: f32) {
    let Some((u, v, z, face)) = captain_angling(s, w) else { return };
    figure_pose(r, f, u, v, z, face, coat, sash, true, 1.0, time, 0.0, 0.0, 0.08);
    let (strain, fish) = match w.fishery.rod {
        Rod::Bite(_) => (1.0, None),
        _ => {
            let since = w.tick.saturating_sub(w.fishery.landed);
            (0.0, (w.fishery.landed > 0 && since <= 1).then_some(since as f32))
        }
    };
    let jig = if strain > 0.0 { (time * 14.0).sin() * 0.03 } else { (time * 0.6).sin() * 0.03 };
    draw_rod(r, f, sea, u, v, z, 1.0, 0.55, jig, strain, fish, time);
}
