//! Rules from the GDD, checked against the simulation.

use saltgrave::items::{Inv, Item};
use saltgrave::ship::{Faction, HullKind};
use saltgrave::terrain::{IslandKind, Owner};
use saltgrave::world::{build_cost, DockSite, PlayerState, World, COURIER_HOLD_CAP, LANE_FLAG};
use sg_engine::math::Dir8;

fn put(w: &mut World, id: u32, pos: (i32, i32), facing: Dir8) {
    let s = w.ship_mut(id).unwrap();
    s.pos = pos;
    s.prev_pos = pos;
    s.facing = facing;
    s.prev_facing = facing;
    s.move_acc = 0.0;
}

/// A clear Deep spot far from everything, for staging fights.
fn deep_spot(w: &World, kind: HullKind) -> (i32, i32) {
    // out in the Reaches, a third of the way to the Storm Wall
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.3;
    let c = w.terrain.center();
    let pts = (0..256).flat_map(|k| {
        let ang = k as f32 / 256.0 * std::f32::consts::TAU;
        (0..6).map(move |j| c + sg_engine::math::angle_vec(ang) * (r + j as f32 * 9.0))
    });
    for p in pts {
        let (x, y) = (p.x as i32, p.y as i32);
        {
            let ok = (-4..=4).all(|dy| (-4..=4).all(|dx| w.terrain.passable(x + dx, y + dy, true) && w.terrain.current_at(x + dx, y + dy).is_none()));
            let t = w.tile_at(sg_engine::math::v2(x as f32 + 0.5, y as f32 + 0.5));
            if ok
                && w.fits(kind, t, Dir8::N)
                && w.terrain.sd_at(sg_engine::math::v2(x as f32, y as f32)) > 12.0
                && !w.in_storm(sg_engine::math::v2(x as f32, y as f32))
            {
                return t;
            }
        }
    }
    panic!("no deep spot");
}

/// A Crown-waters tile in the shallows: not a lane, not a harbor, room for a cutter.
fn crown_spot(w: &World) -> (i32, i32) {
    let c = w.terrain.center();
    for r in 10..120 {
        for k in 0..64 {
            let a = k as f32 / 64.0 * std::f32::consts::TAU;
            let p = c + sg_engine::math::angle_vec(a) * r as f32;
            let cell = (p.x as i32, p.y as i32);
            let t = w.tile_at(p);
            let deep_near = (-3..=3).any(|dy| (-3..=3).any(|dx| w.terrain.h_tile(cell.0 + dx, cell.1 + dy) < -0.36));
            if w.terrain.in_crown(cell.0, cell.1)
                && w.terrain.sd_at(p) < -6.0
                && !deep_near
                && !w.in_dock_zone(p)
                && w.fits(HullKind::Brigantine, t, Dir8::N)
                && w.find_spot(t, HullKind::Cutter, Dir8::N) == Some(t)
            {
                return t;
            }
        }
    }
    panic!("no crown spot");
}

/// A tile inside one of the lanes, within Crown waters.
fn lane_spot(w: &World) -> (i32, i32) {
    let path = &w.terrain.atlas.lanes[0].path;
    path.iter()
        .find(|p| w.terrain.in_lane(p.x as i32, p.y as i32) && w.terrain.in_crown(p.x as i32, p.y as i32))
        .map(|&p| w.tile_at(p))
        .expect("a lane tile in Crown waters")
}

/// Remove NPCs so tests are isolated.
fn quiet(w: &mut World) {
    let pid = w.player;
    w.ships.retain(|s| s.id == pid);
    w.ais.clear();
    w.spawn_cd = u32::MAX;
    w.hauler_cd = u32::MAX;
}

fn spawn_merchant(w: &mut World, pos: (i32, i32), facing: Dir8) -> u32 {
    w.spawn_ship(HullKind::Sloop, Faction::Merchant, "Test Prize", "Testy", pos, facing)
}

