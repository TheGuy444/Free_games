//! Crafting: one recipe table, by hand and at the Smith, Tannery and Forge; each station's
//! skill unlocking its recipes; stations at every Crown hub and ones you put up; mining for
//! ore, smelting and steel; armor; bolas and fur.

use saltgrave::crafting::{craft_index, Armor, CraftAt, Make, Station, ARMORS, CRAFTS, STATIONS, STATION_REACH};
use saltgrave::forage::Thing;
use saltgrave::items::Item;
use saltgrave::skills::{xp_for_level, Skill};
use saltgrave::terrain::PropKind;
use saltgrave::world::{DockSite, World, RECIPES};
use sg_engine::math::{v2, Vec2};

fn recipe(name: &str) -> usize {
    craft_index(name).unwrap_or_else(|| panic!("a {} recipe", name))
}

fn give(w: &mut World, t: Thing, n: usize) {
    for _ in 0..n {
        w.captain.pack.put_back(t);
    }
}

fn at_level(w: &mut World, level: u32) {
    w.captain.exp = xp_for_level(level);
}

fn skill_to(w: &mut World, s: Skill, level: u32) {
    w.captain.skills.xp[s as usize] = xp_for_level(level);
}

fn docked(seed: u64) -> (World, usize) {
    let mut w = World::new(seed);
    let hub = w.captain.home;
    w.dock(DockSite::Hub(hub));
    (w, hub)
}

