//! Pirate bands: mustered at the Crown, territorial round a home island, building bigger ships
//! there over time, and swept away when they die.

use saltgrave::ai::Role;
use saltgrave::items::Item;
use saltgrave::pirates::{secs, Stage, SWEEP_TICKS};
use saltgrave::ship::{Faction, HullKind};
use saltgrave::world::{World, Zone};

/// A world with no free-roaming pirates or merchants, and no bands of its own yet.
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
    w
}

fn band_ship(w: &World, id: u32) -> &saltgrave::ship::Ship {
    w.ship(w.band(id).unwrap().flagship()).unwrap()
}

#[test]
fn default_build_times_are_half_an_hour_and_a_day() {
    let c = saltgrave::pirates::PirateConfig::default();
    assert_eq!(c.medium_build_ticks, 3000); // 30 min of 0.6 s ticks
    assert_eq!(c.large_build_ticks, 144_000); // 24 h
    assert_eq!(secs(60), 100);
    assert_eq!(c.hulls, [HullKind::Cutter, HullKind::Brigantine, HullKind::Galleon]);
}

#[test]
fn bands_muster_at_a_crown_hub_and_take_a_small_rig_from_the_dock() {
    let mut w = quiet_world(7);
    let id = w.spawn_band(Some(0)).expect("a band musters");
    let s = band_ship(&w, id).clone();
    assert_eq!(s.kind, HullKind::Cutter);
    assert_eq!(s.faction, Faction::Pirate);
    assert_eq!(s.crew, 0.0, "nobody aboard until they've walked down the pier");
    assert_eq!(w.zone_at(s.center()), Zone::Harbor, "she's waiting at the Crown dock");
    assert_eq!(w.musters.len(), 1);
    for _ in 0..20 {
        w.step();
    }
    let b = w.band(id).unwrap();
    assert_eq!(b.stage(), Stage::Outbound);
    assert_eq!(band_ship(&w, id).crew, 3.0, "a 3-man rig");
    assert!(w.musters.is_empty());
}

#[test]
fn a_band_builds_up_through_the_tiers_swapping_boats_at_home() {
    let mut w = quiet_world(7);
    w.pirate_cfg.medium_build_ticks = 60;
    w.pirate_cfg.large_build_ticks = 80;
    let id = w.spawn_band(Some(0)).unwrap();
    let first = w.band(id).unwrap().flagship();
    let mut saw_build = false;
    for _ in 0..20_000 {
        w.step();
        let b = w.band(id).expect("band survives a quiet sea");
        if b.build.is_some() && w.ship_tier(b.flagship()) == 0 {
            saw_build = true;
        }
        if w.ship_tier(b.flagship()) == 1 && b.stage() == Stage::Patrol {
            break;
        }
    }
    let b = w.band(id).unwrap().clone();
    assert!(saw_build, "they laid a keel on their island");
    assert_eq!(w.ship_tier(b.flagship()), 1, "stage {:?}", b.stage());
    assert!(w.ship(first).is_none(), "the old cutter was broken up");
    let s = band_ship(&w, id);
    assert_eq!(s.kind, HullKind::Brigantine);
    // extra hands came out from the island, as many as its pool of idle hands had (`prizes.rs`)
    let drawn = w.prizes.log.recruited as f32;
    assert!(drawn > 0.0, "hands came out from the island");
    assert_eq!(s.crew, (3.0 + drawn).min(s.spec().crew), "every hand drawn from the pool is aboard");
    assert!(s.hold.get(Item::Pine) >= 10, "the old cutter's timbers are in her hold");
    assert!(s.hold.get(Item::Powder) > 0);
    // (her band's home now: if they couldn't get in to the first island, they settled another)
    let home_c = w.terrain.islands[b.home].center;
    assert!(s.center().dist(home_c) < w.terrain.islands[b.home].radius + 30.0, "she's at her home island");
    // and the big one goes straight on the slip
    assert_eq!(b.build.as_ref().map(|x| x.kind), Some(HullKind::Galleon));
    for _ in 0..20_000 {
        w.step();
        let b = w.band(id).unwrap();
        if w.ship_tier(b.flagship()) == 2 && b.stage() == Stage::Patrol {
            break;
        }
    }
    let b = w.band(id).unwrap();
    assert_eq!(w.ship_tier(b.flagship()), 2);
    assert!(b.build.is_none(), "nothing bigger to build");
    assert_eq!(band_ship(&w, id).kind, HullKind::Galleon);
}

#[test]
fn bands_stay_territorial_round_their_island() {
    let mut w = quiet_world(11);
    w.pirate_cfg.medium_build_ticks = u64::MAX / 4;
    let id = w.spawn_band(Some(1)).unwrap();
    let home = w.band(id).unwrap().home;
    let (hc, hr) = (w.terrain.islands[home].center, w.terrain.islands[home].radius);
    let mut patrol_ticks = 0;
    let mut far = 0.0f32;
    for _ in 0..12_000 {
        w.step();
        if w.band(id).unwrap().stage() == Stage::Patrol {
            patrol_ticks += 1;
            far = far.max(band_ship(&w, id).center().dist(hc));
        }
        if patrol_ticks > 3000 {
            break;
        }
    }
    assert!(patrol_ticks > 3000, "they reached home and settled in");
    let cfg = &w.pirate_cfg;
    assert!(far < hr + cfg.roam_radius * 1.5, "strayed {far:.0} from home");
}

