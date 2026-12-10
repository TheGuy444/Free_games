//! People and animals: the captain, the crew, you on foot, and the island's beasts.
use super::*;

/// A person on foot at `at`, facing `angle`; `phase` animates the stride while `moving`.
pub fn draw_walker(r: &mut R3, at: Vec3, angle: f32, coat: Color, sash: Color, captain: bool, phase: f32, moving: f32, t: f32) {
    let f = Frame::flat(at, angle);
    figure_walk(r, &f, 0.0, 0.0, 0.0, (1.0, 0.0), coat, sash, captain, 1.0, t, phase, moving);
}

/// A sailor standing at (u, v) on the deck at height `z`, facing `face` (in the ship's frame).
#[allow(clippy::too_many_arguments)]
pub(crate) fn figure(r: &mut R3, f: &Frame, u: f32, v: f32, z: f32, face: (f32, f32), coat: Color, sash: Color, captain: bool, scale: f32, t: f32) {
    figure_pose(r, f, u, v, z, face, coat, sash, captain, scale, t, 0.0, 0.0, 0.0);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn figure_walk(
    r: &mut R3,
    f: &Frame,
    u: f32,
    v: f32,
    z: f32,
    face: (f32, f32),
    coat: Color,
    sash: Color,
    captain: bool,
    scale: f32,
    t: f32,
    phase: f32,
    moving: f32,
) {
    figure_pose(r, f, u, v, z, face, coat, sash, captain, scale, t, phase, moving, 0.0);
}

/// Colors for people.
const SKIN: Color = 0xd8a882;
const BOOTS: Color = 0x1c1814;
const BREECHES: Color = 0x2e2a26;
const TRIM: Color = 0xd9a93a;
const SHIRT_WHITE: Color = 0xe8e2d2;
const HAIR: Color = 0x2a1c14;

/// A person, built chunky and low-poly. The captain wears a long navy coat (broad shoulders,
/// flared skirts, gold trim and epaulettes) and a wide tricorne, hands on the spokes; the crew
/// wear loose shirts (`coat` is the shirt color for them), rolled sleeves and bandanas. `lean`
/// tips the body forward from the hips (crouched at a gun).
#[allow(clippy::too_many_arguments)]
pub(crate) fn figure_pose(
    r: &mut R3,
    f: &Frame,
    u: f32,
    v: f32,
    z: f32,
    face: (f32, f32),
    coat: Color,
    sash: Color,
    captain: bool,
    scale: f32,
    t: f32,
    phase: f32,
    moving: f32,
    lean: f32,
) {
    let len = (face.0 * face.0 + face.1 * face.1).sqrt().max(1e-5);
    let (fu, fv) = (face.0 / len, face.1 / len);
    let (su, sv) = (-fv, fu);
    let k = scale;
    let hgt = PERSON_H * k;
    let sway = (t * 1.1).sin() * 0.006;
    let hip = hgt * 0.44;
    // the gait: 0 standing, 1 a walk, 2 a run. The body rises over each planted foot and
    // dips as the legs pass the wide part of the stride (twice a stride), and a runner leans
    // into it.
    let gait = moving.clamp(0.0, 2.0);
    let walk_k = gait.min(1.0);
    let run = (gait - 1.0).clamp(0.0, 1.0);
    let bob = if gait > 0.0 { (0.35 - phase.sin().abs()) * (0.008 + 0.006 * run) * k * walk_k } else { 0.0 };
    let lean = lean + (0.05 * walk_k + 0.16 * run) * if gait > 0.0 { 1.0 } else { 0.0 };
    // body point: forward, sideways, up (above the hips it leans forward by `lean`)
    let at = |df: f32, ds: f32, dz: f32| {
        let df = df + lean * (dz - hip).max(0.0);
        let dz = if dz > hip { hip + (dz - hip) * (1.0 - lean * 0.35) } else { dz };
        f.p(u + fu * df + su * ds, v + fv * df + sv * ds + sway * dz / hgt, z + dz + bob)
    };
    // a tapered block: (front-back half, side half) at the bottom and at the top
    let taper = |r: &mut R3, b: (f32, f32), z0: f32, tp: (f32, f32), z1: f32, col: Color, top: Color| {
        r.block(
            [
                at(-b.0, -b.1, z0),
                at(b.0, -b.1, z0),
                at(b.0, b.1, z0),
                at(-b.0, b.1, z0),
                at(-tp.0, -tp.1, z1),
                at(tp.0, -tp.1, z1),
                at(tp.0, tp.1, z1),
                at(-tp.0, tp.1, z1),
            ],
            col,
            top,
        );
    };
    // ---- legs and boots: each leg swings from the hip and bends at the knee, the foot
    // lifting clear as it comes through and planting flat as it goes back
    let fwd3 = {
        let d = at(0.01, 0.0, 0.0) - at(0.0, 0.0, 0.0);
        d * (1.0 / d.len().max(1e-6))
    };
    let leg_len = hip + 0.003 * k;
    for side in [-1.0f32, 1.0] {
        let s_ph = if side > 0.0 { phase } else { phase + std::f32::consts::PI };
        let stride = (0.034 * walk_k + 0.015 * run) * k;
        let reach = if gait > 0.0 { s_ph.sin() * stride } else { 0.0 };
        let lift = if gait > 0.0 { s_ph.cos().max(0.0) * (0.012 + 0.012 * run) * k * walk_k } else { 0.0 };
        let ds = side * 0.012 * k;
        // the foot is placed on the ground (the body's bob doesn't carry it)
        let foot = |a: f32, b: f32, zz: f32| at(reach + a, ds + b, zz + lift - bob);
        let w = 0.011 * k;
        let boot = 0.035 * k;
        r.block(
            [
                foot(-w, -w, 0.0),
                foot(w * 1.5, -w, 0.0),
                foot(w * 1.5, w, 0.0),
                foot(-w, w, 0.0),
                foot(-w, -w, boot),
                foot(w, -w, boot),
                foot(w, w, boot),
                foot(-w, w, boot),
            ],
            BOOTS,
            BOOTS,
        );
        // two-bone reach from hip to ankle, the knee bending forward
        let hip_p = at(0.0, ds, hip);
        let ankle = foot(0.0, 0.0, boot);
        let span = ankle - hip_p;
        let dist = span.len().max(1e-6);
        let axis = span * (1.0 / dist);
        let rest = leg_len - boot;
        let half = rest * 0.5;
        let out = (half * half - dist * dist * 0.25).max(0.0).sqrt();
        let bend = fwd3 - axis * fwd3.dot(axis);
        let bend = bend * (1.0 / bend.len().max(1e-6));
        let knee = hip_p + span * 0.5 + bend * out;
        r.pole(hip_p, knee, w * 1.05, BREECHES);
        r.pole(knee, ankle, w, BREECHES);
    }
    let shoulder = hgt * 0.8;
    let neck = hgt * 0.84;
    if captain {
        // the long coat: skirts flaring to the knee, a broad-shouldered body
        taper(r, (0.03 * k, 0.034 * k), hgt * 0.2, (0.022 * k, 0.028 * k), hip + 0.006, coat, coat);
        taper(r, (0.0305 * k, 0.0345 * k), hgt * 0.2, (0.03 * k, 0.034 * k), hgt * 0.23, TRIM, TRIM);
        taper(r, (0.021 * k, 0.027 * k), hip, (0.024 * k, 0.043 * k), shoulder, coat, shade(coat, 1.1));
        taper(r, (0.022 * k, 0.0285 * k), hip - 0.002, (0.022 * k, 0.0285 * k), hip + 0.012 * k, sash, sash);
        // gold down the front, epaulettes, a white cravat at the throat
        r.pole(at(0.023 * k, 0.0, hip), at(0.025 * k, 0.0, shoulder), 0.003 * k, TRIM);
        for side in [-1.0f32, 1.0] {
            r.ball(at(0.0, side * 0.038 * k, shoulder + 0.002), 0.011 * k, TRIM);
        }
        r.ball(at(0.02 * k, 0.0, neck - 0.006), 0.01 * k, SHIRT_WHITE);
    } else {
        // a loose shirt, belted
        taper(r, (0.02 * k, 0.027 * k), hip, (0.022 * k, 0.037 * k), shoulder, coat, shade(coat, 1.08));
        taper(r, (0.0205 * k, 0.0275 * k), hip - 0.002, (0.0205 * k, 0.0275 * k), hip + 0.008 * k, 0x4a3222, 0x4a3222);
    }
    // ---- arms: shoulder, elbow, hand
    for side in [-1.0f32, 1.0] {
        let sh = at(0.0, side * 0.036 * k, shoulder - 0.006);
        let (el, hand) = if moving > 0.0 {
            // arms swing against the legs; a runner's are bent and pump higher
            let sw = -side * phase.sin() * (0.035 * walk_k + 0.012 * run);
            (at(sw * 0.5 - 0.004 * run, side * 0.042 * k, hgt * 0.6), at(sw + 0.018 * run, side * 0.04 * k, hgt * (0.42 + 0.1 * run)))
        } else if captain {
            // both hands forward on the wheel's spokes, either side of the hub
            (at(0.03 * k, side * 0.056 * k, hgt * 0.64), at(0.066 * k, side * 0.048 * k, hgt * 0.62))
        } else if lean > 0.0 {
            // hauling on a gun tackle
            (at(0.03 * k, side * 0.042 * k, hgt * 0.52), at(0.06 * k, side * 0.03 * k, hgt * 0.36))
        } else {
            let sw = (t * 1.7 + side).sin() * 0.005;
            (at(0.006, side * 0.042 * k, hgt * 0.6), at(0.012, side * 0.038 * k, hgt * 0.44 + sw))
        };
        let sleeve = coat;
        r.pole(sh, el, 0.011 * k, sleeve);
        if captain {
            r.pole(el, hand, 0.01 * k, sleeve);
            r.pole(el.lerp(hand, 0.78), el.lerp(hand, 0.9), 0.0115 * k, TRIM);
        } else {
            // rolled sleeves: bare forearms
            r.pole(el, hand, 0.008 * k, SKIN);
        }
        r.ball(hand, 0.009 * k, if captain { 0x3a2a1e } else { SKIN });
    }
    // ---- head, hair, hat
    // Solid, depth-tested blocks rather than `ball`s: a ball is a flat disc drawn at one depth,
    // so a hair or bandana ball overlapping the head showed as a round blob stuck in the skull.
    let chin = hgt * 0.835;
    let crown = chin + 0.034 * k;
    r.pole(at(0.0, 0.0, neck - 0.01), at(0.0, 0.0, chin + 0.004 * k), 0.009 * k, SKIN);
    // the head: a little narrower at the jaw than at the brow
    taper(r, (0.016 * k, 0.015 * k), chin, (0.019 * k, 0.018 * k), crown, SKIN, SKIN);
    // eyes: two dark marks just proud of the face
    for side in [-1.0f32, 1.0] {
        let (e0, e1) = (side * 0.005 * k, side * 0.009 * k);
        let (z0, z1) = (chin + 0.019 * k, chin + 0.023 * k);
        let fu = 0.0188 * k;
        r.quad(at(fu, e0, z0), at(fu, e1, z0), at(fu, e1, z1), at(fu, e0, z1), 0x1a1410);
    }
    // hair: over the back and the top of the skull, tied back in a queue
    let (hb, hf, hs) = (-0.0205 * k, -0.002 * k, 0.0185 * k);
    let (hz0, hz1) = (chin + 0.012 * k, crown + 0.003 * k);
    r.block(
        [at(hb, -hs, hz0), at(hf, -hs, hz0), at(hf, hs, hz0), at(hb, hs, hz0), at(hb, -hs, hz1), at(hf, -hs, hz1), at(hf, hs, hz1), at(hb, hs, hz1)],
        HAIR,
        HAIR,
    );
    r.pole(at(hb, 0.0, chin + 0.016 * k), at(-0.026 * k, 0.0, hgt * 0.8), 0.005 * k, HAIR);
    if captain {
        tricorne(r, &at, crown - 0.012 * k, k);
    } else {
        // bandana: a cloth cap over the brow and crown, knotted at the back
        taper(r, (0.0225 * k, 0.021 * k), crown - 0.012 * k, (0.021 * k, 0.0195 * k), crown + 0.007 * k, sash, sash);
        r.pole(at(-0.022 * k, 0.0, crown - 0.006 * k), at(-0.034 * k, 0.006 * k, crown - 0.02 * k), 0.005 * k, sash);
    }
}

/// A wide three-cornered hat, one corner forward, brim turned up between the corners.
fn tricorne(r: &mut R3, at: &dyn Fn(f32, f32, f32) -> Vec3, b: f32, k: f32) {
    let felt = 0x161412;
    let rim = |ang: f32, rad: f32, dz: f32| at(ang.cos() * rad * k, ang.sin() * rad * k, b + dz * k);
    let c = at(0.0, 0.0, b + 0.012 * k);
    let mut pts = Vec::new();
    for i in 0..6 {
        let ang = i as f32 / 6.0 * std::f32::consts::TAU;
        if i % 2 == 0 {
            pts.push(rim(ang, 0.054, 0.016)); // a corner, cocked up
        } else {
            pts.push(rim(ang, 0.036, 0.026)); // the upturned brim between corners
        }
    }
    for i in 0..6 {
        let j = (i + 1) % 6;
        r.tri(c, pts[i], pts[j], if i % 2 == 0 { felt } else { 0x221e1a });
    }
    // the crown
    let top = at(0.0, 0.0, b + 0.036 * k);
    for i in 0..6 {
        let j = (i + 1) % 6;
        let a0 = i as f32 / 6.0 * std::f32::consts::TAU;
        let a1 = j as f32 / 6.0 * std::f32::consts::TAU;
        r.tri(top, rim(a0, 0.024, 0.012), rim(a1, 0.024, 0.012), 0x1e1a17);
    }
}

/// A wild animal, walking or grazing (`phase` swings the legs).
pub fn draw_animal(r: &mut R3, kind: crate::forage::Beast, at: Vec3, heading: f32, phase: f32, moving: bool) {
    use crate::forage::Beast;
    let f = Frame::flat(at, heading);
    let swing = if moving { phase.sin() * 0.02 } else { 0.0 };
    let bx = |r: &mut R3, u0: f32, u1: f32, hw: f32, z0: f32, z1: f32, col: Color| {
        r.block(
            [f.p(u0, -hw, z0), f.p(u1, -hw, z0), f.p(u1, hw, z0), f.p(u0, hw, z0), f.p(u0, -hw, z1), f.p(u1, -hw, z1), f.p(u1, hw, z1), f.p(u0, hw, z1)],
            col,
            shade(col, 1.1),
        );
    };
    match kind {
        Beast::Goat | Beast::Boar => {
            let goat = kind == Beast::Goat;
            let (col, len, hgt, hw) = if goat { (0xe8e2d4, 0.12, 0.1, 0.03) } else { (0x4a3426, 0.14, 0.085, 0.04) };
            let leg = if goat { 0.055 } else { 0.04 };
            for (u, v, s) in [(len * 0.35, hw * 0.7, 1.0), (len * 0.35, -hw * 0.7, -1.0), (-len * 0.35, hw * 0.7, -1.0), (-len * 0.35, -hw * 0.7, 1.0)] {
                r.pole(f.p(u + swing * s, v, 0.0), f.p(u, v, leg), 0.007, shade(col, 0.7));
            }
            bx(r, -len * 0.5, len * 0.5, hw, leg, hgt, col);
            // head, held forward
            let hu = len * 0.5;
            bx(r, hu - 0.01, hu + 0.04, hw * 0.6, hgt - 0.02, hgt + 0.025, shade(col, 0.95));
            if goat {
                r.pole(f.p(hu + 0.005, 0.01, hgt + 0.025), f.p(hu - 0.02, 0.012, hgt + 0.05), 0.004, 0x8a7a60);
                r.pole(f.p(hu + 0.005, -0.01, hgt + 0.025), f.p(hu - 0.02, -0.012, hgt + 0.05), 0.004, 0x8a7a60);
            } else {
                r.pole(f.p(hu + 0.035, 0.012, hgt - 0.01), f.p(hu + 0.05, 0.016, hgt + 0.005), 0.003, 0xe8e0d0);
                r.pole(f.p(hu + 0.035, -0.012, hgt - 0.01), f.p(hu + 0.05, -0.016, hgt + 0.005), 0.003, 0xe8e0d0);
            }
        }
        Beast::Turtle => {
            // a domed, plated shell, flippers out to the sides, head forward
            let shell = 0x5a6a3a;
            blob(r, f.p(0.0, 0.0, 0.012), 0.06, 0.035, shell, heading);
            for (u, v) in [(0.02, 0.0), (-0.02, 0.02), (-0.02, -0.02)] {
                blob(r, f.p(u, v, 0.03), 0.022, 0.012, shade(shell, 1.18), heading + u * 30.0);
            }
            let paddle = if moving { phase.sin() * 0.012 } else { 0.0 };
            for side in [-1.0f32, 1.0] {
                r.tri(f.p(0.03, side * 0.03, 0.01), f.p(0.005 + paddle * side, side * 0.085, 0.004), f.p(-0.005, side * 0.035, 0.01), 0x8a8a6a);
                r.tri(f.p(-0.035, side * 0.025, 0.008), f.p(-0.06 - paddle * side, side * 0.05, 0.003), f.p(-0.05, side * 0.015, 0.008), 0x8a8a6a);
            }
            r.ball(f.p(0.07, 0.0, 0.016), 0.014, 0x9a9a78);
            r.ball(f.p(0.078, 0.008, 0.02), 0.003, 0x1a1a14);
            r.ball(f.p(0.078, -0.008, 0.02), 0.003, 0x1a1a14);
        }
        Beast::Deer => {
            let col = 0x9a5a32;
            let (len, hgt, hw, leg) = (0.13, 0.13, 0.028, 0.08);
            for (u, v, s) in [(len * 0.38, hw * 0.7, 1.0), (len * 0.38, -hw * 0.7, -1.0), (-len * 0.38, hw * 0.7, -1.0), (-len * 0.38, -hw * 0.7, 1.0)] {
                r.pole(f.p(u + swing * s * 1.6, v, 0.0), f.p(u, v, leg), 0.005, shade(col, 0.65));
            }
            bx(r, -len * 0.5, len * 0.5, hw, leg, hgt, col);
            // pale rump and a white scut
            bx(r, -len * 0.55, -len * 0.42, hw * 0.9, leg + 0.01, hgt - 0.005, 0xe8dcc4);
            // long neck up to the head
            let hu = len * 0.5;
            r.pole(f.p(hu - 0.01, 0.0, hgt - 0.01), f.p(hu + 0.02, 0.0, hgt + 0.05), 0.012, col);
            bx(r, hu + 0.01, hu + 0.055, hw * 0.55, hgt + 0.035, hgt + 0.06, shade(col, 0.92));
            r.ball(f.p(hu + 0.058, 0.0, hgt + 0.045), 0.006, 0x1a1210);
            // antlers: a beam each side with a couple of tines
            for side in [-1.0f32, 1.0] {
                let base = f.p(hu + 0.02, side * 0.01, hgt + 0.06);
                let tip = f.p(hu - 0.01, side * 0.045, hgt + 0.12);
                r.pole(base, tip, 0.003, 0xd8c8a0);
                r.pole(f.p(hu + 0.005, side * 0.025, hgt + 0.085), f.p(hu + 0.03, side * 0.035, hgt + 0.11), 0.0025, 0xd8c8a0);
                r.pole(f.p(hu - 0.005, side * 0.038, hgt + 0.105), f.p(hu + 0.012, side * 0.055, hgt + 0.13), 0.0025, 0xd8c8a0);
            }
        }
        Beast::Bear | Beast::Ox => {
            // big and heavy-set: a deep body on short thick legs
            let bear = kind == Beast::Bear;
            let (col, len, hgt, hw, leg) = if bear { (0x4a3020, 0.19, 0.14, 0.055, 0.06) } else { (0x3a2a22, 0.21, 0.15, 0.05, 0.075) };
            for (u, v, s) in [(len * 0.35, hw * 0.7, 1.0), (len * 0.35, -hw * 0.7, -1.0), (-len * 0.35, hw * 0.7, -1.0), (-len * 0.35, -hw * 0.7, 1.0)] {
                r.pole(f.p(u + swing * s, v, 0.0), f.p(u, v, leg), 0.013, shade(col, 0.7));
            }
            bx(r, -len * 0.5, len * 0.5, hw, leg, hgt, col);
            let hu = len * 0.5;
            if bear {
                // a hump over the shoulders, a round head and two small ears
                bx(r, len * 0.05, len * 0.38, hw * 0.85, hgt - 0.01, hgt + 0.02, shade(col, 1.08));
                bx(r, hu - 0.01, hu + 0.05, hw * 0.65, hgt - 0.045, hgt + 0.005, shade(col, 0.95));
                r.ball(f.p(hu + 0.055, 0.0, hgt - 0.025), 0.012, 0x2a1a12);
                r.ball(f.p(hu + 0.01, 0.022, hgt + 0.01), 0.008, col);
                r.ball(f.p(hu + 0.01, -0.022, hgt + 0.01), 0.008, col);
            } else {
                // a pale stripe down the back, a low head and long forward-curving horns
                bx(r, -len * 0.45, len * 0.45, hw * 0.2, hgt, hgt + 0.004, 0xb8a080);
                bx(r, hu - 0.01, hu + 0.05, hw * 0.55, hgt - 0.05, hgt - 0.005, shade(col, 0.92));
                for side in [-1.0f32, 1.0] {
                    let base = f.p(hu + 0.01, side * 0.025, hgt - 0.01);
                    let out = f.p(hu + 0.01, side * 0.07, hgt + 0.01);
                    let tip = f.p(hu + 0.04, side * 0.06, hgt + 0.045);
                    r.pole(base, out, 0.004, 0xe0d4b8);
                    r.pole(out, tip, 0.003, 0xe0d4b8);
                }
            }
        }
        Beast::Seal => {
            // a sleek grey slug of a body, propped on its fore-flippers, head raised
            let col = 0x6a6e72;
            blob(r, f.p(-0.03, 0.0, 0.014), 0.045, 0.022, shade(col, 0.95), heading);
            blob(r, f.p(0.02, 0.0, 0.02), 0.04, 0.028, col, heading + 1.0);
            r.ball(f.p(0.07, 0.0, 0.045), 0.02, shade(col, 1.08));
            r.ball(f.p(0.088, 0.008, 0.05), 0.003, 0x101010);
            r.ball(f.p(0.088, -0.008, 0.05), 0.003, 0x101010);
            let paddle = if moving { phase.sin() * 0.01 } else { 0.0 };
            for side in [-1.0f32, 1.0] {
                r.tri(f.p(0.03, side * 0.03, 0.012), f.p(0.04 + paddle, side * 0.06, 0.002), f.p(0.015, side * 0.035, 0.008), shade(col, 0.8));
            }
            r.tri(f.p(-0.07, 0.0, 0.01), f.p(-0.11, 0.03, 0.004), f.p(-0.11, -0.03, 0.004), shade(col, 0.8));
        }
        Beast::Crocodile | Beast::Lizard => {
            // long and low: a scaled body on splayed legs, a long snout and a tapering tail
            let croc = kind == Beast::Crocodile;
            let (col, len, hw, hgt) = if croc { (0x4a5a32, 0.2, 0.035, 0.035) } else { (0x7a6a48, 0.11, 0.02, 0.022) };
            bx(r, -len * 0.5, len * 0.5, hw, 0.008, hgt, col);
            // a ridge of scutes down the back
            let n = if croc { 6 } else { 4 };
            for k in 0..n {
                let u = -len * 0.45 + len * 0.9 * k as f32 / (n - 1) as f32;
                r.ball(f.p(u, 0.0, hgt), hw * 0.28, shade(col, 0.8));
            }
            let hu = len * 0.5;
            bx(r, hu, hu + len * 0.35, hw * 0.6, 0.008, hgt * 0.75, shade(col, 1.05));
            r.ball(f.p(hu + 0.01, hw * 0.4, hgt * 0.9), 0.003, 0xd8c040);
            r.ball(f.p(hu + 0.01, -hw * 0.4, hgt * 0.9), 0.003, 0xd8c040);
            let wag = if moving { phase.sin() * len * 0.15 } else { 0.0 };
            r.tri(f.p(-hu, hw * 0.8, hgt * 0.6), f.p(-hu, -hw * 0.8, hgt * 0.6), f.p(-hu - len * 0.8, wag, 0.006), shade(col, 0.9));
            for (u, s) in [(len * 0.3, 1.0f32), (-len * 0.3, -1.0)] {
                for side in [-1.0f32, 1.0] {
                    r.pole(f.p(u, side * hw, hgt * 0.4), f.p(u + swing * s, side * (hw + len * 0.15), 0.0), if croc { 0.007 } else { 0.004 }, shade(col, 0.75));
                }
            }
        }
        Beast::Wolf | Beast::Hyena | Beast::Jaguar => {
            // lean hunters: a long body on four legs, the head held low and forward, a tail
            let (col, len, hgt, hw, leg) = match kind {
                Beast::Wolf => (0x7a7a76, 0.14, 0.085, 0.03, 0.055),
                Beast::Hyena => (0x9a8058, 0.13, 0.09, 0.03, 0.06),
                _ => (0xc89038, 0.16, 0.07, 0.03, 0.045),
            };
            for (u, v, s) in [(len * 0.38, hw * 0.7, 1.0), (len * 0.38, -hw * 0.7, -1.0), (-len * 0.38, hw * 0.7, -1.0), (-len * 0.38, -hw * 0.7, 1.0)] {
                r.pole(f.p(u + swing * s * 1.4, v, 0.0), f.p(u, v, leg), 0.006, shade(col, 0.7));
            }
            if kind == Beast::Hyena {
                // high shoulders sloping down to the haunches, and a dark mane
                bx(r, 0.0, len * 0.5, hw, leg, hgt + 0.01, col);
                bx(r, -len * 0.5, 0.0, hw * 0.9, leg - 0.01, hgt - 0.01, col);
                bx(r, -len * 0.1, len * 0.45, hw * 0.25, hgt + 0.01, hgt + 0.02, 0x3a2a1a);
            } else {
                bx(r, -len * 0.5, len * 0.5, hw, leg, hgt, col);
            }
            if kind == Beast::Wolf {
                // a pale belly
                bx(r, -len * 0.35, len * 0.35, hw * 0.8, leg - 0.004, leg + 0.008, 0xc8c4bc);
            }
            if kind == Beast::Jaguar {
                // rosettes down its flanks
                for k in 0..5 {
                    let u = -len * 0.4 + k as f32 * len * 0.2;
                    for side in [-1.0f32, 1.0] {
                        r.ball(f.p(u, side * hw, hgt - 0.015 - (k % 2) as f32 * 0.012), 0.006, 0x2a1a10);
                    }
                }
            }
            let hu = len * 0.5;
            let hz = if kind == Beast::Jaguar { hgt } else { hgt + 0.005 };
            bx(r, hu - 0.01, hu + 0.035, hw * 0.75, hz - 0.03, hz + 0.008, shade(col, 0.95));
            // muzzle, eyes and ears
            bx(r, hu + 0.035, hu + 0.06, hw * 0.4, hz - 0.03, hz - 0.012, shade(col, 0.85));
            r.ball(f.p(hu + 0.062, 0.0, hz - 0.02), 0.004, 0x101010);
            r.ball(f.p(hu + 0.03, 0.012, hz - 0.005), 0.003, 0xe0c040);
            r.ball(f.p(hu + 0.03, -0.012, hz - 0.005), 0.003, 0xe0c040);
            for side in [-1.0f32, 1.0] {
                let ear = if kind == Beast::Wolf { 0.028 } else { 0.016 };
                r.tri(
                    f.p(hu, side * 0.006, hz + 0.008),
                    f.p(hu + 0.012, side * 0.016, hz + 0.008),
                    f.p(hu + 0.004, side * 0.013, hz + 0.008 + ear),
                    shade(col, 0.8),
                );
            }
            let wag = if moving { phase.sin() * 0.012 } else { 0.0 };
            let (tail, droop) = match kind {
                Beast::Jaguar => (0.12, 0.02),
                Beast::Wolf => (0.07, -0.03),
                _ => (0.05, -0.02),
            };
            r.pole(f.p(-hu, 0.0, hgt - 0.01), f.p(-hu - tail, wag, hgt - 0.01 + droop), 0.006, shade(col, 0.9));
        }
        Beast::Elk => {
            // a big dark deer: humped shoulders, a long head with a hanging bell, broad flat antlers
            let col = 0x4a3a2a;
            let (len, hgt, hw, leg) = (0.18, 0.16, 0.04, 0.1);
            for (u, v, s) in [(len * 0.36, hw * 0.7, 1.0), (len * 0.36, -hw * 0.7, -1.0), (-len * 0.36, hw * 0.7, -1.0), (-len * 0.36, -hw * 0.7, 1.0)] {
                r.pole(f.p(u + swing * s * 1.4, v, 0.0), f.p(u, v, leg), 0.007, 0x8a7a68);
            }
            bx(r, -len * 0.5, len * 0.5, hw, leg, hgt, col);
            bx(r, len * 0.1, len * 0.45, hw * 0.85, hgt - 0.01, hgt + 0.025, shade(col, 1.08));
            let hu = len * 0.5;
            r.pole(f.p(hu - 0.01, 0.0, hgt), f.p(hu + 0.02, 0.0, hgt + 0.03), 0.016, col);
            bx(r, hu + 0.01, hu + 0.075, hw * 0.5, hgt + 0.005, hgt + 0.04, shade(col, 0.92));
            r.pole(f.p(hu + 0.03, 0.0, hgt + 0.005), f.p(hu + 0.03, 0.0, hgt - 0.03), 0.006, shade(col, 0.8));
            r.ball(f.p(hu + 0.078, 0.0, hgt + 0.02), 0.006, 0x1a1210);
            for side in [-1.0f32, 1.0] {
                let base = f.p(hu + 0.02, side * 0.012, hgt + 0.04);
                let palm = f.p(hu + 0.0, side * 0.06, hgt + 0.06);
                r.pole(base, palm, 0.004, 0xd8c8a0);
                r.tri(palm, f.p(hu - 0.03, side * 0.1, hgt + 0.09), f.p(hu + 0.03, side * 0.095, hgt + 0.085), 0xd8c8a0);
            }
        }
        Beast::Crab => {
            blob(r, f.p(0.0, 0.0, 0.012), 0.022, 0.012, 0xc4442a, heading);
            for side in [-1.0f32, 1.0] {
                r.pole(f.p(0.01, side * 0.015, 0.01), f.p(0.032 + swing.abs(), side * 0.03, 0.014), 0.004, 0xd85a38);
                r.ball(f.p(0.035 + swing.abs(), side * 0.032, 0.015), 0.007, 0xd85a38);
                for k in 0..3 {
                    let u = -0.012 + k as f32 * 0.01;
                    r.line(f.p(u, side * 0.015, 0.008), f.p(u - 0.004, side * 0.034, 0.0), 0xb83a24);
                }
            }
        }
    }
}
