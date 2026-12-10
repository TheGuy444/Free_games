//! The ghost ship: horns in the dark in the late hours, a ship out of the mist that fires a
//! couple of volleys of ghost rounds and real iron at you and any pirates in reach, and fades.

use saltgrave::ai::Role;
use saltgrave::gunnery::Ball;
use saltgrave::items::Item;
use saltgrave::monsters::ghost_ship::{late_hour, Phase, FIRE_R, GHOST_ID, MAX_VOLLEYS, MIN_VOLLEYS};
use saltgrave::ship::{tile_of, Ammo, Faction, HullKind};
use saltgrave::world::{Event, World};
use sg_engine::math::{angle_vec, v2, v3, Dir8, Vec2};

fn quiet_world(seed: u64) -> World {
    let mut w = World::new(seed);
    let npc: Vec<u32> = w.ais.iter().filter(|a| matches!(a.role, Role::Pirate | Role::Merchant)).map(|a| a.ship).collect();
    for id in npc {
        w.ship_mut(id).unwrap().alive = false;
    }
    w.ais.retain(|a| !matches!(a.role, Role::Pirate | Role::Merchant));
    w.spawn_cd = u32::MAX;
    w.hauler_cd = u32::MAX;
    w.band_cd = u32::MAX;
    w.pirate_cfg.max_bands = 1;
    // the other things of the night stay away, so only she is out there
    w.monsters.serpent = false;
    w.monsters.kraken = false;
    w.monsters.ghost_ship = false;
    w.sea.freaks.on = false;
    w.undock();
    w
}

/// Open water out in the Reaches, with room all round.
fn open_sea(w: &World, skip: usize) -> Vec2 {
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.35;
    let c = w.terrain.center();
    (0..720).map(|k| c + angle_vec(k as f32 / 720.0 * 6.283) * r).filter(|&p| w.open_deep(p)).nth(skip).expect("open deep water")
}

fn put(w: &mut World, id: u32, p: Vec2) {
    let s = w.ship_mut(id).unwrap();
    s.pos = tile_of(p);
    s.prev_pos = s.pos;
    s.sail = 0;
}

/// You hove to out at sea, at midnight.
fn midnight_at_sea(w: &mut World, skip: usize) -> u32 {
    let pid = w.player;
    let sea = open_sea(w, skip);
    put(w, pid, sea);
    w.clear_storm();
    w.sea.set_weather(2.0, Dir8::W);
    w.skip_to_hour(0.0);
    pid
}

fn messages(w: &mut World) -> Vec<String> {
    w.events.drain(..).filter_map(|e| if let Event::Msg(m, _) = e { Some(m) } else { None }).collect()
}

#[test]
fn she_only_sails_in_the_late_hours() {
    assert!(late_hour(23.5) && late_hour(0.0) && late_hour(2.9));
    assert!(!late_hour(21.5) && !late_hour(3.5) && !late_hour(12.0));
    // daylight: she won't come even when called
    let mut w = quiet_world(4);
    let sea = open_sea(&w, 0);
    let pid = w.player;
    put(&mut w, pid, sea);
    assert!(!w.is_night());
    assert!(!w.raise_ghost_ship(), "not by day");
    // at night, out at sea, she does
    w.skip_to_hour(0.0);
    assert!(w.raise_ghost_ship());
    assert!(!w.raise_ghost_ship(), "only one at a time");
}

#[test]
fn she_keeps_out_of_crown_waters() {
    let mut w = quiet_world(4);
    w.skip_to_hour(0.0);
    // just out of the hub: still Crown waters
    assert!(!w.raise_ghost_ship(), "not in Crown waters");
    assert!(w.ghost.ship.is_none());
}

