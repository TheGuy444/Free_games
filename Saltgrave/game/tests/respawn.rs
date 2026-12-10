//! Death and what you leave behind: you wake at your home hub with an empty pack, your ship
//! sails on with whoever took her (hold and all) until you take her back or she's sunk, and
//! every cove of yours is contested for 30 minutes: get back to it or lose it to a band.

use saltgrave::ai::Role;
use saltgrave::forage::Thing;
use saltgrave::items::{Inv, Item};
use saltgrave::ship::{tile_of, Faction, HullKind};
use saltgrave::terrain::{IslandKind, Owner};
use saltgrave::world::{DockSite, PlayerState, World};
use sg_engine::math::{v2, Dir8, Vec2};

/// Nobody else at sea: no NPCs, no bands, no monsters.
fn quiet(seed: u64) -> World {
    let mut w = World::new(seed);
    let pid = w.player;
    w.ships.retain(|s| s.id == pid);
    w.ais.clear();
    w.spawn_cd = u32::MAX;
    w.hauler_cd = u32::MAX;
    w.band_cd = u32::MAX;
    w.estate.raid_cd = u32::MAX;
    w.monsters.kraken = false;
    w.monsters.serpent = false;
    w
}

fn put(w: &mut World, id: u32, pos: (i32, i32)) {
    let s = w.ship_mut(id).unwrap();
    s.pos = pos;
    s.prev_pos = pos;
    s.facing = Dir8::N;
    s.prev_facing = Dir8::N;
    s.move_acc = 0.0;
    s.sail = 0;
}

fn dock_of(w: &World, island: usize) -> Vec2 {
    let d = w.terrain.islands[island].dock;
    v2(d.0 as f32 + 0.5, d.1 as f32 + 0.5)
}

/// Plant your flag on the first charted, unclaimed Islet. Returns the island.
fn claim(w: &mut World) -> usize {
    w.undock();
    let (ii, dock) = w
        .terrain
        .islands
        .iter()
        .enumerate()
        .find(|(_, i)| i.kind == IslandKind::Islet && i.owner == Owner::Unclaimed && i.wave <= w.open_wave)
        .map(|(k, i)| (k, w.dock_tile(i.dock)))
        .unwrap();
    let pid = w.player;
    let spot = w.find_spot(dock, HullKind::Cutter, Dir8::N).unwrap();
    put(w, pid, spot);
    w.ship_mut(pid).unwrap().hold = Inv::with(&[(Item::Pine, 15), (Item::Hemp, 10)]);
    w.intent.plant = true;
    w.step();
    assert_eq!(w.terrain.islands[ii].owner, Owner::Player);
    ii
}

/// Sail the player's ship far off, out of everyone's way.
fn player_away(w: &mut World, from: Vec2) {
    let pid = w.player;
    let far = (0..400)
        .map(|k| from + sg_engine::math::angle_vec(k as f32 * 0.7) * (150.0 + k as f32))
        .find(|&p| w.open_deep(p) && w.fits_at(HullKind::Cutter, p, Dir8::N))
        .expect("open water far off");
    put(w, pid, tile_of(far));
}

/// A spot for a hull of this kind at a cove's dock.
fn at_dock(w: &World, island: usize, kind: HullKind) -> (i32, i32) {
    let d = w.dock_tile(w.terrain.islands[island].dock);
    w.find_spot(d, kind, Dir8::N).expect("room at the dock")
}

/// You, in a ship of your own, back at sea (as after respawning and fitting out again).
fn new_ship(w: &mut World, kind: HullKind, pos: (i32, i32)) -> u32 {
    let id = w.spawn_ship(kind, Faction::Player, "Second Chance", "You", pos, Dir8::N);
    w.player = id;
    w.pstate = PlayerState::Sailing;
    id
}

