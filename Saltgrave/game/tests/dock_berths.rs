//! The hub berth is yours to come and go from: ships calling at a Crown hub (haulers,
//! merchants, a pirate band mustering, privateers putting out) tie up at visitors' berths clear
//! of your fairway, and the harbor master warps anything left lying in it out of your way.

use saltgrave::ai::{Ai, Role};
use saltgrave::ship::{tile_of, Faction, HullKind};
use saltgrave::world::{DockSite, World, FAIRWAY_LEN};
use sg_engine::math::Vec2;

const SEEDS: [u64; 3] = [7, 11, 23];

/// A world with nobody else at sea, and nothing new turning up.
fn quiet(seed: u64) -> World {
    let mut w = World::new(seed);
    for id in w.ais.iter().map(|a| a.ship).collect::<Vec<_>>() {
        w.ship_mut(id).unwrap().alive = false;
    }
    w.ais.clear();
    w.ships.retain(|s| s.alive);
    w.spawn_cd = u32::MAX;
    w.hauler_cd = u32::MAX;
    w.band_cd = u32::MAX;
    w
}

/// Tied up at the home hub's berth: the world, the hub, and where she lies.
fn moored(seed: u64) -> (World, usize, Vec2) {
    let mut w = quiet(seed);
    let hub = w.captain.home;
    w.dock(DockSite::Hub(hub));
    assert!(w.berth(hub), "seed {seed}: she ties up at the berth");
    let at = w.player_ship().unwrap().center();
    (w, hub, at)
}

/// A ship of `kind` coming in from seaward, sailing for the hub as `role`.
fn inbound(w: &mut World, hub: usize, kind: HullKind, role: Role) -> u32 {
    let h = w.terrain.harbors[hub].clone();
    let start = tile_of(h.berth + h.facing.vec() * 14.0);
    let f = h.facing.rot(4);
    let spot = w.find_spot(start, kind, f).expect("room to come in");
    let id = w.spawn_ship(kind, Faction::Merchant, "Caller", "Cap", spot, f);
    w.ship_mut(id).unwrap().sail = 1;
    let mut ai = Ai::new(id, role);
    ai.hub = hub;
    w.ais.push(ai);
    id
}

/// Cast off, put on all sail and hold her straight: ticks until she's clear of the berth.
fn sail_out(w: &mut World, from: Vec2) -> Option<u32> {
    w.undock();
    for t in 0..200 {
        w.intent.sail = if t == 0 { 2 } else { 0 };
        w.step();
        if w.player_ship().unwrap().center().dist(from) > 6.0 {
            return Some(t);
        }
    }
    None
}

#[test]
fn visitors_berths_keep_out_of_your_fairway() {
    for seed in SEEDS {
        let (w, hub, _) = moored(seed);
        let h = &w.terrain.harbors[hub];
        for kind in [HullKind::Cutter, HullKind::Sloop, HullKind::Galleon] {
            let t = w.visitor_berth(hub, 0, kind, h.pier.1).unwrap_or_else(|| panic!("seed {seed}: no visitor's berth for a {kind:?}"));
            assert!(!w.hull_in_fairway(hub, kind, t, h.facing), "seed {seed}: a {kind:?}'s berth is in your fairway");
            assert!(w.fits(kind, t, h.facing));
        }
    }
}

#[test]
fn ships_calling_at_the_hub_never_box_you_in() {
    for seed in SEEDS {
        for kind in [HullKind::Galleon, HullKind::Sloop] {
            let (mut w, hub, at) = moored(seed);
            let band = w.spawn_band(Some(hub)).expect("a band musters");
            let cutter = w.bands.iter().find(|b| b.id == band).unwrap().members[0].ship;
            let c = w.ship(cutter).unwrap();
            assert!(!w.hull_in_fairway(hub, c.kind, c.pos, c.facing), "seed {seed}: the band's cutter waits in your fairway");
            let caller = inbound(&mut w, hub, kind, Role::Hauler);
            // she comes in and ties up (and lies there a while)
            let mut tied = false;
            for _ in 0..1500 {
                w.step();
                let Some(s) = w.ship(caller) else { break };
                if s.sail == 0 && s.center().dist(w.terrain.harbors[hub].berth) < 8.0 {
                    tied = true;
                    break;
                }
            }
            assert!(tied, "seed {seed}: the {kind:?} comes in and ties up");
            let s = w.ship(caller).unwrap();
            assert!(!w.hull_in_fairway(hub, s.kind, s.pos, s.facing), "seed {seed}: the {kind:?} ties up in your fairway");
            let t = sail_out(&mut w, at);
            assert!(t.is_some_and(|t| t < 80), "seed {seed}: with a {kind:?} in, you couldn't get out ({t:?} ticks)");
        }
    }
}

#[test]
fn the_harbor_master_clears_a_hull_lying_in_your_way() {
    for seed in SEEDS {
        let (mut w, hub, at) = moored(seed);
        let h = w.terrain.harbors[hub].clone();
        // a sloop lying dead ahead of your bow, sails furled
        let d = h.facing.vec();
        let ahead = (8..40).map(|k| tile_of(h.berth + d * (k as f32 * 0.15 + 3.0))).find(|&t| w.fits(HullKind::Sloop, t, h.facing)).expect("water ahead");
        let id = w.spawn_ship(HullKind::Sloop, Faction::Merchant, "Lubber", "Cap", ahead, h.facing);
        w.ship_mut(id).unwrap().sail = 0;
        assert!(w.hull_in_fairway(hub, HullKind::Sloop, ahead, h.facing));
        assert!(w.ship(id).unwrap().center().dist(h.berth) < FAIRWAY_LEN);
        let t = sail_out(&mut w, at);
        let s = w.ship(id).unwrap();
        assert!(!w.hull_in_fairway(hub, s.kind, s.pos, s.facing), "seed {seed}: the sloop's still in your way");
        assert!(t.is_some_and(|t| t < 80), "seed {seed}: you couldn't get out ({t:?} ticks)");
    }
}
