//! Person-sized tiles: ships and people share one 1.5 m grid.

use saltgrave::ship::{tile_center, HullKind, TILE};
use saltgrave::walk::{self, Ground, Walker};
use saltgrave::world::{DockSite, World};
use sg_engine::math::Dir8;

fn ashore(seed: u64) -> (World, usize) {
    let mut w = World::new(seed);
    let hub = w.captain.home;
    w.dock(DockSite::Hub(hub));
    assert!(w.berth(hub), "the starter cutter ties up at the berth");
    (w, hub)
}

#[test]
fn ships_are_many_person_tiles_long() {
    // a sloop is ~33 m (scaled up from 25 m so the crew don't look like giants): about 22
    // tiles of 1.5 m, and a galleon about twice that
    let sloop = (HullKind::Sloop.spec().length / TILE).round();
    let galleon = (HullKind::Galleon.spec().length / TILE).round();
    assert!((20.0..=24.0).contains(&sloop), "sloop {} tiles", sloop);
    assert!(galleon > sloop * 1.7, "galleon {} tiles", galleon);
}

#[test]
fn ships_sail_whole_person_tiles_per_tick() {
    let (mut w, hub) = ashore(3);
    w.undock();
    let pid = w.player;
    let start = w.player_ship().unwrap().pos;
    w.ship_mut(pid).unwrap().sail = 2;
    for _ in 0..20 {
        w.step();
    }
    let end = w.player_ship().unwrap().pos;
    let moved = (((end.0 - start.0).pow(2) + (end.1 - start.1).pow(2)) as f32).sqrt();
    assert!(moved > 10.0, "out of {} harbor under sail: moved {} tiles", w.terrain.hub_name(hub), moved);
}

#[test]
fn walk_from_deck_down_the_gangplank_to_the_store() {
    let (w, hub) = ashore(7);
    let sea = w.sea.frame_at_tick(w.tick, 0.0);
    let (deck, _) = walk::gangplank(&w, hub, &sea).expect("a gangplank to the pier");
    let mut wk = Walker::new(&w, hub, deck.xy());
    assert_eq!(wk.ground(&w, &sea).map(|g| matches!(g, Ground::Deck | Ground::Plank)), Some(true));
    let door = w.terrain.harbors[hub].door;
    let mut route = wk.path_to(&w, &sea, walk::tile_of(door), 50_000);
    assert!(!route.is_empty(), "a way ashore to the store");
    let mut grounds = vec![];
    let mut ticks = 0;
    while !route.is_empty() && ticks < 400 {
        wk.tick_path(&w, &sea, &mut route, 1);
        grounds.push(wk.ground(&w, &sea).unwrap());
        ticks += 1;
    }
    assert!(tile_center(wk.tile).dist(door) < 0.2, "at the store door");
    // OSRS pace: one tile a tick on foot
    assert!(ticks >= 4, "{} ticks", ticks);
    for g in [Ground::Plank, Ground::Pier, Ground::Land] {
        assert!(grounds.contains(&g), "the way ashore crosses {:?}", g);
    }
}

#[test]
fn you_cannot_walk_on_water_or_through_walls() {
    let (w, hub) = ashore(7);
    let sea = w.sea.frame_at_tick(w.tick, 0.0);
    let h = w.terrain.harbors[hub].clone();
    // step off the end of the pier: it's the harbor
    let mut wk = Walker::new(&w, hub, h.pier.1 - h.facing.vec() * 0.1);
    for _ in 0..10 {
        wk.tick(&w, &sea, Some(h.facing), 1);
    }
    assert!(wk.ground(&w, &sea).is_some(), "still on something solid");
    // the store's walls stop you
    assert!(wk.surface(&w, &sea, h.store).is_none(), "inside the store's walls is not a tile");
    let _ = Dir8::N;
}

#[test]
fn hubs_have_branches_stones_and_trees_to_fell() {
    let w = World::new(7);
    for &hi in &w.terrain.hubs {
        let near = |t: saltgrave::forage::Thing| w.land.forage.iter().filter(|f| f.thing == t && w.terrain.island_at(f.pos) == Some(hi)).count();
        assert!(near(saltgrave::forage::Thing::Branch) >= 10, "branches on {}", w.terrain.islands[hi].name);
        assert!(near(saltgrave::forage::Thing::Stone) >= 10, "stones on {}", w.terrain.islands[hi].name);
        let trees = w.terrain.props.iter().filter(|p| p.island == Some(hi) && saltgrave::forage::timber(p.kind).is_some()).count();
        assert!(trees >= 40, "woods on {}: {}", w.terrain.islands[hi].name, trees);
        // no houses: the hub is the Crown store and the market (`tests/crown_cove.rs`)
        let houses = w.terrain.props.iter().filter(|p| p.island == Some(hi) && matches!(p.kind, saltgrave::terrain::PropKind::House { .. })).count();
        assert_eq!(houses, 0, "{} houses on {}", houses, w.terrain.islands[hi].name);
    }
}

