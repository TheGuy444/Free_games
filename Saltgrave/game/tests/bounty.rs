//! The captain's log and the Crown bounty outpost: islands are logged when you sail to them,
//! the chart and the outpost only know what's in your log, a bounty hires Crown privateers who
//! hunt the band, and the purse is paid when the band is finished.

use saltgrave::ai::Role;
use saltgrave::items::Item;
use saltgrave::ship::{tile_of, Faction, HullKind};
use saltgrave::world::{DockSite, PlayerState, World, Zone};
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

/// A settled band of these hulls near `skip`'s open water, and its home island.
fn band_at(w: &mut World, kinds: &[HullKind], skip: usize) -> (u32, usize) {
    let at = open_sea(w, skip);
    let id = w.debug_band_fleet(kinds, at, Dir8::E).expect("a band");
    let home = w.band(id).unwrap().home;
    (id, home)
}

/// Docked at the player's home hub, with plenty in storage for stakes.
fn dock_home(w: &mut World) -> usize {
    let h = w.captain.home;
    w.pstate = PlayerState::Docked(DockSite::Hub(h));
    w.captain.storage[h].add(Item::Rations, 100);
    w.captain.storage[h].add(Item::Rum, 100);
    w.captain.storage[h].add(Item::Powder, 200);
    h
}

/// Water a cutter floats in off this island's shore, within `max` of it.
fn water_off(w: &World, k: usize, max: f32) -> Option<Vec2> {
    let isl = &w.terrain.islands[k];
    (3..=max as i32)
        .flat_map(|d| (0..64).map(move |i| isl.center + angle_vec(i as f32 / 64.0 * 6.283) * (isl.radius + d as f32)))
        .find(|&p| w.fits_at(HullKind::Cutter, p, Dir8::N) && w.fits_at(HullKind::Cutter, p, Dir8::E))
}

fn hunters(w: &World) -> Vec<u32> {
    w.ships.iter().filter(|s| s.alive && s.faction == Faction::Hunter && s.company == 0).map(|s| s.id).collect()
}

#[test]
fn coordinates_read_like_a_navigators_log() {
    let w = quiet_world(7);
    let c = w.terrain.center();
    assert_eq!(w.coords(c), "14°00'N 62°00'W");
    assert_eq!(w.coords(c + v2(0.0, -90.0)), "15°30'N 62°00'W", "north is up the chart");
    assert_eq!(w.coords(c + v2(30.0, 0.0)), "14°00'N 61°30'W", "east is to the right");
}

#[test]
fn hubs_are_known_and_islands_are_logged_only_once_you_sail_to_them() {
    let mut w = quiet_world(7);
    w.step();
    for &h in &w.terrain.hubs {
        assert!(w.logged(h), "every chart has the Crown hubs");
    }
    let (k, off) = (0..w.terrain.islands.len())
        .filter(|&k| w.terrain.islands[k].kind.claimable() && w.charted(k) && !w.logged(k))
        .find_map(|k| water_off(&w, k, 10.0).map(|p| (k, p)))
        .expect("an island with water off it");
    assert!(!w.logged(k));
    assert!(w.destinations().iter().all(|d| d.at != w.terrain.islands[k].center), "no course to an island you've never seen");
    // sail up to it
    let isl = w.terrain.islands[k].clone();
    let pid = w.player;
    put(&mut w, pid, off);
    w.events.clear();
    w.step();
    assert!(w.logged(k), "within sight of its shore, it goes in the log");
    let said = w.events.iter().any(|e| matches!(e, saltgrave::world::Event::Msg(m, _) if m.contains(&isl.name) && m.contains(&w.coords(isl.center))));
    assert!(said, "you're told its coordinates");
}

#[test]
fn islands_under_the_waves_fog_are_never_logged() {
    let mut w = quiet_world(7);
    let (k, off) = (0..w.terrain.islands.len())
        .filter(|&k| w.terrain.islands[k].kind.claimable() && !w.charted(k))
        .find_map(|k| water_off(&w, k, 8.0).map(|p| (k, p)))
        .expect("a fogged island");
    let pid = w.player;
    put(&mut w, pid, off);
    w.step();
    assert!(!w.logged(k));
}