#[test]
fn salvage_share_matches_gdd() {
    let mut w = World::new(1);
    quiet(&mut w);
    let p = deep_spot(&w, HullKind::Sloop);
    let id = spawn_merchant(&mut w, p, Dir8::N);
    w.ship_mut(id).unwrap().hold = Inv::with(&[(Item::Rum, 400)]);
    w.ship_mut(id).unwrap().hull_hp = -1.0;
    // trigger sinking via a tick: set sinking directly through damage path
    w.ship_mut(id).unwrap().sinking = Some(0);
    w.step();
    let floating: u32 = w.crates.iter().map(|c| c.items.get(Item::Rum)).sum();
    let stash: u32 = w.wrecks.iter().map(|wr| wr.stash.get(Item::Rum)).sum();
    // 25% floats, 25% stays for divers, 50% lost (stochastic rounding per stack)
    assert!((99..=101).contains(&floating), "floating {}", floating);
    assert!((99..=101).contains(&stash), "stash {}", stash);
    // fitted cannons: each 50% to stay in the hull (sloop: 6 guns)
    let cannons: u32 = w.wrecks.iter().map(|wr| wr.stash.get(Item::Cannon)).sum();
    assert!(cannons <= 6);
    // the captain escapes in a longboat
    assert!(w.ships.iter().any(|s| s.is_longboat() && s.faction == Faction::Merchant));
}

#[test]
fn boarding_captures_ship_and_hold() {
    let mut w = World::new(2);
    quiet(&mut w);
    let p = deep_spot(&w, HullKind::Sloop);
    let pid = w.player;
    put(&mut w, pid, p, Dir8::N);
    let mid = spawn_merchant(&mut w, (p.0 + 7, p.1), Dir8::N);
    {
        let m = w.ship_mut(mid).unwrap();
        m.crew = 2.0;
        m.sail = 0;
        m.hold = Inv::with(&[(Item::Iron, 20)]);
    }
    w.intent.board = true;
    w.step();
    // her hands are fought on deck: guard a raised blade, swing otherwise
    for _ in 0..400 {
        let Some(b) = w.deck_fight() else { break };
        let raised = b.fight.as_ref().unwrap().melee.men.iter().any(|m| m.up() && m.windup);
        w.intent.guard = raised;
        w.intent.strike = !raised;
        w.step();
    }
    let prize = w.ship(mid).expect("prize still afloat");
    assert_eq!(prize.faction, Faction::Player, "captured");
    assert!(prize.derelict, "prize awaits a captain");
    assert_eq!(prize.hold.get(Item::Iron), 20, "the whole hold comes with her");
    assert!(w.ships.iter().any(|s| s.is_longboat() && s.faction == Faction::Merchant), "their captain rows away");
    // plunder (limited by hold space) then take command
    w.ship_mut(pid).unwrap().hold = Inv::new();
    w.intent.plunder = true;
    w.step();
    assert_eq!(w.player_ship().unwrap().hold.get(Item::Iron), 20);
    w.intent.take_command = true;
    w.step();
    assert_eq!(w.player, mid);
}

#[test]
fn fast_ships_cannot_be_grappled() {
    let mut w = World::new(3);
    quiet(&mut w);
    let p = deep_spot(&w, HullKind::Sloop);
    let pid = w.player;
    put(&mut w, pid, p, Dir8::N);
    let mid = spawn_merchant(&mut w, (p.0 + 7, p.1), Dir8::N);
    let (a, b) = (w.ship(pid).unwrap().clone(), {
        let m = w.ship_mut(mid).unwrap();
        m.sail = 2;
        m.speed_now = 1.0;
        m.clone()
    });
    assert!(w.can_board(&a, &b).is_err());
    let m = w.ship_mut(mid).unwrap();
    m.sails_hp = 5.0; // chain-shotted
    let b = m.clone();
    assert!(w.can_board(&a, &b).is_ok());
}

