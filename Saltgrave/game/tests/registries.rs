//! The content tables: beasts, things you carry, goods, hulls and factions. Each kind of
//! content is one row in one table, and everything else reads the row. These hold the tables
//! to their own rules (in enum order, every row present, columns that must agree do), and pin
//! what the old hand-written `match`es and `if` chains did, so moving them into the tables
//! changed nothing in play.

use saltgrave::atlas::Biome;
use saltgrave::cove::Stock;
use saltgrave::forage::{food_to_rations, Thing, FOODS, THINGS};
use saltgrave::gear::{Kit, KitClass};
use saltgrave::items::{Item, ALL_ITEMS};
use saltgrave::ship::{Faction, HullKind, FACTIONS, HULLS};
use saltgrave::skills::Skill;
use saltgrave::wildlife::{herd_for, Beast, Blow, BEASTS};

const BIOMES: [Biome; 5] = [Biome::Temperate, Biome::Tropical, Biome::Boreal, Biome::Volcanic, Biome::Arid];

// ------------------------------------------------------------------------------ beasts

#[test]
fn every_country_has_a_herd_and_only_the_common_beasts_herd() {
    for b in BIOMES {
        assert!(!herd_for(b).is_empty(), "no herd beasts for {:?} islands", b);
    }
    for d in &BEASTS {
        assert!(d.herd.is_empty() || d.roams.is_none(), "the {} both herds and roams", d.name);
        assert!(!d.verb.is_empty(), "the {} has no verb", d.name);
    }
}

#[test]
fn the_herds_are_the_old_herds() {
    // (Boreal had the same four, in another order)
    let mut boreal = herd_for(Biome::Boreal);
    boreal.sort_by_key(|b| *b as usize);
    assert_eq!(boreal, vec![Beast::Goat, Beast::Boar, Beast::Deer, Beast::Deer]);
    assert_eq!(herd_for(Biome::Tropical), vec![Beast::Boar, Beast::Crab, Beast::Crab, Beast::Turtle]);
    assert_eq!(herd_for(Biome::Volcanic), vec![Beast::Goat, Beast::Crab, Beast::Turtle]);
    assert_eq!(herd_for(Biome::Arid), vec![Beast::Goat, Beast::Crab, Beast::Turtle]);
    assert_eq!(herd_for(Biome::Temperate), vec![Beast::Goat, Beast::Boar, Beast::Crab, Beast::Deer]);
}

#[test]
fn bites_say_and_sound_what_they_did() {
    let verb = |b: Beast| b.def().verb;
    assert_eq!(verb(Beast::Bear), "mauls");
    assert_eq!(verb(Beast::Boar), "gores");
    assert_eq!(verb(Beast::Crab), "pinches");
    for b in [Beast::Ox, Beast::Elk, Beast::Goat, Beast::Deer] {
        assert_eq!(verb(b), "charges into");
    }
    for b in [Beast::Wolf, Beast::Jaguar, Beast::Hyena, Beast::Crocodile, Beast::Lizard, Beast::Seal, Beast::Turtle] {
        assert_eq!(verb(b), "bites");
    }
    let blow = |b: Beast| b.def().blow;
    assert_eq!(blow(Beast::Crab), Blow::Pincers);
    for b in [Beast::Ox, Beast::Elk, Beast::Goat, Beast::Deer, Beast::Boar] {
        assert_eq!(blow(b), Blow::Hooves);
    }
    assert_eq!(blow(Beast::Bear), Blow::Jaws);
}

// ------------------------------------------------------------------------------ things you carry

/// Every `Thing` but ship's goods. The `match` below won't compile when a variant is added:
/// add it here, and its row to `forage::THINGS`.
const ALL_THINGS: [Thing; 28] = [
    Thing::Branch,
    Thing::Stone,
    Thing::Grass,
    Thing::StoneAxe,
    Thing::Berries,
    Thing::Meat,
    Thing::Produce,
    Thing::Wheelbarrow,
    Thing::Apple,
    Thing::Coconut,
    Thing::Limes,
    Thing::Hide,
    Thing::SaltedMeat,
    Thing::IronAxe,
    Thing::Sword,
    Thing::Bow,
    Thing::Spear,
    Thing::StonePick,
    Thing::IronPick,
    Thing::Fur,
    Thing::Bolas,
    Thing::SteelPick,
    Thing::Leather,
    Thing::Sealskin,
    Thing::ScaledHide,
    Thing::WoodAxe,
    Thing::WoodPick,
    Thing::Spyglass,
];