#[test]
fn pirates_fight_other_bands_and_you_but_not_their_own() {
    let mut w = quiet_world(7);
    w.pirate_cfg.max_bands = 3;
    let a = w.spawn_band(Some(0)).unwrap();
    let b = w.spawn_band(Some(1)).unwrap();
    let (sa, sb) = (band_ship(&w, a).clone(), band_ship(&w, b).clone());
    let p = w.player_ship().unwrap().clone();
    assert!(w.hostile(&sa, &sb));
    assert!(w.hostile(&sa, &p));
    assert!(!w.hostile(&sa, &sa));
}

#[test]
fn when_a_band_dies_its_build_is_swept_out_to_sea() {
    let mut w = quiet_world(7);
    let id = w.spawn_band(Some(0)).unwrap();
    for _ in 0..20_000 {
        w.step();
        if w.band(id).unwrap().build.is_some() {
            break;
        }
    }
    assert!(w.band(id).unwrap().build.is_some());
    let sid = w.band(id).unwrap().flagship();
    w.ship_mut(sid).unwrap().sinking = Some(0);
    w.step();
    assert!(w.band(id).is_none(), "the band is finished");
    assert_eq!(w.swept.len(), 1, "their half-built hull goes off the beach");
    for _ in 0..SWEEP_TICKS + 1 {
        w.step();
    }
    assert!(w.swept.is_empty(), "and vanishes");
}

#[test]
fn rival_bands_that_meet_open_fire_on_each_other() {
    let mut w = quiet_world(7);
    w.pirate_cfg.max_bands = 2;
    w.pirate_cfg.medium_build_ticks = 40;
    w.pirate_cfg.large_build_ticks = u64::MAX / 4;
    let a = w.spawn_band(Some(0)).unwrap();
    let b = w.spawn_band(Some(1)).unwrap();
    for _ in 0..20_000 {
        w.step();
        let ready = |id| w.band(id).map(|x| w.ship_tier(x.flagship()) == 1 && x.stage() == Stage::Patrol).unwrap_or(false);
        if ready(a) && ready(b) {
            break;
        }
    }
    assert_eq!(w.ship_tier(w.band(a).unwrap().flagship()), 1);
    assert_eq!(w.ship_tier(w.band(b).unwrap().flagship()), 1);
    // bring b's brigantine up within sight of a's, out in a's home waters
    let (pa, kind) = (band_ship(&w, a).pos, band_ship(&w, b).kind);
    let sb = w.band(b).unwrap().flagship();
    let spot = (0..8)
        .map(|d| sg_engine::math::Dir8(d).delta())
        .filter_map(|(dx, dy)| w.find_spot((pa.0 + dx * 45, pa.1 + dy * 45), kind, sg_engine::math::Dir8::N))
        .find(|&t| saltgrave::ship::tile_center(t).dist(saltgrave::ship::tile_center(pa)) > 5.0)
        .expect("room alongside");
    {
        let s = w.ship_mut(sb).unwrap();
        s.pos = spot;
        s.prev_pos = spot;
    }
    let (ha, hb) = (band_ship(&w, a).hull_hp, band_ship(&w, b).hull_hp);
    let mut engaged = false;
    for _ in 0..400 {
        w.step();
        let tgt = |sid| w.ais.iter().find(|x| x.ship == sid).and_then(|x| x.target);
        if let (Some(ba), Some(bb)) = (w.band(a), w.band(b)) {
            if tgt(ba.flagship()) == Some(bb.flagship()) || tgt(bb.flagship()) == Some(ba.flagship()) {
                engaged = true;
            }
        }
    }
    assert!(engaged, "they came about to fight");
    let hurt = |id: u32, h: f32| w.band(id).map(|x| w.ship(x.flagship()).map(|s| s.hull_hp < h).unwrap_or(true)).unwrap_or(true);
    assert!(hurt(a, ha) || hurt(b, hb), "shots were exchanged");
}

/// Two bands, `a` brought up to a medium ship patrolling home, `b` still in its cutter.
fn medium_and_small(w: &mut World, large_ticks: u64) -> (u32, u32) {
    w.pirate_cfg.max_bands = 2;
    w.pirate_cfg.medium_build_ticks = 40;
    w.pirate_cfg.large_build_ticks = u64::MAX / 4;
    let a = w.spawn_band(Some(0)).unwrap();
    for _ in 0..20_000 {
        w.step();
        let x = w.band(a).unwrap();
        if w.ship_tier(x.flagship()) == 1 && x.stage() == Stage::Patrol {
            break;
        }
    }
    assert_eq!(w.ship_tier(w.band(a).unwrap().flagship()), 1);
    w.pirate_cfg.large_build_ticks = large_ticks;
    if let Some(bd) = w.bands[0].build.as_mut() {
        bd.ticks = large_ticks;
    }
    let b = w.spawn_band(Some(1)).unwrap();
    for _ in 0..20 {
        w.step();
    }
    (a, b)
}

