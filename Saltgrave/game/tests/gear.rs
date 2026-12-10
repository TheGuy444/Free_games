//! Fruit trees and bushes, hunting with axe, sword and bow, hides and salted meat, the
//! captain's level, bags from a grass satchel up to the kraken bag, and the Crown general store.

use saltgrave::ai::Role;
use saltgrave::crafting::{craft_index, CraftAt, Station, CRAFTS};
use saltgrave::forage::{Pack, Thing, CARRY, FRUIT_MAX, FRUIT_REGROW, PACK_SLOTS};
use saltgrave::gear::{Bag, Make, ALL_BAGS, BOW_REACH, WARES};
use saltgrave::items::{Item, ALL_ITEMS, BARTER_ITEMS, ITEM_COUNT};
use saltgrave::kraken::Phase;
use saltgrave::ship::{tile_of, HullKind};
use saltgrave::skills::{xp_for_level, DEMO_XP_RATE};
use saltgrave::terrain::PropKind;
use saltgrave::world::{DockSite, World};
use sg_engine::math::{angle_vec, v2, Vec2};

fn recipe(name: &str) -> usize {
    craft_index(name).unwrap_or_else(|| panic!("a {} recipe", name))
}

/// Standing at hub `hub`'s Crown station `st`.
fn at_station(w: &World, hub: usize, st: Station) -> CraftAt {
    w.crown_station(hub, st).unwrap_or_else(|| panic!("a Crown {:?} at hub {}", st, hub))
}