#[allow(dead_code)]
fn listed(t: Thing) {
    match t {
        Thing::Branch
        | Thing::Stone
        | Thing::Grass
        | Thing::StoneAxe
        | Thing::Berries
        | Thing::Meat
        | Thing::Produce
        | Thing::Wheelbarrow
        | Thing::Apple
        | Thing::Coconut
        | Thing::Limes
        | Thing::Hide
        | Thing::SaltedMeat
        | Thing::IronAxe
        | Thing::Sword
        | Thing::Bow
        | Thing::Spear
        | Thing::StonePick
        | Thing::IronPick
        | Thing::Fur
        | Thing::Bolas
        | Thing::SteelPick
        | Thing::Leather
        | Thing::Sealskin
        | Thing::ScaledHide
        | Thing::WoodAxe
        | Thing::WoodPick
        | Thing::Spyglass
        | Thing::Goods(_) => {}
    }
}

#[test]
fn every_thing_has_one_row_in_enum_order() {
    assert_eq!(THINGS.len(), ALL_THINGS.len());
    for (k, t) in ALL_THINGS.into_iter().enumerate() {
        assert_eq!(THINGS[k].thing, t, "row {} of THINGS is out of order", k);
        assert!(!t.name().is_empty());
    }
    assert!(Thing::Goods(Item::Pine).def().is_none(), "goods come from ITEMS");
    assert_eq!(Thing::Goods(Item::Pine).name(), Item::Pine.name());
}

#[test]
fn every_food_spoils_and_is_kept_in_the_pack_food_list() {
    for d in &THINGS {
        assert_eq!(d.food.is_some(), FOODS.contains(&d.thing), "{}: a food row must be in FOODS, and only food", d.name);
    }
    for (k, a) in FOODS.iter().enumerate() {
        assert!(!FOODS[k + 1..].contains(a), "{} is in FOODS twice", a.name());
    }
    // the old rations: two handfuls of berries, apples or limes to a ration, one of the rest
    for t in [Thing::Berries, Thing::Apple, Thing::Limes] {
        assert_eq!(food_to_rations(t, 5), Some((2, 1)));
    }
    for t in [Thing::Meat, Thing::Produce, Thing::Coconut, Thing::SaltedMeat] {
        assert_eq!(food_to_rations(t, 5), Some((5, 0)));
    }
    assert_eq!(food_to_rations(Thing::Hide, 5), None);
}

#[test]
fn the_weapons_hunt_as_they_always_did() {
    let k = |t: Thing| Kit::of(t).map(|k| (k.dmg, k.chance, k.reach, k.class()));
    use saltgrave::gear::{BOLAS_REACH, BOW_REACH, MELEE_REACH, SPEAR_REACH};
    assert_eq!(k(Thing::WoodAxe), Some((1, 0.5, MELEE_REACH, KitClass::Blade)));
    assert_eq!(k(Thing::StoneAxe), Some((1, 0.6, MELEE_REACH, KitClass::Blade)));
    assert_eq!(k(Thing::IronAxe), Some((1, 0.7, MELEE_REACH, KitClass::Blade)));
    assert_eq!(k(Thing::Sword), Some((2, 0.75, MELEE_REACH, KitClass::Blade)));
    assert_eq!(k(Thing::Bow), Some((2, 0.65, BOW_REACH, KitClass::Bow)));
    assert_eq!(k(Thing::Spear), Some((2, 0.7, SPEAR_REACH, KitClass::Spear)));
    assert_eq!(k(Thing::Bolas), Some((0, 0.7, BOLAS_REACH, KitClass::Bolas)));
    assert_eq!(k(Thing::StonePick), None);
    // you reach for the closest first
    let reach: Vec<f32> = KitClass::HUNT_ORDER.iter().map(|c| c.reach()).collect();
    assert!(reach.windows(2).all(|w| w[0] < w[1]), "HUNT_ORDER is closest first: {:?}", reach);
}

