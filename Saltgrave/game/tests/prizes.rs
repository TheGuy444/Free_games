//! Prizes: whether a band sets out to sink a ship or take her, how boardings between pirates
//! end, and where a band finds the hands to man what it takes (`prizes.rs`).

use saltgrave::ai::Role;
use saltgrave::pirates::Stage;
use saltgrave::ship::HullKind;
use saltgrave::world::World;
use sg_engine::math::{angle_vec, Dir8, Vec2};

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
    w.monsters.kraken = false;
    w.monsters.serpent = false;
    w
}

fn open_sea(w: &World, skip: usize) -> Vec2 {
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.35;
    let c = w.terrain.center();
    let roomy = |p: Vec2| w.open_deep(p) && (0..8).all(|i| w.open_deep(p + angle_vec(i as f32 / 8.0 * 6.283) * 9.0));
    (0..720).map(|k| c + angle_vec(k as f32 / 720.0 * 6.283) * r).filter(|&p| roomy(p)).cycle().nth(skip).expect("open deep water")
}

/// Two bands far enough apart that they won't fight unless told to.
fn two_bands(w: &mut World, a: &[HullKind], b: &[HullKind]) -> (u32, u32) {
    let x = open_sea(w, 0);
    let y = open_sea(w, 300);
    (w.debug_band_fleet(a, x, Dir8::N).unwrap(), w.debug_band_fleet(b, y, Dir8::N).unwrap())
}

fn flag(w: &World, band: u32) -> u32 {
    w.band(band).unwrap().flagship()
}

#[test]
fn the_odds_of_taking_her_follow_the_band_s_fleet() {
    use HullKind::*;
    let mut w = quiet_world(7);
    let (brig, cutter) = two_bands(&mut w, &[Brigantine], &[Cutter]);
    let (b, c) = (w.ship(flag(&w, brig)).unwrap().clone(), w.ship(flag(&w, cutter)).unwrap().clone());
    assert_eq!(w.take_odds(&b, &c), 0.60, "a real ship with room in her fleet wants a prize");
    assert_eq!(w.take_odds(&c, &b), 0.10, "a small rig can't keep one");

    let mut w = quiet_world(7);
    let (mix, gal) = two_bands(&mut w, &[Brigantine, Brigantine, Cutter], &[Galleon]);
    let (m, g) = (w.ship(flag(&w, mix)).unwrap().clone(), w.ship(flag(&w, gal)).unwrap().clone());
    assert!((w.take_odds(&m, &g) - 0.75).abs() < 1e-6, "a bigger hull than one they sail is worth more");

    let mut w = quiet_world(7);
    let (full, other) = two_bands(&mut w, &[Brigantine; 5], &[Brigantine]);
    let (f, o) = (w.ship(flag(&w, full)).unwrap().clone(), w.ship(flag(&w, other)).unwrap().clone());
    assert_eq!(w.take_odds(&f, &o), 0.25, "a full fleet only boards to plunder");

    let mut w = quiet_world(7);
    let (brig, other) = two_bands(&mut w, &[Brigantine], &[Brigantine]);
    let id = flag(&w, brig);
    w.ship_mut(id).unwrap().crew = 15.0; // nothing over the 60% she keeps
    let (b, o) = (w.ship(id).unwrap().clone(), w.ship(flag(&w, other)).unwrap().clone());
    assert_eq!(w.take_odds(&b, &o), 0.30, "no prize crew to spare halves the odds");
}

#[test]
fn a_prize_gets_pressed_men_and_a_prize_crew_and_sails_home() {
    let mut w = quiet_world(7);
    let (a, b) = two_bands(&mut w, &[HullKind::Brigantine], &[HullKind::Brigantine]);
    let (wa, pb) = (flag(&w, a), flag(&w, b));
    w.ship_mut(pb).unwrap().crew = 2.0; // two left standing when she struck
    w.capture(wa, pb);
    let log = w.prizes.log.clone();
    assert!(log.pressed <= 2);
    // a prize crew is 30% of her 24, rounded up: pressed men first, the rest from the winner
    let prize = w.ship(pb).unwrap();
    assert_eq!(prize.crew, 8.0);
    assert_eq!(log.pressed + log.drafted, 8);
    assert_eq!(w.ship(wa).unwrap().crew, 24.0 - log.drafted as f32);
    assert!(w.ship(wa).unwrap().crew >= 24.0 * 0.6, "the winner keeps 60% of her own crew");
    let band = w.band(a).unwrap();
    assert_eq!(band.members.len(), 2);
    assert_eq!(band.members[1].stage, Stage::Refitting, "she sails home to be manned");
}

#[test]
fn the_winner_never_boards_her_own_new_prize() {
    let mut w = quiet_world(7);
    let (a, b) = two_bands(&mut w, &[HullKind::Brigantine], &[HullKind::Cutter]);
    let (wa, pb) = (flag(&w, a), flag(&w, b));
    // she's alongside, and the winner was set on her
    let p = w.ship(pb).unwrap().pos;
    w.ship_mut(wa).unwrap().pos = (p.0 + 2, p.1);
    w.capture(wa, pb);
    let crew = w.ship(wa).unwrap().crew;
    for _ in 0..200 {
        w.step();
        assert!(w.boardings.is_empty(), "no grapples between band-mates");
    }
    let band = w.band(a).unwrap();
    assert_eq!(band.members.len(), 2, "one prize, taken once");
    assert_eq!(w.ship(wa).unwrap().crew, crew);
}

