//! The world stocked for the stations: big game with skins for the Tannery (bears, seals, wild
//! oxen, crocodiles, monitor lizards), ore veins in the islands' rocks for the Forge, the
//! steel pick, and the weight of everything new.

use saltgrave::atlas::Biome;
use saltgrave::crafting::{craft_index, Armor, CraftAt, Station, CRAFTS};
use saltgrave::forage::{Thing, CARRY, HEAVY};
use saltgrave::items::Item;
use saltgrave::mining::{Ore, ORES, PICKS};
use saltgrave::skills::{xp_for_level, Skill};
use saltgrave::wildlife::{Beast, ALL_BEASTS, BEASTS};
use saltgrave::world::{DockSite, World};
use sg_engine::math::v2;

fn recipe(name: &str) -> usize {
    craft_index(name).unwrap_or_else(|| panic!("a {} recipe", name))
}

fn give(w: &mut World, t: Thing, n: usize) {
    for _ in 0..n {
        w.captain.pack.put_back(t);
    }
}

fn skill_to(w: &mut World, s: Skill, level: u32) {
    w.captain.skills.xp[s as usize] = xp_for_level(level);
}

/// Bring down beast `i` with a sword from right beside it; returns what the kill gave.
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

fn kill(w: &mut World, i: usize) -> saltgrave::gear::Hunt {
    give(w, Thing::Sword, 1);
    let from = w.land.animals[i].pos + v2(0.1, 0.0);
    for _ in 0..200 {
        let h = w.hunt(i, from).expect("in reach");
        if h.killed {
            return h;
        }
    }
    panic!("never brought it down");
}

#[test]
fn the_beast_table_hangs_together() {
    for (k, d) in BEASTS.iter().enumerate() {
        assert_eq!(d.beast as usize, k, "{} is out of order", d.name);
        assert!(d.hp > 0 && !d.drops.is_empty() && !d.zones.is_empty(), "{}", d.name);
        assert!(d.height.0 < d.height.1 && d.speed.0 < d.speed.1, "{}", d.name);
    }
    // the common herds keep what they always dropped
    assert_eq!((Beast::Goat.meat(), Beast::Goat.hide(), Beast::Goat.fur()), (2, 1, 1));
    assert_eq!((Beast::Deer.meat(), Beast::Deer.hide(), Beast::Deer.fur()), (3, 2, 1));
    assert_eq!((Beast::Boar.meat(), Beast::Boar.hide(), Beast::Boar.fur()), (3, 1, 0));
    assert_eq!((Beast::Turtle.meat(), Beast::Turtle.hide()), (4, 0));
    // the big game is where the skins are
    assert!(Beast::Bear.fur() >= 3 && Beast::Ox.hide() >= 3);
    assert!(Beast::Seal.drops(Thing::Sealskin) > 0);
    assert!(Beast::Crocodile.drops(Thing::ScaledHide) > 0 && Beast::Lizard.drops(Thing::ScaledHide) > 0);
}

#[test]
fn big_game_roams_its_own_country() {
    let w = World::new(7);
    for b in ALL_BEASTS {
        let Some(r) = b.def().roams else { continue };
        let here: Vec<_> = w.land.animals.iter().filter(|a| a.kind == b).collect();
        assert!(!here.is_empty(), "no {} anywhere", b.name());
        for a in here {
            let isl = &w.terrain.islands[a.island];
            assert!(r.biomes.contains(&isl.biome), "a {} on a {:?} island", b.name(), isl.biome);
            assert!(!w.terrain.hubs.contains(&a.island), "big game stays off the Crown hubs");
            assert!(b.likes(w.terrain.zone_at(a.pos)) && b.habitable(w.terrain.height_at(a.pos)));
        }
    }
    // every country has a beast to skin for the Tannery
    let skins = [Thing::Hide, Thing::Fur, Thing::Sealskin, Thing::ScaledHide];
    for biome in [Biome::Temperate, Biome::Tropical, Biome::Boreal, Biome::Volcanic, Biome::Arid] {
        let ok = w.land.animals.iter().any(|a| w.terrain.islands[a.island].biome == biome && skins.iter().any(|&t| a.kind.drops(t) > 0));
        assert!(ok, "nothing to skin in {:?} country", biome);
    }
}

