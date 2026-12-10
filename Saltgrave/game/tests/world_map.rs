//! The world map: structure of the atlas, the demo map built from it, and how islands feed
//! the shipyards.

use saltgrave::atlas::{Atlas, Band, Tier, WorldSpec, ARCHETYPES, CHUNK, CROWNS};
use saltgrave::items::{Grade, Item, ALL_ITEMS};
use saltgrave::ship::HullKind;
use saltgrave::terrain::Owner;
use saltgrave::world::{build_cost, yard_hulls, Cove, World, RECIPES};
use sg_engine::math::v2;

fn full(seed: u64) -> Atlas {
    Atlas::generate(WorldSpec::full(), seed)
}

#[test]
fn atlas_is_deterministic() {
    let (a, b) = (full(3), full(3));
    assert_eq!(a.islands.len(), b.islands.len());
    for (x, y) in a.islands.iter().zip(&b.islands) {
        assert_eq!(x.name, y.name);
        assert_eq!(x.center.x.to_bits(), y.center.x.to_bits());
        assert_eq!(x.wave, y.wave);
    }
    let c = full(4);
    assert!(a.islands.iter().zip(&c.islands).any(|(x, y)| x.center.dist(y.center) > 1.0), "another seed, another world");
}

#[test]
fn the_server_world_is_capped_and_opens_in_waves() {
    for seed in [1, 2, 3, 7] {
        let a = full(seed);
        let s = &a.spec;
        let count = |t: Tier| a.islands.iter().filter(|i| i.tier == t).count();
        assert_eq!(count(Tier::Hub), 4);
        assert_eq!(count(Tier::Islet), s.islets, "seed {}", seed);
        // Isles include the big landmasses
        assert_eq!(count(Tier::Isle), s.isles + s.landmasses, "seed {}", seed);
        assert!(a.islands.iter().filter(|i| i.radius >= 16.0).count() >= s.landmasses * 3 / 4, "big landmasses (seed {})", seed);
        assert_eq!(count(Tier::Stronghold), s.strongholds, "seed {}", seed);
        // GDD: ~60 claimable islands at launch, never enough to go around
        let (i, l, h) = a.claimable_by_wave(0);
        assert!((50..=90).contains(&(i + l + h)), "launch claimable {} (seed {})", i + l + h, seed);
        assert!(h >= 4, "Strongholds worth fighting over from day one (seed {})", seed);
        // the cap: everything opens eventually, and that's all there is
        let (i, l, h) = a.claimable_by_wave(s.waves - 1);
        assert_eq!(i + l + h, s.islets + s.isles + s.landmasses + s.strongholds);
        // each later wave lies further out on average
        let mean_u = |w: u8| {
            let v: Vec<f32> = a.archipelagos.iter().filter(|x| x.wave == w).map(|x| a.u_at(x.center)).collect();
            v.iter().sum::<f32>() / v.len().max(1) as f32
        };
        for w in 1..s.waves {
            assert!(mean_u(w) > mean_u(w - 1), "wave {} should lie beyond wave {} (seed {})", w + 1, w, seed);
        }
    }
}

#[test]
fn the_crown_is_the_safe_core() {
    let a = full(5);
    for (k, c) in a.crowns.iter().enumerate() {
        assert!(a.crown_sd(c.hub) < 0.0, "{} sits inside Crown waters", c.name());
        let lanes: Vec<_> = a.lanes.iter().filter(|l| l.crown == k).collect();
        assert_eq!(lanes.len(), 2, "two lanes per hub");
        for l in &lanes {
            assert!(a.crown_sd(l.mouth()) > 0.0, "lanes run out past the Reef Line");
        }
        // the pair don't mirror each other: different lengths out past the reef
        let ext: Vec<f32> = lanes.iter().map(|l| a.crown_sd(l.mouth())).collect();
        assert!((ext[0] - ext[1]).abs() > 0.5, "{}'s lanes are skewed, not symmetric", c.name());
    }
    // Crown waters hold the four hubs and nothing else; the hubs work their starter goods
    for i in a.islands.iter().filter(|i| a.crown_sd(i.center) < 0.0) {
        assert_eq!(i.tier, Tier::Hub, "{} is a {:?} inside Crown waters", i.name, i.tier);
        assert!(!i.deposits.is_empty() && i.deposits.iter().all(|d| d.item.grade() == Grade::Starter), "starter-grade goods only");
    }
    // each hub has its own silhouette
    let shapes: std::collections::HashSet<_> = a.islands.iter().filter(|i| i.tier == Tier::Hub).map(|i| format!("{:?}", i.shape)).collect();
    assert_eq!(shapes.len(), 4, "four different hub shapes");
    for i in a.islands.iter().filter(|i| i.tier.claimable()) {
        assert!(a.crown_sd(i.center) > 0.0, "nothing claimable inside Crown waters");
    }
}

