//! Pirate factions: bands that claim islands in the same region ally or go to war, allies
//! don't fight each other, a fleet under fire sends up a flare and allies within range come to
//! help, and once a day every ship of an alliance's fleet may mutiny.

use saltgrave::ai::Role;
use saltgrave::clock::DAY_TICKS;
use saltgrave::factions::Pact;
use saltgrave::ship::{tile_of, HullKind};
use saltgrave::world::{Event, World};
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
    w.undock();
    w
}

/// Open deep water in the Reaches with room round it for a fleet.
fn open_sea(w: &World, skip: usize) -> Vec2 {
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.35;
    let c = w.terrain.center();
    let roomy = |p: Vec2| w.open_deep(p) && (0..8).all(|i| w.open_deep(p + angle_vec(i as f32 / 8.0 * 6.283) * 9.0));
    (0..720).map(|k| c + angle_vec(k as f32 / 720.0 * 6.283) * r).filter(|&p| roomy(p)).cycle().nth(skip).expect("open deep water")
}

fn put(w: &mut World, id: u32, p: Vec2) {
    let s = w.ship_mut(id).unwrap();
    s.pos = tile_of(p);
    s.prev_pos = s.pos;
    s.sail = 0;
}

/// The player far off, out of everyone's way.
fn player_away(w: &mut World) {
    let far = open_sea(w, 300);
    let pid = w.player;
    put(w, pid, far);
}

fn flag(w: &World, band: u32) -> u32 {
    w.band(band).unwrap().flagship()
}

fn target(w: &World, ship: u32) -> Option<u32> {
    w.ais.iter().find(|a| a.ship == ship).and_then(|a| a.target)
}

#[test]
fn neighbours_ally_or_go_to_war_and_distant_bands_do_neither() {
    for (chance, want) in [(1.0, Pact::Allied), (0.0, Pact::War)] {
        let mut w = quiet_world(7);
        player_away(&mut w);
        w.factions.cfg.ally_chance = chance;
        let sea = open_sea(&w, 5);
        let a = w.debug_band_fleet(&[HullKind::Brigantine], sea, Dir8::N).unwrap();
        let b = w.debug_band_fleet(&[HullKind::Brigantine], sea + angle_vec(1.0) * 12.0, Dir8::N).unwrap();
        let (ha, hb) = (w.band(a).unwrap().home, w.band(b).unwrap().home);
        let d = w.terrain.islands[ha].center.dist(w.terrain.islands[hb].center);
        // the same region...
        w.factions.cfg.region_radius = d + 1.0;
        w.band_settled(b);
        match want {
            Pact::Allied => {
                assert!(w.allied(a, b), "they made common cause");
                assert!(!w.at_war(a, b));
                let al = w.band_alliance(a).expect("an alliance");
                assert_eq!(al.bands.len(), 2);
                let (sa, sb) = (w.ship(flag(&w, a)).unwrap().clone(), w.ship(flag(&w, b)).unwrap().clone());
                assert!(!w.hostile(&sa, &sb), "allies don't fight");
            }
            Pact::War => {
                assert!(w.at_war(a, b), "it's war for the region");
                assert!(!w.allied(a, b));
                assert!(w.band_alliance(a).is_none());
                let (sa, sb) = (w.ship(flag(&w, a)).unwrap().clone(), w.ship(flag(&w, b)).unwrap().clone());
                assert!(w.hostile(&sa, &sb));
            }
        }
        // ...but a band whose island is further off than the region has nothing to settle
        let mut w2 = quiet_world(7);
        w2.factions.cfg.ally_chance = chance;
        let a = w2.debug_band_fleet(&[HullKind::Brigantine], sea, Dir8::N).unwrap();
        let b = w2.debug_band_fleet(&[HullKind::Brigantine], sea + angle_vec(1.0) * 12.0, Dir8::N).unwrap();
        w2.factions.cfg.region_radius = d - 1.0;
        w2.band_settled(b);
        assert!(!w2.allied(a, b) && !w2.at_war(a, b));
    }
}

