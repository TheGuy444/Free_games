//! Island landscapes: landforms, ground zones, and how they feed farming, forage and animals.

use saltgrave::atlas::{Biome, Tier};
use saltgrave::landscape::{fertility, Landform, Zone, LANDFORMS};
use saltgrave::terrain::Terrain;
use sg_engine::math::v2;

fn claimable(t: &Terrain) -> Vec<usize> {
    (0..t.islands.len()).filter(|&i| matches!(t.islands[i].kind, Tier::Islet | Tier::Isle | Tier::Stronghold)).collect()
}

#[test]
fn every_landform_turns_up_and_keeps_the_cove_dry() {
    let t = Terrain::generate(7);
    let isl = claimable(&t);
    for lf in LANDFORMS {
        let n = isl.iter().filter(|&&i| t.islands[i].landform == lf).count();
        println!("{:?}: {}", lf, n);
        assert!(n > 0, "no {:?} islands", lf);
    }
    for &i in &isl {
        let c = t.islands[i].center;
        assert!(t.height_at(c) > 0.05, "{} ({:?}) is under water in the middle: {}", t.islands[i].name, t.islands[i].landform, t.height_at(c));
    }
    // hubs keep their towns
    for &h in &t.hubs {
        assert_eq!(t.islands[h].landform, Landform::Rolling);
    }
}

#[test]
fn landforms_have_their_own_profiles() {
    let t = Terrain::generate(7);
    let peak = |i: usize| {
        let isl = &t.islands[i];
        let mut best: f32 = -1.0;
        for k in 0..400 {
            let a = k as f32 * 0.37;
            let r = (k % 20) as f32 / 20.0 * isl.radius;
            best = best.max(t.height_at(isl.center + v2(a.cos(), a.sin()) * r));
        }
        best
    };
    for &i in &claimable(&t) {
        let isl = &t.islands[i];
        match isl.landform {
            // the crater floor sits well below the rim
            Landform::Caldera => assert!(peak(i) > t.height_at(isl.center) + 0.2, "{}: no rim round the crater", isl.name),
            // a lowland never climbs far
            Landform::Lowland => assert!(peak(i) < 0.6, "{}: lowland {} high", isl.name, peak(i)),
            _ => {}
        }
    }
}

#[test]
fn islands_have_varied_ground() {
    let t = Terrain::generate(7);
    let mut seen = [false; 13];
    for &i in &claimable(&t) {
        let mix = t.zone_mix(i);
        for (k, &m) in mix.iter().enumerate() {
            if m > 0.0 {
                seen[k] = true;
            }
        }
    }
    for z in [Zone::Beach, Zone::Marsh, Zone::Meadow, Zone::Woods, Zone::Jungle, Zone::Heath, Zone::Scrub, Zone::Highland, Zone::Ash, Zone::Peak] {
        assert!(seen[z as usize], "no {:?} anywhere", z);
    }
    // a big island isn't one zone wall to wall
    let big: Vec<usize> = claimable(&t).into_iter().filter(|&i| t.islands[i].radius > 7.0).collect();
    let varied = big.iter().filter(|&&i| t.zone_mix(i).iter().filter(|&&m| m > 0.08).count() >= 3).count();
    assert!(varied * 4 >= big.len() * 3, "only {} of {} big islands have 3+ zones", varied, big.len());
    // undergrowth follows the ground
    use saltgrave::terrain::PropKind;
    for p in &t.props {
        match p.kind {
            PropKind::Reeds => assert_eq!(t.zone_at(p.pos + v2(0.0, 0.0)), Zone::Marsh, "reeds off the marsh"),
            PropKind::Cactus => assert_eq!(t.islands[p.island.unwrap()].biome, Biome::Arid),
            _ => {}
        }
    }
    println!("{}", t.describe_land(big[0]));
}