#[test]
fn crown_waters_are_safe_but_lane_is_not() {
    let mut w = World::new(4);
    quiet(&mut w);
    let pid = w.player;
    let s = w.player_ship().unwrap().clone();
    // starts in the harbor: safe
    assert!(!w.attackable(&s));
    // find a crown, non-lane tile
    let crown = crown_spot(&w);
    let cp = saltgrave::ship::tile_center(crown);
    assert!(w.terrain.in_crown(cp.x as i32, cp.y as i32) && !w.terrain.in_lane_at(cp));
    let spot = w.find_spot(crown, HullKind::Cutter, Dir8::N).unwrap();
    put(&mut w, pid, spot, Dir8::N);
    w.step();
    assert!(!w.attackable(w.player_ship().unwrap()), "Crown waters: no PvP");
    // into the lane
    let lt = lane_spot(&w);
    assert!(w.terrain.in_lane_at(saltgrave::ship::tile_center(lt)));
    put(&mut w, pid, lt, Dir8::SE);
    w.step();
    let s = w.player_ship().unwrap();
    assert!(w.attackable(s), "lanes are open PvP");
    assert_eq!(s.lane_flag, LANE_FLAG);
    // step back into safe Crown water: still flagged for a while
    put(&mut w, pid, spot, Dir8::N);
    w.step();
    assert!(w.attackable(w.player_ship().unwrap()), "no hopping back to safety");
    for _ in 0..LANE_FLAG + 1 {
        w.step();
    }
    assert!(!w.attackable(w.player_ship().unwrap()));
}

#[test]
fn shallows_stop_deep_hulls() {
    let w = World::new(5);
    let crown_shallow = crown_spot(&w);
    assert!(w.fits(HullKind::Brigantine, crown_shallow, Dir8::N));
    assert!(!w.fits(HullKind::Galleon, crown_shallow, Dir8::N), "galleons can't cross the shallows");
    let lane = lane_spot(&w);
    let path = &w.terrain.atlas.lanes[0].path;
    let i = path.iter().position(|&p| w.tile_at(p) == lane).unwrap();
    let lane_dir = Dir8::from_vec(path[(i + 1).min(path.len() - 1)] - path[i.saturating_sub(1)]);
    assert!(w.fits(HullKind::Galleon, lane, lane_dir), "but can use the lane");
    // and a path for a galleon from the Deep to the hub exists only via the lane
    let from = deep_spot(&w, HullKind::Galleon);
    let fc = saltgrave::ship::tile_center(from);
    let path = w.find_path((fc.x as i32, fc.y as i32), w.terrain.hub_dock(w.captain.home), HullKind::Galleon);
    assert!(!path.is_empty());
    assert!(path.iter().all(|&(x, y)| !w.terrain.in_crown(x, y)
        || w.terrain.in_lane(x, y)
        || w.in_dock_zone(sg_engine::math::v2(x as f32 + 0.5, y as f32 + 0.5))
        || w.terrain.h_tile(x, y) < -0.36));
}

#[test]
fn courier_rules() {
    let mut w = World::new(6);
    quiet(&mut w);
    assert!(w.courier_out().is_ok());
    let s = w.player_ship().unwrap();
    assert!(s.cover > 0, "cover on arrival");
    assert!(w.terrain.sd_at(s.center()) > 5.0, "dropped out in the Deep");
    assert!(!w.attackable(s), "untouchable under cover");
    assert!(w.courier_out().is_err(), "one trip per cooldown");
    // big hulls never ride; light holds only
    let mut w = World::new(6);
    quiet(&mut w);
    let pid = w.player;
    w.ship_mut(pid).unwrap().kind = HullKind::Galleon;
    assert!(w.courier_check().is_err());
    w.ship_mut(pid).unwrap().kind = HullKind::Brigantine;
    w.ship_mut(pid).unwrap().hold = Inv::with(&[(Item::Hemp, COURIER_HOLD_CAP + 1)]);
    assert!(w.courier_check().is_err());
    w.ship_mut(pid).unwrap().hold = Inv::with(&[(Item::Hemp, COURIER_HOLD_CAP)]);
    assert!(w.courier_check().is_ok());
}