#[test]
fn the_outpost_needs_your_coordinates_and_a_band_there() {
    let mut w = quiet_world(7);
    let (_, home) = band_at(&mut w, &[HullKind::Cutter], 0);
    assert!(w.post_bounty(home).unwrap_err().contains("dock"), "posted at a Crown outpost");
    let h = dock_home(&mut w);
    let e = w.post_bounty(home).unwrap_err();
    assert!(e.contains("coordinates"), "{}", e);
    assert!(w.bounty_board(h).is_empty(), "the board only lists holds in your log");
    assert_eq!(w.unlogged_holds(), 1);
    // an island in your log that nobody holds
    let free = (0..w.terrain.islands.len()).find(|&k| k != home && w.terrain.islands[k].kind.claimable() && w.charted(k)).unwrap();
    w.log_island(free);
    assert!(w.post_bounty(free).unwrap_err().contains("No pirate band"));
    w.log_island(home);
    assert_eq!(w.bounty_board(h).len(), 1);
    assert_eq!(w.unlogged_holds(), 0);
}

#[test]
fn posting_pays_the_stake_and_privateers_muster_in_the_harbor() {
    let mut w = quiet_world(7);
    let (band, home) = band_at(&mut w, &[HullKind::Brigantine, HullKind::Cutter], 0);
    w.log_island(home);
    let h = dock_home(&mut w);
    let before = w.captain.storage[h].clone();
    let row = w.bounty_board(h)[0].clone();
    assert_eq!(row.band, band);
    assert_eq!(row.ships, 2);
    w.post_bounty(home).expect("bounty posted");
    for &(item, n) in &row.stake {
        assert_eq!(w.captain.storage[h].get(item), before.get(item) - n, "stake of {:?} paid", item);
    }
    let hs = hunters(&w);
    assert_eq!(hs.len(), 3, "one more privateer than the band has ships");
    for &id in &hs {
        let s = w.ship(id).unwrap();
        assert_eq!(s.kind, HullKind::Brigantine, "matched to the band's biggest hull");
        assert_eq!(w.zone_at(s.center()), Zone::Harbor, "they muster in the hub's harbor");
        assert!(w.ais.iter().any(|a| a.ship == id && a.role == Role::Hunter));
    }
    assert!(w.post_bounty(home).unwrap_err().contains("already"), "one bounty per band");
    assert_eq!(w.bounty_board(h)[0].hunters_afloat, 3);
}

#[test]
fn no_stake_no_bounty() {
    let mut w = quiet_world(7);
    let (_, home) = band_at(&mut w, &[HullKind::Cutter], 0);
    w.log_island(home);
    let h = w.captain.home;
    w.pstate = PlayerState::Docked(DockSite::Hub(h));
    w.captain.storage[h] = saltgrave::items::Inv::new();
    assert!(w.post_bounty(home).unwrap_err().contains("want"));
    assert!(hunters(&w).is_empty());
    assert!(w.outpost.bounties.is_empty());
}

#[test]
fn privateers_and_pirates_are_enemies_and_nobody_else_s() {
    let mut w = quiet_world(7);
    let (band, home) = band_at(&mut w, &[HullKind::Cutter], 0);
    w.log_island(home);
    dock_home(&mut w);
    w.post_bounty(home).unwrap();
    let hunter = w.ship(hunters(&w)[0]).unwrap().clone();
    let pirate = w.ship(w.band(band).unwrap().flagship()).unwrap().clone();
    let me = w.player_ship().unwrap().clone();
    assert!(w.hostile(&hunter, &pirate) && w.hostile(&pirate, &hunter));
    assert!(!w.hostile(&hunter, &me) && !w.hostile(&me, &hunter), "the Crown's privateers leave you be");
}