#[test]
fn horns_first_then_she_rises_fires_a_couple_of_volleys_and_vanishes() {
    let mut w = quiet_world(11);
    let pid = midnight_at_sea(&mut w, 0);
    assert!(w.raise_ghost_ship());
    let first = messages(&mut w);
    assert!(first.iter().any(|m| m.contains("horn")), "{:?}", first);
    let g = w.ghost.ship.clone().unwrap();
    assert!(matches!(g.phase, Phase::Horns(_)));
    assert_eq!(g.shown(), 0.0, "nothing to see while the horns sound");
    let d = g.pos.dist(w.player_ship().unwrap().center());
    assert!(d > 9.0 && d < FIRE_R, "she shows in the distance, inside reach of her guns: {}", d);

    let mut log = Vec::new();
    let mut seen = false;
    let mut volleys = 0;
    let mut ticks = 0;
    while w.ghost.ship.is_some() && ticks < 400 {
        let before = w.ghost.ship.as_ref().map(|g| g.fired).unwrap_or(0);
        w.step();
        w.sea.set_weather(2.0, Dir8::W);
        log.extend(messages(&mut w));
        if let Some(g) = &w.ghost.ship {
            seen |= g.shown() > 0.99;
            volleys += (g.fired - before) as u32;
        }
        ticks += 1;
    }
    assert!(w.ghost.ship.is_none(), "she's gone after her volleys");
    assert!(seen, "she showed");
    assert!((MIN_VOLLEYS as u32..=MAX_VOLLEYS as u32).contains(&volleys), "a couple of volleys: {}", volleys);
    assert!(log.iter().any(|m| m.contains("GHOST SHIP")), "{:?}", log);
    assert!(log.iter().any(|m| m.contains("ghost ship fires")), "{:?}", log);
    assert!(log.iter().any(|m| m.contains("fades into the mist")), "{:?}", log);
    assert!(ticks < 120, "a short visit: {} ticks", ticks);
    assert_eq!(w.ghost.sightings, 1);
    let _ = pid;
}

#[test]
fn she_fires_ghost_rounds_and_real_iron_at_every_ship_in_reach() {
    let mut w = quiet_world(21);
    let pid = midnight_at_sea(&mut w, 0);
    assert!(w.raise_ghost_ship());
    let gpos = w.ghost.ship.as_ref().unwrap().pos;
    let pc = w.player_ship().unwrap().center();
    // a pirate on the far side of you, inside her reach, and one far out of it
    let near = gpos + (pc - gpos).norm() * 8.0 + (pc - gpos).norm().perp() * 3.0;
    let far = gpos + (gpos - pc).norm() * (FIRE_R + 15.0);
    let near_id = w.spawn_ship(HullKind::Sloop, Faction::Pirate, "Near Thing", "Cap", tile_of(near), Dir8::N);
    let far_id = w.spawn_ship(HullKind::Sloop, Faction::Pirate, "Far Thing", "Cap", tile_of(far), Dir8::N);
    // and a merchant in reach on the other side: she attacks everyone
    let trader = gpos + (pc - gpos).norm() * 8.0 - (pc - gpos).norm().perp() * 3.0;
    let trader_id = w.spawn_ship(HullKind::Sloop, Faction::Merchant, "Honest Trade", "Cap", tile_of(trader), Dir8::N);
    for id in [near_id, far_id] {
        w.ship_mut(id).unwrap().hold.add(Item::RoundShot, 10);
    }

    let mut seen = std::collections::HashSet::new();
    let (mut ghost, mut iron) = (0, 0);
    let mut targets = std::collections::HashSet::new();
    let mut ticks = 0;
    while w.ghost.ship.is_some() && ticks < 400 {
        w.step();
        w.sea.set_weather(2.0, Dir8::W);
        for b in &w.balls {
            if b.shooter == GHOST_ID && seen.insert(b.id) {
                if b.ghost {
                    ghost += 1;
                } else {
                    iron += 1;
                }
                targets.insert(b.target.unwrap());
            }
        }
        ticks += 1;
    }
    assert!(ghost > 0 && iron > 0, "a mix: {} ghost, {} iron", ghost, iron);
    assert!(ghost > iron, "mostly ghost rounds: {} ghost, {} iron", ghost, iron);
    assert!(targets.contains(&pid), "she fires on you");
    assert!(targets.contains(&near_id), "and on a pirate in reach");
    assert!(targets.contains(&trader_id), "and on a merchant in reach");
    assert!(!targets.contains(&far_id), "but not one out of it");
}

/// A ball of hers flying straight at the middle of a ship's side from close by.
fn ball_at(w: &World, target: u32, ghost: bool) -> Ball {
    let t = w.ship(target).unwrap();
    let c = t.center();
    let side = t.facing.vec().perp();
    let from = c + side * 1.5;
    let z = t.spec().freeboard * 0.5;
    Ball {
        id: 9_000_000 + ghost as u32,
        volley: 0,
        shooter: GHOST_ID,
        faction: None,
        target: Some(target),
        ammo: Ammo::Round,
        guns: 0,
        pos: v3(from.x, from.y, z),
        vel: v3(-side.x * 7.0, -side.y * 7.0, 0.0),
        weight: 1.0,
        bounces: 0,
        through: None,
        scored: false,
        ghost,
        age: 0.0,
        path: Vec::new(),
        dead: None,
    }
}

