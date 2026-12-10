//! Your shipmates on screen: about the deck, at work ashore, coming aft in a mutiny, and their
//! panel on the HUD (see `crate::crew`).

use super::hud::{bar, panel, DIM, GOLD, GREEN, INK, RED};
use super::models::coats;
use super::models::{figure_pose, helm_spot, Frame};
use super::r3::R3;
use super::SCREEN_W;
use crate::crew::{Mutiny, Order, MUTINEER_HP, REACH, SATIETY_MAX, YOU_HP};
use crate::ship::Ship;
use crate::world::World;
use sg_engine::math::Vec3;
use sg_engine::Canvas;

/// Boarders' shirts, by man.
const BOARDER_SHIRTS: [u32; 6] = [0xc8bca0, 0x8a6a4a, 0x6a7a8a, 0xb0a070, 0x7a5a5a, 0xd8d0bc];
/// Mutineers' sashes.
const MUTINY_SASH: u32 = 0xa01818;
const MATE_SASH: u32 = 0x2f6fd0;
/// A metre in world units.
const M: f32 = 0.1;

/// The hands aboard your ship: at their stations, or coming aft at you with cutlasses.
pub fn draw_on_deck(r: &mut R3, f: &Frame, s: &Ship, w: &World, time: f32) {
    if s.id != w.player || s.is_longboat() {
        return;
    }
    let (_, hz) = helm_spot(s.kind);
    if let Some(mt) = &w.crew.mutiny {
        draw_fight(r, f, s, mt, |k| w.crew.mates.get(k).map(|m| (m.shirt, MUTINY_SASH)), time);
        return;
    }
    if let Some(b) = w.deck_fight() {
        // boarders over the rail (or your hands' foes on hers), coming at you at the wheel
        let foe = if b.a == s.id { b.b } else { b.a };
        let sash = w.ship(foe).map(|o| coats(o.faction).1).unwrap_or(MUTINY_SASH);
        let mt = &b.fight.as_ref().unwrap().melee;
        draw_fight(r, f, s, mt, |k| Some((BOARDER_SHIRTS[k % BOARDER_SHIRTS.len()], sash)), time);
        return;
    }
    for (k, mate) in w.crew.mates.iter().enumerate() {
        if mate.ashore.is_some() {
            continue;
        }
        let (u, v) = World::mate_deck_spot(s.kind, k);
        let face = if k == 0 { (1.0, 0.0) } else { (0.2, 1.0) };
        let lean = if mate.hungry() { 0.3 } else { 0.0 };
        figure_pose(r, f, u, v, hz.min(s.spec().freeboard), face, mate.shirt, MATE_SASH, false, 1.0, time * 1.3 + k as f32 * 2.1, 0.0, 0.0, lean);
    }
}

/// Men coming aft at you with cutlasses, and your own blade: a mutiny or a boarding.
/// `look(m.mate)` gives each man's shirt and sash.
fn draw_fight(r: &mut R3, f: &Frame, s: &Ship, mt: &Mutiny, look: impl Fn(usize) -> Option<(u32, u32)>, time: f32) {
    let (hu, hz) = helm_spot(s.kind);
    let a = s.spec().length * 0.5;
    for (k, m) in mt.men.iter().enumerate() {
        let Some((shirt, sash)) = look(m.mate) else { continue };
        // drawn a pace clear of the wheel so you can see them come at you over it
        let side = if k % 2 == 0 { 0.08 } else { -0.08 };
        let u = (hu + 0.16 + m.dist * M).min(a * 0.8);
        draw_shafts(r, f, u, side, hz, m.shafts, !m.up());
        if !m.up() {
            // down on the planks, blade thrown away
            figure_pose(r, f, u, side, hz, (-1.0, 0.0), shirt, sash, false, 0.95, time, 0.0, 0.0, 0.9);
            continue;
        }
        let moving = if m.dist > REACH { 1.0 } else { 0.0 };
        let lean = if m.stagger > 0 {
            -0.25
        } else if m.windup {
            0.35
        } else {
            0.1
        };
        figure_pose(r, f, u, side, hz, (-1.0, 0.0), shirt, sash, false, 1.0, time, time * 9.0 + k as f32, moving, lean);
        // the cutlass: raised high when he's about to swing
        let grip = f.p(u - 0.02, side + 0.035, hz + 0.1);
        let tip = if m.windup { f.p(u - 0.01, side + 0.05, hz + 0.24) } else { f.p(u - 0.09, side + 0.04, hz + 0.12) };
        r.pole(grip, tip, 0.004, 0xd8dce0);
        r.ball(grip, 0.008, 0x3a2414);
    }
    // your own blade, flashing when it lands
    let grip = f.p(hu + 0.02, -0.04, hz + 0.1);
    let tip = if mt.struck {
        f.p(hu + 0.14, -0.02, hz + 0.1)
    } else if mt.guard {
        f.p(hu + 0.05, 0.03, hz + 0.2)
    } else {
        f.p(hu + 0.1, -0.05, hz + 0.16)
    };
    r.pole(grip, tip, 0.004, if mt.struck { 0xffffff } else { 0xd8dce0 });
}