#[test]
fn big_game_leaves_the_old_world_where_it_was() {
    // the big game is laid last, from its own dice: the herds before it are unchanged
    let w = World::new(7);
    let first_big = w.land.animals.iter().position(|a| a.kind.def().roams.is_some()).expect("big game");
    assert!(w.land.animals[first_big..].iter().all(|a| a.kind.def().roams.is_some()), "big game comes after the herds");
}

#[test]
fn skinning_the_big_game() {
    let mut w = World::new(7);
    let croc = w.land.animals.iter().position(|a| a.kind == Beast::Crocodile).expect("a crocodile");
    give(&mut w, Thing::Wheelbarrow, 1);
    let h = kill(&mut w, croc);
    assert_eq!(h.skins as usize, Beast::Crocodile.drops(Thing::ScaledHide));
    assert_eq!(w.captain.pack.count(Thing::ScaledHide), Beast::Crocodile.drops(Thing::ScaledHide));
    assert!(h.text.contains("scaled hide"), "{}", h.text);
    let seal = w.land.animals.iter().position(|a| a.kind == Beast::Seal).expect("a seal");
    w.captain.pack.slots.clear();
    give(&mut w, Thing::Wheelbarrow, 1);
    kill(&mut w, seal);
    assert_eq!(w.captain.pack.count(Thing::Sealskin), Beast::Seal.drops(Thing::Sealskin));
    let bear = w.land.animals.iter().position(|a| a.kind == Beast::Bear).expect("a bear");
    w.captain.pack.slots.clear();
    give(&mut w, Thing::Wheelbarrow, 1);
    let h = kill(&mut w, bear);
    assert_eq!((h.meat, h.hides, h.furs), (5, 2, 3));
}

#[test]
fn leather_and_scale_armor_at_the_tannery() {
    let mut w = World::new(7);
    let hub = w.captain.home;
    w.dock(DockSite::Hub(hub));
    w.captain.exp = xp_for_level(10);
    skill_to(&mut w, Skill::Tanning, 10);
    let tannery = w.crown_station(hub, Station::Tannery).unwrap();
    give(&mut w, Thing::Hide, 2);
    give(&mut w, Thing::Branch, 1);
    w.make_craft(recipe("Tan leather"), &tannery).expect("leather");
    give(&mut w, Thing::Sealskin, 1);
    w.make_craft(recipe("Tan sealskin"), &tannery).expect("leather from sealskin");
    assert_eq!(w.captain.pack.count(Thing::Leather), 2);
    assert_eq!(w.captain.pack.count(Thing::Hide) + w.captain.pack.count(Thing::Sealskin), 0);
    give(&mut w, Thing::ScaledHide, 4);
    assert!(w.make_craft(recipe("Scale armor"), &tannery).unwrap_err().contains("Crown"), "not at the Crown's tannery");
    let mine = own_station(&mut w, Station::Tannery);
    w.make_craft(recipe("Scale armor"), &mine).expect("scale armor");
    assert_eq!(w.captain.pack.armor, Some(Armor::Scale));
    assert!(Armor::Scale.guard() > Armor::Fur.guard() && Armor::Scale.guard() < Armor::Plate.guard());
}

