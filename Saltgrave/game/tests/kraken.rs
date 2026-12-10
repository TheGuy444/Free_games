//! The kraken: only in open deep water; grips and sinks a ship left to fight it alone with
//! too few guns; and is killed by enough broadsides, yours or a pirate fleet's.

use saltgrave::ai::Role;
use saltgrave::items::Item;
use saltgrave::kraken::{Hold, Phase, REACH_TICKS, REPEL_DMG, SECOND_TICKS};
use saltgrave::pirates::Stage;
use saltgrave::ship::{tile_of, HullKind};
use saltgrave::world::World;
use sg_engine::math::{angle_vec, v2, Vec2};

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

/// Open deep water out in the Reaches, a third of the way to the Storm Wall.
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

fn arm(w: &mut World, id: u32) {
    let s = w.ship_mut(id).unwrap();
    s.hold.add(Item::RoundShot, 300);
    s.hold.add(Item::Powder, 300);
    s.crew = s.spec().crew;
}

#[test]
fn it_never_rises_near_land() {
    let mut w = quiet_world(9);
    w.undock();
    let pid = w.player;
    // in Crown waters, by the hub
    assert!(!w.raise_kraken(pid), "not in the harbor");
    // off a small island's beach
    let isl = w.terrain.islands.iter().position(|i| i.kind == saltgrave::terrain::IslandKind::Islet).unwrap();
    let c = w.terrain.islands[isl].center;
    let r = w.terrain.islands[isl].radius;
    let off = (0..64).map(|k| c + angle_vec(k as f32 / 64.0 * 6.283) * (r + 2.5)).find(|&p| w.fits_at(HullKind::Cutter, p, sg_engine::math::Dir8::N)).unwrap();
    put(&mut w, pid, off);
    assert!(!w.open_deep(off));
    assert!(!w.raise_kraken(pid), "not within sight of a beach");
    // out in open deep water it can
    let sea = open_sea(&w, 0);
    put(&mut w, pid, sea);
    assert!(w.raise_kraken(pid));
}

#[test]
fn it_sinks_a_ship_that_does_not_fight() {
    let mut w = quiet_world(9);
    w.undock();
    let pid = w.player;
    let sea = open_sea(&w, 0);
    put(&mut w, pid, sea);
    assert!(w.raise_kraken(pid));
    for _ in 0..200 {
        w.step();
        if w.kraken.is_none() {
            break;
        }
    }
    let s = w.ships.iter().find(|s| s.id == pid);
    assert!(s.map(|s| s.sinking.is_some() || !s.alive).unwrap_or(true), "rolled over and taken down");
    assert_eq!(w.krakens_slain, 0);
}

#[test]
fn a_well_gunned_ship_kills_it() {
    let mut w = quiet_world(9);
    w.undock();
    let pid = w.player;
    // guns enough to finish it before the second set of arms gets a hold on her
    w.ship_mut(pid).unwrap().kind = HullKind::Frigate;
    {
        let s = w.ship_mut(pid).unwrap();
        s.hull_hp = s.spec().hull;
        s.sails_hp = s.spec().sails;
    }
    arm(&mut w, pid);
    let sea = open_sea(&w, 0);
    put(&mut w, pid, sea);
    assert!(w.raise_kraken(pid));
    let crates = w.crates.len();
    let mut killed = false;
    for k in 0..240 {
        if matches!(w.kraken.as_ref().map(|k| k.phase), Some(Phase::Gripping(_))) {
            w.intent.fire = [k % 2 == 0, k % 2 == 1];
        }
        w.step();
        killed |= w.kraken.as_ref().map(|k| k.dead()).unwrap_or(false);
        if w.kraken.is_none() {
            break;
        }
    }
    assert!(killed, "slain by broadsides");
    assert_eq!(w.krakens_slain, 1);
    assert!(w.player_ship().map(|s| s.sinking.is_none()).unwrap_or(false), "she survives");
    assert!(w.crates.len() > crates, "what it had swallowed floats up");
}

