//! The Crown stores and the privateer companies: stores hold real stock and use it up, the
//! Crown posts orders (paying over the odds) for what runs short, you or a company ship fill
//! them, the companies build their ships out of the stores, and they go to war with pirate bands
//! (and bands with them).

use saltgrave::ai::Role;
use saltgrave::items::{Inv, Item};
use saltgrave::privateers::{Leg, Task};
use saltgrave::ship::{tile_of, Faction, HullKind};
use saltgrave::world::{DockSite, PlayerState, World};
use sg_engine::math::{angle_vec, v2, Dir8, Vec2};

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

/// Put a ship in free water off a dock (a 10 m navigation cell).
fn put_at_dock(w: &mut World, id: u32, dock: (i32, i32)) {
    let kind = w.ship(id).unwrap().kind;
    let tile = w.find_spot_ignoring(w.dock_tile(dock), kind, Dir8::S, id).expect("room off the dock");
    let s = w.ship_mut(id).unwrap();
    s.pos = tile;
    s.prev_pos = tile;
    s.sail = 0;
}

/// Step until the stores and companies have had their round.
fn round(w: &mut World) {
    let every = w.crown.cfg.think_every;
    w.step();
    while w.tick % every != 0 {
        w.step();
    }
}

/// Company ships at sea.
fn company_ships(w: &World) -> Vec<u32> {
    w.ships.iter().filter(|s| s.alive && s.faction == Faction::Hunter && s.company != 0).map(|s| s.id).collect()
}

/// Every good in a store at its usual level, so nothing else is ordered.
fn fill_stores(w: &mut World) {
    let stock = w.crown.cfg.stock.clone();
    for inv in &mut w.crown.stores {
        for &(i, par, _) in &stock {
            let have = inv.get(i);
            inv.add(i, par * 2 - have.min(par * 2));
        }
    }
}

#[test]
fn every_hub_has_a_stocked_store_and_a_company() {
    let w = World::new(7);
    let hubs = w.terrain.hubs.len();
    assert_eq!(w.crown.stores.len(), hubs);
    assert_eq!(w.crown.companies.len(), hubs, "one privateer company to a hub");
    for h in 0..hubs {
        let stock = w.store_stock(h);
        assert_eq!(stock.len(), w.crown.cfg.stock.len());
        for (item, have, par) in stock {
            assert!(have as f32 >= par as f32 * 0.74 && have <= par, "{:?}: {} of {}", item, have, par);
        }
        let c = w.crown.company_at(h).unwrap();
        assert_eq!(c.fleet.len(), w.crown.cfg.start_fleet.len());
        assert!(c.fleet.iter().all(|s| s.ship == 0), "laid up in the hub, not at sea");
    }
    assert!(w.crown.orders.is_empty());
}

#[test]
fn the_hubs_use_up_their_stock() {
    let mut w = quiet_world(7);
    let before = w.crown.stores[0].get(Item::Fish);
    for _ in 0..600 {
        w.step();
    }
    assert!(w.crown.stores[0].get(Item::Fish) < before, "a quarter of a day eats into the fish");
}

#[test]
fn a_good_that_runs_low_is_posted_for_over_the_odds() {
    let mut w = quiet_world(7);
    fill_stores(&mut w);
    let h = 1;
    let par = w.crown.cfg.par(Item::Rope);
    w.crown.stores[h].take(Item::Rope, u32::MAX);
    w.crown.stores[h].add(Item::Rope, 3);
    round(&mut w);
    let o = w.crown.order_for(h, Item::Rope).expect("the Crown posts for rope").clone();
    assert!(o.qty >= par - 3 && o.qty <= par, "for what's short of its usual level ({})", o.qty);
    assert_eq!(w.crown.orders.len(), 1, "only what's run low is ordered");
    // the pay is worth more than the rope
    let board = &w.boards[h];
    let pay: f32 = w.order_pay(h, Item::Rope, 10).iter().map(|&(i, n)| board.value(i) * n as f32).sum();
    let fair = board.value(Item::Rope) * 10.0;
    assert!(pay >= fair * (1.0 + w.crown.cfg.bump) - 0.01, "pays the bump over fair ({pay} vs {fair})");
    assert!(pay < fair * 1.6, "but not a fortune ({pay} vs {fair})");
}