/// A band patrolling near an island, a little way off its dock.
fn band_near(w: &mut World, island: usize, kinds: &[HullKind], skip: usize) -> u32 {
    let c = w.terrain.islands[island].center;
    let r = w.terrain.islands[island].radius;
    let p = (0..720)
        .map(|k| c + sg_engine::math::angle_vec(k as f32 / 720.0 * 6.283) * (r + 25.0))
        .filter(|&p| w.open_deep(p) && (0..8).all(|i| w.open_deep(p + sg_engine::math::angle_vec(i as f32 / 8.0 * 6.283) * 8.0)))
        .cycle()
        .nth(skip * 37)
        .expect("open water near the island");
    w.debug_band_fleet(kinds, p, Dir8::N).expect("a band")
}

#[test]
fn dying_empties_your_pack_and_wakes_you_at_home_with_your_coves_contested() {
    let mut w = quiet(3);
    let ii = claim(&mut w);
    w.captain.pack.slots.push(Thing::Stone);
    w.captain.pack.slots.push(Thing::StoneAxe);
    w.captain.pack.quiver = 12;
    let skills = w.captain.skills.total();
    let storage = w.captain.storage[w.captain.home].clone();
    w.walk_the_plank();
    assert_eq!(w.player, 0, "you're ashore at the hub, with no ship under you");
    assert_eq!(w.pstate, PlayerState::Docked(DockSite::Hub(w.captain.home)));
    assert!(w.captain.pack.slots.is_empty() && w.captain.pack.quiver == 0, "what you carried is gone");
    assert_eq!(w.captain.skills.total(), skills, "skills are never lost");
    assert_eq!(w.captain.storage[w.captain.home].iter().count(), storage.iter().count(), "hub storage is kept");
    let c = w.afterlife.contest(ii).expect("the cove is contested");
    assert_eq!(c.until, w.tick + w.afterlife.cfg.window);
    assert_eq!(w.afterlife.cfg.window, 3000, "30 minutes of 0.6 s ticks");
    assert_eq!(w.terrain.islands[ii].owner, Owner::Player, "still yours, for now");
    assert_eq!(w.afterlife.log.deaths, 1);
    // dying again doesn't put the clock back
    let until = c.until;
    w.step();
    w.walk_the_plank();
    assert_eq!(w.afterlife.contest(ii).unwrap().until, until);
}

#[test]
fn a_band_keeps_your_ship_hold_and_all_even_from_a_small_rig() {
    let mut w = quiet(5);
    w.undock();
    let pid = w.player;
    w.ship_mut(pid).unwrap().hold = Inv::with(&[(Item::Rum, 20), (Item::Iron, 7)]);
    let at = w.player_ship().unwrap().center();
    let band = w
        .debug_band_fleet(&[HullKind::Cutter], at + v2(30.0, 0.0), Dir8::N)
        .or_else(|| w.debug_band_fleet(&[HullKind::Cutter], at + v2(-30.0, 0.0), Dir8::N))
        .unwrap();
    let flag = w.band(band).unwrap().flagship();
    w.capture(flag, pid);
    assert!(w.player_ship().unwrap().is_longboat(), "you got away in the longboat");
    let s = w.ship(pid).expect("your ship is still afloat").clone();
    assert!(s.alive && s.sinking.is_none(), "a small rig would strip and scuttle any other prize, but not yours");
    assert_eq!(s.faction, Faction::Pirate);
    assert_eq!(s.band, band, "she's in their fleet");
    assert!(w.band(band).unwrap().member(pid).is_some());
    assert_eq!(s.hold.get(Item::Rum), 20, "her hold is as you left it");
    assert_eq!(s.hold.get(Item::Iron), 7);
    assert!(w.afterlife.is_lost(pid));
    assert_eq!(w.lost_ships().len(), 1);
    for _ in 0..30 {
        w.step();
    }
    assert!(w.ship(pid).is_some_and(|s| s.alive && s.band == band), "she sails on with them");
    // and she's never broken up for a bigger hull on their slip
    if let Some(bd) = &w.band(band).unwrap().build {
        assert_ne!(bd.for_ship, pid);
    }
}