#[test]
fn a_ghost_round_leaves_no_mark_but_her_iron_holes_you_and_a_pirate() {
    let mut w = quiet_world(5);
    let pid = midnight_at_sea(&mut w, 0);
    let pc = w.player_ship().unwrap().center();
    let pirate = w.spawn_ship(HullKind::Sloop, Faction::Pirate, "Black Gull", "Cap", tile_of(pc + v2(6.0, 0.0)), Dir8::N);
    for id in [pid, pirate] {
        let hull = w.ship(id).unwrap().hull_hp;
        // a ghost round: it strikes and bursts, and she's untouched
        let b = ball_at(&w, id, true);
        w.balls.push(b);
        let mut burst = false;
        for _ in 0..3 {
            w.step();
            burst |= w.events.iter().any(|e| matches!(e, Event::Impact { kind: saltgrave::gunnery::ImpactKind::Ghost, .. }));
            w.events.clear();
        }
        assert!(burst, "it burst into mist");
        assert_eq!(w.ship(id).unwrap().hull_hp, hull, "a ghost round harms nothing");
        // her iron: a real hole
        let b = ball_at(&w, id, false);
        w.balls.push(b);
        for _ in 0..3 {
            w.step();
        }
        assert!(w.ship(id).unwrap().hull_hp < hull - 2.0, "her iron holes the {}", if id == pid { "player" } else { "pirate" });
    }
}

#[test]
fn on_her_own_she_comes_only_in_the_late_hours_and_not_when_turned_off() {
    let mut w = quiet_world(8);
    midnight_at_sea(&mut w, 0);
    w.skip_to_hour(12.0);
    w.monsters.ghost_ship = true;
    w.monsters.ghost_ship_rarity = 40.0;
    // the afternoon and evening: never
    while w.hour() < 22.9 && w.hour() > 11.0 {
        w.step();
        w.sea.set_weather(2.0, Dir8::W);
        assert!(w.ghost.ship.is_none(), "not at {:.1}", w.hour());
    }
    // the late hours: on every night setting she comes
    while !w.late_night() {
        w.step();
    }
    let mut came = false;
    while w.late_night() && !came {
        w.step();
        w.sea.set_weather(2.0, Dir8::W);
        came = w.ghost.ship.is_some();
    }
    assert!(came, "she came in the late hours");

    // switched off, she never does
    let mut w = quiet_world(8);
    midnight_at_sea(&mut w, 0);
    w.monsters.ghost_ship = false;
    w.monsters.ghost_ship_rarity = 40.0;
    for _ in 0..400 {
        w.step();
        w.sea.set_weather(2.0, Dir8::W);
        assert!(w.ghost.ship.is_none());
    }
}

#[test]
fn she_can_be_sent_away() {
    let mut w = quiet_world(3);
    midnight_at_sea(&mut w, 0);
    assert!(!w.banish_ghost_ship(), "nothing to send away");
    assert!(w.raise_ghost_ship());
    assert!(w.banish_ghost_ship());
    for _ in 0..20 {
        w.step();
    }
    assert!(w.ghost.ship.is_none());
}

#[test]
fn she_fades_once_you_are_out_of_open_water() {
    let mut w = quiet_world(3);
    midnight_at_sea(&mut w, 0);
    assert!(w.raise_ghost_ship());
    for _ in 0..30 {
        w.step();
        if w.ghost.ship.as_ref().is_some_and(|g| g.present()) {
            break;
        }
    }
    assert!(w.ghost.ship.as_ref().is_some_and(|g| g.present()), "she's come");
    // you make it into port: she doesn't follow you in
    let home = w.captain.home;
    w.pstate = saltgrave::world::PlayerState::Docked(saltgrave::world::DockSite::Hub(home));
    w.step();
    assert!(matches!(w.ghost.ship.as_ref().unwrap().phase, Phase::Fading(_)), "she fades");
    for _ in 0..20 {
        w.step();
    }
    assert!(w.ghost.ship.is_none(), "gone");
}
