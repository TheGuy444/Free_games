//! Your holdings: claiming a cove, farming its fields, refitting your ship there out of your own
//! stores, pirate raids on it, and your fleet of up to three ships.

use saltgrave::atlas::Biome;
use saltgrave::holdings::{refit_cost, Crop, Defence, FleetOrder, Refit, CONSORTS_MAX, FLEET_MAX, UPKEEP_EVERY};
use saltgrave::items::{Inv, Item};
use saltgrave::pirates::Stage;
use saltgrave::ship::{Faction, HullKind};
use saltgrave::terrain::{IslandKind, Owner};
use saltgrave::world::{DockSite, World};
use sg_engine::math::Dir8;

fn put(w: &mut World, id: u32, pos: (i32, i32), facing: Dir8) {
    let s = w.ship_mut(id).unwrap();
    s.pos = pos;
    s.prev_pos = pos;
    s.facing = facing;
    s.prev_facing = facing;
    s.move_acc = 0.0;
    s.sail = 0;
}

/// Nobody else at sea: no NPCs, no bands.
fn quiet(seed: u64) -> World {
    let mut w = World::new(seed);
    let pid = w.player;
    w.ships.retain(|s| s.id == pid);
    w.ais.clear();
    w.spawn_cd = u32::MAX;
    w.hauler_cd = u32::MAX;
    w.band_cd = u32::MAX;
    w.estate.raid_cd = u32::MAX;
    w
}

/// Plant your flag on the first charted, unclaimed Islet. Returns the island.
fn claim(w: &mut World) -> usize {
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
    put(w, pid, spot, Dir8::N);
    w.ship_mut(pid).unwrap().hold = Inv::with(&[(Item::Pine, 15), (Item::Hemp, 10)]);
    w.intent.plant = true;
    w.step();
    assert_eq!(w.terrain.islands[ii].owner, Owner::Player);
    ii
}

/// A ship of yours lying derelict right alongside your own.
fn derelict_alongside(w: &mut World, kind: HullKind) -> u32 {
    let p = w.player_ship().unwrap().clone();
    for r in 2..40 {
        for (dx, dy) in [(r, 0), (-r, 0), (0, r), (0, -r), (r, r), (-r, r), (r, -r), (-r, -r)] {
            let at = (p.pos.0 + dx, p.pos.1 + dy);
            if w.find_spot(at, kind, p.facing) != Some(at) {
                continue;
            }
            let id = w.spawn_ship(kind, Faction::Player, "Spare", "nobody", at, p.facing);
            let ok = World::adjacent(w.player_ship().unwrap(), w.ship(id).unwrap());
            if ok {
                let s = w.ship_mut(id).unwrap();
                s.derelict = true;
                s.crew = 3.0;
                return id;
            }
            w.ships.retain(|s| s.id != id);
        }
    }
    panic!("no room alongside");
}

#[test]
fn claiming_lays_out_fields_and_brings_seed() {
    let mut w = quiet(10);
    let ii = claim(&mut w);
    let h = w.holding(ii).expect("a holding comes with the cove");
    assert_eq!(h.fields.len(), 2, "an Islet has two fields");
    assert!(h.fields.iter().all(|f| f.sown.is_none()));
    let wh = &w.coves.iter().find(|c| c.island == ii).unwrap().warehouse;
    assert_eq!(wh.get(Item::Grain), 4, "a sack of seed grain comes ashore with the flag");
}

#[test]
fn sow_grow_and_harvest_into_the_warehouse() {
    let mut w = quiet(10);
    let ii = claim(&mut w);
    w.set_crop(ii, 0, Crop::Grain).unwrap();
    w.sow(ii, 0).expect("seed grain in the warehouse");
    assert_eq!(w.cove_mut(ii).unwrap().warehouse.get(Item::Grain), 2);
    assert!(w.harvest(ii, 0).is_err(), "not ripe yet");
    assert!(w.set_crop(ii, 0, Crop::Hemp).is_err(), "can't change crops once it's sown");
    let (ticks, n) = w.crop_terms(ii, Crop::Grain);
    for _ in 0..ticks {
        w.step();
    }
    assert!(w.holding(ii).unwrap().fields[0].ripe(w.tick));
    w.work_field(ii, 0).unwrap();
    assert!(w.cove_mut(ii).unwrap().warehouse.get(Item::Grain) >= 2 + n);
    assert!(w.holding(ii).unwrap().fields[0].sown.is_none(), "harvested fields lie fallow");
    // nothing to sow with
    w.cove_mut(ii).unwrap().warehouse.take(Item::Hemp, 99);
    w.set_crop(ii, 1, Crop::Hemp).unwrap();
    assert!(w.sow(ii, 1).is_err(), "hemp needs hemp seed");
}

