//! Swimming, diving and the breath gauge; the reef's creatures; the spear.

use saltgrave::crafting::{Station, CRAFTS};
use saltgrave::diving::{BREATH_BASE, BREATH_REGAIN, MIN_DIVE_DEPTH, OYSTER_REGROW, SWIM_MAX_DEPTH};
use saltgrave::forage::Thing;
use saltgrave::gear::{Kit, MELEE_REACH, SPEAR_REACH, WARES};
use saltgrave::items::{Item, ALL_ITEMS, BARTER_ITEMS};
use saltgrave::reef::{Fauna, Take, FAUNA};
use saltgrave::skills::Skill;
use saltgrave::walk::tile_center;
use saltgrave::world::{PlayerState, World};
use sg_engine::math::{angle_vec, v2, Vec2};

/// A world with the captain ashore on an island, and a spot of diving water off its beach.
fn ashore() -> (World, Vec2) {
    let mut w = World::new(7);
    w.undock();
    w.ships.retain(|s| s.faction == saltgrave::ship::Faction::Player);
    for isl in 0..w.terrain.islands.len() {
        let c = w.terrain.islands[isl].center;
        let r = w.terrain.islands[isl].radius;
        for k in 0..64 {
            for j in 0..80 {
                let p = c + angle_vec(k as f32 / 64.0 * std::f32::consts::TAU) * (r * 0.3 + j as f32 * 0.2);
                if (0.3..0.5).contains(&w.water_depth(p)) && w.swimmable(p) && w.terrain.island_near(p, 3.0) == Some(isl) {
                    w.pstate = PlayerState::Ashore(isl);
                    return (w, p);
                }
            }
        }
    }
    panic!("no diving water anywhere");
}

fn give(w: &mut World, t: Thing, n: usize) {
    for _ in 0..n {
        w.captain.pack.slots.push(t);
    }
}

fn step(w: &mut World, n: u32) {
    for _ in 0..n {
        w.step();
    }
}

#[test]
fn you_swim_only_in_water_and_not_out_to_open_sea() {
    let (w, p) = ashore();
    assert!(w.swimmable(p));
    let isl = match w.pstate {
        PlayerState::Ashore(i) => i,
        _ => unreachable!(),
    };
    assert!(!w.swimmable(w.terrain.islands[isl].center), "the middle of an island is land");
    // somewhere far deeper than a swimmer goes
    let deep = (0..200).map(|k| v2(5.0 + k as f32 * 3.0, 5.0)).find(|&q| w.water_depth(q) > SWIM_MAX_DEPTH + 0.1);
    if let Some(q) = deep {
        assert!(!w.swimmable(q), "open sea");
    }
    // and never through a ship's hull
    let s = w.player_ship().unwrap();
    assert!(!w.swimmable(s.center()));
}

#[test]
fn diving_runs_your_breath_down_and_the_surface_gives_it_back() {
    let (mut w, p) = ashore();
    w.swim_enter(p);
    assert!(w.diver.swimming);
    let full = w.breath_max();
    assert_eq!(full, BREATH_BASE, "a new diver's lungs");
    w.diver.breath = full;
    w.dive().expect("deep enough to dive");
    assert!(w.diver.under);
    step(&mut w, 10);
    assert_eq!(w.diver.breath, full - 10, "a tick of breath every tick under");
    w.come_up();
    step(&mut w, 1);
    assert_eq!(w.diver.breath, full - 10 + BREATH_REGAIN, "air at the surface");
    step(&mut w, 20);
    assert_eq!(w.diver.breath, full, "back to full, no further");
    assert!(w.captain.skills.xp[Skill::Diving as usize] > 0, "diving earns Diving experience");
}

#[test]
fn you_cant_dive_in_the_shallows_or_while_gasping() {
    let (mut w, p) = ashore();
    w.swim_enter(p);
    w.diver.breath = 3;
    assert!(w.dive().is_err(), "catch your breath first");
    w.diver.breath = w.breath_max();
    // a wading spot
    let shallow = (0..400)
        .map(|k| p + angle_vec(k as f32 * 0.3) * (k as f32 * 0.01))
        .find(|&q| w.swimmable(q) && w.water_depth(q) < MIN_DIVE_DEPTH && w.water_depth(q) > 0.0);
    if let Some(q) = shallow {
        w.swim_to(q);
        assert!(w.dive().is_err(), "too shallow");
    }
}

