//! Shipmates: signing on at the dock, hunger, mutiny, and the shot they make for you.

use saltgrave::crafting::{Make, Station, CRAFTS};
use saltgrave::crew::{self, Order, MATES_FROM_DOCK};
use saltgrave::forage::Thing;
use saltgrave::items::{Inv, Item};
use saltgrave::ship::{tile_of, Faction, HullKind};
use saltgrave::terrain::IslandKind;
use saltgrave::world::{Cove, DockSite, PlayerState, World};
use sg_engine::math::Dir8;

fn quiet(w: &mut World) {
    for s in w.ships.iter_mut() {
        if s.faction != Faction::Player {
            s.alive = false;
        }
    }
    w.ships.retain(|s| s.alive);
    w.band_cd = u32::MAX;
    w.spawn_cd = u32::MAX;
    w.hauler_cd = u32::MAX;
}

/// Out of the home hub with two hands aboard, all else quiet.
fn with_mates(seed: u64) -> World {
    let mut w = World::new(seed);
    w.crew.earned = true;
    let hub = w.captain.home;
    w.dock(DockSite::Hub(hub));
    w.undock();
    quiet(&mut w);
    assert_eq!(w.crew.mates.len(), MATES_FROM_DOCK);
    w
}

fn no_food(w: &mut World) {
    let pid = w.player;
    let s = w.ship_mut(pid).unwrap();
    for &(item, _) in &crew::FOODS {
        let n = s.hold.get(item);
        s.hold.take(item, n);
    }
}

#[test]
fn cannonballs_are_not_free() {
    let w = World::new(7);
    let hold = &w.player_ship().unwrap().hold;
    let home = &w.captain.storage[w.captain.home];
    for it in [Item::RoundShot, Item::ChainShot, Item::Grape] {
        assert_eq!(hold.get(it), 0, "no free {} in the hold", it.name());
        assert_eq!(home.get(it), 0, "no free {} in storage", it.name());
    }
    // ...but you can knap your own from stones, by hand
    let by_hand = |it: Item| CRAFTS.iter().find(|r| r.at == Station::Hand && matches!(r.make, Make::Thing(Thing::Goods(i), _) if i == it));
    let r = by_hand(Item::RoundShot).expect("a round shot recipe");
    assert!(r.cost.iter().all(|(t, _)| *t == Thing::Stone));
    assert!(matches!(r.make, Make::Thing(_, n) if n as usize == crew::hand_yield(Thing::Goods(Item::RoundShot)) && n >= 2));
    assert!(by_hand(Item::Grape).is_some());
}

#[test]
fn two_hands_sign_on_once_you_have_built_a_ship() {
    let mut w = World::new(7);
    let hub = w.captain.home;
    w.dock(DockSite::Hub(hub));
    w.undock();
    assert!(w.crew.mates.is_empty(), "no hands for the free starter cutter");
    // build a cutter at the slip
    w.captain.storage[hub].add(Item::Pine, 40);
    w.captain.storage[hub].add(Item::Rope, 10);
    w.captain.storage[hub].add(Item::Canvas, 10);
    w.dock(DockSite::Hub(hub));
    w.lay_keel(hub, HullKind::Cutter).unwrap();
    let (_, done) = w.feed_project(hub).unwrap();
    assert!(done, "she launches");
    w.undock();
    assert_eq!(w.crew.mates.len(), MATES_FROM_DOCK, "two hands come aboard from the dock");
    // the dock makes up the number, and never more
    w.crew.mates.pop();
    w.dock(DockSite::Hub(hub));
    w.undock();
    assert_eq!(w.crew.mates.len(), MATES_FROM_DOCK);
}

#[test]
fn hungry_hands_eat_from_the_hold() {
    let mut w = with_mates(7);
    no_food(&mut w);
    let pid = w.player;
    w.ship_mut(pid).unwrap().hold.add(Item::Rations, 3);
    for m in &mut w.crew.mates {
        m.satiety = 30.0;
    }
    w.step();
    assert!(w.crew.mates.iter().all(|m| m.satiety > 60.0), "they ate");
    assert_eq!(w.player_ship().unwrap().hold.get(Item::Rations), 1);
    // a full belly lasts minutes, not seconds
    for _ in 0..300 {
        w.step();
    }
    assert!(w.crew.mates.iter().all(|m| !m.hungry()));
}

#[test]
fn starving_hands_mutiny() {
    let mut w = with_mates(7);
    no_food(&mut w);
    for m in &mut w.crew.mates {
        m.satiety = 0.0;
    }
    let mut t = 0;
    while w.crew.mutiny.is_none() && t < 600 {
        w.step();
        t += 1;
    }
    assert!(w.crew.mutiny.is_some(), "they rise after {} ticks of starving", t);
    assert!(t > 30, "not at once: there's warning ({} ticks)", t);
    // the wheel and guns are out of your hands in the fight
    w.intent.turn = 1;
    w.intent.fire = [true, true];
    w.step();
    let s = w.player_ship().unwrap();
    assert_eq!(s.ctl_turn, 0);
    assert_eq!(s.ctl_fire, [false, false]);
}

/// Guard a raised blade, swing otherwise.
fn fight_well(w: &mut World) -> u32 {
    let mut t = 0;
    while w.crew.mutiny.is_some() && t < 400 {
        let mt = w.crew.mutiny.as_ref().unwrap();
        let raised = mt.men.iter().any(|m| m.up() && m.windup);
        w.intent.guard = raised;
        w.intent.strike = !raised;
        w.step();
        t += 1;
    }
    t
}