#[test]
fn a_ripe_field_left_standing_rots() {
    let mut w = quiet(10);
    let ii = claim(&mut w);
    w.sow(ii, 0).unwrap();
    let (ticks, n) = w.crop_terms(ii, w.holding(ii).unwrap().fields[0].crop);
    for _ in 0..ticks * 2 + 2 {
        w.step();
    }
    assert!(w.holding(ii).unwrap().fields[0].rotting(w.tick));
    let item = w.holding(ii).unwrap().fields[0].crop.item();
    let before = w.cove_mut(ii).unwrap().warehouse.get(item);
    w.harvest(ii, 0).unwrap();
    let after = w.cove_mut(ii).unwrap().warehouse.get(item);
    assert!(after - before <= n / 2 + 1, "half of it rotted");
}

#[test]
fn crops_suit_their_biomes() {
    assert!(Crop::Cane.suit(Biome::Tropical) > Crop::Cane.suit(Biome::Temperate) * 3.0);
    assert!(Crop::Grain.suit(Biome::Temperate) > Crop::Grain.suit(Biome::Tropical));
    assert_eq!(Crop::best_for(Biome::Tropical), Crop::Cane);
    assert_eq!(Crop::best_for(Biome::Temperate), Crop::Grain);
    assert_eq!(Crop::best_for(Biome::Arid), Crop::Cotton);
    let w = World::new(3);
    let isl = |b: Biome| w.terrain.islands.iter().position(|i| i.biome == b && i.kind.claimable());
    if let (Some(t), Some(c)) = (isl(Biome::Tropical), isl(Biome::Temperate)) {
        let (tt, tn) = w.crop_terms(t, Crop::Cane);
        let (ct, cn) = w.crop_terms(c, Crop::Cane);
        assert!(tn > cn && tt < ct, "cane grows bigger and faster in the tropics");
    }
}

#[test]
fn hands_farm_faster_and_bring_in_the_harvest() {
    let mut w = quiet(10);
    let ii = claim(&mut w);
    w.crew.earned = true;
    w.sign_on_mates();
    w.ship_mut(w.player).unwrap().hold.add(Item::Rations, 30);
    w.dock(DockSite::Cove(ii));
    w.cove_mut(ii).unwrap().warehouse.add(Item::Grain, 10);
    w.set_crop(ii, 0, Crop::Grain).unwrap();
    w.sow(ii, 0).unwrap();
    while w.crew.order != saltgrave::crew::Order::Farm {
        w.crew_order_toggle();
    }
    let (ticks, n) = w.crop_terms(ii, Crop::Grain);
    let grain0 = w.cove_mut(ii).unwrap().warehouse.get(Item::Grain);
    for _ in 0..(ticks * 3 / 4 + 20) {
        w.step();
    }
    let grain = w.cove_mut(ii).unwrap().warehouse.get(Item::Grain);
    assert!(grain >= grain0 + n - 2, "the hands harvested a field that grows half as fast again ({} -> {})", grain0, grain);
    assert!(w.holding(ii).unwrap().fields[0].sown.is_some(), "and sowed it again");
}