/// A band brought up to a Brigantine, with a Cutter prize in its fleet: two ships.
fn pirate_fleet(w: &mut World) -> (u32, u32, u32) {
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
    let b = w.spawn_band(Some(1)).unwrap();
    for _ in 0..20 {
        w.step();
    }
    let (brig, prize) = (w.band(a).unwrap().flagship(), w.band(b).unwrap().flagship());
    w.capture(brig, prize);
    w.step();
    assert_eq!(w.band(a).unwrap().members.len(), 2, "a two-ship fleet");
    w.band_cd = u32::MAX;
    (a, brig, prize)
}

#[test]
fn it_goes_for_pirates_too_and_a_pirate_fleet_fights_and_kills_it() {
    let mut w = quiet_world(7);
    let (band, brig, cutter) = pirate_fleet(&mut w);
    assert_eq!(w.ship(brig).unwrap().kind, HullKind::Brigantine);
    // out at sea together, the player's ship far off
    let sea = open_sea(&w, 3);
    put(&mut w, brig, sea);
    put(&mut w, cutter, sea + v2(3.2, 2.0));
    arm(&mut w, brig);
    arm(&mut w, cutter);
    let pid = w.player;
    let far = open_sea(&w, 300);
    put(&mut w, pid, far);
    // heading east, so it rises off her bow on the cutter's side whatever course the band
    // happened to be on when it formed
    {
        let s = w.ship_mut(brig).unwrap();
        s.facing = sg_engine::math::Dir8::E;
        s.prev_facing = s.facing;
    }
    // it rises under the brigantine
    assert!(w.raise_kraken(brig));
    let mut killed = false;
    let mut cutter_fired = false;
    let mut closest: f32 = f32::MAX;
    for _ in 0..300 {
        w.step();
        if let (Some(b), Some(c)) = (w.kraken_body(), w.ship(cutter)) {
            if w.kraken.as_ref().map(|k| k.active()).unwrap_or(false) {
                closest = closest.min(c.center().dist(b));
                cutter_fired |= c.reload.iter().any(|&r| r > 0);
            }
        }
        killed |= w.kraken.as_ref().map(|k| k.dead()).unwrap_or(false);
        if w.kraken.is_none() {
            break;
        }
    }
    assert!(killed, "the fleet's broadsides kill it (hp left {:?})", w.kraken.as_ref().map(|k| k.hp));
    assert!(cutter_fired && closest < 6.0, "the rest of the fleet came about and fought it (closest {:.1})", closest);
    assert_eq!(w.krakens_slain, 1);
    let alive = |id: u32| w.ship(id).map(|s| s.alive && s.sinking.is_none()).unwrap_or(false);
    assert!(alive(brig), "the gripped Brigantine survives, her fleet beside her");
    assert!(w.band(band).is_some());
}

#[test]
fn the_storm_raises_it_under_pirates_in_open_water() {
    let mut w = quiet_world(7);
    let (_, brig, _) = pirate_fleet(&mut w);
    let sea = open_sea(&w, 3);
    put(&mut w, brig, sea);
    let pid = w.player;
    let far = open_sea(&w, 300);
    put(&mut w, pid, far);
    // a howling storm right over the pirates
    w.storm.pos = sea;
    w.storm.r = 25.0;
    w.storm.vel = v2(0.0, 0.0);
    w.sea.set_weather(10.0, sg_engine::math::Dir8::W);
    let mut risen_on = None;
    for _ in 0..6000 {
        w.step();
        if let Some(k) = &w.kraken {
            risen_on = Some(k.target);
            break;
        }
        // keep them out there
        let s = w.ship(brig).map(|s| s.center());
        if s.map(|c| c.dist(sea) > 2.0 || !w.open_deep(c)).unwrap_or(true) {
            if w.ship(brig).is_some() {
                put(&mut w, brig, sea);
            }
        }
    }
    let t = risen_on.expect("in time it rises");
    assert_ne!(t, pid, "under the pirates, not you, far off in a calm sea");
}