#[test]
fn with_their_fleet_full_your_ship_sails_on_as_a_free_pirate() {
    let mut w = quiet(5);
    w.undock();
    let pid = w.player;
    w.ship_mut(pid).unwrap().hold = Inv::with(&[(Item::Rum, 20)]);
    let at = w.player_ship().unwrap().center();
    let kinds = [HullKind::Brigantine, HullKind::Cutter, HullKind::Cutter, HullKind::Cutter, HullKind::Cutter];
    let band = (1..20).find_map(|k| w.debug_band_fleet(&kinds, at + v2(25.0 + k as f32 * 5.0, 0.0), Dir8::N)).unwrap();
    assert_eq!(w.band(band).unwrap().members.len(), 5);
    let flag = w.band(band).unwrap().flagship();
    w.capture(flag, pid);
    let s = w.ship(pid).unwrap().clone();
    assert!(s.alive && s.sinking.is_none(), "not scuttled");
    assert_eq!((s.faction, s.band), (Faction::Pirate, 0), "a free pirate under her prize crew");
    assert!(s.crew >= 1.0);
    assert_eq!(s.hold.get(Item::Rum), 20);
    assert!(w.ais.iter().any(|a| a.ship == pid && a.role == Role::Pirate));
    assert_eq!(w.band(band).unwrap().members.len(), 5, "the fleet still caps at five");
    assert!(w.afterlife.is_lost(pid));
}

#[test]
fn you_can_board_and_take_your_ship_back_with_her_hold() {
    let mut w = quiet(5);
    w.undock();
    let old = w.player;
    w.ship_mut(old).unwrap().hold = Inv::with(&[(Item::Rum, 20)]);
    let at = w.player_ship().unwrap().center();
    let band = w
        .debug_band_fleet(&[HullKind::Brigantine], at + v2(30.0, 0.0), Dir8::N)
        .or_else(|| w.debug_band_fleet(&[HullKind::Brigantine], at + v2(-30.0, 0.0), Dir8::N))
        .unwrap();
    let flag = w.band(band).unwrap().flagship();
    w.capture(flag, old);
    w.walk_the_plank();
    assert!(w.afterlife.is_lost(old), "still out there after you die");
    // back at sea in a new ship, you catch her and win her deck
    let spot = w.find_spot(tile_of(at + v2(0.0, 20.0)), HullKind::Brigantine, Dir8::N).unwrap();
    let me = new_ship(&mut w, HullKind::Brigantine, spot);
    w.capture(me, old);
    let s = w.ship(old).unwrap().clone();
    assert_eq!(s.faction, Faction::Player, "she's yours again");
    assert!(s.derelict, "alongside, waiting for you to take command");
    assert_eq!(s.hold.get(Item::Rum), 20);
    assert!(!w.afterlife.is_lost(old));
    assert_eq!(w.afterlife.log.ships_retaken, 1);
    w.step();
    assert!(w.band(band).is_none_or(|b| b.member(old).is_none()), "out of their fleet");
}

#[test]
fn a_lost_ship_that_goes_to_the_bottom_is_gone_for_good() {
    let mut w = quiet(5);
    w.undock();
    let old = w.player;
    let at = w.player_ship().unwrap().center();
    let band = w
        .debug_band_fleet(&[HullKind::Brigantine], at + v2(30.0, 0.0), Dir8::N)
        .or_else(|| w.debug_band_fleet(&[HullKind::Brigantine], at + v2(-30.0, 0.0), Dir8::N))
        .unwrap();
    let flag = w.band(band).unwrap().flagship();
    w.capture(flag, old);
    w.ship_mut(old).unwrap().alive = false;
    w.step();
    assert!(w.afterlife.lost.is_empty());
    assert_eq!(w.afterlife.log.ships_sunk, 1);
}