#[test]
fn refits_take_every_material_from_your_stores() {
    let mut w = quiet(10);
    let ii = claim(&mut w);
    let pid = w.player;
    assert!(w.refit(ii, Refit::Planking).is_err(), "only docked at the cove");
    w.dock(DockSite::Cove(ii));
    w.ship_mut(pid).unwrap().hold = Inv::new();
    assert!(w.refit(ii, Refit::Planking).is_err(), "nothing to build with");
    let cost = refit_cost(w.player_ship().unwrap(), Refit::Planking).unwrap();
    // half in the warehouse, the rest in the hold
    for &(i, n) in &cost {
        w.cove_mut(ii).unwrap().warehouse.add(i, n / 2);
        w.ship_mut(pid).unwrap().hold.add(i, n - n / 2);
    }
    let hull0 = w.player_ship().unwrap().max_hull();
    w.refit(ii, Refit::Planking).unwrap();
    let s = w.player_ship().unwrap();
    assert!(s.max_hull() > hull0 * 1.15);
    assert!((s.hull_hp - s.max_hull()).abs() < 0.01, "new planking is sound");
    for &(i, _) in &cost {
        assert_eq!(w.cove_mut(ii).unwrap().warehouse.get(i) + w.player_ship().unwrap().hold.get(i), 0, "all of it used");
    }
    // the hold refit makes room, and every refit stops at level 2
    let haul0 = w.player_ship().unwrap().haul();
    for _ in 0..2 {
        let c = refit_cost(w.player_ship().unwrap(), Refit::Hold).unwrap();
        for (i, n) in c {
            w.cove_mut(ii).unwrap().warehouse.add(i, n);
        }
        w.refit(ii, Refit::Hold).unwrap();
    }
    assert!(w.player_ship().unwrap().haul() as f32 >= haul0 as f32 * 1.45);
    assert!(refit_cost(w.player_ship().unwrap(), Refit::Hold).is_none());
    assert!(w.refit(ii, Refit::Hold).is_err());
    // bigger hulls pay more
    let big = saltgrave::ship::Ship::new(999, HullKind::Galleon, Faction::Player, "Big", "You", (0, 0), Dir8::N);
    let small = saltgrave::ship::Ship::new(998, HullKind::Cutter, Faction::Player, "Small", "You", (0, 0), Dir8::N);
    let total = |c: Vec<(Item, u32)>| c.iter().map(|x| x.1).sum::<u32>();
    assert!(total(refit_cost(&big, Refit::Rig).unwrap()) > total(refit_cost(&small, Refit::Rig).unwrap()) * 4);
}

/// A band whose flagship lies off your cove, patrolling, ready to raid.
fn raider_at(w: &mut World, ii: usize, kind: HullKind) -> (u32, u32) {
    w.pirate_cfg.max_bands = 1;
    let band = w.spawn_band(Some(0)).expect("a band musters");
    w.musters.clear();
    let sid = w.band(band).unwrap().flagship();
    let b = w.bands.iter_mut().find(|b| b.id == band).unwrap();
    b.settled = true;
    b.members[0].stage = Stage::Patrol;
    let dock = w.dock_tile(w.terrain.islands[ii].dock);
    // swap in the hull we want, near the dock
    let spot = w.find_spot(dock, kind, Dir8::N).unwrap();
    {
        let s = w.ship_mut(sid).unwrap();
        s.kind = kind;
        s.hull_hp = kind.spec().hull;
        s.crew = kind.spec().crew;
        // shot and powder aboard, or she'd make for home to fill her magazine first
        s.hold = saltgrave::pirates::magazine(kind);
    }
    put(w, sid, spot, Dir8::N);
    (band, sid)
}

fn send_raid(w: &mut World, ii: usize) {
    w.estate.cfg.grace = 0;
    w.estate.cfg.raid_chance = 1.0;
    w.holding_mut(ii).unwrap().claimed = 0;
    w.estate.raid_cd = 0;
}

#[test]
fn raiders_sack_the_warehouse_fields_and_moored_ships() {
    let mut w = quiet(10);
    let ii = claim(&mut w);
    // your ship sails far off; your old cutter lies moored at the cove
    let pid = w.player;
    let old = derelict_alongside(&mut w, HullKind::Cutter);
    let hub = w.dock_tile(w.terrain.hub_dock(0));
    let far = w.find_spot(hub, HullKind::Cutter, Dir8::N).unwrap();
    put(&mut w, pid, far, Dir8::N);
    w.cove_mut(ii).unwrap().warehouse.add(Item::Iron, 20);
    w.cove_mut(ii).unwrap().warehouse.add(Item::Rum, 10);
    w.sow(ii, 0).unwrap();
    w.holding_mut(ii).unwrap().fields[0].sown = Some((0, 1)); // ripe already
    let (_band, sid) = raider_at(&mut w, ii, HullKind::Brigantine);
    send_raid(&mut w, ii);
    let mut landed = false;
    for _ in 0..400 {
        w.step();
        landed |= w.estate.raids.iter().any(|r| r.landed.is_some());
        if landed && w.estate.raids.is_empty() {
            break;
        }
    }
    assert!(landed, "they came in and landed");
    assert!(w.estate.raids.is_empty(), "and finished the raid");
    let wh = &w.coves.iter().find(|c| c.island == ii).unwrap().warehouse;
    assert_eq!(wh.get(Item::Iron), 10, "half the iron is gone");
    assert_eq!(wh.get(Item::Rum), 5);
    let raider = w.ship(sid).unwrap();
    assert_eq!(raider.hold.get(Item::Iron), 10, "the loot is in the raider's hold");
    assert!(w.holding(ii).unwrap().fields[0].sown.is_none(), "the ripe crop was taken");
    assert_eq!(w.holding(ii).unwrap().raided, 1);
    let o = w.ship(old);
    assert!(o.map(|s| s.faction != Faction::Player || s.sinking.is_some()).unwrap_or(true), "the moored cutter is lost to them");
}