#[test]
fn there_are_no_free_roaming_pirates_any_more() {
    let mut w = World::new(5);
    for _ in 0..300 {
        w.step();
    }
    assert!(!w.ais.iter().any(|a| a.role == Role::Pirate), "pirates only come as bands");
    assert!(w.ais.iter().any(|a| a.role == Role::Rover), "and bands muster on their own");
    for b in &w.bands {
        assert_eq!(b.members.len(), 1, "every band starts solo");
    }
}

#[test]
fn a_medium_ship_that_takes_a_pirate_adds_her_to_its_fleet_and_queues_her_upgrades() {
    let mut w = quiet_world(7);
    let (a, b) = medium_and_small(&mut w, 60);
    let (wa, pb) = (w.band(a).unwrap().flagship(), w.band(b).unwrap().flagship());
    w.capture(wa, pb);
    w.step();
    assert!(w.band(b).is_none(), "the beaten band is finished");
    let band = w.band(a).unwrap();
    assert_eq!(band.members.len(), 2);
    assert_eq!(band.members[1].ship, pb);
    assert_eq!(w.ship(pb).unwrap().band, a);
    assert!(w.ais.iter().any(|x| x.ship == pb && x.role == Role::Rover));
    // one slip: the flagship's galleon first, then the prize cutter's way up, one at a time
    let mut order = Vec::new();
    for _ in 0..60_000 {
        w.step();
        let band = w.band(a).expect("band holds together in a quiet sea");
        if let Some(bd) = &band.build {
            let slot = band.member(bd.for_ship).unwrap();
            if order.last() != Some(&(slot, bd.kind)) {
                order.push((slot, bd.kind));
            }
        }
        let all_large = band.members.iter().all(|m| w.ship_tier(m.ship) == 2);
        if all_large && band.members.iter().all(|m| m.stage == Stage::Patrol) {
            break;
        }
    }
    let band = w.band(a).unwrap();
    assert!(band.members.iter().all(|m| w.ship_tier(m.ship) == 2), "build order {order:?}");
    assert_eq!(order, vec![(0, HullKind::Galleon), (1, HullKind::Brigantine), (1, HullKind::Galleon)]);
    assert_eq!(band.home, w.band(a).unwrap().home, "still the one island");
}

#[test]
fn a_small_ship_or_a_full_fleet_scuttles_its_prize() {
    let mut w = quiet_world(7);
    w.pirate_cfg.max_bands = 3;
    let a = w.spawn_band(Some(0)).unwrap();
    let b = w.spawn_band(Some(1)).unwrap();
    for _ in 0..20 {
        w.step();
    }
    let (wa, pb) = (w.band(a).unwrap().flagship(), w.band(b).unwrap().flagship());
    w.capture(wa, pb);
    assert!(w.ship(pb).unwrap().sinking.is_some(), "a 3-man rig can't spare a prize crew");
    w.step();
    assert_eq!(w.band(a).unwrap().members.len(), 1);

    let mut w = quiet_world(7);
    let (a, b) = medium_and_small(&mut w, u64::MAX / 4);
    w.pirate_cfg.max_fleet = 1;
    let (wa, pb) = (w.band(a).unwrap().flagship(), w.band(b).unwrap().flagship());
    w.capture(wa, pb);
    assert!(w.ship(pb).unwrap().sinking.is_some(), "no room in the fleet");
    assert_eq!(w.band(a).unwrap().members.len(), 1);
    assert_eq!(saltgrave::pirates::PirateConfig::default().max_fleet, 5);
}

#[test]
fn when_the_flagship_is_lost_the_next_ship_leads() {
    let mut w = quiet_world(7);
    let (a, b) = medium_and_small(&mut w, u64::MAX / 4);
    let (wa, pb) = (w.band(a).unwrap().flagship(), w.band(b).unwrap().flagship());
    w.capture(wa, pb);
    w.step();
    assert_eq!(w.band(a).unwrap().members.len(), 2);
    w.ship_mut(wa).unwrap().sinking = Some(0);
    w.step();
    let band = w.band(a).expect("the band lives on in its other ship");
    assert_eq!(band.flagship(), pb);
    assert_eq!(band.members.len(), 1);
    // the galleon was for the lost flagship; the cutter needs a brigantine, so it's swept away
    assert_eq!(w.swept.len(), 1);
    for _ in 0..3 {
        w.step();
    }
    assert_eq!(w.band(a).unwrap().build.as_ref().map(|x| (x.for_ship, x.kind)), Some((pb, HullKind::Brigantine)));
}
