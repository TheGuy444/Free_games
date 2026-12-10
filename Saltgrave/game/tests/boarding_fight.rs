//! Boardings you're part of are fought on deck, with the mutiny's swing and guard: the fight
//! decides whether she's taken. Boardings between other ships are still fought by the numbers.

use saltgrave::items::{Inv, Item};
use saltgrave::ship::{Faction, HullKind};
use saltgrave::world::{deck_foes, World, DECK_FOES_MAX};
use sg_engine::math::Dir8;

fn put(w: &mut World, id: u32, pos: (i32, i32), facing: Dir8) {
    let s = w.ship_mut(id).unwrap();
    s.pos = pos;
    s.prev_pos = pos;
    s.facing = facing;
    s.prev_facing = facing;
    s.move_acc = 0.0;
}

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

/// You out in the deep with a slowed ship of `faction` alongside, manned by `crew`.
fn alongside(seed: u64, faction: Faction, crew: f32) -> (World, u32, u32) {
    let mut w = World::new(seed);
    quiet(&mut w);
    let p = deep_spot(&w, HullKind::Sloop);
    let pid = w.player;
    put(&mut w, pid, p, Dir8::N);
    let id = w.spawn_ship(HullKind::Sloop, faction, "Test Prize", "Testy", (p.0 + 7, p.1), Dir8::N);
    w.ais.retain(|a| a.ship != id);
    let s = w.ship_mut(id).unwrap();
    s.crew = crew;
    s.sail = 0;
    s.hold = Inv::with(&[(Item::Iron, 20)]);
    (w, pid, id)
}

/// Guard a raised blade, swing otherwise, until the fight on deck ends. Returns the ticks.
fn fight_well(w: &mut World) -> u32 {
    let mut t = 0;
    while let Some(b) = w.deck_fight() {
        assert!(t < 600, "the fight ends");
        let raised = b.fight.as_ref().unwrap().melee.men.iter().any(|m| m.up() && m.windup);
        w.intent.guard = raised;
        w.intent.strike = !raised;
        w.step();
        t += 1;
    }
    t
}

/// Stand there and take it.
fn stand_idle(w: &mut World) {
    let mut t = 0;
    while w.deck_fight().is_some() {
        assert!(t < 600, "the fight ends");
        w.step();
        t += 1;
    }
}

#[test]
fn boarding_a_manned_ship_is_a_fight_on_deck() {
    let (mut w, pid, id) = alongside(2, Faction::Merchant, 8.0);
    w.intent.board = true;
    w.step();
    let b = w.deck_fight().expect("you fight for her deck");
    assert_eq!((b.a, b.b), (pid, id));
    let n = b.fight.as_ref().unwrap().melee.men.len();
    assert!(n >= 1 && n <= DECK_FOES_MAX);
    // the wheel and the guns are out of your hands while you fight
    w.intent.turn = 1;
    w.intent.fire = [true, true];
    w.step();
    let s = w.player_ship().unwrap();
    assert_eq!(s.ctl_turn, 0);
    assert_eq!(s.ctl_fire, [false, false]);
    // and nothing is settled by the numbers while you're at it
    assert_eq!(w.ship(id).unwrap().faction, Faction::Merchant);
}

#[test]
fn win_the_deck_and_she_is_yours() {
    for seed in [2, 5, 9] {
        let (mut w, pid, id) = alongside(seed, Faction::Merchant, 8.0);
        let crew0 = w.player_ship().unwrap().crew;
        w.intent.board = true;
        w.step();
        let t = fight_well(&mut w);
        let prize = w.ship(id).expect("prize still afloat");
        assert_eq!(prize.faction, Faction::Player, "seed {}: captured after {} ticks", seed, t);
        assert!(prize.derelict, "she awaits a captain");
        assert_eq!(prize.hold.get(Item::Iron), 20, "hold and all");
        assert_eq!(w.player, pid, "you're still aboard your own ship");
        assert!(w.player_ship().unwrap().crew < crew0, "a prize crew goes across");
        assert!(w.ships.iter().any(|s| s.is_longboat() && s.faction == Faction::Merchant), "their captain rows away");
    }
}

#[test]
fn cut_down_on_her_deck_and_your_boarders_fall_back() {
    let (mut w, pid, id) = alongside(3, Faction::Merchant, 8.0);
    let crew0 = w.player_ship().unwrap().crew;
    w.intent.board = true;
    w.step();
    stand_idle(&mut w);
    assert_eq!(w.player, pid, "you keep your own ship");
    let her = w.ship(id).unwrap();
    assert_eq!(her.faction, Faction::Merchant, "she isn't taken");
    assert!(her.boarding.is_none() && w.player_ship().unwrap().boarding.is_none(), "the grapples are cut");
    assert!(w.boardings.is_empty());
    assert!(w.player_ship().unwrap().crew < crew0, "it cost you hands");
}

