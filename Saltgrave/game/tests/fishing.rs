//! Fishing: shoals come up while you sail, you anchor on one, the crew's lines bring fish in,
//! and the captain's rod rewards a quick strike.

use saltgrave::fishing::{Rod, Shoal, BITE_WINDOW, SHOAL_R};
use saltgrave::items::Item;
use saltgrave::ship::{tile_of, HullKind};
use saltgrave::skills::Skill;
use saltgrave::world::{Work, World};
use sg_engine::math::{v2, Dir8, Vec2};

fn quiet(w: &mut World) {
    let pid = w.player;
    w.ships.retain(|s| s.id == pid);
    w.ais.clear();
    w.spawn_cd = u32::MAX;
    w.hauler_cd = u32::MAX;
    w.band_cd = u32::MAX;
    w.monsters.kraken = false;
}

/// Open water out in the Reaches, clear of land, with room to sail about.
fn open_water(w: &World) -> Vec2 {
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.3;
    let c = w.terrain.center();
    for k in 0..720 {
        let p = c + sg_engine::math::angle_vec(k as f32 / 720.0 * std::f32::consts::TAU) * r;
        let (x, y) = (p.x as i32, p.y as i32);
        let clear = (-6..=6).all(|dy| (-6..=6).all(|dx| w.terrain.passable(x + dx, y + dy, true) && w.terrain.current_at(x + dx, y + dy).is_none()));
        if clear && w.terrain.island_near(p, 8.0).is_none() && !w.in_storm(p) && w.fits(HullKind::Cutter, tile_of(p), Dir8::N) {
            return p;
        }
    }
    panic!("no open water");
}

fn put(w: &mut World, p: Vec2) {
    let pid = w.player;
    let s = w.ship_mut(pid).unwrap();
    s.pos = tile_of(p);
    s.prev_pos = s.pos;
    s.facing = Dir8::N;
    s.prev_facing = Dir8::N;
    s.sail = 0;
    s.move_acc = 0.0;
    s.hold = saltgrave::items::Inv::new();
}

/// A world with your cutter lying in open water and a shoal right under her.
fn at_a_shoal(kind: Shoal) -> (World, u32) {
    let mut w = World::new(5);
    quiet(&mut w);
    w.fishery.enabled = false;
    let p = open_water(&w);
    put(&mut w, p);
    let c = w.player_ship().unwrap().center();
    let id = w.spawn_fishing_spot(c + v2(0.5, 0.0), kind);
    (w, id)
}

#[test]
fn shoals_come_up_while_sailing() {
    let mut w = World::new(9);
    quiet(&mut w);
    let p = open_water(&w);
    put(&mut w, p);
    w.ship_mut(w.player).unwrap().sail = 1;
    let mut seen = 0;
    for k in 0..900 {
        // tack about so we stay in open water
        w.intent.turn = if k % 40 < 2 { 1 } else { 0 };
        w.step();
        seen = seen.max(w.fishery.spots.iter().filter(|s| s.live()).count());
        let c = w.player_ship().unwrap().center();
        for s in &w.fishery.spots {
            assert!(s.pos.dist(c) < 120.0, "shoals come up near you");
            assert!(w.terrain.passable(s.pos.x as i32, s.pos.y as i32, false), "shoals are on the water");
        }
    }
    assert!(seen >= 1, "at least one shoal came up in nine minutes of sailing");
    assert!(seen <= saltgrave::fishing::MAX_SHOALS);
}