#[test]
fn back_at_your_cove_in_time_it_is_yours_again() {
    let mut w = quiet(7);
    let ii = claim(&mut w);
    let at = dock_of(&w, ii);
    player_away(&mut w, at);
    w.walk_the_plank();
    assert!(w.afterlife.contested(ii));
    let spot = at_dock(&w, ii, HullKind::Cutter);
    new_ship(&mut w, HullKind::Cutter, spot);
    w.step();
    assert!(!w.afterlife.contested(ii), "your own ship at the dock raises your colours again");
    assert_eq!(w.terrain.islands[ii].owner, Owner::Player);
    assert_eq!(w.afterlife.log.reclaimed, 1);
}

#[test]
fn nobody_comes_back_and_the_cove_is_abandoned() {
    let mut w = quiet(7);
    let ii = claim(&mut w);
    let at = dock_of(&w, ii);
    player_away(&mut w, at);
    w.afterlife.cfg.window = 30;
    w.walk_the_plank();
    for _ in 0..40 {
        w.step();
    }
    assert!(!w.afterlife.contested(ii));
    assert_eq!(w.terrain.islands[ii].owner, Owner::Unclaimed, "anyone's now");
    assert!(w.coves.iter().all(|c| c.island != ii));
    assert!(w.holding(ii).is_none());
    assert_eq!(w.afterlife.log.abandoned, 1);
}

/// Die with a cove and a band nearby, with contenders sent at every check.
fn contested_cove(seed: u64, kinds: &[&[HullKind]]) -> (World, usize, Vec<u32>) {
    let mut w = quiet(seed);
    let ii = claim(&mut w);
    let at = dock_of(&w, ii);
    player_away(&mut w, at);
    w.cove_mut(ii).unwrap().warehouse = Inv::with(&[(Item::Grain, 30), (Item::Iron, 10)]);
    let bands: Vec<u32> = kinds.iter().enumerate().map(|(k, ks)| band_near(&mut w, ii, ks, k)).collect();
    w.afterlife.cfg.contest_chance = 1.0;
    w.afterlife.cfg.contest_every = 1;
    w.walk_the_plank();
    (w, ii, bands)
}

/// Step until a band has sent a ship for the cove, then put her at the dock. Returns her id.
fn contender_at_dock(w: &mut World, ii: usize, band: u32) -> u32 {
    for _ in 0..20 {
        if let Some(x) = w.afterlife.contest(ii).and_then(|c| c.contenders.iter().find(|x| x.band == band)) {
            let (id, kind) = (x.ship, w.ship(x.ship).unwrap().kind);
            let spot = at_dock(w, ii, kind);
            put(w, id, spot);
            return id;
        }
        w.step();
    }
    panic!("no contender from band {}", band);
}

#[test]
fn an_escort_that_holds_your_dock_takes_the_island_for_a_new_allied_band() {
    let (mut w, ii, bands) = contested_cove(11, &[&[HullKind::Brigantine, HullKind::Cutter]]);
    let band = bands[0];
    let flag = w.band(band).unwrap().flagship();
    let ship = contender_at_dock(&mut w, ii, band);
    assert_ne!(ship, flag, "they send an escort, the flagship stays home");
    // (room in her hold for the loot)
    w.ship_mut(ship).unwrap().hold = Inv::new();
    for _ in 0..(w.afterlife.cfg.hold_ticks + 30) {
        w.step();
        if w.terrain.islands[ii].owner != Owner::Player {
            break;
        }
    }
    assert_eq!(w.terrain.islands[ii].owner, Owner::Unclaimed);
    assert!(w.coves.iter().all(|c| c.island != ii), "your cove is gone");
    let colony = w.bands.iter().find(|b| b.home == ii).expect("a band holds it now");
    assert_ne!(colony.id, band);
    assert_eq!(colony.flagship(), ship);
    assert!(w.allied(colony.id, band), "allied to the band that sent her");
    assert!(w.band(band).unwrap().member(ship).is_none());
    let h = &w.ship(ship).unwrap().hold;
    assert!(h.get(Item::Iron) == 10 && h.get(Item::Grain) > 0, "the warehouse goes into her hold, best goods first");
    assert_eq!(w.afterlife.log.taken, 1);
}