#[test]
fn you_finish_the_band_and_collect_the_whole_purse() {
    let mut w = quiet_world(7);
    let (band, home) = band_at(&mut w, &[HullKind::Cutter], 0);
    w.log_island(home);
    let h = dock_home(&mut w);
    w.post_bounty(home).unwrap();
    let purse = w.outpost.bounties[0].purse.clone();
    assert!(purse.iter().any(|&(i, _)| i == Item::Pearl));
    let before = w.captain.storage[h].clone();
    let flag = w.band(band).unwrap().flagship();
    let pid = w.player;
    let s = w.ship_mut(flag).unwrap();
    s.last_hit_by = Some(pid);
    s.alive = false;
    w.step();
    assert!(w.band(band).is_none());
    assert!(w.outpost.bounties.is_empty());
    for &(item, n) in &purse {
        assert_eq!(w.captain.storage[h].get(item), before.get(item) + n, "{:?}", item);
    }
    assert!(w.outpost.settled[0].by_you);
}

#[test]
fn someone_else_finishes_them_and_you_get_the_informants_share() {
    let mut w = quiet_world(7);
    let (band, home) = band_at(&mut w, &[HullKind::Brigantine], 0);
    w.log_island(home);
    let h = dock_home(&mut w);
    w.post_bounty(home).unwrap();
    let purse = w.outpost.bounties[0].purse.clone();
    let before = w.captain.storage[h].clone();
    let flag = w.band(band).unwrap().flagship();
    let hunter = hunters(&w)[0];
    let s = w.ship_mut(flag).unwrap();
    s.last_hit_by = Some(hunter);
    s.alive = false;
    w.step();
    assert!(w.outpost.bounties.is_empty());
    for &(item, n) in &purse {
        let half = (n as f32 * w.outpost.cfg.informant_share).round() as u32;
        assert_eq!(w.captain.storage[h].get(item), before.get(item) + half, "{:?}", item);
    }
    assert!(!w.outpost.settled[0].by_you);
}

#[test]
fn privateers_sail_out_to_the_island_and_stand_down_when_the_job_is_done() {
    let mut w = quiet_world(7);
    let (band, home) = band_at(&mut w, &[HullKind::Cutter], 0);
    // the band's ship away on an excursion, so the privateers have to sail out
    let away = open_sea(&w, 200);
    let flag = w.band(band).unwrap().flagship();
    put(&mut w, flag, away);
    w.ship_mut(flag).unwrap().crew = 0.0; // a ghost ship: nobody to sail her home
    w.log_island(home);
    dock_home(&mut w);
    w.post_bounty(home).unwrap();
    w.undock();
    let pid = w.player;
    let far = open_sea(&w, 400);
    put(&mut w, pid, far);
    let id = hunters(&w)[0];
    let isl = w.terrain.islands[home].clone();
    let d0 = w.ship(id).unwrap().center().dist(isl.center);
    let mut best = d0;
    for _ in 0..3000 {
        w.step();
        if let Some(s) = w.ship(id) {
            best = best.min(s.center().dist(isl.center));
        }
        if best < isl.radius + 25.0 {
            break;
        }
    }
    assert!(best < isl.radius + 25.0, "a privateer reached the band's waters ({} -> {})", d0, best);
    // the band is finished: they head home and stand down
    let s = w.ship_mut(flag).unwrap();
    s.alive = false;
    for _ in 0..4000 {
        w.step();
        if hunters(&w).is_empty() {
            break;
        }
    }
    assert!(hunters(&w).is_empty(), "the squadron stood down in harbor");
}

