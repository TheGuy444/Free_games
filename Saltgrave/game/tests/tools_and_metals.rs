//! Tools wear out and shatter (the use bar in the pack), wooden tools under stone ones, and the
//! metals the iron pick opens up: copper and tin into bronze, and bronze, iron, steel and
//! deep-vein iron into armor.

use saltgrave::crafting::{craft_index, Armor, CraftAt, Station, ARMORS, CRAFTS};
use saltgrave::forage::{Pack, Thing};
use saltgrave::items::{Inv, Item};
use saltgrave::skills::{xp_for_level, Skill};
use saltgrave::tools::{uses, AXES, TOOLS};
use saltgrave::world::{DockSite, Event, World};
use sg_engine::math::v2;

fn recipe(name: &str) -> usize {
    craft_index(name).unwrap_or_else(|| panic!("a {} recipe", name))
}

fn give(w: &mut World, t: Thing, n: usize) {
    for _ in 0..n {
        w.captain.pack.put_back(t);
    }
}

/// Put up your own `st` on dry ground on an island out of Crown waters, and stand at it.
fn own_station(w: &mut World, st: Station) -> CraftAt {
    for (i, isl) in w.terrain.islands.iter().enumerate() {
        if w.terrain.hubs.contains(&i) {
            continue;
        }
        for k in 0..40 {
            let p = isl.center + v2((k % 7) as f32 * 0.3 - 0.9, (k / 7) as f32 * 0.3 - 0.9);
            if w.terrain.island_at(p) == Some(i) && w.terrain.height_at(p) > 0.15 && !w.crown_land(i, p) {
                w.workshops.sites.push(saltgrave::crafting::Site { station: st, island: i, pos: p, crown: false });
                return CraftAt::at(i, p, None);
            }
        }
    }
    panic!("no dry ground out of Crown waters");
}

fn docked(seed: u64) -> (World, usize) {
    let mut w = World::new(seed);
    let hub = w.captain.home;
    w.dock(DockSite::Hub(hub));
    let pid = w.player;
    w.ship_mut(pid).unwrap().hold = Inv::new();
    (w, hub)
}

#[test]
fn a_tool_wears_down_and_shatters() {
    let mut p = Pack::default();
    p.put_back(Thing::StonePick);
    let max = uses(Thing::StonePick).unwrap();
    assert_eq!(p.uses_left(Thing::StonePick), Some(max));
    assert_eq!(p.slot_wear(0), Some(1.0), "fresh: a full bar");
    for _ in 0..max / 2 {
        assert!(!p.wear_out(Thing::StonePick));
    }
    assert!((p.slot_wear(0).unwrap() - 0.5).abs() < 0.02, "half worn: half a bar");
    for _ in 0..max / 2 - 1 {
        assert!(!p.wear_out(Thing::StonePick));
    }
    assert_eq!(p.uses_left(Thing::StonePick), Some(1));
    assert!(p.wear_out(Thing::StonePick), "the last use shatters it");
    assert_eq!(p.count(Thing::StonePick), 0, "and it's gone");
    // things that don't wear have no bar
    p.put_back(Thing::Stone);
    assert_eq!(p.slot_wear(0), None);
}

#[test]
fn a_spare_comes_out_fresh() {
    let mut p = Pack::default();
    p.put_back(Thing::IronAxe);
    p.put_back(Thing::IronAxe);
    p.wear_out(Thing::IronAxe);
    assert!(p.slot_wear(0).unwrap() < 1.0, "the first is the one in use");
    assert_eq!(p.slot_wear(1), Some(1.0), "the spare is untouched");
    let max = uses(Thing::IronAxe).unwrap();
    for _ in 1..max {
        p.wear_out(Thing::IronAxe);
    }
    assert_eq!(p.count(Thing::IronAxe), 1);
    assert_eq!(p.uses_left(Thing::IronAxe), Some(max), "the spare starts fresh");
    // lose the last of a kind and the next one you get is fresh too
    p.wear_out(Thing::IronAxe);
    p.take(Thing::IronAxe, 1);
    p.put_back(Thing::IronAxe);
    assert_eq!(p.uses_left(Thing::IronAxe), Some(max));
}

#[test]
fn every_tool_wears_and_better_ones_last_longer() {
    let u = |t| uses(t).unwrap();
    assert!(u(Thing::WoodAxe) < u(Thing::StoneAxe) && u(Thing::StoneAxe) < u(Thing::IronAxe));
    assert!(u(Thing::WoodPick) < u(Thing::StonePick) && u(Thing::StonePick) < u(Thing::IronPick) && u(Thing::IronPick) < u(Thing::SteelPick));
    for p in saltgrave::mining::PICKS.iter() {
        assert!(uses(p.thing).is_some(), "{} wears", p.thing.name());
    }
    for a in AXES.iter() {
        assert!(uses(a.thing).is_some(), "{} wears", a.thing.name());
    }
    for t in [Thing::Sword, Thing::Spear, Thing::Bow] {
        assert!(uses(t).is_some(), "{} wears", t.name());
    }
    // the axes are best first, and every tool is made somewhere
    for a in AXES.windows(2) {
        assert!(a[0].bite > a[1].bite);
    }
    for d in TOOLS.iter() {
        assert!(CRAFTS.iter().any(|c| c.make == saltgrave::crafting::Make::Thing(d.thing, 1)), "no recipe for {}", d.thing.name());
    }
}