#[test]
fn a_stockade_cuts_the_loot() {
    let mut w = quiet(10);
    let ii = claim(&mut w);
    let pid = w.player;
    let hub = w.dock_tile(w.terrain.hub_dock(0));
    let far = w.find_spot(hub, HullKind::Cutter, Dir8::N).unwrap();
    put(&mut w, pid, far, Dir8::N);
    w.cove_mut(ii).unwrap().warehouse.add(Item::Pine, 30);
    w.cove_mut(ii).unwrap().warehouse.add(Item::Rope, 6);
    w.build_defence(ii, Defence::Stockade).unwrap();
    assert_eq!(w.holding(ii).unwrap().stockade, 1);
    w.cove_mut(ii).unwrap().warehouse.add(Item::Iron, 20);
    raider_at(&mut w, ii, HullKind::Brigantine);
    send_raid(&mut w, ii);
    for _ in 0..400 {
        w.step();
        if w.holding(ii).unwrap().raided > 0 {
            break;
        }
    }
    assert_eq!(w.holding(ii).unwrap().raided, 1);
    assert_eq!(w.cove_mut(ii).unwrap().warehouse.get(Item::Iron), 14, "behind a stockade they get away with 30%");
}

#[test]
fn being_at_the_dock_drives_raiders_off() {
    let mut w = quiet(10);
    let ii = claim(&mut w);
    w.cove_mut(ii).unwrap().warehouse.add(Item::Iron, 20);
    let pid = w.player;
    let hub = w.dock_tile(w.terrain.hub_dock(0));
    let far = w.find_spot(hub, HullKind::Cutter, Dir8::N).unwrap();
    put(&mut w, pid, far, Dir8::N);
    raider_at(&mut w, ii, HullKind::Cutter);
    send_raid(&mut w, ii);
    for _ in 0..200 {
        w.step();
        if w.estate.raids.iter().any(|r| r.landed.is_some()) {
            break;
        }
    }
    assert!(w.estate.raids.iter().any(|r| r.landed.is_some()), "they landed");
    // you come in to the dock while they're ashore
    let dock = w.dock_tile(w.terrain.islands[ii].dock);
    let spot = w.find_spot(dock, HullKind::Cutter, Dir8::N).unwrap();
    put(&mut w, pid, spot, Dir8::N);
    w.step();
    assert!(w.estate.raids.is_empty(), "driven off");
    for _ in 0..100 {
        w.step();
    }
    assert_eq!(w.cove_mut(ii).unwrap().warehouse.get(Item::Iron), 20, "nothing taken");
    assert_eq!(w.holding(ii).unwrap().raided, 0);
}

#[test]
fn fleet_is_three_ships_at_most() {
    assert_eq!(FLEET_MAX, 3);
    assert_eq!(CONSORTS_MAX, 2);
    let w = World::new(1);
    assert_eq!(w.pirate_cfg.max_fleet, 5, "bands still run up to five");
    let mut w = quiet(10);
    let a = derelict_alongside(&mut w, HullKind::Cutter);
    w.join_fleet().unwrap();
    let b = derelict_alongside(&mut w, HullKind::Cutter);
    w.join_fleet().unwrap();
    assert_eq!(w.estate.fleet, vec![a, b]);
    assert!(!w.ship(a).unwrap().derelict);
    let c = derelict_alongside(&mut w, HullKind::Cutter);
    assert!(w.join_fleet().is_err(), "a third consort is one too many");
    assert!(w.ship(c).unwrap().derelict);
    assert_eq!(w.consorts().len(), 2);
}