#[test]
fn a_full_fleet_presses_the_hands_it_has_room_for_and_scuttles_her() {
    let mut w = quiet_world(7);
    let (a, b) = two_bands(&mut w, &[HullKind::Brigantine; 5], &[HullKind::Brigantine]);
    let (wa, pb) = (flag(&w, a), flag(&w, b));
    w.ship_mut(wa).unwrap().crew = 14.0;
    w.ship_mut(pb).unwrap().crew = 9.0;
    w.capture(wa, pb);
    assert!(w.ship(pb).unwrap().sinking.is_some());
    let pressed = w.prizes.log.pressed as f32;
    assert!(pressed >= 4.0 && pressed <= 5.0, "about half of the 9 who struck: {pressed}");
    assert_eq!(w.ship(wa).unwrap().crew, 14.0 + pressed);
    assert_eq!(w.prizes.log.scuttled, 1);
}

#[test]
fn between_pirates_a_beaten_crew_strikes_and_is_pressed() {
    let mut w = quiet_world(7);
    let (a, b) = two_bands(&mut w, &[HullKind::Brigantine], &[HullKind::Brigantine]);
    let (wa, pb) = (flag(&w, a), flag(&w, b));
    let p = w.ship(pb).unwrap().pos;
    w.ship_mut(wa).unwrap().pos = (p.0 + 2, p.1);
    w.ship_mut(pb).unwrap().crew = 10.0;
    w.start_boarding(wa, pb);
    for _ in 0..60 {
        w.step();
        if w.boardings.is_empty() {
            break;
        }
    }
    assert_eq!(w.prizes.log.struck, 1, "she struck before the last man fell");
    assert_eq!(w.ship(pb).unwrap().band, a, "and she's theirs");
    assert!(w.prizes.log.pressed > 0, "with some of her crew pressed into service");
}

#[test]
fn outnumbered_boarders_fall_back_and_the_band_sinks_her_instead() {
    let mut w = quiet_world(7);
    let (a, b) = two_bands(&mut w, &[HullKind::Brigantine], &[HullKind::Brigantine]);
    let (wa, pb) = (flag(&w, a), flag(&w, b));
    let p = w.ship(pb).unwrap().pos;
    w.ship_mut(wa).unwrap().pos = (p.0 + 2, p.1);
    w.ship_mut(wa).unwrap().crew = 12.0;
    w.start_boarding(wa, pb);
    for _ in 0..60 {
        w.step();
        if w.boardings.is_empty() {
            break;
        }
    }
    assert_eq!(w.prizes.log.repelled, 1, "thrown back over the rail");
    assert!(w.ship(wa).unwrap().crew > 0.5, "not fought to the last man");
    assert_eq!(w.ship(wa).unwrap().band, a, "and they keep their own ship");
}

/// A Brigantine short of hands with `pool` idle hands on her island: run until she's been
/// lying off home for a while. Returns the world, her band and her id.
fn short_handed_at_home(pool: f32) -> (World, u32, u32) {
    let mut w = quiet_world(7);
    w.prizes.cfg.pool_fill_ticks = u64::MAX / 4; // no drifters arriving
    let (a, _) = two_bands(&mut w, &[HullKind::Brigantine], &[HullKind::Cutter]);
    let id = flag(&w, a);
    w.ship_mut(id).unwrap().crew = 12.0;
    w.bands.iter_mut().find(|b| b.id == a).unwrap().hands = pool;
    let mut lying = 0;
    for _ in 0..8000 {
        w.step();
        let st = w.band(a).unwrap().members[0].stage;
        if st == Stage::Repairing {
            lying += 1;
        }
        if lying > 300 || (lying > 0 && st == Stage::Patrol) {
            break;
        }
    }
    assert!(lying > 0, "she made it home");
    (w, a, id)
}

#[test]
fn ships_are_manned_from_the_island_pool_and_wait_when_it_runs_dry() {
    // enough for 70%: she takes them all and puts to sea short-handed
    let (w, a, id) = short_handed_at_home(5.0);
    assert_eq!(w.ship(id).unwrap().crew, 17.0);
    assert!(w.band(a).unwrap().hands < 1.0);
    assert_eq!(w.band(a).unwrap().members[0].stage, Stage::Patrol);
    // not enough: she lies at home, laid up, until hands come
    let (w, a, id) = short_handed_at_home(2.0);
    assert_eq!(w.ship(id).unwrap().crew, 14.0);
    assert_eq!(w.band(a).unwrap().members[0].stage, Stage::Repairing);
    assert!(w.prizes.log.laid_up > 0);
    // plenty: she's filled right up
    let (w, a, id) = short_handed_at_home(40.0);
    assert_eq!(w.ship(id).unwrap().crew, 24.0);
    assert_eq!(w.band(a).unwrap().hands, 28.0);
}

#[test]
fn the_pool_fills_with_the_island() {
    let w = quiet_world(7);
    let c = &w.prizes.cfg;
    use saltgrave::atlas::Tier::*;
    assert_eq!((c.pool_cap(Islet), c.pool_cap(Isle), c.pool_cap(Stronghold)), (30.0, 50.0, 80.0));
    assert_eq!(c.prize_crew_for(24.0), 8.0);
    assert_eq!(c.prize_crew_for(6.0), 2.0);
    assert_eq!(c.prize_crew_for(50.0), 15.0);
}