#[test]
fn a_band_joining_an_alliance_takes_up_its_wars_and_rival_alliances_can_only_fight() {
    let mut w = quiet_world(7);
    player_away(&mut w);
    let mut ids = Vec::new();
    for k in 0..5 {
        let p = open_sea(&w, k * 40);
        ids.push(w.debug_band_fleet(&[HullKind::Cutter], p, Dir8::N).unwrap());
    }
    let [a, b, c, d, e] = ids[..] else { unreachable!() };
    assert_eq!(w.settle_pact(a, b, Pact::Allied), Pact::Allied);
    assert_eq!(w.settle_pact(c, a, Pact::War), Pact::War);
    assert!(w.at_war(c, a) && w.at_war(c, b), "war on one ally is war on the alliance");
    assert_eq!(w.settle_pact(d, b, Pact::Allied), Pact::Allied);
    assert!(w.at_war(d, c), "a new ally takes up the alliance's wars");
    assert_eq!(w.band_alliance(a).unwrap().bands.len(), 3);
    // c and e make an alliance of their own: the two alliances can't merge, only fight
    assert_eq!(w.settle_pact(e, c, Pact::Allied), Pact::Allied);
    assert!(w.at_war(e, a), "e took up c's war");
    assert_eq!(w.settle_pact(e, d, Pact::Allied), Pact::War);
    assert_eq!(w.factions.alliances.len(), 2);
}

#[test]
fn a_fleet_under_fire_sends_up_a_flare_and_allies_in_range_come_to_help() {
    let mut w = quiet_world(11);
    player_away(&mut w);
    let sea = open_sea(&w, 20);
    // a and b allied, b's fleet lying 35 off; an enemy, c, right on a
    let a = w.debug_band_fleet(&[HullKind::Brigantine], sea, Dir8::N).unwrap();
    let b = w.debug_band_fleet(&[HullKind::Brigantine, HullKind::Cutter], open_sea(&w, 20 + 1), Dir8::N).unwrap();
    let c = w.debug_band_fleet(&[HullKind::Brigantine], sea + angle_vec(0.0) * 7.0, Dir8::N).unwrap();
    w.settle_pact(a, b, Pact::Allied);
    w.settle_pact(c, a, Pact::War);
    let (fa, fb, fc) = (flag(&w, a), flag(&w, b), flag(&w, c));
    // b's flagship out of sight of the fight, but inside flare range
    let spot = (0..32)
        .map(|k| sea + angle_vec(k as f32 / 32.0 * 6.283) * 35.0)
        .find(|&p| w.open_deep(p) && w.fits_at(HullKind::Brigantine, p, Dir8::N))
        .expect("water for b");
    put(&mut w, fb, spot);
    let start = w.ship(fb).unwrap().center().dist(w.ship(fa).unwrap().center());
    assert!(start > w.pirate_cfg.rally_radius && start < w.factions.cfg.flare_radius, "{start}");
    let mut flared = false;
    let mut answered = false;
    let mut closest = start;
    for _ in 0..600 {
        w.step();
        flared |= w.events.iter().any(|e| matches!(e, Event::Flare { .. }));
        if !w.factions.flares.is_empty() {
            assert_eq!(w.factions.flares[0].band, a);
        }
        let (Some(sa), Some(sb)) = (w.ship(fa), w.ship(fb)) else { break };
        closest = closest.min(sa.center().dist(sb.center()));
        if target(&w, fb) == Some(fc) {
            answered = true;
            break;
        }
    }
    assert!(flared, "a sent up a flare once c opened fire");
    assert!(w.factions.log.answered >= 1, "b saw it");
    assert!(answered || closest < start - 10.0, "b came to a's help (closest {closest:.0} of {start:.0})");
}

#[test]
fn bands_outside_an_alliance_send_up_no_flare() {
    let mut w = quiet_world(11);
    player_away(&mut w);
    let sea = open_sea(&w, 20);
    let _a = w.debug_band_fleet(&[HullKind::Brigantine], sea, Dir8::N).unwrap();
    let _c = w.debug_band_fleet(&[HullKind::Brigantine], sea + angle_vec(0.0) * 7.0, Dir8::N).unwrap();
    for _ in 0..300 {
        w.step();
    }
    assert_eq!(w.factions.log.flares, 0);
}

#[test]
fn mutiny_is_rolled_once_a_day_and_only_in_an_alliance() {
    let mut w = quiet_world(7);
    player_away(&mut w);
    w.factions.cfg.mutiny_chance = 1.0;
    let a = w.debug_band_fleet(&[HullKind::Brigantine], open_sea(&w, 0), Dir8::N).unwrap();
    let b = w.debug_band_fleet(&[HullKind::Brigantine], open_sea(&w, 60), Dir8::N).unwrap();
    let loner = w.debug_band_fleet(&[HullKind::Brigantine], open_sea(&w, 120), Dir8::N).unwrap();
    w.settle_pact(a, b, Pact::Allied);
    while w.tick + 1 < DAY_TICKS {
        w.step();
    }
    assert_eq!(w.factions.log.mutinies, 0, "nothing before the day's roll");
    w.step();
    assert_eq!(w.tick, DAY_TICKS);
    // the first flagship to rise takes its band out, and an alliance of one is no alliance:
    // the other band has no pact left to mutiny against
    assert_eq!(w.factions.log.mutinies, 1, "one of the alliance's flagships, never the loner");
    assert!(w.factions.alliances.is_empty(), "the alliance broke up");
    assert!(w.at_war(a, b), "and its old members are at war");
    assert!(!w.at_war(loner, a) && !w.at_war(loner, b));
    assert!(w.band(a).is_some() && w.band(b).is_some(), "the bands sail on");
}