#[test]
fn the_best_blade_is_the_one_you_swing() {
    let mut p = saltgrave::forage::Pack::default();
    let mut best = Vec::new();
    // worst first, as the old list had them best first: sword, iron axe, stone axe, wooden axe
    for t in [Thing::WoodAxe, Thing::StoneAxe, Thing::IronAxe, Thing::Sword] {
        p.slots.push(t);
        best.push(p.melee().map(|k| k.thing));
    }
    assert_eq!(best, vec![Some(Thing::WoodAxe), Some(Thing::StoneAxe), Some(Thing::IronAxe), Some(Thing::Sword)]);
    // a bow needs arrows
    p.slots.push(Thing::Bow);
    assert!(p.ranged().is_none());
    p.quiver = 1;
    assert_eq!(p.ranged().map(|k| k.thing), Some(Thing::Bow));
}

#[test]
fn tools_and_the_barrow_are_kept_through_a_knockout() {
    assert!(Thing::Wheelbarrow.kept());
    assert!(Thing::StoneAxe.kept() && Thing::Bow.kept());
    assert!(!Thing::Meat.kept() && !Thing::Hide.kept());
}

// ------------------------------------------------------------------------------ goods

#[test]
fn goods_stack_in_the_bays_and_train_the_skills_they_always_did() {
    let bay = |i: Item| -> Option<Stock> {
        // the old `Stock::of`
        Some(match i {
            Item::Pine | Item::Hardwood | Item::Ironwood => Stock::Timber,
            Item::Rope | Item::Hemp => Stock::Cordage,
            Item::Canvas | Item::Cotton | Item::Silk => Stock::Sailcloth,
            Item::Iron | Item::DeepIron | Item::Cannon | Item::RoundShot | Item::ChainShot | Item::Grape | Item::Steel => Stock::Ironwork,
            Item::Tar => Stock::Tar,
            Item::Powder | Item::Sulfur | Item::Saltpeter => Stock::Powder,
            Item::Rations | Item::Fish | Item::Salt | Item::Rum | Item::Grain | Item::Sugar => Stock::Victuals,
            _ => return None,
        })
    };
    let skill = |i: Item| match i {
        Item::Hardwood | Item::Pine | Item::Ironwood => Skill::Logging,
        Item::Iron | Item::DeepIron | Item::Sulfur | Item::Saltpeter => Skill::Mining,
        _ => Skill::Farming,
    };
    for i in ALL_ITEMS {
        assert_eq!(Stock::of(i), bay(i), "{}'s bay", i.name());
        assert_eq!(i.def().gathered_by, skill(i), "{}'s skill", i.name());
    }
}

// ------------------------------------------------------------------------------ hulls

#[test]
fn every_hull_has_its_row_in_order() {
    for (k, h) in HULLS.iter().enumerate() {
        assert_eq!(h.kind as usize, k, "{} is out of order in HULLS", h.name);
        assert_eq!(h.kind.spec().name, h.name);
    }
    let masts: Vec<u8> = HullKind::all().map(|k| k.masts()).collect();
    assert_eq!(masts, vec![0, 1, 2, 1, 2, 2, 3, 3]);
    assert!(HULLS.iter().filter(|h| h.rowed).all(|h| h.kind == HullKind::Longboat));
    assert!(HULLS.iter().filter(|h| !h.warship).all(|h| matches!(h.kind, HullKind::Longboat | HullKind::Lugger)));
}

#[test]
fn every_roles_hull_shares_add_up() {
    let p: u32 = HULLS.iter().map(|h| h.spawn.pirate as u32).sum();
    let m: u32 = HULLS.iter().map(|h| h.spawn.merchant as u32).sum();
    assert_eq!((p, m), (100, 100));
}