#[test]
fn barter_board_taxes_in_kind_and_escrows() {
    let mut w = World::new(7);
    let h = w.captain.home;
    w.captain.storage[h] = Inv::with(&[(Item::Rum, 1000), (Item::Hemp, 1000)]);
    // post an offer: goods leave storage into escrow
    let now = w.tick;
    w.boards[h].post(&mut w.captain.storage[h], Item::Rum, 100, Item::Iron, 10, 2, now).unwrap();
    assert_eq!(w.captain.storage[h].get(Item::Rum), 800);
    let id = w.boards[h].offers.iter().find(|o| o.poster == saltgrave::economy::Poster::Player).unwrap().id;
    assert!(w.boards[h].cancel(id, &mut w.captain.storage[h]));
    assert_eq!(w.captain.storage[h].get(Item::Rum), 1000);
    // fill an NPC offer for something we have
    w.boards[h].offers.clear();
    w.boards[h].spawn_npc_offer(&mut w.rng, 0);
    let o = w.boards[h].offers[0].clone();
    w.captain.storage[h].add(o.want, o.want_lot * o.lots);
    let before = w.captain.storage[h].get(o.give);
    let r = w.boards[h].fill(o.id, o.lots, &mut w.captain.storage[h], &mut w.rng, 1).unwrap();
    let got = w.captain.storage[h].get(o.give) - before;
    let gross = o.give_lot * o.lots;
    assert_eq!(got + r.tax_taken, gross);
    assert!(r.tax_taken as f32 <= (gross as f32 * 0.01).ceil());
}

#[test]
fn losing_a_ship_longboat_then_plank() {
    let mut w = World::new(8);
    quiet(&mut w);
    let p = deep_spot(&w, HullKind::Cutter);
    let pid = w.player;
    put(&mut w, pid, p, Dir8::N);
    w.ship_mut(pid).unwrap().sinking = Some(0);
    w.step();
    let lb = w.player_ship().expect("in a longboat");
    assert!(lb.is_longboat());
    assert_eq!(w.captain.charms.len(), 2);
    w.walk_the_plank();
    assert_eq!(w.player, 0);
    assert!(w.captain.charms.is_empty(), "plank costs charms and tattoos");
    assert_eq!(w.pstate, PlayerState::Docked(DockSite::Hub(w.captain.home)));
    assert!(w.claim_free_cutter().is_ok(), "never stranded");
    assert_eq!(w.player_ship().unwrap().kind, HullKind::Cutter);
}

#[test]
fn ransom_keeps_charms_and_pays_from_storage() {
    let mut w = World::new(9);
    let h = w.captain.home;
    w.captain.storage[h] = Inv::with(&[(Item::Rum, 10)]);
    // pirates now muster as bands at the Crown, so call one up to be the captor
    let band = w.spawn_band(None).unwrap();
    let captor = w.band(band).unwrap().flagship();
    w.pstate = PlayerState::Captive { captor, ransom: Inv::with(&[(Item::Rum, 4)]) };
    w.pay_ransom();
    assert_eq!(w.captain.storage[h].get(Item::Rum), 6);
    assert_eq!(w.captain.charms.len(), 2);
    assert_eq!(w.pstate, PlayerState::Sailing);
}

#[test]
fn claim_islet_and_build_brigantine() {
    let mut w = World::new(10);
    quiet(&mut w);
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
    put(&mut w, pid, spot, Dir8::N);
    w.ship_mut(pid).unwrap().hold = Inv::with(&[(Item::Pine, 15), (Item::Hemp, 10)]);
    w.intent.plant = true;
    w.step();
    assert_eq!(w.terrain.islands[ii].owner, Owner::Player);
    assert_eq!(w.coves.len(), 1);
    assert_eq!(w.dock_available(), Some(DockSite::Cove(ii)));
    w.dock(DockSite::Cove(ii));
    for (it, n) in build_cost(HullKind::Brigantine) {
        w.cove_mut(ii).unwrap().warehouse.add(it, n);
    }
    w.build_ship(HullKind::Brigantine, Some(ii)).unwrap();
    assert_eq!(w.player_ship().unwrap().kind, HullKind::Brigantine);
    assert!(w.ship(pid).unwrap().derelict, "old cutter stays moored at the cove");
}