#[test]
fn you_can_fill_a_crown_order_and_are_paid_for_it() {
    let mut w = quiet_world(7);
    fill_stores(&mut w);
    let h = w.captain.home;
    w.crown.stores[h].take(Item::Rope, u32::MAX);
    round(&mut w);
    let o = w.order_board(h).into_iter().find(|o| o.item == Item::Rope).expect("an order for rope");
    // not from sea
    assert!(w.deliver_order(o.id).is_err());
    w.pstate = PlayerState::Docked(DockSite::Hub(h));
    w.captain.storage[h] = Inv::with(&[(Item::Rope, 100)]);
    let pay = w.order_pay(h, Item::Rope, o.left);
    w.deliver_order(o.id).expect("filled");
    assert_eq!(w.captain.storage[h].get(Item::Rope), 100 - o.left);
    for (i, n) in pay {
        assert!(w.captain.storage[h].get(i) >= n, "paid {:?} into storage", i);
    }
    assert!(w.crown.order_for(h, Item::Rope).is_none(), "the order is filled");
    assert_eq!(w.crown.stores[h].get(Item::Rope), o.left, "and the rope is in the store");
}

#[test]
fn the_general_store_sells_out_of_its_own_stock() {
    let mut w = quiet_world(7);
    let h = w.captain.home;
    w.pstate = PlayerState::Docked(DockSite::Hub(h));
    w.captain.storage[h] = Inv::with(&[(Item::Pine, 30)]);
    let salt = 0; // "Salt x2"
    w.crown.stores[h].take(Item::Salt, u32::MAX);
    let e = w.buy_ware(h, salt).unwrap_err();
    assert!(e.contains("out of salt"), "{e}");
    assert_eq!(w.captain.storage[h].get(Item::Pine), 30, "nothing paid");
    w.crown.stores[h].add(Item::Salt, 10);
    let pine = w.crown.stores[h].get(Item::Pine);
    w.buy_ware(h, salt).expect("in stock again");
    assert_eq!(w.crown.stores[h].get(Item::Salt), 8, "the salt came out of the store");
    assert_eq!(w.crown.stores[h].get(Item::Pine), pine + 3, "and your pine went into it");
}

#[test]
fn a_company_ship_fetches_what_the_crown_is_short_of() {
    let mut w = quiet_world(7);
    fill_stores(&mut w);
    let h = 0;
    let ci = w.crown.companies.iter().position(|c| c.hub == h).unwrap();
    w.crown.stores[h].take(Item::Tar, u32::MAX);
    round(&mut w);
    let ships = company_ships(&w);
    assert_eq!(ships.len(), 1, "one ship sails for it");
    let id = ships[0];
    let s = w.ship(id).unwrap();
    assert_eq!(s.kind, HullKind::Lugger, "the company's carrier");
    let order = w.crown.order_for(h, Item::Tar).unwrap().clone();
    assert_eq!(order.runner, id);
    let Some(Task::Supply { source, leg: Leg::Outbound, .. }) = w.crown.companies[ci].fleet.iter().find(|x| x.ship == id).map(|x| x.task.clone()) else {
        panic!("she's on a supply run")
    };
    assert_ne!(source, w.terrain.hubs[h], "she sails somewhere else for it");
    // bring her to the source: she lies off and loads
    let dock = w.terrain.islands[source].dock;
    put_at_dock(&mut w, id, dock);
    let mut loaded = false;
    for _ in 0..200 {
        w.step();
        let task = w.crown.companies[ci].fleet.iter().find(|x| x.ship == id).map(|x| x.task.clone());
        if let Some(Task::Supply { leg: Leg::Homebound, carried, .. }) = task {
            assert!(carried > 0);
            loaded = true;
            break;
        }
    }
    assert!(loaded, "she loaded and turned for home");
    assert!(w.ship(id).unwrap().hold.get(Item::Tar) >= order.left(), "the tar's in her hold");
    // and home: the tar goes into the store, the company is paid, and she lays up
    let credit = w.crown.companies[ci].credit;
    let home = w.terrain.hub_dock(h);
    put_at_dock(&mut w, id, home);
    for _ in 0..30 {
        w.step();
        if company_ships(&w).is_empty() {
            break;
        }
    }
    assert!(company_ships(&w).is_empty(), "laid up in the hub");
    assert!(w.crown.order_for(h, Item::Tar).is_none(), "the order is met");
    // (less what their own slip bought of it since)
    assert!(w.crown.stores[h].get(Item::Tar) + 6 >= order.left(), "the store has its tar");
    assert!(w.crown.companies[ci].credit > credit, "the company is paid");
    assert_eq!(w.crown.companies[ci].fleet.iter().filter(|x| x.ship == 0).count(), w.crown.companies[ci].fleet.len());
    assert!(w.crown.log.delivered >= order.left());
}