#[test]
fn fight_off_a_mutiny() {
    for seed in [3, 7, 11] {
        let mut w = with_mates(seed);
        let pid = w.player;
        w.start_mutiny();
        let t = fight_well(&mut w);
        assert!(w.crew.mutiny.is_none(), "seed {}: the fight ends ({} ticks)", seed, t);
        assert_eq!(w.player, pid, "seed {}: you keep your ship", seed);
        assert_eq!(w.player_ship().unwrap().faction, Faction::Player);
        assert_eq!(w.crew.mates.len(), MATES_FROM_DOCK, "they throw down their blades and stay");
        assert_eq!(w.crew.discontent, 0.0);
    }
}

#[test]
fn lose_the_fight_and_they_take_the_ship() {
    let mut w = with_mates(7);
    let old = w.player;
    w.start_mutiny();
    let mut t = 0;
    while w.crew.mutiny.is_some() && t < 400 {
        w.step();
        t += 1;
    }
    assert!(w.player_ship().unwrap().is_longboat(), "over the side in the longboat");
    let s = w.ship(old).expect("your old ship sails on");
    assert_eq!(s.faction, Faction::Pirate, "under the black flag");
    assert!(w.crew.mates.is_empty());
    assert_eq!(w.captain.ships_lost, 1);
    assert!(w.afterlife.is_lost(old), "she's on your chart to take back (`respawn.rs`)");
}

fn anchor_off_islet(w: &mut World) -> usize {
    let stones = |w: &World, i: usize| w.land.forage.iter().filter(|f| f.thing == Thing::Stone && w.terrain.island_at(f.pos) == Some(i)).count();
    let mut isles: Vec<usize> = (0..w.terrain.islands.len()).filter(|&i| !matches!(w.terrain.islands[i].kind, IslandKind::Hub | IslandKind::Rock)).collect();
    isles.sort_by_key(|&i| std::cmp::Reverse(stones(w, i)));
    let pid = w.player;
    for isl in isles {
        let c = w.terrain.islands[isl].center;
        let r = w.terrain.islands[isl].radius;
        for k in 0..64 {
            for j in 0..40 {
                let p = c + sg_engine::math::angle_vec(k as f32 / 64.0 * 6.283) * (r * 0.5 + j as f32 * 0.15);
                if !w.fits_at(HullKind::Cutter, p, Dir8::N) {
                    continue;
                }
                let t = tile_of(p);
                let s = w.ship_mut(pid).unwrap();
                s.pos = t;
                s.prev_pos = t;
                s.sail = 0;
                if w.landing_spot().map(|l| l.0) == Some(isl) {
                    return isl;
                }
                break;
            }
        }
    }
    panic!("no anchorage off a stony island");
}

#[test]
fn hands_knap_shot_ashore_and_bring_it_aboard() {
    let mut w = with_mates(7);
    let pid = w.player;
    w.ship_mut(pid).unwrap().hold.add(Item::Rations, 20);
    let isl = anchor_off_islet(&mut w);
    w.go_ashore().expect("row ashore");
    assert_eq!(w.crew.order, Order::StayAboard);
    for _ in 0..30 {
        w.step();
    }
    assert_eq!(w.crew.ashore(), 0, "by default they stay with the ship");
    w.crew_order_toggle();
    let stones_before = w.land.forage.iter().filter(|f| f.thing == Thing::Stone && f.gone_until.is_none() && w.terrain.island_at(f.pos) == Some(isl)).count();
    for _ in 0..240 {
        w.step();
    }
    assert_eq!(w.crew.ashore(), MATES_FROM_DOCK, "both hands went ashore");
    let stones_after = w.land.forage.iter().filter(|f| f.thing == Thing::Stone && f.gone_until.is_none() && w.terrain.island_at(f.pos) == Some(isl)).count();
    assert!(stones_after < stones_before, "they picked up the island's stones");
    assert!(w.crew.haul > 0, "and knapped shot ({} of {} stones left)", stones_after, stones_before);
    let haul = w.crew.haul;
    let room = w.player_ship().unwrap().hold_free();
    w.return_aboard();
    assert_eq!(w.crew.ashore(), 0, "they row back with you");
    assert_eq!(w.player_ship().unwrap().hold.get(Item::RoundShot), haul.min(room), "and stow it in the hold");
}

#[test]
fn hands_cast_shot_at_your_cove() {
    let mut w = with_mates(7);
    let isl = anchor_off_islet(&mut w);
    w.coves.push(Cove { island: isl, warehouse: Inv::with(&[(Item::Iron, 2), (Item::Rations, 10)]) });
    w.dock(DockSite::Cove(isl));
    assert_eq!(w.pstate, PlayerState::Docked(DockSite::Cove(isl)));
    w.crew_order_toggle();
    for m in &mut w.crew.mates {
        m.satiety = 40.0;
    }
    no_food(&mut w);
    for _ in 0..100 {
        w.step();
    }
    let wh = &w.coves.iter().find(|c| c.island == isl).unwrap().warehouse;
    assert_eq!(wh.get(Item::Iron), 0);
    assert_eq!(wh.get(Item::RoundShot), 12, "two casts of six");
    assert!(wh.get(Item::Rations) < 10, "they feed themselves from the warehouse");
}
