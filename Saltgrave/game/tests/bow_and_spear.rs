//! The bow and the spear: a spear thrown ashore (R) and picked back up, arrows and spears you
//! can see in flight, and both weapons in a fight on deck (a boarding or a mutiny).

use saltgrave::crew::{Mutineer, REACH, SPEAR_DECK_REACH};
use saltgrave::events::Missile;
use saltgrave::forage::Thing;
use saltgrave::gear::{Kit, BOW_REACH, PICK_UP_REACH, SPEAR_REACH, SPEAR_THROW_REACH, THROW_DMG};
use saltgrave::items::{Inv, Item};
use saltgrave::ship::{Faction, HullKind};
use saltgrave::world::{Event, World};
use sg_engine::math::{v2, Dir8};

fn give(w: &mut World, t: Thing, n: usize) {
    for _ in 0..n {
        w.captain.pack.slots.push(t);
    }
}

/// A beast with some fight in its hide (more than one thrown spear's worth).
fn tough_beast(w: &World) -> usize {
    w.land.animals.iter().position(|a| a.dead_until.is_none() && a.kind.hp() > 3).expect("a beast tougher than a spear's throw")
}

/// Somewhere just beyond a thrust and inside a throw of animal `i`.
fn in_a_throw(w: &World, i: usize) -> sg_engine::math::Vec2 {
    w.land.animals[i].pos + v2((SPEAR_REACH + SPEAR_THROW_REACH) * 0.5, 0.0)
}

#[test]
fn a_thrown_spear_reaches_past_a_thrust_and_strikes_harder() {
    let mut w = World::new(7);
    let i = tough_beast(&w);
    let from = in_a_throw(&w, i);
    assert!(w.spear_throw_target(from).is_none(), "nothing to throw without a spear");
    assert!(w.throw_spear(i, from).is_err());
    give(&mut w, Thing::Spear, 40);
    assert!(w.hunt_kit(i, from).is_none(), "out of a thrust's reach");
    assert!(w.spear_throw_target(from).is_some(), "but in a throw");
    let k = Kit::of(Thing::Spear).unwrap();
    // throw till one lands: it takes the spear's blow and the throw's on top
    let mut landed = false;
    for _ in 0..30 {
        let hp = w.land.animals[i].hp;
        let h = w.throw_spear(i, from).expect("in a throw");
        if h.hit && !h.killed {
            assert_eq!(hp - w.land.animals[i].hp, k.dmg + THROW_DMG);
            landed = true;
            break;
        }
    }
    assert!(landed, "a spear lands in thirty throws");
    // too far even to throw
    let far = w.land.animals[i].pos + v2(SPEAR_THROW_REACH * 1.5, 0.0);
    assert!(w.throw_spear(i, far).is_err());
}

#[test]
fn a_spear_that_does_not_kill_lies_where_it_fell_as_worn_as_it_went() {
    let mut w = World::new(7);
    let i = tough_beast(&w);
    let from = in_a_throw(&w, i);
    give(&mut w, Thing::Spear, 1);
    w.captain.pack.wear.insert(Thing::Spear, 5);
    w.events.clear();
    let h = w.throw_spear(i, from).expect("in a throw");
    assert!(!h.killed, "one throw doesn't bring a tough beast down");
    assert_eq!(w.captain.pack.count(Thing::Spear), 0, "it left your hand");
    assert_eq!(w.land.dropped.len(), 1, "it's lying out there");
    let d = w.land.dropped[0].clone();
    assert_eq!((d.thing, d.wear), (Thing::Spear, 6), "the throw took a use");
    assert!(d.pos.dist(w.land.animals[i].pos) < 0.5, "it came down by the beast");
    // you see it fly
    assert!(w.events.iter().any(|e| matches!(e, Event::Missile { kind: Missile::Spear, .. })));
    // walk over and pick it up: it's the same spear
    assert_eq!(w.dropped_near(d.pos + v2(PICK_UP_REACH * 0.5, 0.0), PICK_UP_REACH), Some(0));
    assert!(w.dropped_near(d.pos + v2(PICK_UP_REACH * 2.0, 0.0), PICK_UP_REACH).is_none());
    w.pick_up_dropped(0).expect("picked up");
    assert!(w.land.dropped.is_empty());
    assert_eq!(w.captain.pack.count(Thing::Spear), 1);
    assert_eq!(w.captain.pack.wear.get(&Thing::Spear), Some(&6));
    // a dropped spear is saved with the shore
    let i2 = tough_beast(&w);
    let from2 = in_a_throw(&w, i2);
    w.throw_spear(i2, from2).expect("in a throw");
    let l = World::load_bytes(&w.save_bytes()).expect("the save loads");
    assert_eq!(l.land.dropped, w.land.dropped);
}