#[test]
fn companies_build_their_ships_out_of_the_store() {
    let mut w = quiet_world(7);
    fill_stores(&mut w);
    let h = 2;
    let ci = w.crown.companies.iter().position(|c| c.hub == h).unwrap();
    // their sloop's been lost: they lay a keel for one
    w.crown.companies[ci].fleet.retain(|s| s.kind == HullKind::Lugger);
    let pine = w.crown.stores[h].get(Item::Pine);
    for _ in 0..(w.crown.cfg.buy_every * 3) {
        w.step();
    }
    let k = w.crown.companies[ci].build.clone().expect("a keel on the slip");
    assert_eq!(k.kind, HullKind::Sloop, "the first ship the fleet's short of");
    assert!(w.crown.stores[h].get(Item::Pine) < pine, "pine bought out of the store");
    let hulls = w.privateer_hulls(h);
    assert_eq!(hulls.len(), 1);
    assert!(hulls[0].1 > 0.0 && hulls[0].1 < 0.5, "materials coming in ({})", hulls[0].1);
    for _ in 0..3000 {
        w.step();
        if w.crown.companies[ci].build.as_ref().map(|b| b.materials_in()).unwrap_or(true) {
            break;
        }
    }
    let p = w.privateer_hulls(h)[0].1;
    assert!(p >= 0.5, "every material in: she's on the slip ({p})");
    w.crown.companies[ci].build.as_mut().unwrap().slip_left = 1;
    for _ in 0..w.crown.cfg.buy_every {
        w.step();
    }
    assert!(w.crown.companies[ci].build.is_none() || w.crown.companies[ci].build.as_ref().unwrap().kind != HullKind::Sloop);
    assert!(w.crown.companies[ci].fleet.iter().any(|s| s.kind == HullKind::Sloop), "launched into the fleet");
    assert!(w.crown.log.launched >= 1);
}

#[test]
fn company_ships_and_bands_fight_only_at_war() {
    let mut w = quiet_world(7);
    let at = open_sea(&w, 0);
    let band = w.debug_band_fleet(&[HullKind::Brigantine], at, Dir8::E).unwrap();
    // war: the company sends its warship out after the band
    let cid = w.crown.companies[0].id;
    w.company_declares_war(cid, band);
    assert!(w.crown.at_war(cid, band));
    round(&mut w);
    let id = company_ships(&w).into_iter().find(|&s| w.ship(s).unwrap().kind == HullKind::Sloop).expect("she sails");
    let task = w.crown.companies[0].fleet.iter().find(|s| s.ship == id).unwrap().task.clone();
    assert!(matches!(task, Task::Hunt { band: b, .. } if b == band), "to hunt the band: {task:?}");
    let flag = w.band(band).unwrap().flagship();
    let (me, them, you) = (w.ship(id).unwrap().clone(), w.ship(flag).unwrap().clone(), w.player_ship().unwrap().clone());
    assert!(w.hostile(&me, &them) && w.hostile(&them, &me), "at war, they fight");
    assert!(!w.hostile(&me, &you), "and leave you be");
    w.crown.companies[0].wars.clear();
    assert!(!w.hostile(&me, &them) && !w.hostile(&them, &me), "at peace, they leave each other be");
    assert!(!w.hostile(&me, &you), "you're still at peace with them");
    // you declare war on them
    let h = w.captain.home;
    w.pstate = PlayerState::Docked(DockSite::Hub(h));
    w.declare_war_on_company(cid).unwrap();
    let me = w.ship(id).unwrap().clone();
    assert!(w.hostile(&me, &you) && w.hostile(&you, &me), "now they're fair game, and so are you");
    assert!(w.make_peace_with_company(cid).is_err(), "peace costs a tribute you haven't got");
    for &(i, n) in &w.crown.cfg.peace_tribute.clone() {
        w.captain.storage[h].add(i, n);
    }
    w.make_peace_with_company(cid).unwrap();
    assert!(!w.hostile(&me, &you));
    // a band can declare war on a company too, and takes its allies in with it
    let other = w.crown.companies[1].id;
    w.band_declares_war(band, other);
    assert!(w.crown.at_war(other, band));
    assert!(w.crown.log.wars_by_bands >= 1);
    // bounty privateers are no part of it
    assert_eq!(w.company_of(&them), 0);
}