#[test]
fn diving_levels_give_you_more_breath() {
    let (mut w, _) = ashore();
    let before = w.breath_max();
    w.captain.skills.add(Skill::Diving, saltgrave::skills::xp_for_level(10));
    assert!(w.breath_max() >= before + 18, "{} -> {}", before, w.breath_max());
}

#[test]
fn running_out_of_breath_blacks_you_out_and_costs_something_but_never_a_tool() {
    let (mut w, p) = ashore();
    give(&mut w, Thing::Spear, 1);
    give(&mut w, Thing::Stone, 1);
    w.swim_enter(p);
    w.diver.breath = w.breath_max();
    w.dive().unwrap();
    let n = w.breath_max() + 2;
    step(&mut w, n);
    assert!(!w.diver.under, "you come to at the surface");
    assert_eq!(w.diver.blackouts, 1);
    assert_eq!(w.captain.pack.count(Thing::Spear), 1, "the spear stays with you");
    assert_eq!(w.captain.pack.count(Thing::Stone), 0, "the stone is lost to the deep");
}

#[test]
fn leaving_the_island_takes_you_out_of_the_water() {
    let (mut w, p) = ashore();
    w.swim_enter(p);
    w.dive().unwrap();
    w.return_aboard();
    step(&mut w, 1);
    assert!(!w.diver.swimming && !w.diver.under);
    assert!(w.reef.life.is_empty());
}

#[test]
fn the_reef_comes_to_life_round_a_diver_and_by_depth() {
    let (mut w, p) = ashore();
    w.swim_enter(p);
    w.diver.breath = w.breath_max();
    w.dive().unwrap();
    step(&mut w, 30);
    assert!(!w.reef.life.is_empty(), "reef life spawns round you");
    for c in &w.reef.life {
        let d = c.kind.def();
        assert!(c.pos.dist(p) < 9.0, "kept near the diver");
        assert!(w.water_depth(c.home) >= d.depth.0 * 0.5, "{} in water that suits it", d.name);
    }
    // every kind has at most its share
    for d in FAUNA.iter() {
        assert!(w.reef.life.iter().filter(|c| c.kind == d.kind).count() <= d.most, "too many {}", d.name);
    }
}

#[test]
fn the_reef_never_shifts_the_rest_of_the_simulation() {
    let (mut a, p) = ashore();
    let (mut b, _) = ashore();
    a.swim_enter(p);
    a.diver.breath = a.breath_max();
    a.dive().unwrap();
    step(&mut a, 40);
    step(&mut b, 40);
    assert_eq!(a.rng.next_u32(), b.rng.next_u32(), "the main dice");
    assert_eq!(a.wild_rng.next_u32(), b.wild_rng.next_u32(), "the wild dice");
}

#[test]
fn a_spear_takes_fish_under_water_and_bare_hands_take_crabs() {
    let (mut w, p) = ashore();
    w.swim_enter(p);
    w.diver.breath = w.breath_max();
    w.dive().unwrap();
    w.reef.life.clear();
    w.add_swimmer(Fauna::ReefFish, p + v2(0.2, 0.0), 0.0, 0.3);
    assert!(w.spear_fish(0).is_err(), "no spear");
    give(&mut w, Thing::Spear, 1);
    let mut caught = false;
    for _ in 0..40 {
        if w.reef.life.is_empty() {
            break;
        }
        w.reef.life[0].pos = p + v2(0.2, 0.0);
        w.reef.life[0].fleeing = 0;
        let c = w.spear_fish(0).expect("in reach");
        caught |= c.killed;
    }
    assert!(caught);
    assert_eq!(w.captain.pack.count(Thing::Goods(Item::Fish)), 1, "a fish in the pack");
    // a crab by hand, without the spear
    w.captain.pack.slots.retain(|&t| t != Thing::Spear);
    w.add_swimmer(Fauna::Crab, p + v2(0.1, 0.0), 0.0, 0.0);
    let mut got = false;
    for _ in 0..40 {
        if w.reef.life.is_empty() {
            break;
        }
        w.reef.life[0].pos = p + v2(0.1, 0.0);
        got |= w.spear_fish(0).unwrap().killed;
    }
    assert!(got);
    assert_eq!(w.captain.pack.count(Thing::Meat), 1);
}