#[test]
fn a_lone_ship_that_takes_your_cove_moves_her_band_there() {
    let (mut w, ii, bands) = contested_cove(11, &[&[HullKind::Brigantine]]);
    let band = bands[0];
    let old_home = w.band(band).unwrap().home;
    contender_at_dock(&mut w, ii, band);
    for _ in 0..(w.afterlife.cfg.hold_ticks + 30) {
        w.step();
    }
    assert_eq!(w.band(band).unwrap().home, ii, "one fleet, one island: they move");
    assert_ne!(old_home, ii);
    assert_eq!(w.terrain.islands[ii].owner, Owner::Unclaimed);
}

#[test]
fn two_bands_after_the_same_cove_go_to_war_for_it() {
    let (mut w, ii, bands) = contested_cove(13, &[&[HullKind::Brigantine], &[HullKind::Brigantine]]);
    let (a, b) = (bands[0], bands[1]);
    assert!(!w.allied(a, b) && !w.at_war(a, b));
    for _ in 0..10 {
        w.step();
        if w.afterlife.contest(ii).map(|c| c.contenders.len()).unwrap_or(0) >= 2 {
            break;
        }
    }
    assert_eq!(w.afterlife.contest(ii).unwrap().contenders.len(), 2);
    assert!(w.at_war(a, b), "it's war for the island");
}

#[test]
fn allies_leave_a_cove_to_the_ally_already_going_for_it() {
    let (mut w, ii, bands) = contested_cove(13, &[&[HullKind::Brigantine], &[HullKind::Brigantine]]);
    let (a, b) = (bands[0], bands[1]);
    w.settle_pact(a, b, saltgrave::factions::Pact::Allied);
    for _ in 0..10 {
        w.step();
    }
    assert_eq!(w.afterlife.contest(ii).unwrap().contenders.len(), 1);
}

#[test]
fn your_ship_at_the_dock_keeps_a_contender_from_holding_it() {
    let (mut w, ii, bands) = contested_cove(11, &[&[HullKind::Brigantine]]);
    let ship = contender_at_dock(&mut w, ii, bands[0]);
    // you come back in a galleon and lie at the dock alongside her
    let d = w.dock_tile(w.terrain.islands[ii].dock);
    let spot = w.find_spot_ignoring(d, HullKind::Galleon, Dir8::N, ship).unwrap();
    let me = new_ship(&mut w, HullKind::Galleon, spot);
    w.ship_mut(me).unwrap().hull_hp = 10_000.0;
    for _ in 0..(w.afterlife.cfg.hold_ticks + 20) {
        w.step();
        put(&mut w, me, spot);
    }
    assert_eq!(w.terrain.islands[ii].owner, Owner::Player, "they can't hold it with you there");
    let c = w.afterlife.contest(ii);
    // either it's still being fought over, or you drove her off and took it back
    assert!(c.is_none_or(|c| c.held.is_none()));
}

#[test]
fn your_lost_ship_is_never_sent_off_the_edge_of_the_world() {
    // idle pirates far from you are quietly despawned; a ship of yours that was taken must not be
    let mut w = quiet(5);
    w.undock();
    let pid = w.player;
    let at = w.player_ship().unwrap().center();
    let kinds = [HullKind::Brigantine, HullKind::Cutter, HullKind::Cutter, HullKind::Cutter, HullKind::Cutter];
    let band = (1..20).find_map(|k| w.debug_band_fleet(&kinds, at + v2(25.0 + k as f32 * 5.0, 0.0), Dir8::N)).unwrap();
    let flag = w.band(band).unwrap().flagship();
    w.capture(flag, pid);
    assert!(w.ais.iter().any(|a| a.ship == pid && a.role == Role::Pirate), "a free pirate under a prize crew");
    // she sails far off, with nobody in her sights
    let far = (0..2000)
        .map(|k| at + sg_engine::math::angle_vec(k as f32 * 0.37) * (300.0 + k as f32 * 0.2))
        .find(|&p| w.open_deep(p) && w.fits_at(HullKind::Cutter, p, Dir8::N))
        .expect("open water far off");
    put(&mut w, pid, tile_of(far));
    w.spawn_cd = 0;
    for _ in 0..3 {
        if let Some(a) = w.ais.iter_mut().find(|a| a.ship == pid) {
            a.target = None;
            a.provoked = false;
        }
        w.step();
    }
    assert!(w.ship(pid).is_some_and(|s| s.alive), "still out there to be taken back");
    assert!(w.afterlife.is_lost(pid));
    assert_eq!(w.afterlife.log.ships_sunk, 0, "and not reported sunk");
}