#[test]
fn repel_boarders_and_keep_your_ship() {
    for seed in [4, 6] {
        let (mut w, pid, id) = alongside(seed, Faction::Pirate, 6.0);
        w.start_boarding(id, pid);
        let b = w.deck_fight().expect("you fight the boarders on your deck");
        assert_eq!((b.a, b.b), (id, pid));
        let theirs = w.ship(id).unwrap().crew;
        fight_well(&mut w);
        assert_eq!(w.player, pid, "seed {}: she's still yours", seed);
        assert_eq!(w.player_ship().unwrap().faction, Faction::Player);
        assert!(w.boardings.is_empty() && w.player_ship().unwrap().boarding.is_none(), "thrown back over the rail");
        assert!(w.ship(id).unwrap().crew < theirs, "the boarders paid for it");
    }
}

#[test]
fn fail_to_repel_them_and_they_take_her() {
    let (mut w, pid, id) = alongside(4, Faction::Pirate, 6.0);
    w.start_boarding(id, pid);
    stand_idle(&mut w);
    assert!(w.player_ship().unwrap().is_longboat(), "over the side in the longboat");
    assert_eq!(w.ship(pid).unwrap().faction, Faction::Pirate, "she sails under their flag");
    assert_eq!(w.captain.ships_lost, 1);
    assert!(w.afterlife.is_lost(pid), "she's on your chart to take back");
    let _ = id;
}

#[test]
fn cut_loose_mid_fight() {
    let (mut w, pid, id) = alongside(2, Faction::Merchant, 8.0);
    w.intent.board = true;
    w.step();
    assert!(w.deck_fight().is_some());
    w.intent.board = true;
    w.step();
    assert!(w.deck_fight().is_none() && w.boardings.is_empty());
    assert!(w.player_ship().unwrap().boarding.is_none() && w.ship(id).unwrap().boarding.is_none());
    assert_eq!(w.player, pid);
}

#[test]
fn an_empty_ship_is_simply_taken() {
    let (mut w, _, id) = alongside(2, Faction::Merchant, 0.0);
    w.intent.board = true;
    w.step();
    assert!(w.deck_fight().is_none(), "nobody aboard to fight");
    w.step();
    assert_eq!(w.ship(id).unwrap().faction, Faction::Player);
}

#[test]
fn a_bigger_crew_sends_more_men_at_you() {
    assert_eq!(deck_foes(10.0, 10.0), 2, "two against an even crew");
    assert!(deck_foes(10.0, 2.0) < deck_foes(10.0, 10.0));
    assert!(deck_foes(10.0, 40.0) > deck_foes(10.0, 10.0));
    assert_eq!(deck_foes(2.0, 200.0), DECK_FOES_MAX);
    // and never more than they have aboard
    let (mut w, _, _) = alongside(2, Faction::Merchant, 2.0);
    let pid = w.player;
    w.ship_mut(pid).unwrap().crew = 1.0;
    w.intent.board = true;
    w.step();
    assert!(w.deck_fight().unwrap().fight.as_ref().unwrap().melee.men.len() <= 2);
}

#[test]
fn boardings_between_other_ships_are_fought_by_the_numbers() {
    let (mut w, _, id) = alongside(2, Faction::Merchant, 8.0);
    let p = w.ship(id).unwrap().pos;
    let pirate = w.spawn_ship(HullKind::Sloop, Faction::Pirate, "Black Gull", "Rook", (p.0, p.1 + 7), Dir8::N);
    w.ais.retain(|a| a.ship != pirate);
    w.start_boarding(pirate, id);
    assert!(w.boardings.iter().all(|b| b.fight.is_none()));
    assert!(w.deck_fight().is_none());
    for _ in 0..200 {
        if w.boardings.is_empty() {
            break;
        }
        w.step();
    }
    assert!(w.boardings.is_empty(), "it settles itself without you");
}

#[test]
fn a_fight_on_deck_saves_and_loads_mid_fight() {
    let (mut w, _, _) = alongside(2, Faction::Merchant, 8.0);
    w.intent.board = true;
    w.step();
    for _ in 0..4 {
        w.intent.strike = true;
        w.step();
    }
    let before = w.deck_fight().unwrap().clone();
    let l = World::load_bytes(&w.save_bytes()).expect("the save loads");
    let after = l.deck_fight().expect("still fighting after loading");
    let (a, b) = (before.fight.as_ref().unwrap(), after.fight.as_ref().unwrap());
    assert_eq!(a.names, b.names);
    assert_eq!(a.melee.you_hp, b.melee.you_hp);
    assert_eq!(a.melee.men.len(), b.melee.men.len());
    for (x, y) in a.melee.men.iter().zip(&b.melee.men) {
        assert_eq!((x.hp, x.dist, x.cd, x.windup, x.stagger), (y.hp, y.dist, y.cd, y.windup, y.stagger));
    }
    assert!(l.save_bytes() == w.save_bytes(), "the loaded game saves the same bytes");
}