/// Arrows and spears stuck in a man at (u, side) on the deck: shafts slanting back toward you,
/// fletched, or standing up out of him where he lies.
fn draw_shafts(r: &mut R3, f: &Frame, u: f32, side: f32, hz: f32, n: u8, down: bool) {
    for k in 0..n.min(4) {
        let o = k as f32;
        let dv = (o - 1.5) * 0.012;
        let (at, tail) = if down {
            (f.p(u + 0.02 - o * 0.03, side + dv, hz + 0.02), f.p(u + 0.0 - o * 0.03, side + dv * 2.0, hz + 0.12))
        } else {
            let z = hz + 0.13 - o * 0.025;
            (f.p(u - 0.01, side + dv, z), f.p(u - 0.09, side + dv * 2.0, z + 0.025))
        };
        r.pole(at, tail, 0.0025, 0x8a6a42);
        r.ball(tail, 0.006, 0xe8e2d2);
    }
}

/// Hands at work ashore: walking to stones, crouched knapping them.
pub fn draw_ashore(r: &mut R3, w: &World, alpha: f32, time: f32, ground: impl Fn(sg_engine::math::Vec2) -> f32) {
    for (k, mate) in w.crew.mates.iter().enumerate() {
        let Some(sh) = &mate.ashore else { continue };
        let p = sh.prev + (sh.pos - sh.prev) * alpha;
        let at = Vec3::from2(p, ground(p));
        let moving = if sh.pos.dist(sh.prev) > 1e-4 { 1.0 } else { 0.0 };
        let f = Frame::flat(at, sh.heading);
        let lean = if sh.knap > 0 { 0.55 } else { 0.0 };
        figure_pose(r, &f, 0.0, 0.0, 0.0, (1.0, 0.0), mate.shirt, MATE_SASH, false, 1.0, time, time * 9.0 + k as f32, moving, lean);
        if sh.knap > 0 {
            // the stone in his hands, rising and falling
            let tap = (time * 8.0 + k as f32).sin().max(0.0) * 0.03;
            r.ball(f.p(0.07, 0.0, 0.05 + tap), 0.014, 0x9a968c);
        }
    }
}