#[test]
fn consorts_follow_and_starving_crews_desert() {
    let mut w = quiet(10);
    let pid = w.player;
    // out in open water
    let isl = claim(&mut w);
    let _ = isl;
    let a = derelict_alongside(&mut w, HullKind::Cutter);
    w.join_fleet().unwrap();
    assert_eq!(w.estate.order, FleetOrder::Follow);
    let food = UPKEEP_EVERY as usize;
    w.ship_mut(a).unwrap().hold = Inv::new();
    w.ship_mut(a).unwrap().crew = 3.0;
    // no food in her hold: her hands go hungry, then desert, and she drops out of the fleet
    for _ in 0..food * 6 {
        w.step();
    }
    assert!(w.ship(a).unwrap().derelict, "her hands deserted");
    assert!(w.estate.fleet.is_empty());
    let _ = pid;
}

#[test]
fn consorts_keep_station_on_you() {
    let mut w = quiet(10);
    let pid = w.player;
    let _ = claim(&mut w);
    let a = derelict_alongside(&mut w, HullKind::Cutter);
    w.join_fleet().unwrap();
    w.ship_mut(a).unwrap().hold.add(Item::Rations, 20);
    w.ship_mut(a).unwrap().crew = HullKind::Cutter.spec().crew;
    // sail off; she follows
    let d0 = w.ship(a).unwrap().center().dist(w.player_ship().unwrap().center());
    w.ship_mut(pid).unwrap().sail = 2;
    for _ in 0..150 {
        w.step();
    }
    let pc = w.player_ship().unwrap().center();
    let moved = w.ship(a).unwrap().center().dist(pc);
    assert!(w.ship(a).unwrap().speed_now > 0.0 || moved < 8.0, "she's under way with you");
    assert!(moved < d0 + 12.0, "she kept up ({} -> {})", d0, moved);
}

#[test]
fn shifting_your_flag_to_a_consort() {
    let mut w = quiet(10);
    let pid = w.player;
    let a = derelict_alongside(&mut w, HullKind::Sloop);
    w.join_fleet().unwrap();
    w.intent.take_command = true;
    w.step();
    assert_eq!(w.player, a, "you sail the sloop now");
    assert_eq!(w.estate.fleet, vec![pid], "and your cutter takes her place in the fleet");
    assert!(!w.ship(pid).unwrap().derelict);
}

#[test]
fn grain_feeds_the_crew_and_bakes_into_rations() {
    assert!(saltgrave::crew::food_value(Item::Grain).is_some());
    let r = saltgrave::world::RECIPES.iter().find(|r| r.cost.iter().any(|c| c.0 == Item::Grain)).expect("a grain recipe");
    assert_eq!(r.out.0, Item::Rations);
}

#[test]
fn copper_sheathing_and_metal_refits() {
    let mut w = quiet(10);
    let ii = claim(&mut w);
    let pid = w.player;
    w.dock(DockSite::Cove(ii));
    w.ship_mut(pid).unwrap().hold = Inv::new();
    let s0 = w.player_ship().unwrap().clone();
    let cost = refit_cost(&s0, Refit::Sheathing).unwrap();
    assert!(cost.iter().any(|c| c.0 == Item::Copper), "sheathing is copper");
    for (i, n) in cost {
        w.cove_mut(ii).unwrap().warehouse.add(i, n);
    }
    w.refit(ii, Refit::Sheathing).unwrap();
    let s = w.player_ship().unwrap();
    assert!(s.max_hull() > s0.max_hull() * 1.05, "sheathing toughens the hull");
    assert!(saltgrave::holdings::refit_bonus(&s.refits, |d| d.speed) > 0.0, "and faster");
    // the second level of every refit wants a metal off the Forge
    let mut s1 = s0.clone();
    s1.refits = [1; saltgrave::holdings::REFIT_COUNT];
    let metals = [Item::Iron, Item::Steel, Item::Copper, Item::Bronze];
    for r in saltgrave::holdings::ALL_REFITS {
        let c = refit_cost(&s1, r).unwrap();
        assert!(c.iter().any(|x| metals.contains(&x.0)), "{} level 2 takes metal", r.name());
    }
}