#[test]
fn a_cove_a_band_took_is_theirs_until_they_are_finished() {
    let (mut w, ii, bands) = contested_cove(11, &[&[HullKind::Brigantine]]);
    let band = bands[0];
    contender_at_dock(&mut w, ii, band);
    for _ in 0..(w.afterlife.cfg.hold_ticks + 30) {
        w.step();
    }
    assert_eq!(w.band(band).unwrap().home, ii);
    // back in a ship of your own, at the island they took: no planting your flag over theirs
    let d = w.dock_tile(w.terrain.islands[ii].dock);
    let flag = w.band(band).unwrap().flagship();
    let spot = w.find_spot_ignoring(d, HullKind::Cutter, Dir8::N, flag).unwrap();
    let me = new_ship(&mut w, HullKind::Cutter, spot);
    w.ship_mut(me).unwrap().hold = Inv::with(&[(Item::Pine, 15), (Item::Hemp, 10)]);
    w.intent.plant = true;
    w.step();
    assert_eq!(w.terrain.islands[ii].owner, Owner::Unclaimed, "it's their hold now");
    assert!(w.coves.iter().all(|c| c.island != ii));
    assert_eq!(w.ship(me).unwrap().hold.get(Item::Pine), 15, "nothing paid");
}

#[test]
fn a_bounty_follows_its_band_to_the_cove_it_took() {
    let (mut w, ii, bands) = contested_cove(11, &[&[HullKind::Brigantine]]);
    let band = bands[0];
    let old_home = w.band(band).unwrap().home;
    w.outpost.bounties.push(saltgrave::bounty::Bounty {
        id: 99,
        band,
        band_name: "them".into(),
        island: old_home,
        hub: 0,
        posted: w.tick,
        purse: vec![(Item::Pearl, 1)],
        hunters: Vec::new(),
    });
    contender_at_dock(&mut w, ii, band);
    for _ in 0..(w.afterlife.cfg.hold_ticks + 30) {
        w.step();
    }
    assert_eq!(w.band(band).unwrap().home, ii);
    assert_eq!(w.outpost.bounty_on(band).unwrap().island, ii, "the privateers hunt them where they are now");
}

#[test]
fn lying_at_the_dock_when_the_window_closes_is_not_a_claim() {
    let (mut w, ii, bands) = contested_cove(11, &[&[HullKind::Brigantine]]);
    let band = bands[0];
    let old_home = w.band(band).unwrap().home;
    contender_at_dock(&mut w, ii, band);
    // the window closes part way through her hold
    let close = w.tick + w.afterlife.cfg.hold_ticks / 2;
    w.afterlife.contests.iter_mut().find(|c| c.island == ii).unwrap().until = close;
    for _ in 0..(w.afterlife.cfg.hold_ticks / 2 + 20) {
        w.step();
    }
    assert!(w.afterlife.contest(ii).is_none(), "the window has closed");
    assert_eq!(w.afterlife.log.taken, 0, "she never saw her claim through");
    assert_eq!(w.afterlife.log.abandoned, 1);
    assert_eq!(w.band(band).unwrap().home, old_home, "the band stays where it was");
    assert_eq!(w.terrain.islands[ii].owner, Owner::Unclaimed);
}