#[test]
fn npcs_put_to_sea_in_the_hulls_they_always_did() {
    // the old chains in `World::spawn_npc`
    let pirate = |r: f32| {
        if r < 0.3 {
            HullKind::Cutter
        } else if r < 0.6 {
            HullKind::Sloop
        } else if r < 0.85 {
            HullKind::Schooner
        } else {
            HullKind::Brigantine
        }
    };
    let merchant = |r: f32| {
        if r < 0.15 {
            HullKind::Cutter
        } else if r < 0.4 {
            HullKind::Lugger
        } else if r < 0.7 {
            HullKind::Sloop
        } else {
            HullKind::Brigantine
        }
    };
    let mut rng = sg_engine::Rng::new(5);
    let rolls = (0..200_000).map(|_| rng.f32()).chain((0..=1000).map(|k| k as f32 / 1000.0));
    for r in rolls {
        assert_eq!(HullKind::roll_for(true, r), pirate(r), "pirate at {}", r);
        assert_eq!(HullKind::roll_for(false, r), merchant(r), "merchant at {}", r);
    }
}

#[test]
fn hulls_cost_and_take_on_the_slip_what_they_always_did() {
    use saltgrave::world::build_cost;
    assert_eq!(build_cost(HullKind::Cutter), vec![(Item::Pine, 20), (Item::Rope, 6), (Item::Canvas, 4)]);
    assert!(build_cost(HullKind::Longboat).is_empty());
    assert_eq!(build_cost(HullKind::Galleon).iter().map(|c| c.1).sum::<u32>(), 90 + 40 + 20 + 40 + 24 + 12 + 16 + 8);
    let q: Vec<u64> = HullKind::all().map(|k| k.spec().slip_quarter_days).collect();
    assert_eq!(q, vec![4, 1, 1, 2, 2, 4, 4, 4]);
}

// ------------------------------------------------------------------------------ factions

#[test]
fn every_faction_has_its_row_in_order_and_war_goes_both_ways() {
    for (k, f) in FACTIONS.iter().enumerate() {
        assert_eq!(f.faction as usize, k, "{} is out of order in FACTIONS", f.label);
        for g in &FACTIONS {
            assert_eq!(f.faction.fights(g.faction), g.faction.fights(f.faction), "{} and {} disagree", f.label, g.label);
        }
    }
}

#[test]
fn the_factions_fight_who_they_always_did() {
    // the old `hostile_factions`
    let old = |a: Faction, b: Faction| {
        if a == Faction::Hunter || b == Faction::Hunter {
            return (a == Faction::Pirate) != (b == Faction::Pirate);
        }
        if a == b || a == Faction::Crown || b == Faction::Crown {
            return false;
        }
        a == Faction::Player || b == Faction::Player
    };
    for a in &FACTIONS {
        for b in &FACTIONS {
            if a.faction == Faction::Pirate && b.faction == Faction::Pirate {
                continue; // (by band: `World::hostile`)
            }
            assert_eq!(a.faction.fights(b.faction), old(a.faction, b.faction), "{} vs {}", a.label, b.label);
        }
    }
}

// ------------------------------------------------------------------------------ biomes

#[test]
fn every_biome_has_its_row_in_order() {
    use saltgrave::landscape::BIOMES;
    for (k, d) in BIOMES.iter().enumerate() {
        assert_eq!(d.biome as usize, k, "{} is out of order in BIOMES", d.name);
        assert_eq!(Biome::from_u8(k as u8), d.biome);
        let sum: f32 = d.landforms.iter().map(|l| l.1).sum();
        assert!((sum - 1.0).abs() < 1e-4, "{}'s landforms add to {}", d.name, sum);
    }
    assert_eq!(Biome::from_u8(200), Biome::Temperate, "breakers read as temperate");
}