#[test]
fn privateers_fight_the_band_they_were_hired_against() {
    let mut w = quiet_world(7);
    let at = open_sea(&w, 0);
    let band = w.debug_band_fleet(&[HullKind::Cutter], at, Dir8::E).unwrap();
    let home = w.band(band).unwrap().home;
    w.log_island(home);
    dock_home(&mut w);
    w.post_bounty(home).unwrap();
    w.undock();
    let pid = w.player;
    let far = open_sea(&w, 400);
    put(&mut w, pid, far);
    // bring the squadron straight to the fight
    for (k, id) in hunters(&w).into_iter().enumerate() {
        put(&mut w, id, at + angle_vec(k as f32 * 2.0) * 9.0);
        w.ship_mut(id).unwrap().sail = 1;
    }
    let flag = w.band(band).unwrap().flagship();
    for _ in 0..1500 {
        w.step();
        if w.band(band).is_none() {
            break;
        }
    }
    assert!(w.band(band).is_none(), "two sloops of privateers finish a lone cutter");
    assert!(w.ship(flag).map(|s| !s.alive || s.sinking.is_some() || s.faction != Faction::Pirate).unwrap_or(true));
    assert_eq!(w.outpost.settled.len(), 1);
}

#[test]
fn lost_privateers_leave_the_bounty_standing_and_you_can_hire_more() {
    let mut w = quiet_world(7);
    let (band, home) = band_at(&mut w, &[HullKind::Cutter], 0);
    w.log_island(home);
    let h = dock_home(&mut w);
    w.post_bounty(home).unwrap();
    for id in hunters(&w) {
        w.ship_mut(id).unwrap().alive = false;
    }
    w.step();
    assert_eq!(w.outpost.bounties.len(), 1, "the bounty stands");
    assert_eq!(w.bounty_board(h)[0].hunters_afloat, 0);
    assert!(w.band(band).is_some());
    w.post_bounty(home).expect("a fresh squadron");
    assert_eq!(hunters(&w).len(), 2);
    assert_eq!(w.outpost.bounties.len(), 1, "still the one bounty");
}

#[test]
fn the_outpost_carries_only_so_many_bounties() {
    let mut w = quiet_world(7);
    let n = w.outpost.cfg.max_open;
    let mut homes = Vec::new();
    let mut skip = 0;
    while homes.len() < n + 1 && skip < 700 {
        let at = open_sea(&w, skip);
        skip += 37;
        if let Some(id) = w.debug_band_fleet(&[HullKind::Cutter], at, Dir8::E) {
            homes.push(w.band(id).unwrap().home);
        }
    }
    assert!(homes.len() > n, "enough bands for the test");
    dock_home(&mut w);
    for &k in &homes {
        w.log_island(k);
    }
    for &k in homes.iter().take(n) {
        w.post_bounty(k).unwrap();
    }
    assert!(w.post_bounty(homes[n]).unwrap_err().contains("only carry"));
}

#[test]
fn you_cant_board_a_privateer() {
    let mut w = quiet_world(7);
    let (_, home) = band_at(&mut w, &[HullKind::Cutter], 0);
    w.log_island(home);
    dock_home(&mut w);
    w.post_bounty(home).unwrap();
    w.undock();
    let at = open_sea(&w, 400);
    let pid = w.player;
    put(&mut w, pid, at);
    let id = hunters(&w)[0];
    let me = w.player_ship().unwrap().clone();
    let beside = at + me.facing.rot(2).vec() * 1.6;
    put(&mut w, id, beside);
    assert_eq!(w.board_candidate(), None);
}

#[test]
fn even_a_lone_cutter_s_purse_beats_the_privateers_stake() {
    let mut w = quiet_world(7);
    let (_, home) = band_at(&mut w, &[HullKind::Cutter], 0);
    w.log_island(home);
    let h = dock_home(&mut w);
    let row = w.bounty_board(h).into_iter().find(|r| r.island == home).unwrap();
    let worth = |bill: &[(Item, u32)]| bill.iter().map(|&(i, n)| i.npc_value() * n as f32).sum::<f32>();
    assert_eq!(row.ships, 1);
    assert!(worth(&row.purse) > worth(&row.stake), "purse {:?} vs stake {:?}", row.purse, row.stake);
    let pearls = row.purse.iter().find(|x| x.0 == Item::Pearl).map(|x| x.1).unwrap_or(0);
    assert_eq!(pearls, w.outpost.cfg.min_shares, "the minimum purse");
}