#[test]
fn ore_veins_follow_the_country() {
    let w = World::new(7);
    for o in ORES.iter() {
        let n = w.land.veins.values().filter(|&&v| v == o.ore).count();
        assert!(n > 0, "no {} anywhere", o.name);
    }
    for (&prop, &v) in &w.land.veins {
        let p = &w.terrain.props[prop];
        assert!(matches!(p.kind, saltgrave::terrain::PropKind::Rock), "only rocks are veins");
        let isl = &w.terrain.islands[p.island.expect("ashore")];
        let d = v.def();
        assert!(d.biomes.contains(&isl.biome) && d.tiers.contains(&isl.kind) && d.zones.contains(&w.terrain.zone_at(p.pos)), "{} out of its country", d.name);
    }
    // the same world lays the same veins
    assert_eq!(World::new(7).land.veins, w.land.veins);
    // and plenty of plain rock is still plain rock
    let rocks = w.terrain.props.iter().filter(|p| matches!(p.kind, saltgrave::terrain::PropKind::Rock) && p.island.is_some()).count();
    assert!(w.land.veins.len() * 3 < rocks, "{} veins of {} rocks", w.land.veins.len(), rocks);
}

#[test]
fn each_pick_opens_its_own_veins() {
    let mut w = World::new(7);
    let vein_of = |w: &World, o: Ore| w.land.veins.iter().filter(|(_, &v)| v == o).map(|(&p, _)| p).min().unwrap_or_else(|| panic!("a {:?}", o));
    give(&mut w, Thing::StonePick, 2);
    give(&mut w, Thing::Wheelbarrow, 1);
    // the stone pick breaks an iron vein: more ore than stone, and more pieces than a plain rock
    let iron = vein_of(&w, Ore::IronVein);
    let mut swings = 0;
    while !w.land.spent(iron) {
        w.mine(iron).expect("a swing");
        swings += 1;
        assert!(swings < 400);
    }
    let (ore, stone) = (w.captain.pack.count(Thing::Goods(Item::IronOre)), w.captain.pack.count(Thing::Stone));
    assert_eq!(ore + stone, Ore::IronVein.def().pieces as usize);
    assert!(Ore::IronVein.def().pieces > saltgrave::forage::PIECES_PER_ROCK);
    // ... and nothing harder: copper, tin, sulfur and saltpeter want an iron pick
    w.captain.pack.slots.retain(|t| matches!(t, Thing::StonePick | Thing::Wheelbarrow));
    for o in [Ore::SulfurVent, Ore::CopperVein, Ore::TinSeam] {
        let e = w.mine(vein_of(&w, o)).unwrap_err();
        assert!(e.contains("iron pick"), "{}", e);
    }
    give(&mut w, Thing::IronPick, 2);
    for (o, item) in [(Ore::SulfurVent, Item::Sulfur), (Ore::CopperVein, Item::CopperOre), (Ore::TinSeam, Item::TinOre)] {
        let v = vein_of(&w, o);
        while !w.land.spent(v) {
            w.mine(v).unwrap();
        }
        assert!(w.captain.pack.count(Thing::Goods(item)) > 0, "{:?} gives {:?}", o, item);
        w.captain.pack.slots.retain(|t| matches!(t, Thing::StonePick | Thing::IronPick | Thing::Wheelbarrow));
    }
    // the deep lode turns an iron pick: it's what the steel pick is for
    let lode = vein_of(&w, Ore::DeepLode);
    let e = w.mine(lode).unwrap_err();
    assert!(e.contains("steel pick"), "{}", e);
    give(&mut w, Thing::SteelPick, 1);
    while !w.land.spent(lode) {
        w.mine(lode).unwrap();
    }
    assert!(w.captain.pack.count(Thing::Goods(Item::DeepOre)) > 0);
    assert!(w.captain.skills.xp[Skill::Mining as usize] > 0);
}