#[test]
fn turtles_and_jellyfish_cant_be_taken() {
    let (mut w, p) = ashore();
    give(&mut w, Thing::Spear, 1);
    w.swim_enter(p);
    w.diver.breath = w.breath_max();
    w.dive().unwrap();
    w.reef.life.clear();
    w.add_swimmer(Fauna::Turtle, p + v2(0.2, 0.0), 0.0, 0.5);
    w.add_swimmer(Fauna::Jellyfish, p + v2(0.2, 0.1), 0.0, 0.5);
    assert!(w.spear_fish(0).is_err());
    assert!(w.spear_fish(1).is_err());
    assert_eq!(Fauna::Turtle.def().take, Take::Never);
}

#[test]
fn jellyfish_sting_and_eels_bite_and_it_costs_breath() {
    let (mut w, p) = ashore();
    w.swim_enter(p);
    w.diver.breath = w.breath_max();
    w.dive().unwrap();
    w.reef.life.clear();
    w.add_swimmer(Fauna::Eel, p + v2(0.05, 0.0), 0.0, 0.0);
    let before = w.diver.breath;
    step(&mut w, 1);
    assert_eq!(w.diver.breath, before - 1 - Fauna::Eel.def().harm, "the eel's bite");
    assert!(w.diver.hurt > 0);
}

#[test]
fn oysters_lie_on_the_seabed_hold_pearls_and_grow_back() {
    let (mut w, p) = ashore();
    // find a diving spot with an oyster
    let mut found = None;
    'f: for r in 0..200 {
        for k in 0..32 {
            let q = p + angle_vec(k as f32 / 32.0 * 6.283) * (r as f32 * 0.05);
            if !w.swimmable(q) || w.water_depth(q) < MIN_DIVE_DEPTH {
                continue;
            }
            if let Some(&t) = w.oysters_near(q, 0.2).first() {
                found = Some((q, t));
                break 'f;
            }
        }
    }
    let (q, t) = found.expect("an oyster bed near the island");
    w.swim_enter(q);
    w.swim_to(tile_center(t));
    assert!(w.open_oyster(t).is_err(), "dive down first");
    w.diver.breath = w.breath_max();
    w.dive().unwrap();
    w.open_oyster(t).expect("prised open");
    assert!(!w.oyster_at(t), "picked");
    assert!(w.open_oyster(t).is_err());
    w.tick += OYSTER_REGROW + 1;
    assert!(w.oyster_at(t), "grown back");
    // over many oysters, some hold pearls
    let had = w.captain.pack.count(Thing::Goods(Item::Pearl));
    let mut pearls = 0;
    for _ in 0..60 {
        w.reef.picked.clear();
        if w.open_oyster(t).unwrap().contains("pearl!") {
            pearls += 1;
        }
    }
    assert!((5..40).contains(&pearls), "{} pearls from 60 oysters", pearls);
    assert_eq!(w.captain.pack.count(Thing::Goods(Item::Pearl)), had + pearls);
}

#[test]
fn pearls_are_goods_nobody_barters_for() {
    assert!(ALL_ITEMS.contains(&Item::Pearl));
    assert!(!BARTER_ITEMS.contains(&Item::Pearl));
    assert_eq!(Item::Pearl.name(), "Pearl");
}

#[test]
fn the_spear_is_made_by_hand_reaches_past_a_blade_and_hunts_on_land() {
    let r = CRAFTS.iter().find(|r| r.name == "Spear").expect("a spear recipe");
    assert_eq!(r.at, Station::Hand, "made by hand");
    assert!(r.cost.iter().all(|(t, _)| matches!(t, Thing::Branch | Thing::Stone | Thing::Grass)), "made from what lies about");
    assert!(WARES.iter().any(|w| w.name == "Spear"), "and sold at the Crown store");
    let k = Kit::of(Thing::Spear).unwrap();
    assert!(k.reach > MELEE_REACH && k.reach == SPEAR_REACH);
    // on land: an animal a step beyond a sword's reach
    let mut w = World::new(7);
    let i = w.land.animals.iter().position(|a| a.dead_until.is_none()).unwrap();
    let from = w.land.animals[i].pos + v2((MELEE_REACH + SPEAR_REACH) * 0.5, 0.0);
    give(&mut w, Thing::Sword, 1);
    assert!(w.hunt(i, from).is_err(), "out of a sword's reach");
    give(&mut w, Thing::Spear, 1);
    assert!(w.hunt(i, from).is_ok(), "in a spear's reach");
}
