//! The wild: rowing ashore, hunting, farming, and the kraken.

use saltgrave::forage::{Plot, Thing};
use saltgrave::items::Item;
use saltgrave::ship::{tile_of, HullKind};
use saltgrave::terrain::IslandKind;
use saltgrave::world::{PlayerState, World};
use sg_engine::math::Dir8;

fn quiet(w: &mut World) {
    for s in w.ships.iter_mut() {
        if s.faction != saltgrave::ship::Faction::Player {
            s.alive = false;
        }
    }
    w.ships.retain(|s| s.alive);
}

#[test]
fn every_island_has_animals_and_things_to_forage() {
    let w = World::new(7);
    let big: Vec<usize> = (0..w.terrain.islands.len()).filter(|&i| w.terrain.islands[i].radius >= 16.0).collect();
    assert!(big.len() >= 5, "big landmasses: {}", big.len());
    for &i in &big {
        let beasts = w.land.animals.iter().filter(|a| a.island == i).count();
        let berries = w.land.forage.iter().filter(|f| f.thing == Thing::Berries && w.terrain.island_at(f.pos) == Some(i)).count();
        assert!(beasts >= 5, "{} has {} animals", w.terrain.islands[i].name, beasts);
        assert!(berries >= 5, "{} has {} berry bushes", w.terrain.islands[i].name, berries);
    }
}

#[test]
fn row_ashore_and_back() {
    let mut w = World::new(7);
    w.undock();
    quiet(&mut w);
    // lie off an islet's beach
    let isl = w.terrain.islands.iter().position(|i| i.kind == IslandKind::Islet).unwrap();
    let c = w.terrain.islands[isl].center;
    let spot = (0..64)
        .flat_map(|k| (0..40).map(move |j| (k, j)))
        .map(|(k, j)| c + sg_engine::math::angle_vec(k as f32 / 64.0 * 6.283) * (w.terrain.islands[isl].radius + 0.6 + j as f32 * 0.1))
        .find(|&p| w.fits_at(HullKind::Cutter, p, Dir8::N))
        .expect("anchorage");
    let pid = w.player;
    let t = tile_of(spot);
    let s = w.ship_mut(pid).unwrap();
    s.pos = t;
    s.prev_pos = t;
    s.sail = 0;
    let (got, beach) = w.go_ashore().expect("row ashore");
    assert_eq!(got, isl);
    assert!(w.terrain.height_at(beach) > 0.05);
    assert_eq!(w.pstate, PlayerState::Ashore(isl));
    w.return_aboard();
    assert_eq!(w.pstate, PlayerState::Sailing);
}

#[test]
fn hunting_and_farming_feed_the_crew() {
    let mut w = World::new(7);
    // hunt the first animal down
    let i = 0;
    let kind = w.land.animals[i].kind;
    let mut tries = 0;
    loop {
        let now = w.tick;
        let (_, killed) = w.land.strike(i, now);
        tries += 1;
        if killed || tries > 100 {
            break;
        }
    }
    assert!(w.land.animals[i].dead_until.is_some(), "brought down the {}", kind.name());
    // a plot sown with compost ripens sooner and yields more
    let bare = Plot::grow_ticks(0);
    let fed = Plot::grow_ticks(6);
    assert!(fed < bare);
    let p = Plot { pos: sg_engine::math::v2(0.0, 0.0), island: 0, compost: 6, sown: Some((0, fed)) };
    assert!(!p.ripe(fed / 2) && p.ripe(fed));
    assert!(p.yield_n() > Plot { compost: 0, ..p.clone() }.yield_n());
    // produce, meat and berries go aboard as rations
    for t in [Thing::Produce, Thing::Produce, Thing::Meat, Thing::Berries, Thing::Berries, Thing::Berries] {
        w.captain.pack.add(t);
    }
    let goods = w.captain.pack.unload_goods();
    assert_eq!(goods, vec![(Item::Rations, 4)]);
    assert_eq!(w.captain.pack.count(Thing::Berries), 1, "an odd handful stays in the pack");
}