#[test]
fn strongholds_sit_in_the_reaches_not_at_the_rim() {
    for seed in [1, 2, 3] {
        let a = full(seed);
        for s in a.islands.iter().filter(|i| i.tier == Tier::Stronghold) {
            let u = a.u_at(s.center);
            assert!((0.25..0.72).contains(&u), "{} at u={:.2}", s.name, u);
            assert_eq!(a.band_at(s.center), Band::Reaches);
        }
        // and the Wilds hold no claimable land bigger than an Islet, bar the lone big
        // landmasses out there to explore
        for i in a.islands.iter().filter(|i| i.tier.claimable() && a.band_at(i.center) == Band::Wilds) {
            assert!(i.tier == Tier::Islet || (i.radius >= 16.0 && i.archipelago.is_none()), "{} ({:?}) in the Wilds", i.name, i.tier);
        }
    }
}

#[test]
fn islands_dont_overlap_lanes_or_each_other() {
    let a = full(6);
    for (k, i) in a.islands.iter().enumerate() {
        assert!(i.center.dist(a.center) < a.spec.wall_r, "{} inside the Storm Wall", i.name);
        for j in a.islands.iter().skip(k + 1) {
            assert!(i.center.dist(j.center) > i.radius + j.radius, "{} overlaps {}", i.name, j.name);
        }
        if i.tier != Tier::Hub {
            for l in &a.lanes {
                assert!(saltgrave::atlas::polyline_dist(i.center, &l.path) > i.radius + a.spec.lane_w, "{} blocks a lane", i.name);
            }
        }
    }
}

#[test]
fn every_region_has_land_and_its_rare_good_exists() {
    let a = full(7);
    for (k, r) in a.regions.iter().enumerate() {
        assert!(a.archipelagos.iter().any(|x| x.region == k), "{} has no archipelago", r.name);
    }
    for arch in ARCHETYPES.iter() {
        if a.regions.iter().any(|r| std::ptr::eq(r.arch(), arch)) {
            assert!(a.islands.iter().any(|i| i.deposits.iter().any(|d| d.item == arch.rare)), "no {:?} anywhere", arch.rare);
        }
    }
}

#[test]
fn chunks_are_the_same_terrain() {
    let a = Atlas::generate(WorldSpec::demo(), 9);
    let mut buf = vec![0.0; (CHUNK * CHUNK) as usize];
    a.fill_chunk(2, 1, &mut buf);
    for (x, y) in [(0, 0), (17, 40), (63, 63)] {
        let p = v2((2 * CHUNK + x) as f32 + 0.5, (CHUNK + y) as f32 + 0.5);
        assert_eq!(buf[(y * CHUNK + x) as usize].to_bits(), a.height(p).to_bits());
    }
}

#[test]
fn every_ship_material_can_be_found_or_made() {
    let a = full(8);
    let found = |it: Item| a.islands.iter().any(|i| i.deposits.iter().any(|d| d.item == it));
    let made = |it: Item| {
        RECIPES.iter().any(|r| r.out.0 == it)
            || saltgrave::crafting::CRAFTS.iter().any(|c| matches!(c.make, saltgrave::crafting::Make::Thing(saltgrave::forage::Thing::Goods(i), _) if i == it))
    };
    for kind in [HullKind::Cutter, HullKind::Sloop, HullKind::Brigantine, HullKind::Frigate, HullKind::Galleon] {
        for (it, _) in build_cost(kind) {
            assert!(found(it) || made(it), "{:?} needs {:?}, which nothing yields", kind, it);
        }
    }
    // and every raw good in the game turns up somewhere on the map (ores aren't deposits:
    // they're broken out of the rocks and veins ashore with a pick, `World::mine`)
    let mined = |it: Item| it == Item::IronOre || saltgrave::mining::ORES.iter().any(|o| o.item == it);
    for it in ALL_ITEMS.iter().filter(|i| i.grade() != Grade::Worked) {
        assert!(found(*it) || mined(*it), "no deposit of {:?}", it);
    }
}