/// A dry spot inland on an island that isn't a hub: (island, point).
fn island_ground(w: &World) -> (usize, Vec2) {
    for (i, isl) in w.terrain.islands.iter().enumerate() {
        if w.terrain.hubs.contains(&i) {
            continue;
        }
        for k in 0..40 {
            let p = isl.center + v2((k % 7) as f32 * 0.3 - 0.9, (k / 7) as f32 * 0.3 - 0.9);
            if w.terrain.island_at(p) == Some(i) && w.terrain.height_at(p) > 0.15 {
                return (i, p);
            }
        }
    }
    panic!("no dry island ground");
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

#[test]
fn the_recipe_table_hangs_together() {
    // names are unique, so recipes can be found by name
    for (k, c) in CRAFTS.iter().enumerate() {
        assert_eq!(craft_index(c.name), Some(k), "{} is listed twice", c.name);
        assert!(!c.cost.is_empty() && c.ticks > 0, "{} costs nothing or takes no time", c.name);
    }
    // the station table is in enum order, and every station but your hands has a skill and
    // recipes of its own
    for (k, s) in STATIONS.iter().enumerate() {
        assert_eq!(s.station as usize, k);
        assert!(CRAFTS.iter().any(|c| c.at == s.station), "nothing is made at the {}", s.name);
        assert_eq!(s.skill.is_some(), s.station != Station::Hand);
    }
    assert_eq!(STATIONS[Station::Smith as usize].skill, Some(Skill::Smithing));
    assert_eq!(STATIONS[Station::Tannery as usize].skill, Some(Skill::Tanning));
    assert_eq!(STATIONS[Station::Forge as usize].skill, Some(Skill::Founding));
    // basic tools, cloth armor and cloth bags are made by hand
    for name in ["Stone axe", "Stone pick", "Spear", "Cloth armor", "Grass satchel", "Sailcloth rucksack", "Smith"] {
        assert_eq!(CRAFTS[recipe(name)].at, Station::Hand, "{} by hand", name);
    }
    // metal tools, plate and structures at the Smith; hide, fur and bolas at the Tannery;
    // ore, alloy and shot at the Forge
    for name in ["Iron axe", "Iron pick", "Sword", "Plate armor", "Tannery", "Forge"] {
        assert_eq!(CRAFTS[recipe(name)].at, Station::Smith, "{} at the smith", name);
    }
    for name in ["Hide armor", "Fur armor", "Bolas", "Hide pack", "Kraken bag"] {
        assert_eq!(CRAFTS[recipe(name)].at, Station::Tannery, "{} at the tannery", name);
    }
    for name in ["Smelt iron", "Make steel", "Cast round shot", "Cast grapeshot", "Make chain shot", "Found a cannon"] {
        assert_eq!(CRAFTS[recipe(name)].at, Station::Forge, "{} at the forge", name);
    }
    // every suit of armor is made somewhere, and better armor guards more and weighs more
    for a in ARMORS.windows(2) {
        assert!(a[1].guard > a[0].guard && a[1].weight >= a[0].weight);
    }
    for a in ARMORS.iter() {
        assert!(CRAFTS.iter().any(|c| c.make == Make::Armor(a.armor)), "no recipe for {}", a.name);
    }
}

#[test]
fn cannonballs_are_cast_at_the_forge_not_the_workbench() {
    let cast = |it: Item| RECIPES.iter().any(|r| r.out.0 == it && r.cost.iter().any(|c| c.0 == Item::Iron));
    for it in [Item::RoundShot, Item::Grape, Item::ChainShot, Item::Cannon] {
        assert!(!cast(it), "the workbench no longer casts {:?}", it);
    }
    // at the Forge, iron from hub storage becomes shot in hub storage
    let (mut w, hub) = docked(7);
    let forge = w.crown_station(hub, Station::Forge).expect("a Crown forge");
    w.captain.storage[hub].add(Item::Iron, 2);
    let iron = w.captain.storage[hub].get(Item::Iron);
    let m = w.make_craft(recipe("Cast round shot"), &forge).expect("shot");
    assert!(m.contains("storage"), "{}", m);
    assert_eq!(w.captain.storage[hub].get(Item::Iron), iron - 1);
    assert_eq!(w.captain.storage[hub].get(Item::RoundShot), 6);
    // not by the store with no forge in reach
    assert!(w.make_craft(recipe("Cast round shot"), &CraftAt::hub(hub)).unwrap_err().contains("forge"));
}

#[test]
fn every_crown_hub_has_a_smith_a_tannery_and_a_forge_by_the_store() {
    let w = World::new(7);
    for (k, &isl) in w.terrain.hubs.iter().enumerate() {
        let store = w.terrain.harbors[k].store;
        for st in [Station::Smith, Station::Tannery, Station::Forge] {
            let at = w.crown_station(k, st).unwrap_or_else(|| panic!("hub {} has no {:?}", k, st));
            let p = at.pos.unwrap();
            assert_eq!(at.island, Some(isl));
            assert!(w.terrain.height_at(p) > 0.04, "hub {}'s {:?} stands on dry land", k, st);
            assert!(p.dist(store) < 6.0, "hub {}'s {:?} is near the store", k, st);
            assert_eq!(w.stations_at(&at), vec![Station::Hand, st], "only that station in reach");
        }
    }
}

#[test]
fn station_recipes_open_with_the_stations_skill() {
    let mut w = World::new(7);
    let smith = own_station(&mut w, Station::Smith);
    at_level(&mut w, 20);
    give(&mut w, Thing::Goods(Item::Steel), 4);
    give(&mut w, Thing::Hide, 2);
    let plate = recipe("Plate armor");
    let why = w.make_craft(plate, &smith).unwrap_err();
    assert!(why.contains("Smithing"), "{}", why);
    // the menu shows it, locked
    assert!(w.crafts_at(&smith).contains(&plate));
    assert!(w.craft_locked(&CRAFTS[plate]).unwrap().contains("Smithing"));
    // working the smith trains Smithing, and the level-up says what it opened
    skill_to(&mut w, Skill::Smithing, CRAFTS[plate].skill - 1);
    w.events.clear();
    w.xp(Skill::Smithing, 2000);
    assert!(w.captain.skills.level(Skill::Smithing) >= CRAFTS[plate].skill);
    let said = w.events.iter().any(|e| matches!(e, saltgrave::events::Event::Msg(t, _) if t.contains("plate armor")));
    assert!(said, "the level-up names plate armor");
    let m = w.make_craft(plate, &smith).expect("plate");
    assert!(m.contains("plate armor"), "{}", m);
    assert_eq!(w.captain.pack.armor, Some(Armor::Plate));
    assert_eq!(w.guard(), Armor::Plate.guard());
}

#[test]
fn put_up_your_own_smith_then_a_tannery_and_forge_at_it() {
    let mut w = World::new(7);
    let (isl, p) = island_ground(&w);
    at_level(&mut w, 5);
    let here = CraftAt::at(isl, p, None);
    // the smith by hand, from timber, stones and twine
    let smith = recipe("Smith");
    assert!(w.make_craft(smith, &here).is_err(), "nothing to build it from");
    give(&mut w, Thing::Goods(Item::Pine), 2);
    give(&mut w, Thing::Stone, 6);
    give(&mut w, Thing::Grass, 4);
    w.make_craft(smith, &here).expect("a smith");
    assert!(w.captain.pack.slots.is_empty(), "it took what it cost");
    assert!(w.workshops.sites.iter().any(|s| s.station == Station::Smith && !s.crown && s.island == isl));
    assert!(w.stations_at(&here).contains(&Station::Smith));
    // not two on one spot
    give(&mut w, Thing::Goods(Item::Pine), 2);
    give(&mut w, Thing::Stone, 6);
    give(&mut w, Thing::Grass, 4);
    assert!(w.make_craft(smith, &here).unwrap_err().contains("already"));
    // the forge is a stone structure, built at the smith a step away from it
    let beside = CraftAt::at(isl, p + v2(STATION_REACH * 0.75, 0.0), None);
    assert!(w.stations_at(&beside).contains(&Station::Smith), "still in reach of the smith");
    give(&mut w, Thing::Stone, 12);
    give(&mut w, Thing::Goods(Item::Iron), 1);
    assert!(w.make_craft(recipe("Forge"), &beside).unwrap_err().contains("Smithing"));
    skill_to(&mut w, Skill::Smithing, CRAFTS[recipe("Forge")].skill);
    w.make_craft(recipe("Forge"), &beside).expect("a forge");
    assert!(w.stations_at(&beside).contains(&Station::Forge));
}

#[test]
fn mine_ore_smelt_it_and_make_steel() {
    let mut w = World::new(7);
    let rock = w.terrain.props.iter().position(|p| matches!(p.kind, PropKind::Rock) && p.island.is_some()).expect("a rock ashore");
    assert!(w.mine(rock).unwrap_err().contains("pick"), "no pick, no mining");
    give(&mut w, Thing::StonePick, 1);
    give(&mut w, Thing::Wheelbarrow, 1);
    let mut swings = 0;
    while !w.land.spent(rock) {
        w.mine(rock).expect("a swing");
        swings += 1;
        assert!(swings < 400, "the rock never gives");
    }
    let (stone, ore) = (w.captain.pack.count(Thing::Stone), w.captain.pack.count(Thing::Goods(Item::IronOre)));
    assert_eq!(stone + ore, 4, "a rock gives four pieces");
    assert!(w.captain.skills.level(Skill::Mining) >= 1 && w.captain.skills.xp[Skill::Mining as usize] > 0);
    // with an iron pick and some mining, ore turns up more often than not
    let (mut w, hub) = docked(7);
    skill_to(&mut w, Skill::Mining, 20);
    // forty rocks is more than one pick's worth of swings (`tools::TOOLS`): bring a spare
    give(&mut w, Thing::IronPick, 2);
    give(&mut w, Thing::Wheelbarrow, 1);
    let rocks: Vec<usize> = w
        .terrain
        .props
        .iter()
        .enumerate()
        .filter(|(i, p)| matches!(p.kind, PropKind::Rock) && p.island.is_some() && !w.land.veins.contains_key(i))
        .map(|(i, _)| i)
        .take(40)
        .collect();
    let (mut ore, mut stone) = (0, 0);
    for r in rocks {
        while !w.land.spent(r) {
            w.mine(r).unwrap();
            ore += w.captain.pack.count(Thing::Goods(Item::IronOre));
            stone += w.captain.pack.count(Thing::Stone);
            w.captain.pack.slots.retain(|t| matches!(t, Thing::IronPick | Thing::Wheelbarrow));
        }
    }
    assert!(ore > stone, "{} ore, {} stone", ore, stone);
    give(&mut w, Thing::Goods(Item::IronOre), 4);
    // at the forge: charcoal from pine, iron from ore and charcoal, steel from iron and charcoal
    let forge = w.crown_station(hub, Station::Forge).unwrap();
    w.captain.storage[hub] = saltgrave::items::Inv::with(&[(Item::Pine, 6)]);
    let pid = w.player;
    w.ship_mut(pid).unwrap().hold = saltgrave::items::Inv::new();
    w.make_craft(recipe("Burn charcoal"), &forge).expect("charcoal");
    w.make_craft(recipe("Burn charcoal"), &forge).expect("charcoal");
    assert_eq!(w.captain.storage[hub].get(Item::Charcoal), 6);
    let ore_before = w.captain.pack.count(Thing::Goods(Item::IronOre));
    w.make_craft(recipe("Smelt iron"), &forge).expect("iron");
    assert_eq!(w.captain.pack.count(Thing::Goods(Item::IronOre)), ore_before - 2, "the ore in your pack goes in first");
    assert_eq!(w.captain.storage[hub].get(Item::Iron), 1);
    w.make_craft(recipe("Smelt iron"), &forge).expect("iron");
    // steel is past the first ship: the Crown's forge won't make it, your own will
    let steel = recipe("Make steel");
    skill_to(&mut w, Skill::Founding, CRAFTS[steel].skill);
    at_level(&mut w, CRAFTS[steel].level);
    assert!(w.make_craft(steel, &forge).unwrap_err().contains("Crown"), "no steel at the Crown");
    w.captain.pack.slots.clear();
    let mine = own_station(&mut w, Station::Forge);
    give(&mut w, Thing::Wheelbarrow, 1);
    give(&mut w, Thing::Goods(Item::Iron), 2);
    give(&mut w, Thing::Goods(Item::Charcoal), 2);
    w.make_craft(steel, &mine).expect("steel");
    assert_eq!(w.captain.pack.count(Thing::Goods(Item::Steel)), 1);
}

#[test]
fn the_crown_stations_make_starter_tier_things_only() {
    let (mut w, hub) = docked(7);
    at_level(&mut w, 30);
    for s in [Skill::Smithing, Skill::Tanning, Skill::Founding] {
        skill_to(&mut w, s, 30);
    }
    // what the bigger hulls and the second refits are made of comes only from your own forge
    let past_the_first_ship = [Item::Steel, Item::Bronze, Item::Copper, Item::Tin, Item::DeepIron, Item::Cannon];
    for (k, c) in CRAFTS.iter().enumerate() {
        if let Make::Thing(Thing::Goods(i), _) = c.make {
            if past_the_first_ship.contains(&i) {
                assert!(!c.crown, "{} isn't made at the Crown", c.name);
            }
        }
        if c.at == Station::Hand {
            assert!(w.craft_capped(k, &CraftAt::anywhere()).is_none(), "{}: hand work is never capped", c.name);
            continue;
        }
        let crown = w.crown_station(hub, c.at).unwrap();
        assert!(w.crafts_at(&crown).contains(&k), "the menu still lists {}", c.name);
        if c.crown {
            assert!(w.craft_capped(k, &crown).is_none(), "{} is made at the Crown", c.name);
        } else {
            assert!(w.craft_capped(k, &crown).is_some(), "the menu marks {} as not at the Crown", c.name);
            let why = w.make_craft(k, &crown).unwrap_err();
            assert!(why.contains("Crown") && why.contains("your own"), "{}: {}", c.name, why);
            let mine = own_station(&mut w, c.at);
            assert!(w.craft_capped(k, &mine).is_none(), "{} is made at a station of your own", c.name);
        }
    }
    // starter work still goes on at the Crown: iron, shot, the iron tools, leather
    for name in ["Smelt iron", "Cast round shot", "Iron axe", "Iron pick", "Tan leather", "Hide armor", "Burn charcoal"] {
        assert!(CRAFTS[recipe(name)].crown, "{} is made at the Crown", name);
    }
}

#[test]
fn no_station_of_your_own_goes_up_on_crown_land() {
    let (mut w, hub) = docked(7);
    at_level(&mut w, 5);
    skill_to(&mut w, Skill::Smithing, 5);
    let isl = w.terrain.hubs[hub];
    let store = w.terrain.harbors[hub].store;
    // a dry spot on the hub, clear of the Crown's own stations
    let p = (0..200)
        .map(|k| store + v2((k % 20) as f32 * 0.4 - 4.0, (k / 20) as f32 * 0.4 - 2.0))
        .find(|&p| w.terrain.island_at(p) == Some(isl) && w.terrain.height_at(p) > 0.15 && w.site_near(isl, p).is_none())
        .expect("dry ground on the hub");
    assert!(w.crown_land(isl, p));
    let here = CraftAt::at(isl, p, Some(hub));
    give(&mut w, Thing::Goods(Item::Pine), 2);
    give(&mut w, Thing::Stone, 6);
    give(&mut w, Thing::Grass, 4);
    let why = w.make_craft(recipe("Smith"), &here).unwrap_err();
    assert!(why.contains("Crown land"), "{}", why);
    assert!(w.workshops.sites.iter().all(|s| s.island != isl || s.crown), "nothing of yours went up");
    // and the Tannery and Forge structures can't go up beside the Crown's smith either
    let smith = w.crown_station(hub, Station::Smith).unwrap();
    give(&mut w, Thing::Stone, 12);
    give(&mut w, Thing::Goods(Item::Iron), 1);
    let why = w.make_craft(recipe("Forge"), &smith).unwrap_err();
    assert!(why.contains("Crown land") || why.contains("already"), "{}", why);
    assert!(w.workshops.sites.iter().all(|s| s.island != isl || s.crown));
    // a station somebody had put up on a hub before the cap opens nothing past the first ship
    w.workshops.sites.push(saltgrave::crafting::Site { station: Station::Forge, island: isl, pos: p, crown: false });
    assert!(w.own_stations_at(&here).is_empty());
    assert!(w.craft_capped(recipe("Make steel"), &here).is_some());
}

#[test]
fn cloth_armor_by_hand_and_better_armor_at_the_tannery() {
    let (mut w, hub) = docked(7);
    at_level(&mut w, 10);
    let cloth = recipe("Cloth armor");
    give(&mut w, Thing::Goods(Item::Canvas), 2);
    give(&mut w, Thing::Grass, 3);
    w.make_craft(cloth, &CraftAt::anywhere()).expect("cloth armor");
    assert_eq!(w.captain.pack.armor, Some(Armor::Cloth));
    let tannery = w.crown_station(hub, Station::Tannery).unwrap();
    give(&mut w, Thing::Hide, 5);
    give(&mut w, Thing::Grass, 2);
    skill_to(&mut w, Skill::Tanning, CRAFTS[recipe("Hide armor")].skill);
    w.make_craft(recipe("Hide armor"), &tannery).expect("hide armor");
    assert_eq!(w.captain.pack.armor, Some(Armor::Hide));
    assert!(w.captain.skills.xp[Skill::Tanning as usize] > xp_for_level(CRAFTS[recipe("Hide armor")].skill), "the tannery trains Tanning");
    // no going back down
    give(&mut w, Thing::Goods(Item::Canvas), 2);
    give(&mut w, Thing::Grass, 3);
    assert!(w.make_craft(cloth, &CraftAt::anywhere()).unwrap_err().contains("already"));
    // armor weighs on what you can carry
    let mut p = saltgrave::forage::Pack::default();
    let bare = p.load();
    p.armor = Some(Armor::Plate);
    assert_eq!(p.load(), bare + Armor::Plate.def().weight);
}

#[test]
fn a_bolas_snares_an_animal_and_goats_and_deer_give_fur() {
    let mut w = World::new(7);
    let i = w.land.animals.iter().position(|a| a.dead_until.is_none() && a.kind == saltgrave::forage::Beast::Deer).expect("a deer");
    let from = w.land.animals[i].pos + v2(saltgrave::gear::BOLAS_REACH * 0.8, 0.0);
    give(&mut w, Thing::Bolas, 20);
    let mut snared = false;
    for _ in 0..20 {
        let h = w.hunt(i, from).expect("a throw");
        assert!(!h.killed, "a bolas doesn't kill");
        if h.hit {
            snared = true;
            break;
        }
    }
    assert!(snared, "one of twenty bolas lands");
    assert!(w.captain.pack.count(Thing::Bolas) < 20, "a thrown bolas is gone");
    // tangled, it stays put even with you right beside it
    let at = w.land.animals[i].pos;
    w.land.walker_at = Some(at + v2(0.1, 0.0));
    for _ in 0..10 {
        let now = w.tick;
        w.land.tick(&w.terrain, now);
    }
    assert_eq!(w.land.animals[i].pos, at, "a snared deer can't run");
    // and you don't waste another bolas on it
    assert!(w.hunt_kit(i, from).map(|k| k.thing) != Some(Thing::Bolas));
    // close in with a sword (the spare bolas left behind, to have room for the skins): the
    // kill gives fur as well as hide
    let spare = w.captain.pack.count(Thing::Bolas);
    w.captain.pack.take(Thing::Bolas, spare);
    give(&mut w, Thing::Sword, 1);
    let close = at + v2(0.1, 0.0);
    for _ in 0..40 {
        if w.hunt(i, close).unwrap().killed {
            break;
        }
    }
    assert!(w.captain.pack.count(Thing::Fur) >= 1, "deer give fur");
    assert!(w.captain.pack.count(Thing::Hide) >= 1);
}

/// Ashore on dry ground off an island out of Crown waters, rowed in from your ship (anchored
/// off the beach). Nothing in your pack; the hold is emptied so each test fills what it needs.
fn ashore_off_the_crown(w: &mut World) -> CraftAt {
    for (i, isl) in w.terrain.islands.iter().enumerate() {
        if w.terrain.hubs.contains(&i) {
            continue;
        }
        for k in 0..40 {
            let p = isl.center + v2((k % 7) as f32 * 0.3 - 0.9, (k / 7) as f32 * 0.3 - 0.9);
            if w.terrain.island_at(p) == Some(i) && w.terrain.height_at(p) > 0.15 && !w.crown_land(i, p) {
                w.pstate = saltgrave::world::PlayerState::Ashore(i);
                w.captain.pack.slots.clear();
                let pid = w.player;
                w.ship_mut(pid).unwrap().hold = saltgrave::items::Inv::new();
                return CraftAt::at(i, p, None);
            }
        }
    }
    panic!("no dry ground out of Crown waters");
}

fn hold(w: &mut World) -> &mut saltgrave::items::Inv {
    let pid = w.player;
    &mut w.ship_mut(pid).unwrap().hold
}

#[test]
fn ashore_your_anchored_hold_pays_for_a_forge_and_tannery() {
    // the bug: stations only read the pack, and away from a hub nothing gets iron or rope from
    // the hold into it, so neither structure could go up in play. Nothing here is put in the
    // pack but what you pick up by hand (stones and twine).
    let mut w = World::new(7);
    at_level(&mut w, 5);
    skill_to(&mut w, Skill::Smithing, 5);
    let here = ashore_off_the_crown(&mut w);
    let isl = here.island.unwrap();
    hold(&mut w).add(Item::Pine, 7);
    hold(&mut w).add(Item::Rope, 2);
    hold(&mut w).add(Item::Iron, 1);
    give(&mut w, Thing::Stone, 6 + 2 + 12);
    give(&mut w, Thing::Grass, 4);
    // the Smith by hand: its pine comes up from the hold
    w.make_craft(recipe("Smith"), &here).expect("a smith from the hold's timber");
    assert_eq!(hold(&mut w).get(Item::Pine), 5);
    // the Tannery (rope) and the Forge (iron) at it, a step away each side
    let left = CraftAt::at(isl, here.pos.unwrap() + v2(STATION_REACH * 0.75, 0.0), None);
    let right = CraftAt::at(isl, here.pos.unwrap() + v2(-STATION_REACH * 0.75, 0.0), None);
    w.make_craft(recipe("Tannery"), &left).expect("a tannery from the hold's rope");
    w.make_craft(recipe("Forge"), &right).expect("a forge from the hold's iron");
    assert!(w.own_stations_at(&left).contains(&Station::Tannery));
    assert!(w.own_stations_at(&right).contains(&Station::Forge));
    let h = hold(&mut w).clone();
    assert_eq!((h.get(Item::Pine), h.get(Item::Rope), h.get(Item::Iron)), (0, 0, 0), "it all came out of the hold");
    assert!(w.captain.pack.slots.is_empty());
}

#[test]
fn the_hold_counts_only_while_you_are_ashore_off_her() {
    let mut w = World::new(7);
    at_level(&mut w, 5);
    skill_to(&mut w, Skill::Smithing, 5);
    let here = ashore_off_the_crown(&mut w);
    hold(&mut w).add(Item::Pine, 2);
    give(&mut w, Thing::Stone, 6);
    give(&mut w, Thing::Grass, 4);
    assert_eq!(w.gear_have(Thing::Goods(Item::Pine), &here), 2);
    // back aboard (or ashore on some other island), she's nowhere near
    w.pstate = saltgrave::world::PlayerState::Sailing;
    assert_eq!(w.gear_have(Thing::Goods(Item::Pine), &here), 0);
    let why = w.make_craft(recipe("Smith"), &here).unwrap_err();
    assert!(why.contains("hold counts"), "{}", why);
    w.pstate = saltgrave::world::PlayerState::Ashore(here.island.unwrap() + 1);
    assert_eq!(w.gear_have(Thing::Goods(Item::Pine), &here), 0);
}

#[test]
fn a_forge_of_your_own_works_the_hold_and_puts_what_it_makes_there() {
    let mut w = World::new(7);
    for s in [Skill::Smithing, Skill::Founding] {
        skill_to(&mut w, s, 12);
    }
    at_level(&mut w, 8);
    let here = ashore_off_the_crown(&mut w);
    let isl = here.island.unwrap();
    w.workshops.sites.push(saltgrave::crafting::Site { station: Station::Forge, island: isl, pos: here.pos.unwrap(), crown: false });
    hold(&mut w).add(Item::Pine, 9);
    hold(&mut w).add(Item::IronOre, 16);
    // charcoal, then iron from the ore, then steel and a cannon: none of it touches the pack
    for _ in 0..4 {
        w.make_craft(recipe("Burn charcoal"), &here).expect("charcoal");
    }
    for _ in 0..8 {
        w.make_craft(recipe("Smelt iron"), &here).expect("iron");
    }
    assert_eq!(hold(&mut w).get(Item::Iron), 8);
    let msg = w.make_craft(recipe("Make steel"), &here).expect("steel");
    assert!(msg.contains("hold"), "{}", msg);
    w.make_craft(recipe("Found a cannon"), &here).expect("a cannon for a bigger hull");
    let h = hold(&mut w).clone();
    assert_eq!((h.get(Item::Steel), h.get(Item::Cannon), h.get(Item::Iron)), (1, 1, 0));
    assert!(w.captain.pack.slots.is_empty(), "nothing went through the pack");
    // a full hold: what's made comes ashore to you instead
    let pid = w.player;
    let room = w.ship(pid).unwrap().hold_free();
    hold(&mut w).add(Item::Fish, room);
    give(&mut w, Thing::Wheelbarrow, 1);
    give(&mut w, Thing::Goods(Item::Pine), 2);
    w.make_craft(recipe("Burn charcoal"), &here).expect("charcoal into the pack");
    assert_eq!(w.captain.pack.count(Thing::Goods(Item::Charcoal)), 3);
}

#[test]
fn ashore_at_your_cove_the_warehouse_counts_and_takes_what_you_make() {
    let mut w = World::new(7);
    skill_to(&mut w, Skill::Founding, 5);
    let here = ashore_off_the_crown(&mut w);
    let isl = here.island.unwrap();
    w.workshops.sites.push(saltgrave::crafting::Site { station: Station::Forge, island: isl, pos: here.pos.unwrap(), crown: false });
    w.coves.push(saltgrave::world::Cove { island: isl, warehouse: saltgrave::items::Inv::with(&[(Item::Pine, 1)]) });
    hold(&mut w).add(Item::Pine, 1);
    w.make_craft(recipe("Burn charcoal"), &here).expect("charcoal from the warehouse and the hold");
    let c = w.coves.iter().find(|c| c.island == isl).unwrap();
    assert_eq!((c.warehouse.get(Item::Pine), c.warehouse.get(Item::Charcoal)), (0, 3));
    assert_eq!(hold(&mut w).get(Item::Pine), 0);
}

#[test]
fn nothing_claimable_lies_in_crown_waters() {
    // the Crown is a place to start, not a base: no cove of yours, and no station of yours, in
    // its waters
    for seed in [1, 7, 42] {
        let w = World::new(seed);
        for (i, isl) in w.terrain.islands.iter().enumerate() {
            let (x, y) = (isl.center.x as i32, isl.center.y as i32);
            if w.terrain.in_crown(x, y) {
                assert!(!isl.kind.claimable(), "seed {}: {} is claimable in Crown waters", seed, isl.name);
                assert!(w.crown_land(i, isl.center));
            }
        }
    }
}

// ------------------------------------------------------------------- the craft menu

use saltgrave::crafting::{CraftStatus, Source};

#[test]
fn the_menu_puts_what_you_can_make_first_then_what_you_are_short_of_then_what_is_shut() {
    let (mut w, hub) = docked(7);
    at_level(&mut w, 8);
    skill_to(&mut w, Skill::Founding, 3);
    let forge = w.crown_station(hub, Station::Forge).expect("a Crown forge");
    give(&mut w, Thing::Branch, 2);
    give(&mut w, Thing::Grass, 1);
    w.captain.storage[hub].add(Item::Iron, 2);
    w.captain.storage[hub].add(Item::IronOre, 2);
    let rows = w.craft_rows(&forge, Some(Station::Forge), "", false);
    assert!(rows.iter().all(|(k, _)| CRAFTS[*k].at == Station::Forge), "the Forge tab is the Forge's rows");
    assert_eq!(rows.len(), CRAFTS.iter().filter(|c| c.at == Station::Forge).count(), "all of them, shut or not");
    let ranks: Vec<u8> = rows.iter().map(|(_, s)| s.rank()).collect();
    assert!(ranks.windows(2).all(|p| p[0] <= p[1]), "sorted ready, short, ..., shut: {:?}", ranks);
    let status = |name: &str| rows.iter().find(|(k, _)| *k == recipe(name)).unwrap().1.clone();
    assert_eq!(status("Cast round shot"), CraftStatus::Ready, "iron in storage casts shot");
    assert_eq!(status("Smelt iron"), CraftStatus::Missing, "ore but no charcoal");
    assert!(matches!(status("Make steel"), CraftStatus::Capped(_)), "steel isn't made at the Crown");
    // everything in reach: the Forge and your hands, nothing else
    let all = w.craft_rows(&forge, None, "", false);
    assert!(all.iter().all(|(k, _)| matches!(CRAFTS[*k].at, Station::Hand | Station::Forge)));
    assert!(all.iter().any(|(k, s)| *k == recipe("Wooden axe") && *s == CraftStatus::Ready));
    // another station's tab still lists its rows, as somewhere else to go
    let smith = w.craft_rows(&forge, Some(Station::Tannery), "", false);
    assert!(!smith.is_empty() && smith.iter().all(|(_, s)| *s == CraftStatus::Away));
    // ready only
    let ready = w.craft_rows(&forge, None, "", true);
    assert!(!ready.is_empty() && ready.iter().all(|(_, s)| *s == CraftStatus::Ready));
    // a level short is locked, not short
    at_level(&mut w, 1);
    skill_to(&mut w, Skill::Founding, 1);
    let rows = w.craft_rows(&forge, Some(Station::Forge), "", false);
    let cannon = rows.iter().find(|(k, _)| *k == recipe("Make chain shot")).unwrap();
    assert!(matches!(cannon.1, CraftStatus::Locked(_)), "{:?}", cannon.1);
}

#[test]
fn the_menu_searches_names_makings_and_stations() {
    let (w, hub) = docked(7);
    let forge = w.crown_station(hub, Station::Forge).unwrap();
    let axes = w.craft_rows(&forge, None, "AXE ", false);
    assert!(!axes.is_empty());
    assert!(axes.iter().all(|(k, _)| saltgrave::crafting::craft_matches(*k, "axe")));
    assert!(axes.iter().any(|(k, _)| *k == recipe("Stone axe")));
    // by a making: everything that takes iron ore
    let ore = w.craft_rows(&forge, Some(Station::Forge), "iron ore", false);
    assert!(ore.iter().any(|(k, _)| *k == recipe("Smelt iron")));
    assert!(!ore.iter().any(|(k, _)| *k == recipe("Burn charcoal")));
    assert!(w.craft_rows(&forge, None, "zzzz", false).is_empty());
}

#[test]
fn the_menu_shows_where_each_making_comes_from() {
    // at a Crown hub: the pack, then hub storage
    let (mut w, hub) = docked(7);
    let forge = w.crown_station(hub, Station::Forge).unwrap();
    give(&mut w, Thing::Goods(Item::Iron), 1);
    w.captain.storage[hub].add(Item::Iron, 3);
    let stored = w.captain.storage[hub].get(Item::Iron);
    let from = w.craft_sources(Thing::Goods(Item::Iron), &forge);
    assert_eq!(&from[..2], &[(Source::Pack, 1), (Source::Storage, stored)]);
    let total: u32 = from.iter().map(|(_, n)| n).sum();
    assert_eq!(w.gear_have(Thing::Goods(Item::Iron), &forge), total, "the breakdown adds up");
    assert_eq!(w.craft_output_to(recipe("Cast round shot"), &forge), "hub storage");
    assert!(w.craft_sources(Thing::Goods(Item::Steel), &forge).is_empty(), "with none anywhere, nothing's listed");
    // ashore off the Crown with her anchored off the beach: the pack, then the hold
    let mut w = World::new(7);
    let at = ashore_off_the_crown(&mut w);
    give(&mut w, Thing::Goods(Item::Rope), 1);
    hold(&mut w).add(Item::Rope, 4);
    assert_eq!(w.craft_sources(Thing::Goods(Item::Rope), &at), vec![(Source::Pack, 1), (Source::Hold, 4)]);
    assert_eq!(w.gear_have(Thing::Goods(Item::Rope), &at), 5);
}

mod menu_keys {
    use super::*;
    use saltgrave::Game;
    use sg_engine::{App, Canvas, Input, Key};

    fn frame(g: &mut Game, inp: &mut Input, keys: &[Key], typed: &str) {
        let mut cv = Canvas::new(640, 360);
        for &k in keys {
            inp.set(k, true);
        }
        for c in typed.chars() {
            inp.type_char(c);
        }
        g.frame(inp, 0.05, &mut cv);
        inp.end_frame();
        for &k in keys {
            inp.set(k, false);
        }
        g.frame(inp, 0.05, &mut cv);
        inp.end_frame();
    }

    #[test]
    fn tabs_search_and_make_from_the_keyboard() {
        let mut g = Game::new(7);
        let mut s = g.settings.clone();
        s.quality = saltgrave::settings::Quality::Low;
        g.set_settings(s);
        g.start_playing();
        let mut inp = Input::default();
        frame(&mut g, &mut inp, &[], "");
        assert!(g.walker.is_some(), "ashore at the hub");
        for t in [Thing::Branch, Thing::Branch, Thing::Grass] {
            g.world.captain.pack.put_back(t);
        }
        frame(&mut g, &mut inp, &[Key::K], "");
        assert!(g.craft_open);
        assert_eq!(g.craft.tab, 0, "away from a station it opens on everything in reach");
        frame(&mut g, &mut inp, &[Key::D], "");
        assert_eq!(g.craft.tab, 1, "D steps to the next tab");
        frame(&mut g, &mut inp, &[Key::K4], "");
        assert_eq!(g.craft.tab, 3, "the number keys pick a tab: 4 is the fourth");
        frame(&mut g, &mut inp, &[Key::K2], "");
        assert_eq!(g.craft.tab, 1);
        // Tab steps tabs too, and doesn't open the captain's page under the menu
        frame(&mut g, &mut inp, &[Key::Tab], "");
        assert_eq!(g.craft.tab, 2);
        frame(&mut g, &mut inp, &[Key::K1], "");
        // F, and type: letters go to the search, not to walking or the map
        frame(&mut g, &mut inp, &[Key::F], "");
        assert!(g.craft.searching);
        frame(&mut g, &mut inp, &[Key::M], "wooden a");
        assert_eq!(g.craft.query, "wooden a");
        assert!(g.craft_open, "typing doesn't close it");
        frame(&mut g, &mut inp, &[Key::Backspace], "");
        frame(&mut g, &mut inp, &[], "ax");
        assert_eq!(g.craft.query, "wooden ax");
        frame(&mut g, &mut inp, &[Key::Enter], "");
        assert!(!g.craft.searching && g.craft_open, "Enter leaves the search box, the menu stays");
        // Enter again makes the one row left
        frame(&mut g, &mut inp, &[Key::Enter], "");
        assert!(!g.craft_open);
        assert_eq!(g.crafting.map(|c| c.0), Some(recipe("Wooden axe")));
        // Esc clears a search before it closes the menu
        g.crafting = None;
        frame(&mut g, &mut inp, &[Key::K], "");
        assert!(g.craft.query.is_empty(), "a fresh search each time it opens");
        frame(&mut g, &mut inp, &[Key::F], "");
        frame(&mut g, &mut inp, &[], "zz");
        frame(&mut g, &mut inp, &[Key::Enter], "");
        frame(&mut g, &mut inp, &[Key::Escape], "");
        assert!(g.craft_open && g.craft.query.is_empty());
        frame(&mut g, &mut inp, &[Key::Escape], "");
        assert!(!g.craft_open);
    }

    #[test]
    fn click_a_tab_and_double_click_a_row_to_make_it() {
        let mut g = Game::new(7);
        g.start_playing();
        let mut inp = Input::default();
        frame(&mut g, &mut inp, &[], "");
        for t in [Thing::Branch, Thing::Branch, Thing::Grass] {
            g.world.captain.pack.put_back(t);
        }
        frame(&mut g, &mut inp, &[Key::K], "");
        let mut cv = Canvas::new(640, 360);
        let mut click = |g: &mut Game, inp: &mut Input, x: f32, y: f32| {
            inp.set_pointer(Some((x / 640.0, y / 360.0)));
            inp.set_button(sg_engine::MouseButton::Left, true);
            g.frame(inp, 0.02, &mut cv);
            inp.end_frame();
            inp.set_button(sg_engine::MouseButton::Left, false);
            g.frame(inp, 0.02, &mut cv);
            inp.end_frame();
        };
        // the second tab, "By hand", along the top of the crafting column on the right
        click(&mut g, &mut inp, 450.0, 45.0);
        assert_eq!(g.craft.tab, 1);
        // its first row (under the READY heading) is the wooden axe; click it twice
        click(&mut g, &mut inp, 440.0, 100.0);
        assert!(g.craft_open);
        assert_eq!(g.craft.sel, 0);
        click(&mut g, &mut inp, 440.0, 100.0);
        assert!(!g.craft_open, "a double-click makes it");
        assert_eq!(g.crafting.map(|c| c.0), Some(recipe("Wooden axe")));
    }
}