#[test]
fn anchoring_on_a_shoal_puts_the_crew_lines_over() {
    let (mut w, id) = at_a_shoal(Shoal::Mackerel);
    let pid = w.player;
    w.intent.work = true;
    w.step();
    assert_eq!(w.work, Some(Work::Shoal(id)));
    let an = w.fishery.anchored(pid).copied().expect("anchored");
    assert!(an.lines >= 1);
    assert_eq!(w.player_ship().unwrap().sail, 0);
    let stock0 = w.fishery.spot(id).unwrap().stock;
    let start = w.player_ship().unwrap().pos;
    for _ in 0..60 {
        w.step();
    }
    let fish = w.player_ship().unwrap().hold.get(Item::Fish);
    assert!(fish >= 5, "the crew brought in {fish} fish in 36 s");
    assert!(w.fishery.spot(id).map(|s| s.stock).unwrap_or(0) < stock0, "the shoal thins out");
    assert!(w.captain.skills.xp[Skill::Fishing as usize] > 0);
    assert_eq!(w.player_ship().unwrap().pos, start, "she rides to her anchor: no leeway");
    // fishing a shoal beats fishing open water
    let mut w2 = World::new(5);
    quiet(&mut w2);
    w2.fishery.enabled = false;
    let p = open_water(&w2);
    put(&mut w2, p);
    w2.intent.work = true;
    for _ in 0..61 {
        w2.step();
    }
    assert_eq!(w2.work, Some(Work::Fish));
    let plain = w2.player_ship().unwrap().hold.get(Item::Fish);
    assert!(fish > plain * 2, "a shoal is far better than open water ({fish} vs {plain}, {} lines)", an.lines);
}

#[test]
fn setting_sail_weighs_anchor() {
    let (mut w, _) = at_a_shoal(Shoal::Mackerel);
    let pid = w.player;
    w.intent.work = true;
    w.step();
    assert!(w.fishery.anchored(pid).is_some());
    w.intent.sail = 1;
    w.step();
    assert!(w.work.is_none());
    assert!(w.fishery.anchor.is_none(), "anchor's aweigh");
    // and [G] again does too
    let (mut w, _) = at_a_shoal(Shoal::Mackerel);
    w.intent.work = true;
    w.step();
    w.intent.work = true;
    w.step();
    assert!(w.fishery.anchor.is_none());
}

#[test]
fn a_shoal_fishes_out_and_the_gulls_move_on() {
    let (mut w, id) = at_a_shoal(Shoal::Mackerel);
    w.intent.work = true;
    w.step();
    for _ in 0..1500 {
        // land the catch as it comes in, so the hold never fills
        let pid = w.player;
        w.ship_mut(pid).unwrap().hold = saltgrave::items::Inv::new();
        w.step();
        if w.work.is_none() {
            break;
        }
    }
    assert!(w.work.is_none(), "fished out");
    assert!(w.fishery.anchor.is_none());
    assert!(w.fishery.spot(id).map(|s| !s.live()).unwrap_or(true));
    for _ in 0..12 {
        w.step();
    }
    assert!(w.fishery.spot(id).is_none(), "gone once the gulls have scattered");
}

#[test]
fn deep_shoals_need_fishing_level() {
    let (mut w, _) = at_a_shoal(Shoal::Swordfish);
    w.intent.work = true;
    w.step();
    assert!(w.work.is_none(), "a level-1 angler can't work a swordfish shoal");
    assert!(w.fishery.anchor.is_none());
    w.captain.skills.xp[Skill::Fishing as usize] = saltgrave::skills::xp_for_level(Shoal::Swordfish.level());
    w.intent.work = true;
    w.step();
    assert!(w.fishery.anchor.is_some());
}

/// Lie at anchor until the captain's float goes under; returns false if it never does.
fn wait_for_bite(w: &mut World) -> bool {
    for _ in 0..60 {
        w.step();
        if matches!(w.fishery.rod, Rod::Bite(_)) {
            return true;
        }
    }
    false
}

#[test]
fn the_captain_strikes_and_lands_a_big_one() {
    let (mut w, _) = at_a_shoal(Shoal::Tuna);
    w.captain.skills.xp[Skill::Fishing as usize] = saltgrave::skills::xp_for_level(5);
    w.intent.work = true;
    w.step();
    // only the captain fishes here: no crew lines, so the count is the rod's alone
    w.fishery.anchor.as_mut().unwrap().lines = 0;
    w.intent.rod = true;
    w.step();
    assert!(matches!(w.fishery.rod, Rod::Cast(_)), "line in the water");
    assert!(wait_for_bite(&mut w), "something bit");
    let before = w.player_ship().unwrap().hold.get(Item::Fish);
    w.intent.rod = true;
    w.step();
    let got = w.player_ship().unwrap().hold.get(Item::Fish) - before;
    assert!(got >= Shoal::Tuna.yield_each() * 2, "the captain's fish is worth two crew catches (got {got})");
    assert_eq!(w.fishery.landed, w.tick);
    assert!(matches!(w.fishery.rod, Rod::Cast(_)), "baited and cast again");
    // too slow, and it throws the hook
    assert!(wait_for_bite(&mut w));
    let before = w.player_ship().unwrap().hold.get(Item::Fish);
    for _ in 0..=BITE_WINDOW {
        w.step();
    }
    assert_eq!(w.player_ship().unwrap().hold.get(Item::Fish), before, "it got away");
    // [R] while waiting reels in (back to the helm)
    if !matches!(w.fishery.rod, Rod::Cast(_)) {
        w.step();
    }
    w.intent.rod = true;
    w.step();
    assert_eq!(w.fishery.rod, Rod::Stowed);
}