/// Run an unfought kraken on a Brigantine up to the moment it heaves with both sets of arms on
/// her. Returns (ticks from the first grip to the heave, whether the heave rolled her over).
fn heave_trial(seed: u64) -> Option<(u32, bool)> {
    let mut w = quiet_world(seed);
    w.undock();
    let pid = w.player;
    w.ship_mut(pid).unwrap().kind = HullKind::Brigantine;
    {
        let s = w.ship_mut(pid).unwrap();
        s.hull_hp = s.spec().hull;
    }
    let sea = open_sea(&w, (seed as usize * 7) % 30);
    put(&mut w, pid, sea);
    assert!(w.raise_kraken(pid));
    let mut gripped_at = None;
    for k in 0..200u32 {
        let before = w.kraken.as_ref().map(|k| (k.phase, k.hold));
        w.step();
        if gripped_at.is_none() && matches!(w.kraken.as_ref().map(|k| k.phase), Some(Phase::Gripping(_))) {
            gripped_at = Some(k);
        }
        if let Some((Phase::Gripping(_), Hold::Both(0))) = before {
            let sunk = w.ship(pid).map(|s| s.sinking.is_some() || !s.alive).unwrap_or(true);
            return Some((k - gripped_at.unwrap(), sunk));
        }
        if w.kraken.is_none() {
            break;
        }
    }
    None
}

#[test]
fn a_second_set_of_arms_comes_on_a_timer_and_usually_rolls_her_over() {
    let mut toppled = 0;
    let mut heaves = 0;
    for seed in 0..40 {
        if let Some((ticks, sunk)) = heave_trial(100 + seed) {
            // one set of arms for a while, then the second set comes up her side
            assert!(ticks >= SECOND_TICKS as u32 + REACH_TICKS as u32, "the second set waits its turn ({ticks})");
            heaves += 1;
            toppled += sunk as u32;
        }
    }
    assert!(heaves >= 30, "it gets both sets on an unfought ship ({heaves})");
    let rate = toppled as f32 / heaves as f32;
    assert!(rate > 0.55 && rate < 0.95, "a high chance to roll her over in one go, but not a sure thing ({rate:.2})");
}

#[test]
fn enough_shot_into_the_second_set_beats_it_back() {
    let mut w = quiet_world(9);
    w.undock();
    let pid = w.player;
    w.ship_mut(pid).unwrap().kind = HullKind::Brigantine;
    {
        let s = w.ship_mut(pid).unwrap();
        s.hull_hp = s.spec().hull;
    }
    arm(&mut w, pid);
    let sea = open_sea(&w, 0);
    put(&mut w, pid, sea);
    assert!(w.raise_kraken(pid));
    w.kraken.as_mut().unwrap().hp = 5000.0;
    // she holds both broadsides until the second set shows, then lets it have them
    let mut fired_into = 0.0;
    for _ in 0..200 {
        let reaching = matches!(w.kraken.as_ref().unwrap().hold, Hold::Reaching(_));
        w.intent.fire = [reaching, reaching];
        w.step();
        let k = w.kraken.as_ref().unwrap();
        if matches!(k.hold, Hold::Reaching(_)) && k.repel > 0.0 {
            fired_into = k.repel;
            break;
        }
    }
    assert!(fired_into > 0.0 && fired_into < REPEL_DMG, "her own guns, past the arms on her rail, can't do it alone ({fired_into})");
    // a friend alongside puts a broadside into it too
    w.kraken.as_mut().unwrap().repel += 32.0;
    w.intent.fire = [false, false];
    w.step();
    assert_eq!(w.kraken.as_ref().unwrap().hold, Hold::One(SECOND_TICKS), "the second set fell back");
    assert!(w.player_ship().map(|s| s.sinking.is_none()).unwrap_or(false), "she's still afloat");
}