/// Raise a skill to `level` directly.
fn skill_to(w: &mut World, s: saltgrave::skills::Skill, level: u32) {
    w.captain.skills.xp[s as usize] = xp_for_level(level);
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

fn ware(name: &str) -> usize {
    WARES.iter().position(|r| r.name.starts_with(name)).unwrap_or_else(|| panic!("a {} ware", name))
}

/// Raise the captain to `level` directly.
fn at_level(w: &mut World, level: u32) {
    w.captain.exp = xp_for_level(level);
    assert_eq!(w.level(), level);
}

fn give(w: &mut World, t: Thing, n: usize) {
    for _ in 0..n {
        w.captain.pack.slots.push(t);
    }
}

fn docked(seed: u64) -> (World, usize) {
    let mut w = World::new(seed);
    let hub = w.captain.home;
    w.dock(DockSite::Hub(hub));
    assert!(w.berth(hub), "the starter cutter ties up at the berth");
    (w, hub)
}

#[test]
fn islands_have_apple_trees_coconut_palms_and_lime_bushes() {
    let w = World::new(7);
    let apples = w.land.fruit.values().filter(|f| f.fruit == Thing::Apple).count();
    let coconuts = w.land.fruit.values().filter(|f| f.fruit == Thing::Coconut).count();
    assert!(apples >= 10, "{} apple trees", apples);
    assert!(coconuts >= 5, "{} coconut palms", coconuts);
    // apples grow on broadleaf trees, coconuts on palms, every one full to start with
    for (&i, f) in &w.land.fruit {
        let kind = w.terrain.props[i].kind;
        match f.fruit {
            Thing::Apple => assert!(matches!(kind, PropKind::Oak)),
            Thing::Coconut => assert!(matches!(kind, PropKind::Palm)),
            t => panic!("{:?} on a tree", t),
        }
        assert_eq!(f.left, FRUIT_MAX);
    }
    // fruit trees are spread over many islands, not one
    let isles: std::collections::HashSet<usize> = w.land.fruit.keys().filter_map(|&i| w.terrain.props[i].island).collect();
    assert!(isles.len() >= 4, "fruit on {} islands", isles.len());
    let limes = w.land.forage.iter().filter(|f| f.thing == Thing::Limes).count();
    let berries = w.land.forage.iter().filter(|f| f.thing == Thing::Berries).count();
    assert!(limes >= 4 && berries >= 20, "{} lime bushes, {} berry bushes", limes, berries);
}

#[test]
fn pick_an_apple_tree_bare_it_fruits_again_but_fell_it_and_the_apples_are_gone_for_good() {
    let mut w = World::new(7);
    let (&tree, _) = w.land.fruit.iter().find(|(_, f)| f.fruit == Thing::Apple).unwrap();
    let at = w.terrain.props[tree].pos;
    assert_eq!(w.land.fruit_tree_near(&w.terrain, at, 0.3), Some(tree));
    for k in 0..FRUIT_MAX {
        let m = w.pick_fruit(tree).expect("an apple");
        assert!(m.contains(&format!("{} left", FRUIT_MAX - 1 - k)), "{}", m);
    }
    assert_eq!(w.captain.pack.count(Thing::Apple), FRUIT_MAX as usize);
    assert!(w.pick_fruit(tree).is_err(), "picked bare");
    assert_eq!(w.land.fruit_tree_near(&w.terrain, at, 0.3), None);
    // the apples ripen again, one at a time
    let t0 = w.tick;
    for now in t0..t0 + FRUIT_REGROW * 2 + 20 {
        w.land.tick(&w.terrain, now);
    }
    assert!(w.land.fruit[&tree].left >= 1, "it fruits again");
    // fell it: three logs and it's down, and its apples with it
    let mut felled = false;
    for _ in 0..500 {
        let (_, f) = w.land.chop(tree, t0, 1.0);
        if f {
            felled = true;
            break;
        }
    }
    assert!(felled);
    assert!(!w.land.fruit.contains_key(&tree), "no more apples");
    // even once the stump has grown back into a tree
    let later = t0 + 5000;
    for now in later..later + 20 {
        w.land.tick(&w.terrain, now);
    }
    assert!(!w.land.felled(tree), "grown back");
    assert!(!w.land.fruit.contains_key(&tree), "but barren");
    assert!(w.pick_fruit(tree).is_err());
}

#[test]
fn fruit_goes_aboard_as_rations() {
    let mut p = Pack::default();
    for t in [Thing::Apple, Thing::Apple, Thing::Limes, Thing::Limes, Thing::Coconut, Thing::SaltedMeat] {
        assert!(p.add(t));
    }
    let goods = p.unload_goods();
    assert_eq!(goods, vec![(Item::Rations, 4)]);
    assert!(p.slots.is_empty());
}

/// The nearest live animal of a kind that gives hide.
fn hide_beast(w: &World) -> usize {
    w.land.animals.iter().position(|a| a.kind.hide() > 0 && a.dead_until.is_none()).expect("a goat, boar or deer")
}

#[test]
fn no_weapon_no_hunt_and_a_sword_brings_down_meat_and_hide() {
    let mut w = World::new(7);
    let i = hide_beast(&w);
    let at = w.land.animals[i].pos;
    assert!(w.hunt(i, at).is_err(), "bare hands");
    give(&mut w, Thing::Sword, 1);
    let kind = w.land.animals[i].kind;
    let mut killed = None;
    for _ in 0..50 {
        let h = w.hunt(i, at).expect("in reach of the sword");
        if h.killed {
            killed = Some(h);
            break;
        }
    }
    let h = killed.expect("brought down");
    assert_eq!(h.meat as usize, kind.meat());
    assert_eq!(h.hides as usize, kind.hide());
    assert_eq!(w.captain.pack.count(Thing::Hide), kind.hide());
    assert!(w.captain.exp > 0, "hunting earns experience");
    // a sword is surer and harder-hitting than a stone axe
    let sword = saltgrave::gear::Kit::of(Thing::Sword).unwrap();
    let axe = saltgrave::gear::Kit::of(Thing::StoneAxe).unwrap();
    assert!(sword.dmg > axe.dmg && sword.chance > axe.chance);
}

#[test]
fn a_bow_hunts_from_a_distance_and_spends_arrows() {
    let mut w = World::new(7);
    let i = hide_beast(&w);
    let from = w.land.animals[i].pos + v2(BOW_REACH * 0.7, 0.0);
    give(&mut w, Thing::StoneAxe, 1);
    assert!(w.hunt(i, from).is_err(), "an axe doesn't reach that far");
    give(&mut w, Thing::Bow, 1);
    assert!(w.hunt(i, from).is_err(), "a bow with no arrows");
    w.captain.pack.quiver = 30;
    let mut shots = 0;
    let mut killed = false;
    while w.captain.pack.quiver > 0 && !killed {
        let h = w.hunt(i, from).expect("within a bowshot");
        shots += 1;
        killed = h.killed;
    }
    assert!(killed, "brought down with the bow");
    assert_eq!(w.captain.pack.quiver, 30 - shots, "an arrow a shot");
    // too far even for the bow
    let j = w.land.animals.iter().position(|a| a.dead_until.is_none()).unwrap();
    let far = w.land.animals[j].pos + v2(BOW_REACH * 2.0, 0.0);
    assert!(w.hunt(j, far).is_err());
}

#[test]
fn salt_from_the_crown_keeps_meat() {
    let mut w = World::new(7);
    let salt = recipe("Salt meat");
    give(&mut w, Thing::Meat, 3);
    assert!(w.make_craft(salt, &CraftAt::anywhere()).unwrap_err().contains("salt"), "no salt");
    give(&mut w, Thing::Goods(Item::Salt), 1);
    w.make_craft(salt, &CraftAt::anywhere()).expect("salted");
    assert_eq!(w.captain.pack.count(Thing::Meat), 0);
    assert_eq!(w.captain.pack.count(Thing::Goods(Item::Salt)), 0);
    assert_eq!(w.captain.pack.count(Thing::SaltedMeat), 3);
    // over an hour and a half fresh meat mostly rots and salted meat keeps
    let mut fresh = Pack::default();
    let mut cured = Pack::default();
    for _ in 0..10 {
        fresh.add(Thing::Meat);
        cured.add(Thing::SaltedMeat);
    }
    for _ in 0..90 {
        fresh.spoil(100);
        cured.spoil(100);
    }
    assert!(fresh.count(Thing::Meat) <= 5, "fresh meat goes off: {} left", fresh.count(Thing::Meat));
    assert!(cured.count(Thing::SaltedMeat) >= 9, "salted meat keeps: {} left", cured.count(Thing::SaltedMeat));
}

#[test]
fn salting_at_a_hub_takes_salt_out_of_storage() {
    let (mut w, hub) = docked(7);
    w.captain.storage[hub].add(Item::Salt, 2);
    give(&mut w, Thing::Meat, 3);
    w.make_craft(recipe("Salt meat"), &CraftAt::hub(hub)).expect("salt from storage");
    assert_eq!(w.captain.storage[hub].get(Item::Salt), 1);
    assert_eq!(w.captain.pack.count(Thing::SaltedMeat), 3);
}

#[test]
fn every_skill_and_everything_you_do_counts_toward_the_captains_level() {
    let mut w = World::new(7);
    assert_eq!(w.level(), 1);
    w.gain_exp(xp_for_level(2) / DEMO_XP_RATE + 1);
    assert_eq!(w.level(), 2);
    let before = w.captain.exp;
    w.xp(saltgrave::skills::Skill::Fishing, 10);
    assert_eq!(w.captain.exp, before + 10 * DEMO_XP_RATE, "skill experience feeds it");
}

#[test]
fn bags_go_from_a_grass_satchel_up_to_the_kraken_bag() {
    // no bag: 20 slots and 20 weight
    let p = Pack::default();
    assert_eq!((p.slot_limit(), p.capacity()), (PACK_SLOTS, CARRY));
    assert_eq!(PACK_SLOTS, 20);
    // every bag holds more than the one before, and is made from it
    for k in ALL_BAGS.windows(2) {
        assert!(k[1].slots() > k[0].slots() && k[1].carry() > k[0].carry());
        assert_eq!(k[1].from(), Some(k[0]));
    }
    assert_eq!(Bag::GrassSatchel.from(), None);
    assert_eq!(ALL_BAGS[ALL_BAGS.len() - 1], Bag::KrakenBag);

    let (mut w, hub) = docked(7);
    // grass satchel: grass and a branch, anyone can make it
    let satchel = recipe("Grass satchel");
    assert!(w.make_craft(satchel, &CraftAt::anywhere()).is_err());
    give(&mut w, Thing::Grass, 8);
    give(&mut w, Thing::Branch, 1);
    let m = w.make_craft(satchel, &CraftAt::anywhere()).expect("a satchel");
    assert!(m.contains("24 slots"), "{}", m);
    assert_eq!(w.captain.pack.bag, Some(Bag::GrassSatchel));
    assert!(w.captain.pack.slots.is_empty(), "the grass and branch went into it");
    assert!(w.make_craft(satchel, &CraftAt::anywhere()).is_err(), "you already have one");

    // hide pack: level 5, hides, and the satchel
    let hide = recipe("Hide pack");
    give(&mut w, Thing::Hide, 4);
    give(&mut w, Thing::Grass, 4);
    assert!(w.make_craft(hide, &CraftAt::anywhere()).unwrap_err().contains("tannery"), "made at a tannery");
    let tannery = at_station(&w, hub, Station::Tannery);
    assert!(w.make_craft(hide, &tannery).unwrap_err().contains("level 5"));
    at_level(&mut w, 5);
    w.make_craft(hide, &tannery).expect("a hide pack");
    assert_eq!(w.captain.pack.bag, Some(Bag::HidePack));

    // sailcloth rucksack: level 10, sailcloth and rope from storage at the hub
    let ruck = recipe("Sailcloth rucksack");
    at_level(&mut w, 10);
    give(&mut w, Thing::Hide, 2);
    w.captain.storage[hub].add(Item::Canvas, 3);
    w.captain.storage[hub].add(Item::Rope, 2);
    assert!(w.make_craft(ruck, &CraftAt::anywhere()).is_err(), "away from the hub, storage doesn't count");
    let canvas = w.captain.storage[hub].get(Item::Canvas);
    w.make_craft(ruck, &CraftAt::hub(hub)).expect("a rucksack");
    assert_eq!(w.captain.storage[hub].get(Item::Canvas), canvas - 3);
    assert_eq!(w.captain.pack.bag, Some(Bag::SailclothRucksack));

    // kraken bag: level 20, nothing without a kraken head, and cured at a tannery of your own
    // (the Crown's makes starter goods only)
    let kraken = recipe("Kraken bag");
    at_level(&mut w, 20);
    assert!(w.make_craft(kraken, &tannery).unwrap_err().contains("Crown"), "not at the Crown's tannery");
    let mine = own_station(&mut w, Station::Tannery);
    give(&mut w, Thing::Goods(Item::Silk), 2);
    give(&mut w, Thing::Goods(Item::Rope), 4);
    assert!(w.make_craft(kraken, &mine).unwrap_err().contains("Tanning"), "and a tanner's skill");
    skill_to(&mut w, saltgrave::skills::Skill::Tanning, CRAFTS[kraken].skill);
    let why = w.make_craft(kraken, &mine).unwrap_err();
    assert!(why.contains("kraken head"), "{}", why);
    give(&mut w, Thing::Goods(Item::KrakenHead), 1);
    w.make_craft(kraken, &mine).expect("the kraken bag");
    assert_eq!(w.captain.pack.bag, Some(Bag::KrakenBag));
    assert_eq!(w.captain.pack.count(Thing::Goods(Item::KrakenHead)), 0);
    assert_eq!(w.captain.pack.slot_limit(), PACK_SLOTS + Bag::KrakenBag.slots());
    assert_eq!(w.captain.pack.capacity(), CARRY + Bag::KrakenBag.carry());
}

#[test]
fn you_cannot_skip_a_bag() {
    let (mut w, hub) = docked(7);
    at_level(&mut w, 20);
    give(&mut w, Thing::Hide, 4);
    give(&mut w, Thing::Grass, 4);
    let tannery = at_station(&w, hub, Station::Tannery);
    let why = w.make_craft(recipe("Hide pack"), &tannery).unwrap_err();
    assert!(why.contains("grass satchel"), "{}", why);
    assert_eq!(w.captain.pack.count(Thing::Hide), 4, "nothing taken");
}

#[test]
fn a_bag_lets_you_carry_more() {
    let mut p = Pack::default();
    let mut n = 0;
    while p.add(Thing::Grass) {
        n += 1;
    }
    assert_eq!(n, PACK_SLOTS, "weightless grass fills the slots");
    assert!(p.refuse(Thing::Grass).unwrap().contains("satchel"), "and the message points at a bag");
    p.bag = Some(Bag::GrassSatchel);
    for _ in 0..Bag::GrassSatchel.slots() {
        assert!(p.add(Thing::Grass));
    }
    assert!(!p.add(Thing::Grass));
}

#[test]
fn weapons_bow_arrows_and_axes_are_craftable() {
    let mut w = World::new(7);
    // a bow and arrows from what lies about, at level 2
    give(&mut w, Thing::Branch, 4);
    give(&mut w, Thing::Grass, 4);
    give(&mut w, Thing::Stone, 1);
    assert!(w.make_craft(recipe("Bow"), &CraftAt::anywhere()).unwrap_err().contains("level 2"));
    at_level(&mut w, 2);
    w.make_craft(recipe("Bow"), &CraftAt::anywhere()).expect("a bow");
    w.make_craft(recipe("Arrows x10"), &CraftAt::anywhere()).expect("arrows");
    assert_eq!(w.captain.pack.count(Thing::Bow), 1);
    assert_eq!(w.captain.pack.quiver, 10);
    // the iron axe and sword need iron (from storage at a hub) and a level
    let (mut w, hub) = docked(7);
    at_level(&mut w, 5);
    give(&mut w, Thing::Branch, 1);
    give(&mut w, Thing::Hide, 1);
    w.captain.storage[hub].add(Item::Iron, 5);
    assert!(w.make_craft(recipe("Iron axe"), &CraftAt::hub(hub)).unwrap_err().contains("smith"), "metal is worked at a smith");
    let smith = at_station(&w, hub, Station::Smith);
    w.make_craft(recipe("Iron axe"), &smith).expect("an iron axe");
    assert!(w.make_craft(recipe("Sword"), &smith).unwrap_err().contains("Smithing"), "a sword takes some smithing");
    skill_to(&mut w, saltgrave::skills::Skill::Smithing, CRAFTS[recipe("Sword")].skill);
    w.make_craft(recipe("Sword"), &smith).expect("a sword");
    assert!(w.captain.pack.has_axe());
    assert_eq!(w.captain.pack.melee().map(|k| k.thing), Some(Thing::Sword), "the sword is your best blade");
}

#[test]
fn the_crown_general_store_sells_salt_weapons_and_arrows_for_goods() {
    let (mut w, hub) = docked(7);
    w.captain.storage[hub] = saltgrave::items::Inv::with(&[(Item::Pine, 20), (Item::Iron, 10), (Item::Fish, 10)]);
    w.buy_ware(hub, ware("Salt")).expect("salt");
    assert_eq!(w.captain.pack.count(Thing::Goods(Item::Salt)), 2, "salt goes in your pack, for salting meat");
    assert_eq!(w.captain.storage[hub].get(Item::Pine), 17);
    w.buy_ware(hub, ware("Arrows")).expect("arrows");
    assert_eq!(w.captain.pack.quiver, 20);
    // the sword is for a captain of level 5
    let sword = ware("Sword");
    assert!(w.buy_ware(hub, sword).unwrap_err().contains("level 5"));
    at_level(&mut w, 5);
    w.buy_ware(hub, sword).expect("a sword");
    assert_eq!(w.captain.pack.count(Thing::Sword), 1);
    // nothing for nothing
    w.captain.storage[hub] = saltgrave::items::Inv::new();
    let pid = w.player;
    w.ship_mut(pid).unwrap().hold = saltgrave::items::Inv::new();
    assert!(w.buy_ware(hub, ware("Bow")).is_err());
    // bags aren't sold: they're made
    assert!(WARES.iter().all(|wr| !matches!(wr.make, Make::Bag(_))));
}

#[test]
fn the_kraken_head_is_its_own_good_and_nobody_trades_it() {
    assert_eq!(ALL_ITEMS.len(), ITEM_COUNT);
    assert!(ALL_ITEMS.contains(&Item::KrakenHead));
    assert!(!BARTER_ITEMS.contains(&Item::KrakenHead));
    let kraken = &CRAFTS[recipe("Kraken bag")];
    assert!(kraken.cost.iter().any(|&(t, _)| t == Thing::Goods(Item::KrakenHead)));
}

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
    w.pirate_cfg.max_bands = 1;
    w
}