/// The crew panel under the sea panel, and the fight banner in a mutiny.
pub fn hud(cv: &mut Canvas, w: &World, y: i32) {
    if let Some(mt) = &w.crew.mutiny {
        let names: Vec<&str> = mt.men.iter().map(|m| w.crew.mates.get(m.mate).map(|x| x.name.as_str()).unwrap_or("?")).collect();
        fight_panel(cv, "MUTINY", mt, &names, w);
        return;
    }
    if let Some(b) = w.deck_fight() {
        let df = b.fight.as_ref().unwrap();
        let names: Vec<&str> = df.melee.men.iter().map(|m| df.names.get(m.mate).map(|x| x.as_str()).unwrap_or("?")).collect();
        let title = if b.a == w.player { "BOARDING" } else { "REPEL BOARDERS" };
        fight_panel(cv, title, &df.melee, &names, w);
        return;
    }
    if w.crew.mates.is_empty() {
        return;
    }
    let x = 6;
    let h = 15 + w.crew.mates.len() as i32 * 9;
    panel(cv, x, y, 178, h);
    let order = match w.crew.order {
        Order::StayAboard => "with the ship",
        Order::MakeShot => "making shot",
        Order::Farm => "farming",
    };
    cv.text_sh(x + 6, y + 4, "SHIPMATES", GOLD);
    cv.text(x + 64, y + 4, &format!("{} [O]", order), DIM);
    for (k, m) in w.crew.mates.iter().enumerate() {
        let yy = y + 14 + k as i32 * 9;
        let first = m.name.split(' ').next().unwrap_or(&m.name);
        cv.fill_rect(x + 6, yy + 1, 4, 5, m.shirt);
        cv.text(x + 13, yy, first, INK);
        let f = m.satiety / SATIETY_MAX;
        let col = if m.hungry() {
            0xd04a3a
        } else if f < 0.55 {
            0xe0b040
        } else {
            0x6ad06a
        };
        bar(cv, x + 58, yy + 1, 60, 5, f, col);
        let mood = if m.ashore.is_some() { "ashore" } else { m.mood() };
        cv.text(x + 124, yy, mood, if m.hungry() { RED } else { DIM });
    }
    if w.crew.discontent >= 25.0 {
        let t = if w.crew.discontent >= 75.0 { "mutinous" } else { "grumbling" };
        cv.text(x + 124, y + 4, t, RED);
    }
}

/// The fight banner: your health, each man's, and what he's doing.
fn fight_panel(cv: &mut Canvas, title: &str, mt: &Mutiny, names: &[&str], w: &World) {
    // the bow and the spear, if you carry them, on a line of their own under the title
    let pack = &w.captain.pack;
    let mut arms = Vec::new();
    if pack.ranged().is_some() {
        arms.push(format!("[F] arrow ({})", pack.quiver));
    }
    if pack.spear().is_some() {
        arms.push("[R] throw spear".to_string());
    }
    let arms = arms.join("   ");
    let top = if arms.is_empty() { 0 } else { 10 };
    let (pw, ph) = (260, 34 + top + mt.men.len() as i32 * 10);
    let (x, yy0) = ((SCREEN_W - pw) / 2, 40);
    panel(cv, x, yy0, pw, ph);
    cv.text_sh(x + 6, yy0 + 4, title, RED);
    let keys = "[Space] swing   [Shift] guard";
    cv.text(x + pw - 6 - sg_engine::font::width(keys), yy0 + 4, keys, DIM);
    if !arms.is_empty() {
        cv.text(x + pw - 6 - sg_engine::font::width(&arms), yy0 + 14, &arms, DIM);
    }
    let yy = yy0 + top;
    cv.text(x + 6, yy + 15, "YOU", INK);
    bar(cv, x + 60, yy + 16, 120, 5, mt.you_hp / YOU_HP, 0x6ad06a);
    for (k, m) in mt.men.iter().enumerate() {
        let ty = yy + 25 + k as i32 * 10;
        let name = names.get(k).copied().unwrap_or("?");
        let first = name.split(' ').next().unwrap_or(name);
        cv.text(x + 6, ty, first, if m.up() { INK } else { DIM });
        bar(cv, x + 60, ty + 1, 120, 5, m.hp / MUTINEER_HP, 0xd04a3a);
        let (st, c) = if !m.up() {
            ("down".to_string(), DIM)
        } else if m.windup {
            ("BLADE UP!".to_string(), RED)
        } else if m.stagger > 0 {
            ("open!".to_string(), GREEN)
        } else if m.dist > REACH {
            (format!("{:.0} m off", m.dist), DIM)
        } else {
            ("on you".to_string(), GOLD)
        };
        cv.text(x + 186, ty, &st, c);
    }
    let lw = sg_engine::font::width(&mt.last);
    cv.text_sh((SCREEN_W - lw) / 2, yy0 + ph + 3, &mt.last, INK);
}