#[test]
fn gathering_and_fishing_train_skills() {
    let mut w = World::new(11);
    quiet(&mut w);
    let (ii, dock, res) = w
        .terrain
        .islands
        .iter()
        .enumerate()
        .find(|(_, i)| i.kind == IslandKind::Islet && i.owner == Owner::Unclaimed && i.wave <= w.open_wave)
        .map(|(k, i)| (k, w.dock_tile(i.dock), i.resource().unwrap()))
        .unwrap();
    let pid = w.player;
    let spot = w.find_spot(dock, HullKind::Cutter, Dir8::N).unwrap();
    put(&mut w, pid, spot, Dir8::N);
    w.ship_mut(pid).unwrap().sail = 0;
    w.intent.work = true;
    for _ in 0..40 {
        w.step();
    }
    assert!(w.player_ship().unwrap().hold.get(res) >= 8, "gathered {:?}", res);
    assert!(w.terrain.islands[ii].stock < w.terrain.islands[ii].max_stock);
    assert!(w.captain.objectives[3]);
}

#[test]
fn simulation_is_deterministic() {
    let run = || {
        let mut w = World::new(42);
        let _ = w.courier_out();
        for k in 0..800 {
            w.intent.turn = if k % 9 == 0 { 1 } else { 0 };
            w.intent.sail = if k % 50 == 0 { 1 } else { 0 };
            w.intent.fire_auto = k % 11 == 0;
            w.step();
        }
        w.ships.iter().map(|s| (s.id, s.pos, s.facing.0, (s.hull_hp * 10.0) as i32)).collect::<Vec<_>>()
    };
    assert_eq!(run(), run());
}

#[test]
fn deep_goods_bought_at_the_crown_are_no_use_until_you_leave_its_waters() {
    use saltgrave::crafting::{Station, CRAFTS};
    use saltgrave::world::yard_hulls;
    // the Crown board still trades anything barterable, Deep goods, metals and cannon included
    let mut w = World::new(7);
    let h = w.captain.home;
    w.captain.storage[h] = Inv::with(&[(Item::Cotton, 1000)]);
    let now = w.tick;
    w.boards[h].post(&mut w.captain.storage[h], Item::Cotton, 20, Item::Cannon, 1, 2, now).expect("you can post for cannon at the Crown");
    w.boards[h].post(&mut w.captain.storage[h], Item::Cotton, 10, Item::Ironwood, 1, 2, now).expect("and for ironwood");
    // say it all came in: storage full of goods past the first ship
    w.captain.storage[h] = Inv::with(&[
        (Item::Cannon, 20),
        (Item::Ironwood, 60),
        (Item::Hardwood, 120),
        (Item::DeepIron, 30),
        (Item::Steel, 10),
        (Item::Iron, 40),
        (Item::Pine, 120),
        (Item::Charcoal, 20),
    ]);
    w.captain.exp = saltgrave::skills::xp_for_level(30);
    for s in [saltgrave::skills::Skill::Smithing, saltgrave::skills::Skill::Founding, saltgrave::skills::Skill::Tanning] {
        w.captain.skills.xp[s as usize] = saltgrave::skills::xp_for_level(30);
    }
    w.dock(DockSite::Hub(h));
    // the Crown's stations make starter goods only, whatever's in storage
    for (k, c) in CRAFTS.iter().enumerate() {
        if c.at == Station::Hand || c.crown {
            continue;
        }
        let at = w.crown_station(h, c.at).unwrap();
        let why = w.make_craft(k, &at).unwrap_err();
        assert!(why.contains("Crown"), "{}: {}", c.name, why);
    }
    // and its slip lays starter hulls only: the cannon and ironwood can't go into a Sloop here
    let isl = w.terrain.hubs[h];
    assert_eq!(yard_hulls(w.terrain.islands[isl].kind), &[HullKind::Cutter, HullKind::Lugger]);
}