#[test]
fn the_default_is_about_one_mutiny_in_twenty_ship_days() {
    let c = saltgrave::factions::FactionConfig::default();
    assert_eq!(c.mutiny_chance, 0.05);
    assert_eq!(c.mutiny_every, DAY_TICKS);
    let mut rng = sg_engine::rng::Rng::new(3);
    let n = 20_000;
    let hits = (0..n).filter(|_| rng.chance(c.mutiny_chance)).count();
    let rate = hits as f32 / n as f32;
    assert!((0.04..0.06).contains(&rate), "{rate}");
}

#[test]
fn a_mutinous_escort_breaks_away_as_a_band_at_war_with_the_alliance() {
    let mut w = quiet_world(7);
    player_away(&mut w);
    let a = w.debug_band_fleet(&[HullKind::Brigantine, HullKind::Brigantine, HullKind::Cutter], open_sea(&w, 0), Dir8::N).unwrap();
    let b = w.debug_band_fleet(&[HullKind::Brigantine], open_sea(&w, 60), Dir8::N).unwrap();
    w.settle_pact(a, b, Pact::Allied);
    let escort = w.band(a).unwrap().members[1].ship;
    let crew = w.ship(escort).unwrap().crew;
    let bands = w.bands.len();
    w.mutiny(a, escort);
    assert_eq!(w.band(a).unwrap().members.len(), 2, "she's gone from the fleet");
    assert_eq!(w.bands.len(), bands + 1, "under colours of her own");
    let s = w.ship(escort).unwrap();
    let nb = s.band;
    assert!(nb != a && nb != 0);
    assert!(s.crew < crew, "the fight on deck cost hands");
    let new = w.band(nb).unwrap();
    assert_eq!(new.members.len(), 1);
    assert!(!new.settled, "making for an island of her own");
    assert!(w.bands.iter().filter(|x| x.id != nb).all(|x| x.home != new.home), "one fleet per island");
    assert!(w.at_war(nb, a) && w.at_war(nb, b), "at war with the whole alliance");
    let fa = w.ship(flag(&w, a)).unwrap().clone();
    assert!(w.hostile(&fa, w.ship(escort).unwrap()), "her old fleet-mates are free to turn on her");
    assert!(w.band_alliance(a).is_some(), "the alliance holds");
    for _ in 0..5 {
        w.step();
    }
    assert_eq!(w.band(a).unwrap().members.len(), 2);
}

#[test]
fn a_mutiny_on_the_flagship_takes_the_band_out_of_its_alliance() {
    let mut w = quiet_world(7);
    player_away(&mut w);
    let a = w.debug_band_fleet(&[HullKind::Brigantine, HullKind::Cutter], open_sea(&w, 0), Dir8::N).unwrap();
    let b = w.debug_band_fleet(&[HullKind::Brigantine], open_sea(&w, 60), Dir8::N).unwrap();
    let c = w.debug_band_fleet(&[HullKind::Brigantine], open_sea(&w, 120), Dir8::N).unwrap();
    w.settle_pact(a, b, Pact::Allied);
    w.settle_pact(c, b, Pact::Allied);
    w.mutiny(a, flag(&w, a));
    assert_eq!(w.band(a).unwrap().members.len(), 2, "the whole fleet goes with her");
    assert!(w.band_alliance(a).is_none());
    assert!(w.allied(b, c), "the rest hold together");
    assert!(w.at_war(a, b) && w.at_war(a, c), "and the band is at war with its old allies");
}

#[test]
fn fleets_still_cap_at_five_and_one_band_to_an_island() {
    let c = saltgrave::pirates::PirateConfig::default();
    assert_eq!(c.max_fleet, 5);
    let mut w = World::new(3);
    for _ in 0..saltgrave::pirates::secs(40 * 60) {
        w.step();
        for b in &w.bands {
            assert!(b.members.len() <= 5);
        }
        let mut homes: Vec<usize> = w.bands.iter().map(|b| b.home).collect();
        homes.sort();
        let n = homes.len();
        homes.dedup();
        assert_eq!(homes.len(), n, "one fleet to an island");
    }
}