#[test]
fn the_countries_are_what_they_always_were() {
    use saltgrave::atlas::Tier;
    use saltgrave::holdings::Crop::{self, *};
    // the old `Crop::suit`
    let suit = |b: Biome, c: Crop| match (b, c) {
        (Biome::Temperate, Grain) => 1.2,
        (Biome::Temperate, Hemp) => 1.1,
        (Biome::Temperate, Cotton) => 0.6,
        (Biome::Temperate, Cane) => 0.3,
        (Biome::Tropical, Grain) => 0.6,
        (Biome::Tropical, Hemp) => 0.8,
        (Biome::Tropical, Cotton) => 1.2,
        (Biome::Tropical, Cane) => 1.4,
        (Biome::Boreal, Grain) => 0.9,
        (Biome::Boreal, Hemp) => 1.0,
        (Biome::Boreal, Cotton) => 0.3,
        (Biome::Boreal, Cane) => 0.15,
        (Biome::Volcanic, Hemp) => 1.0,
        (Biome::Volcanic, _) => 1.1,
        (Biome::Arid, Cotton) => 1.1,
        (Biome::Arid, _) => 0.5,
    };
    // the old hill heights
    let tall = |t: Tier, b: Biome| match (t, b) {
        (Tier::Stronghold, _) | (_, Biome::Volcanic) => 1.6,
        (Tier::Rock, _) => 0.55,
        (_, Biome::Arid) => 0.8,
        _ => 1.25,
    };
    for b in BIOMES {
        for c in saltgrave::holdings::ALL_CROPS {
            assert_eq!(c.suit(b), suit(b, c), "{:?} in {}", c, b.name());
        }
        for t in [Tier::Hub, Tier::Starter, Tier::Islet, Tier::Isle, Tier::Stronghold, Tier::Rock] {
            assert_eq!(b.hill_height(t), tall(t, b), "{:?} {}", t, b.name());
        }
        assert_eq!(b.def().apples, b != Biome::Tropical);
        assert_eq!(b.def().coconuts, b == Biome::Tropical);
        assert_eq!(b.def().limes, matches!(b, Biome::Tropical | Biome::Arid));
    }
}

// ------------------------------------------------------------------------------ the small tables

#[test]
fn shoals_bags_ammo_and_crops_have_their_rows_in_order() {
    use saltgrave::fishing::SHOALS;
    use saltgrave::gear::BAGS;
    use saltgrave::holdings::CROPS;
    use saltgrave::ship::AMMO;
    assert!(SHOALS.iter().enumerate().all(|(k, d)| d.shoal as usize == k));
    assert!(BAGS.iter().enumerate().all(|(k, d)| d.bag as usize == k));
    assert!(AMMO.iter().enumerate().all(|(k, d)| d.ammo as usize == k));
    assert!(CROPS.iter().enumerate().all(|(k, d)| d.crop as usize == k));
    for w in 0..3 {
        assert_eq!(SHOALS.iter().map(|d| d.odds[w] as u32).sum::<u32>(), 100, "shoal odds in water {}", w);
    }
    // each bag is made from the one before it
    for k in 1..BAGS.len() {
        assert_eq!(BAGS[k].from, Some(BAGS[k - 1].bag));
        assert!(BAGS[k].slots > BAGS[k - 1].slots && BAGS[k].carry > BAGS[k - 1].carry);
    }
}

#[test]
fn shoals_come_up_as_often_as_they_always_did() {
    use saltgrave::fishing::{Shoal, Water};
    // the old chain, by water
    let old = |sd: f32, roll: f32| {
        if sd < 0.0 {
            if roll < 0.85 {
                Shoal::Mackerel
            } else {
                Shoal::Tuna
            }
        } else if sd > 40.0 && roll < 0.35 {
            Shoal::Swordfish
        } else if roll < 0.7 {
            Shoal::Tuna
        } else {
            Shoal::Mackerel
        }
    };
    // same odds (the rolls now walk the table in order, so which roll gives which fish moved)
    for sd in [-5.0f32, 20.0, 60.0] {
        let n = 100_000;
        let mut a = [0u32; 3];
        let mut b = [0u32; 3];
        for k in 0..n {
            let r = (k as f32 + 0.5) / n as f32;
            a[old(sd, r) as usize] += 1;
            b[Shoal::roll_for(Water::at(sd), r) as usize] += 1;
        }
        for s in 0..3 {
            assert!((a[s] as i32 - b[s] as i32).abs() <= 2, "water at {}: {:?} vs {:?}", sd, a, b);
        }
    }
}

#[test]
fn every_set_of_dice_has_its_own_salt() {
    use saltgrave::monsters::MONSTERS;
    use saltgrave::world::{RAID_DICE, WEATHER_DICE};
    let mut salts = vec![saltgrave::forage::SHORE_DICE, WEATHER_DICE, RAID_DICE, 0x5e4_11fe];
    salts.extend(MONSTERS.iter().map(|m| m.dice));
    for (k, a) in salts.iter().enumerate() {
        assert!(!salts[k + 1..].contains(a), "salt {:x} is used twice", a);
    }
}