#[test]
fn a_wooden_pick_only_chips_stone() {
    let mut w = World::new(7);
    skill_to(&mut w, Skill::Mining, 30);
    give(&mut w, Thing::WoodPick, 5);
    let rocks: Vec<usize> = w
        .terrain
        .props
        .iter()
        .enumerate()
        .filter(|(i, p)| matches!(p.kind, saltgrave::terrain::PropKind::Rock) && p.island.is_some() && !w.land.veins.contains_key(i))
        .map(|(i, _)| i)
        .take(5)
        .collect();
    for r in rocks {
        while !w.land.spent(r) {
            w.mine(r).unwrap();
            w.captain.pack.slots.retain(|t| *t == Thing::WoodPick);
        }
    }
    let iron = w.land.veins.iter().find(|(_, &v)| v == Ore::IronVein).map(|(&p, _)| p).unwrap();
    assert!(w.mine(iron).unwrap_err().contains("stone pick"), "an iron vein wants stone at least");
    assert_eq!(w.captain.pack.count(Thing::Goods(Item::IronOre)), 0);
    // and it wears out sooner than a stone one
    assert!(saltgrave::tools::uses(Thing::WoodPick).unwrap() < saltgrave::tools::uses(Thing::StonePick).unwrap());
}

#[test]
fn the_steel_pick_and_deep_iron() {
    let mut w = World::new(7);
    let hub = w.captain.home;
    w.dock(DockSite::Hub(hub));
    w.captain.exp = xp_for_level(10);
    skill_to(&mut w, Skill::Smithing, 10);
    skill_to(&mut w, Skill::Founding, 10);
    // the best pick first in the table, and the steel pick is it
    assert_eq!(PICKS[0].thing, Thing::SteelPick);
    for p in PICKS.windows(2) {
        assert!(p[0].tier > p[1].tier && p[0].bite > p[1].bite && p[0].ore > p[1].ore);
    }
    let crown_smith = w.crown_station(hub, Station::Smith).unwrap();
    let pid = w.player;
    w.ship_mut(pid).unwrap().hold = saltgrave::items::Inv::new();
    w.captain.storage[hub] = saltgrave::items::Inv::with(&[(Item::Steel, 2)]);
    give(&mut w, Thing::Branch, 1);
    give(&mut w, Thing::Leather, 1);
    assert!(w.make_craft(recipe("Steel pick"), &crown_smith).unwrap_err().contains("Crown"), "not at the Crown's smith");
    let smith = own_station(&mut w, Station::Smith);
    give(&mut w, Thing::Goods(Item::Steel), 2);
    w.make_craft(recipe("Steel pick"), &smith).expect("a steel pick");
    assert_eq!(w.captain.pack.pick(), Some(Thing::SteelPick), "the steel pick is the one you swing");
    let forge = own_station(&mut w, Station::Forge);
    give(&mut w, Thing::Wheelbarrow, 1);
    give(&mut w, Thing::Goods(Item::DeepOre), 2);
    give(&mut w, Thing::Goods(Item::Charcoal), 2);
    w.make_craft(recipe("Smelt deep iron"), &forge).expect("deep iron");
    assert_eq!(w.captain.pack.count(Thing::Goods(Item::DeepIron)), 1);
    assert_eq!(CRAFTS[recipe("Smelt deep iron")].at, Station::Forge);
}

#[test]
fn everything_new_is_weighed() {
    // skins weigh like a hide, the steel pick like the iron one
    for t in [Thing::Leather, Thing::Sealskin, Thing::ScaledHide] {
        assert_eq!(t.weight(), Thing::Hide.weight(), "{}", t.name());
    }
    assert_eq!(Thing::SteelPick.weight(), Thing::IronPick.weight());
    // ore is heavier than the metal it smelts to, and needs a barrow
    assert!(Item::DeepOre.weight() > Item::DeepIron.weight());
    assert!(Thing::Goods(Item::DeepOre).heavy() && Thing::Goods(Item::DeepOre).weight() >= HEAVY);
    let mut p = saltgrave::forage::Pack::default();
    assert!(!p.add(Thing::Goods(Item::DeepOre)), "too heavy to shoulder");
    p.put_back(Thing::Wheelbarrow);
    assert!(p.add(Thing::Goods(Item::DeepOre)));
    // a bear's worth of skins fits in a bare pack, weight-wise
    let bear: u32 = Beast::Bear.def().drops.iter().map(|&(t, n)| t.weight() * n as u32).sum();
    assert!(bear <= CARRY, "a bear weighs {}", bear);
}