#[test]
fn bigger_hulls_need_bigger_islands() {
    assert!(!yard_hulls(Tier::Hub).contains(&HullKind::Brigantine), "starter benches stop at the Sloop");
    assert!(yard_hulls(Tier::Islet).contains(&HullKind::Brigantine) && !yard_hulls(Tier::Islet).contains(&HullKind::Frigate));
    assert!(yard_hulls(Tier::Isle).contains(&HullKind::Frigate) && !yard_hulls(Tier::Isle).contains(&HullKind::Galleon));
    assert!(yard_hulls(Tier::Stronghold).contains(&HullKind::Galleon));
    // rare goods gate the big hulls
    let rare = |k: HullKind| build_cost(k).iter().any(|(i, _)| i.grade() == Grade::Rare);
    assert!(!rare(HullKind::Brigantine) && rare(HullKind::Frigate) && rare(HullKind::Galleon));

    let mut w = World::new(12);
    let k = (0..w.terrain.islands.len()).find(|&k| w.terrain.islands[k].kind == Tier::Islet && w.charted(k)).unwrap();
    w.terrain.islands[k].owner = Owner::Player;
    let mut wh = saltgrave::items::Inv::new();
    for (it, n) in build_cost(HullKind::Frigate) {
        wh.add(it, n);
    }
    w.coves.push(Cove { island: k, warehouse: wh });
    assert!(w.build_ship(HullKind::Frigate, Some(k)).is_err(), "an Islet's yard can't lay down a Frigate");
}

#[test]
fn the_demo_map_has_four_hubs_each_with_its_own_market() {
    let w = World::new(13);
    assert_eq!(w.terrain.hubs.len(), 4);
    assert_eq!(w.boards.len(), 4);
    assert_eq!(w.captain.storage.len(), 4);
    for (k, c) in w.terrain.atlas.crowns.iter().enumerate() {
        let starter = CROWNS[c.spec].starter[0];
        // a hub's own starter good is cheap there and dearer at the others
        for j in 0..4 {
            if j != k {
                assert!(w.boards[k].value(starter) < w.boards[j].value(starter), "{} {:?}", c.name(), starter);
            }
        }
    }
}

#[test]
fn islands_are_reachable_and_the_fog_lifts() {
    let mut w = World::new(14);
    let home = w.terrain.hub_dock(w.captain.home);
    // a cutter can reach charted islands from home; a galleon reaches every hub by lane
    let charted: Vec<usize> = (0..w.terrain.islands.len()).filter(|&k| w.terrain.islands[k].kind.claimable() && w.charted(k)).take(4).collect();
    for k in charted {
        let path = w.find_path(home, w.terrain.islands[k].dock, HullKind::Cutter);
        assert!(!path.is_empty(), "can't reach {}", w.terrain.islands[k].name);
    }
    let lane = w.terrain.atlas.lanes[0].mouth();
    for h in 0..4 {
        let path = w.find_path((lane.x as i32, lane.y as i32), w.terrain.hub_dock(h), HullKind::Galleon);
        assert!(!path.is_empty(), "galleon can't reach {}", w.terrain.hub_name(h));
    }
    // waves: something is still under fog, then it isn't
    let fogged = (0..w.terrain.islands.len()).find(|&k| w.terrain.islands[k].kind.claimable() && !w.charted(k)).expect("something uncharted");
    let wave = w.terrain.islands[fogged].wave;
    let fog_before = w.fog.iter().filter(|f| f.wave.is_some()).count();
    while w.open_wave < wave {
        w.open_next_wave();
    }
    assert!(w.charted(fogged));
    assert!(w.fog.iter().filter(|f| f.wave.is_some()).count() < fog_before, "fog banks lift with the wave");
}