#[test]
fn a_slain_kraken_gives_up_its_head() {
    let mut w = quiet_world(9);
    w.undock();
    let pid = w.player;
    {
        let s = w.ship_mut(pid).unwrap();
        s.kind = HullKind::Frigate;
        s.hull_hp = s.spec().hull;
        s.sails_hp = s.spec().sails;
        s.hold.add(Item::RoundShot, 300);
        s.hold.add(Item::Powder, 300);
        s.crew = s.spec().crew;
    }
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.35;
    let c = w.terrain.center();
    let sea: Vec2 = (0..720).map(|k| c + angle_vec(k as f32 / 720.0 * 6.283) * r).find(|&p| w.open_deep(p)).expect("open deep water");
    {
        let s = w.ship_mut(pid).unwrap();
        s.pos = tile_of(sea);
        s.prev_pos = s.pos;
        s.sail = 0;
    }
    assert!(w.raise_kraken(pid));
    for k in 0..240 {
        if matches!(w.kraken.as_ref().map(|k| k.phase), Some(Phase::Gripping(_))) {
            w.intent.fire = [k % 2 == 0, k % 2 == 1];
        }
        w.step();
        if w.kraken.is_none() {
            break;
        }
    }
    assert_eq!(w.krakens_slain, 1);
    let heads: u32 = w.crates.iter().map(|c| c.items.get(Item::KrakenHead)).sum();
    assert_eq!(heads, 1, "one kraken head in the salvage");
}