#[test]
fn ground_sets_how_well_crops_grow() {
    // ash and meadow beat heath and scrub; peaks, salt and sand grow nothing
    assert!(fertility(Zone::Ash, Biome::Volcanic) > fertility(Zone::Heath, Biome::Boreal));
    assert!(fertility(Zone::Meadow, Biome::Tropical) > fertility(Zone::Meadow, Biome::Temperate));
    assert!(fertility(Zone::Meadow, Biome::Temperate) > fertility(Zone::Scrub, Biome::Arid));
    for z in [Zone::Peak, Zone::Saltflat, Zone::Beach, Zone::Sea] {
        assert!(!z.farmable(), "{:?}", z);
    }
    let t = Terrain::generate(7);
    let isl = claimable(&t);
    let f: Vec<f32> = isl.iter().map(|&i| t.island_fertility(i)).collect();
    let (lo, hi) = f.iter().fold((9.0f32, 0.0f32), |(a, b), &x| (a.min(x), b.max(x)));
    println!("island fertility {:.2}..{:.2}", lo, hi);
    assert!(hi - lo > 0.4, "islands should farm differently");
    // the ground under a point and its fertility agree
    for &i in &isl {
        let c = t.islands[i].center;
        let z = t.zone_at(c);
        assert_eq!(t.fertility_at(c), fertility(z, t.islands[i].biome));
    }
}

#[test]
fn animals_and_forage_keep_to_their_ground() {
    use saltgrave::forage::{Beast, Land, Thing};
    let t = Terrain::generate(7);
    let land = Land::generate(&t, 7);
    let mut checked = 0;
    for a in &land.animals {
        if t.islands[a.island].kind == Tier::Hub {
            continue;
        }
        let z = t.zone_at(a.pos);
        let ok = match a.kind {
            Beast::Turtle => matches!(z, Zone::Beach | Zone::Dunes),
            Beast::Deer => matches!(z, Zone::Woods | Zone::Meadow | Zone::Heath),
            _ => true,
        };
        assert!(ok, "{:?} on {:?}", a.kind, z);
        checked += 1;
    }
    assert!(checked > 50);
    for f in &land.forage {
        if f.thing == Thing::Berries {
            let Some(ii) = t.island_at(f.pos) else { continue };
            if t.islands[ii].kind != Tier::Hub {
                assert!(!matches!(t.zone_at(f.pos), Zone::Peak | Zone::Ash | Zone::Saltflat | Zone::Scrub), "berries on {:?}", t.zone_at(f.pos));
            }
        }
    }
}

#[test]
fn people_and_markers_stand_on_the_ground_as_drawn() {
    // The island mesh is two flat triangles per unit square, split corner (x, y) to (x+1, y+1),
    // with `height_at` at the corners. `mesh_height_at` must give exactly that surface.
    let t = Terrain::generate(7);
    let c = t.islands[claimable(&t)[0]].center;
    let (x0, y0) = (c.x.floor() - 3.0, c.y.floor() - 3.0);
    for j in 0..6 {
        for i in 0..6 {
            let (x, y) = (x0 + i as f32, y0 + j as f32);
            let h = |dx: f32, dy: f32| t.height_at(v2(x + dx, y + dy));
            // at the corners it is the height the mesh is built from
            assert!((t.mesh_height_at(v2(x, y)) - h(0.0, 0.0)).abs() < 1e-5);
            // along the diagonal it is the straight line between the two corners on it
            let mid = (h(0.0, 0.0) + h(1.0, 1.0)) * 0.5;
            assert!((t.mesh_height_at(v2(x + 0.5, y + 0.5)) - mid).abs() < 1e-4);
            // inside each triangle it's the plane through its three corners
            let lo = h(0.0, 0.0) + (h(1.0, 0.0) - h(0.0, 0.0)) * 0.75 + (h(1.0, 1.0) - h(1.0, 0.0)) * 0.25;
            assert!((t.mesh_height_at(v2(x + 0.75, y + 0.25)) - lo).abs() < 1e-4);
            let hi = h(0.0, 0.0) + (h(0.0, 1.0) - h(0.0, 0.0)) * 0.75 + (h(1.0, 1.0) - h(0.0, 1.0)) * 0.25;
            assert!((t.mesh_height_at(v2(x + 0.25, y + 0.75)) - hi).abs() < 1e-4);
        }
    }
}