#[test]
fn a_spare_spear_comes_out_fresh_and_a_kill_gives_the_spear_back() {
    let mut w = World::new(7);
    let i = w.land.animals.iter().position(|a| a.dead_until.is_none() && a.kind.hide() > 0).unwrap();
    let from = in_a_throw(&w, i);
    give(&mut w, Thing::Spear, 2);
    w.captain.pack.wear.insert(Thing::Spear, 10);
    let h = w.throw_spear(i, from).unwrap();
    // the worn one went; the spare in your hand is fresh
    if !h.killed {
        assert_eq!(w.captain.pack.count(Thing::Spear), 1);
        assert_eq!(w.captain.pack.wear.get(&Thing::Spear), None);
        assert_eq!(w.land.dropped[0].wear, 11);
    }
    // keep throwing (and fetching) till it's down: the killing spear comes back to your pack
    let mut killed = h.killed;
    for _ in 0..60 {
        if killed {
            break;
        }
        while let Some(k) = w.land.dropped.iter().position(|_| true) {
            w.pick_up_dropped(k).unwrap();
        }
        killed = w.throw_spear(i, from).unwrap().killed;
    }
    assert!(killed, "brought down with thrown spears");
    while let Some(k) = w.land.dropped.iter().position(|_| true) {
        w.pick_up_dropped(k).unwrap();
    }
    assert_eq!(w.captain.pack.count(Thing::Spear), 2, "both spears back in hand");
    assert!(w.captain.pack.count(Thing::Meat) > 0, "and the meat");
}

#[test]
fn a_spear_on_its_last_use_shatters_when_thrown() {
    let mut w = World::new(7);
    let i = tough_beast(&w);
    let from = in_a_throw(&w, i);
    give(&mut w, Thing::Spear, 1);
    let max = saltgrave::tools::uses(Thing::Spear).unwrap();
    w.captain.pack.wear.insert(Thing::Spear, max - 1);
    w.throw_spear(i, from).unwrap();
    assert_eq!(w.captain.pack.count(Thing::Spear), 0);
    assert!(w.land.dropped.is_empty(), "nothing left to pick up");
}

#[test]
fn arrows_and_bolas_are_seen_in_flight() {
    let mut w = World::new(7);
    let i = tough_beast(&w);
    let at = w.land.animals[i].pos;
    give(&mut w, Thing::Bow, 1);
    w.captain.pack.quiver = 5;
    w.events.clear();
    let from = at + v2(BOW_REACH * 0.7, 0.0);
    w.hunt(i, from).unwrap();
    let flew = w.events.iter().find_map(|e| match e {
        Event::Missile { from: f, to, kind: Missile::Arrow, .. } => Some((*f, *to)),
        _ => None,
    });
    let (f, to) = flew.expect("an arrow in the air");
    assert!(f.xy().dist(from) < 1e-3, "loosed from where you stand");
    assert!(to.xy().dist(at) < 0.4, "toward the beast");
    assert!(f.z > to.z - 0.2, "from chest height");
}

// ------------------------------------------------------------------------ on deck

fn quiet(w: &mut World) {
    let pid = w.player;
    w.ships.retain(|s| s.id == pid);
    w.ais.clear();
    w.spawn_cd = u32::MAX;
    w.hauler_cd = u32::MAX;
    w.band_cd = u32::MAX;
}

/// A clear Deep spot far from everything, for staging fights.
fn deep_spot(w: &World, kind: HullKind) -> (i32, i32) {
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.3;
    let c = w.terrain.center();
    for k in 0..256 {
        let ang = k as f32 / 256.0 * std::f32::consts::TAU;
        for j in 0..6 {
            let p = c + sg_engine::math::angle_vec(ang) * (r + j as f32 * 9.0);
            let (x, y) = (p.x as i32, p.y as i32);
            let ok = (-4..=4).all(|dy| (-4..=4).all(|dx| w.terrain.passable(x + dx, y + dy, true) && w.terrain.current_at(x + dx, y + dy).is_none()));
            let t = w.tile_at(sg_engine::math::v2(x as f32 + 0.5, y as f32 + 0.5));
            if ok && w.fits(kind, t, Dir8::N) && w.terrain.sd_at(p) > 12.0 && !w.in_storm(p) {
                return t;
            }
        }
    }
    panic!("no deep spot");
}

/// You've just boarded a slowed merchant manned by `crew`, and the fight on deck is on.
fn boarded(seed: u64, crew: f32) -> (World, u32) {
    let mut w = World::new(seed);
    quiet(&mut w);
    let p = deep_spot(&w, HullKind::Sloop);
    let pid = w.player;
    {
        let s = w.ship_mut(pid).unwrap();
        s.pos = p;
        s.prev_pos = p;
        s.facing = Dir8::N;
        s.prev_facing = Dir8::N;
    }
    let id = w.spawn_ship(HullKind::Sloop, Faction::Merchant, "Test Prize", "Testy", (p.0 + 7, p.1), Dir8::N);
    w.ais.retain(|a| a.ship != id);
    let s = w.ship_mut(id).unwrap();
    s.crew = crew;
    s.sail = 0;
    s.hold = Inv::with(&[(Item::Iron, 20)]);
    w.intent.board = true;
    w.step();
    assert!(w.deck_fight().is_some(), "fighting for her deck");
    (w, id)
}