#[test]
fn wooden_tools_by_hand_and_swinging_wears_them() {
    let mut w = World::new(7);
    give(&mut w, Thing::Branch, 4);
    give(&mut w, Thing::Grass, 3);
    w.make_craft(recipe("Wooden axe"), &saltgrave::crafting::CraftAt::anywhere()).expect("a wooden axe");
    w.make_craft(recipe("Wooden pick"), &saltgrave::crafting::CraftAt::anywhere()).expect("a wooden pick");
    assert_eq!(w.captain.pack.axe(), Some(Thing::WoodAxe));
    assert_eq!(w.captain.pack.pick(), Some(Thing::WoodPick));
    // fell tree after tree until the wooden axe gives out: every swing takes a use
    give(&mut w, Thing::Wheelbarrow, 1);
    let trees: Vec<usize> = w.terrain.props.iter().enumerate().filter(|(_, p)| saltgrave::forage::timber(p.kind).is_some()).map(|(i, _)| i).collect();
    let max = uses(Thing::WoodAxe).unwrap();
    let mut swings = 0;
    'trees: for t in trees {
        while !w.land.felled(t) {
            if w.captain.pack.axe().is_none() {
                break 'trees;
            }
            w.chop(t).expect("a swing");
            w.captain.pack.slots.retain(|t| !matches!(t, Thing::Goods(_)));
            swings += 1;
            if w.captain.pack.axe().is_some() {
                assert_eq!(w.captain.pack.uses_left(Thing::WoodAxe), Some(max - swings));
            }
        }
    }
    assert_eq!(swings, max, "a wooden axe is good for {} swings", max);
    assert_eq!(w.captain.pack.count(Thing::WoodAxe), 0, "it splits on its last use");
    assert!(w.events.iter().any(|e| matches!(e, Event::Msg(m, _) if m.contains("Your wooden axe shatters"))), "and says so");
    assert!(w.chop(0).is_err(), "no axe, no chopping");
}

#[test]
fn copper_and_tin_make_bronze_and_metals_make_armor() {
    let (mut w, hub) = docked(7);
    w.captain.exp = xp_for_level(20);
    for s in [Skill::Founding, Skill::Smithing] {
        w.captain.skills.xp[s as usize] = xp_for_level(20);
    }
    // the Deep metals and the metal suits are past the first ship: not at the Crown's stations
    let crown_forge = w.crown_station(hub, Station::Forge).unwrap();
    w.captain.storage[hub] = Inv::with(&[(Item::CopperOre, 2), (Item::Charcoal, 1)]);
    assert!(w.make_craft(recipe("Smelt copper"), &crown_forge).unwrap_err().contains("Crown"));
    // at a forge and smith of your own, out in the world, from what you carry
    let forge = own_station(&mut w, Station::Forge);
    let smith = own_station(&mut w, Station::Smith);
    give(&mut w, Thing::Wheelbarrow, 1);
    give(&mut w, Thing::Goods(Item::CopperOre), 4);
    give(&mut w, Thing::Goods(Item::Charcoal), 3);
    w.make_craft(recipe("Smelt copper"), &forge).expect("copper");
    w.make_craft(recipe("Smelt copper"), &forge).expect("copper");
    give(&mut w, Thing::Goods(Item::TinOre), 2);
    w.make_craft(recipe("Smelt tin"), &forge).expect("tin");
    give(&mut w, Thing::Goods(Item::Charcoal), 1);
    w.make_craft(recipe("Make bronze"), &forge).expect("bronze");
    assert_eq!(w.captain.pack.count(Thing::Goods(Item::Bronze)), 2);
    give(&mut w, Thing::Goods(Item::Bronze), 2);
    give(&mut w, Thing::Leather, 2);
    w.make_craft(recipe("Bronze armor"), &smith).expect("bronze armor");
    assert_eq!(w.captain.pack.armor, Some(Armor::Bronze));
    w.captain.pack.slots.clear();
    give(&mut w, Thing::Goods(Item::Iron), 5);
    give(&mut w, Thing::Leather, 2);
    w.make_craft(recipe("Mail armor"), &smith).expect("mail");
    assert_eq!(w.captain.pack.armor, Some(Armor::Mail));
    w.captain.pack.slots.clear();
    give(&mut w, Thing::Goods(Item::Steel), 4);
    give(&mut w, Thing::Hide, 2);
    w.make_craft(recipe("Plate armor"), &smith).expect("plate");
    w.captain.pack.slots.clear();
    give(&mut w, Thing::Goods(Item::DeepIron), 4);
    give(&mut w, Thing::Goods(Item::Steel), 2);
    give(&mut w, Thing::Leather, 2);
    w.make_craft(recipe("Deep-iron plate"), &smith).expect("deep-iron plate");
    assert_eq!(w.captain.pack.armor, Some(Armor::DeepPlate));
    assert_eq!(w.guard(), ARMORS.iter().map(|a| a.guard).max().unwrap(), "deep-iron plate guards best");
    // the metal suits come from the Smith, the metals from the Forge
    for name in ["Bronze armor", "Mail armor", "Deep-iron plate"] {
        assert_eq!(CRAFTS[recipe(name)].at, Station::Smith, "{}", name);
    }
    for name in ["Smelt copper", "Smelt tin", "Make bronze", "Found a bronze gun"] {
        assert_eq!(CRAFTS[recipe(name)].at, Station::Forge, "{}", name);
    }
}

#[test]
fn new_metals_are_weighed_like_the_old() {
    // ore lumps need a barrow, like iron ore; ingots weigh like iron
    for i in [Item::CopperOre, Item::TinOre] {
        assert_eq!(i.weight(), Item::IronOre.weight(), "{}", i.name());
        assert!(Thing::Goods(i).heavy());
    }
    for i in [Item::Copper, Item::Bronze] {
        assert_eq!(i.weight(), Item::Iron.weight(), "{}", i.name());
    }
    // wooden tools are as light as stone ones
    assert_eq!(Thing::WoodAxe.weight(), Thing::StoneAxe.weight());
    assert_eq!(Thing::WoodPick.weight(), Thing::StonePick.weight());
}