#[test]
fn two_branches_and_a_stone_make_an_axe_that_fells_a_tree() {
    use saltgrave::crafting::{craft_index, CraftAt, Make, CRAFTS};
    use saltgrave::forage::Thing;
    let mut w = World::new(7);
    let pick = |w: &mut World, t: Thing| {
        let i = w.land.forage.iter().position(|f| f.thing == t && f.gone_until.is_none()).unwrap();
        let now = w.tick;
        let got = w.land.pick_up(i, now);
        w.captain.pack.add(got);
    };
    let axe = craft_index("Stone axe").unwrap();
    assert_eq!(CRAFTS[axe].make, Make::Thing(Thing::StoneAxe, 1));
    let here = CraftAt::anywhere();
    pick(&mut w, Thing::Branch);
    pick(&mut w, Thing::Stone);
    assert!(w.craft_refuse(axe, &here).is_some(), "one branch isn't enough");
    pick(&mut w, Thing::Branch);
    assert!(w.craft_refuse(axe, &here).is_some(), "no twine to lash it with yet");
    pick(&mut w, Thing::Grass);
    pick(&mut w, Thing::Grass);
    assert!(w.craft_refuse(axe, &here).is_none());
    // picked-up things are gone from the ground until they turn up again
    assert_eq!(w.land.forage.iter().filter(|f| f.gone_until.is_some()).count(), 5);
    // fell a tree: every log comes off it, then it's a stump until it regrows
    let tree = w.terrain.props.iter().position(|p| saltgrave::forage::timber(p.kind).is_some()).unwrap();
    let mut logs = 0;
    for _ in 0..200 {
        let now = w.tick;
        let (log, felled) = w.land.chop(tree, now, 0.5);
        logs += log as u32;
        if felled {
            break;
        }
    }
    assert_eq!(logs, 3);
    assert!(w.land.felled(tree));
    for _ in 0..1000 {
        w.step();
    }
    assert!(!w.land.felled(tree), "the stump grows back");
}

#[test]
fn the_shipwright_builds_a_hull_as_you_bring_materials() {
    use saltgrave::items::Item;
    let (mut w, hub) = ashore(7);
    let before = w.captain.hangar.len();
    // keep back half the timber so she goes up in stages
    let pine = w.captain.storage[hub].get(Item::Pine);
    w.captain.storage[hub].take(Item::Pine, pine);
    w.captain.storage[hub].add(Item::Pine, 10);
    let pid = w.player;
    w.ship_mut(pid).unwrap().hold.take(Item::Pine, 1000);
    w.lay_keel(hub, HullKind::Cutter).unwrap();
    assert!(w.lay_keel(hub, HullKind::Lugger).is_err(), "one hull on the slip at a time");
    assert_eq!(w.project(hub).unwrap().progress(), 0.0);
    let (_, done) = w.feed_project(hub).unwrap();
    assert!(!done);
    let p = w.project(hub).unwrap().progress();
    assert!(p > 0.3 && p < 1.0, "part-built: {}", p);
    assert!(w.feed_project(hub).is_err(), "nothing more to give");
    // fell some timber and bring it in the pack: logs are too heavy to shoulder, so barrow them
    use saltgrave::forage::Thing;
    assert!(!w.captain.pack.add(Thing::Goods(Item::Pine)), "a log needs a wheelbarrow");
    assert!(w.captain.pack.add(Thing::Wheelbarrow));
    for _ in 0..10 {
        assert!(w.captain.pack.add(Thing::Goods(Item::Pine)));
    }
    let (msg, done) = w.feed_project(hub).unwrap();
    assert!(done, "{}", msg);
    assert!(w.project(hub).is_none(), "launched off the slip");
    assert_eq!(w.captain.hangar.len(), before + 1);
    assert_eq!(w.captain.hangar.last().unwrap().kind, HullKind::Cutter);
}

#[test]
fn the_slipway_and_shipwright_stand_on_the_quay() {
    let w = World::new(7);
    for h in &w.terrain.harbors {
        assert!(w.terrain.height_at(h.slip) > 0.03, "slip on land");
        assert!(w.terrain.height_at(h.wright) > 0.03, "shipwright on land");
    }
}

#[test]
fn crown_yards_build_only_starter_hulls() {
    let (mut w, hub) = ashore(7);
    for k in [HullKind::Sloop, HullKind::Schooner, HullKind::Brigantine, HullKind::Galleon] {
        assert!(w.lay_keel(hub, k).is_err(), "the Crown won't build a {}", k.spec().name);
    }
    assert!(w.lay_keel(hub, HullKind::Lugger).is_ok());
}