fn men(w: &World) -> Vec<Mutineer> {
    w.deck_fight().unwrap().fight.as_ref().unwrap().melee.men.clone()
}

#[test]
fn arrows_cut_boarders_down_before_they_reach_you() {
    let (mut w, _) = boarded(2, 8.0);
    give(&mut w, Thing::Bow, 1);
    w.captain.pack.quiver = 20;
    let hp0: f32 = men(&w).iter().map(|m| m.hp).sum();
    // loose an arrow every tick they're still coming on
    let mut shots = 0;
    while men(&w).iter().filter(|m| m.up()).all(|m| m.dist > REACH) {
        w.intent.shoot = true;
        w.step();
        shots += 1;
        if w.deck_fight().is_none() || shots > 6 {
            break;
        }
    }
    assert!(w.captain.pack.quiver < 20, "arrows spent");
    let after = if w.deck_fight().is_some() { men(&w) } else { Vec::new() };
    let hp1: f32 = after.iter().map(|m| m.hp).sum();
    assert!(after.is_empty() || hp1 < hp0, "they're hurt before they close: {} -> {}", hp0, hp1);
    assert!(after.iter().any(|m| m.shafts > 0) || after.is_empty(), "arrows stuck in them");
}

#[test]
fn no_arrows_no_shot_on_deck() {
    let (mut w, _) = boarded(2, 8.0);
    give(&mut w, Thing::Bow, 1);
    w.captain.pack.quiver = 0;
    let hp0: f32 = men(&w).iter().map(|m| m.hp).sum();
    w.intent.shoot = true;
    w.step();
    let hp1: f32 = men(&w).iter().map(|m| m.hp).sum();
    assert_eq!(hp0, hp1);
    let last = &w.deck_fight().unwrap().fight.as_ref().unwrap().melee.last;
    assert!(last.contains("quiver"), "{}", last);
}

#[test]
fn a_spear_reaches_a_man_your_cutlass_cannot() {
    let (mut w, _) = boarded(2, 8.0);
    // bring the first man to just past a cutlass's length
    let set = |w: &mut World| {
        let pid = w.player;
        let b = w.boardings.iter_mut().find(|b| b.a == pid).unwrap();
        let mt = &mut b.fight.as_mut().unwrap().melee;
        mt.men[0].dist = REACH + 0.4 + SPEAR_DECK_REACH * 0.5;
        mt.swing_cd = 0;
        for m in mt.men.iter_mut().skip(1) {
            m.dist = 20.0;
        }
    };
    set(&mut w);
    w.intent.strike = true;
    w.step();
    let last = w.deck_fight().unwrap().fight.as_ref().unwrap().melee.last.clone();
    assert!(last.contains("air"), "a cutlass doesn't reach: {}", last);
    give(&mut w, Thing::Spear, 1);
    let mut struck = false;
    for _ in 0..12 {
        set(&mut w);
        w.intent.strike = true;
        w.step();
        if w.deck_fight().is_none() {
            break;
        }
        struck |= w.deck_fight().unwrap().fight.as_ref().unwrap().melee.struck;
        if struck {
            break;
        }
    }
    assert!(struck, "the spear takes him before he closes");
    assert!(w.captain.pack.wear.get(&Thing::Spear).copied().unwrap_or(0) > 0, "and it wears");
}

#[test]
fn a_spear_thrown_on_deck_is_yours_again_when_you_hold_it() {
    for seed in [2, 5, 9] {
        let (mut w, id) = boarded(seed, 8.0);
        give(&mut w, Thing::Spear, 1);
        w.intent.throw = true;
        w.step();
        if w.deck_fight().is_some() {
            assert_eq!(w.captain.pack.count(Thing::Spear), 0, "seed {}: it left your hand", seed);
        }
        // fight the rest out with the cutlass
        let mut t = 0;
        while let Some(b) = w.deck_fight() {
            assert!(t < 600, "the fight ends");
            let raised = b.fight.as_ref().unwrap().melee.men.iter().any(|m| m.up() && m.windup);
            w.intent.guard = raised;
            w.intent.strike = !raised;
            w.step();
            t += 1;
        }
        if w.ship(id).is_some_and(|s| s.faction == Faction::Player) {
            assert_eq!(w.captain.pack.count(Thing::Spear), 1, "seed {}: picked up off her deck", seed);
            assert!(w.captain.pack.wear.get(&Thing::Spear).copied().unwrap_or(0) >= 1);
        }
    }
}

#[test]
fn a_fight_with_a_spear_thrown_saves_and_loads() {
    let (mut w, _) = boarded(5, 12.0);
    give(&mut w, Thing::Spear, 1);
    w.intent.throw = true;
    w.step();
    let Some(b) = w.deck_fight() else { return };
    let thrown = b.fight.as_ref().unwrap().melee.thrown.clone();
    let l = World::load_bytes(&w.save_bytes()).expect("the save loads");
    let lb = l.deck_fight().expect("still fighting");
    assert_eq!(lb.fight.as_ref().unwrap().melee.thrown, thrown);
    assert!(l.save_bytes() == w.save_bytes(), "the loaded game saves the same bytes");
}