#[test]
fn a_company_ship_sunk_by_a_band_means_war() {
    let mut w = quiet_world(7);
    let at = open_sea(&w, 0);
    let band = w.debug_band_fleet(&[HullKind::Cutter], at, Dir8::E).unwrap();
    let flag = w.band(band).unwrap().flagship();
    // (at war with you, so a warship sorties)
    w.crown.companies[0].at_war_with_you = true;
    round(&mut w);
    let id = company_ships(&w)[0];
    let cid = w.crown.companies[0].id;
    let n = w.crown.companies[0].fleet.len();
    put(&mut w, id, at + v2(12.0, 0.0));
    let s = w.ship_mut(id).unwrap();
    s.last_hit_by = Some(flag);
    s.alive = false;
    w.step();
    assert_eq!(w.crown.companies[0].fleet.len(), n - 1, "she's out of the fleet");
    assert!(w.crown.at_war(cid, band), "and the company's at war with the band that sank her");
    assert_eq!(w.crown.log.lost, 1);
}

#[test]
fn the_stores_and_companies_are_saved() {
    let mut w = quiet_world(7);
    fill_stores(&mut w);
    let at = open_sea(&w, 0);
    let band = w.debug_band_fleet(&[HullKind::Brigantine], at, Dir8::E).unwrap();
    w.crown.stores[0].take(Item::Canvas, u32::MAX);
    w.crown.companies[1].fleet.retain(|s| s.kind == HullKind::Lugger);
    let cid = w.crown.companies[0].id;
    w.company_declares_war(cid, band);
    for _ in 0..200 {
        w.step();
    }
    assert!(!company_ships(&w).is_empty() && !w.crown.orders.is_empty() && w.crown.companies[1].build.is_some());
    let bytes = w.save_bytes();
    let mut l = World::load_bytes(&bytes).expect("loads");
    assert_eq!(l.crown.stores, w.crown.stores);
    assert_eq!(l.crown.orders.len(), w.crown.orders.len());
    assert_eq!(l.crown.companies.len(), w.crown.companies.len());
    for (a, b) in l.crown.companies.iter().zip(&w.crown.companies) {
        assert_eq!(
            (a.credit, a.fleet.len(), a.wars.len(), a.build.as_ref().map(|k| k.bill.clone())),
            (b.credit, b.fleet.len(), b.wars.len(), b.build.as_ref().map(|k| k.bill.clone()))
        );
        for (x, y) in a.fleet.iter().zip(&b.fleet) {
            assert_eq!((x.ship, &x.task), (y.ship, &y.task));
        }
    }
    for id in company_ships(&w) {
        assert_eq!(l.ship(id).map(|s| s.company), w.ship(id).map(|s| s.company));
    }
    // and they play on the same
    for _ in 0..400 {
        w.step();
        l.step();
    }
    assert!(w.save_bytes() == l.save_bytes(), "the loaded game plays on as the saved one would have");
}

#[test]
fn a_save_from_before_the_stores_loads_with_them_fresh() {
    let mut w = quiet_world(7);
    for _ in 0..50 {
        w.step();
    }
    let mut bytes = w.save_bytes();
    // an older build had no `crown` field: rename it in the save's name table so this one
    // doesn't know it
    let pat = b"\x05crown";
    let at = bytes.windows(pat.len()).position(|x| x == pat).expect("the field's name is in the table");
    bytes[at + 5] = b'x';
    let mut l = World::load_bytes(&bytes).expect("an older save loads");
    let fresh = World::new(7);
    assert_eq!(l.crown.stores, fresh.crown.stores, "the stores are made fresh");
    assert_eq!(l.crown.companies.len(), fresh.crown.companies.len());
    for _ in 0..50 {
        l.step();
    }
}