#[test]
fn the_rod_needs_the_anchor_down_over_a_shoal() {
    let (mut w, id) = at_a_shoal(Shoal::Mackerel);
    w.intent.rod = true;
    w.step();
    assert_eq!(w.fishery.rod, Rod::Stowed);
    // a shoal out of reach can't be anchored on
    let far = w.fishery.spot(id).unwrap().pos + v2(SHOAL_R * 3.0, 0.0);
    w.fishery.spots.iter_mut().for_each(|s| s.pos = far);
    w.intent.work = true;
    w.step();
    assert_eq!(w.work, Some(Work::Fish), "no shoal here: plain fishing over the side");
}

#[test]
fn shoals_do_not_change_the_rest_of_the_simulation() {
    let run = |fish: bool| {
        let mut w = World::new(42);
        w.fishery.enabled = fish;
        let _ = w.courier_out();
        for k in 0..800 {
            w.intent.turn = if k % 9 == 0 { 1 } else { 0 };
            w.intent.sail = if k % 50 == 0 { 1 } else { 0 };
            w.intent.fire_auto = k % 11 == 0;
            w.step();
        }
        w.ships.iter().map(|s| (s.id, s.pos, s.facing.0, (s.hull_hp * 10.0) as i32)).collect::<Vec<_>>()
    };
    assert_eq!(run(true), run(false));
}

#[test]
fn sharks_come_to_a_ship_fishing_and_take_fish_off_the_lines() {
    use saltgrave::sealife::Kind;
    let (mut w, id) = at_a_shoal(Shoal::Mackerel);
    w.intent.work = true;
    w.step();
    assert!(w.fishery.anchor.is_some());
    // keep the shoal stocked and the hold empty so the work runs on
    let mut sharks = 0;
    let mut took = false;
    for _ in 0..3000 {
        if let Some(s) = w.fishery.spots.iter_mut().find(|s| s.id == id) {
            s.stock = s.stock.max(20);
            s.ttl = s.ttl.max(100);
        }
        let pid = w.player;
        w.ship_mut(pid).unwrap().hold = saltgrave::items::Inv::new();
        w.step();
        sharks = sharks.max(w.sealife.iter().filter(|c| c.kind == Kind::Shark).count());
        if w.events.iter().any(|e| matches!(e, saltgrave::events::Event::Msg(t, _) if t.contains("shark tears"))) {
            took = true;
            break;
        }
    }
    assert!(sharks >= 1, "sharks gather round a ship fishing");
    assert!(took, "and one takes a fish off a line");
}

#[test]
fn the_fishing_anchor_is_the_anchor() {
    let (mut w, _) = at_a_shoal(Shoal::Mackerel);
    let pid = w.player;
    w.intent.work = true;
    w.step();
    assert!(w.fishery.anchored(pid).is_some());
    assert!(w.at_anchor(pid), "anchored to fish is anchored");
    // so you can go over the side while the crew fish...
    w.leave_helm().unwrap();
    let c = w.player_ship().unwrap().center();
    w.go_overboard(c + v2(0.6, 0.0)).expect("over the side at the fishing anchor");
    w.climb_aboard();
    // ...and [K] weighs it, bringing the lines in
    w.take_helm();
    w.toggle_anchor().unwrap();
    w.step();
    assert!(w.work.is_none());
    assert!(w.fishery.anchor.is_none());
    assert!(!w.at_anchor(pid));
}
