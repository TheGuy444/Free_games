//! Making things: one recipe table for everything the captain makes on foot, and the crafting
//! stations some of it needs.
//!
//! - **By hand** ([`Station::Hand`]): basic tools, cloth armor, grass and cloth bags, bows and
//!   arrows, knapped shot. Made anywhere ashore from what you carry.
//! - **Smith** (Smithing): metal tools and blades, plate armor, and the stone and wood
//!   structures (the Tannery and the Forge themselves).
//! - **Tannery** (Tanning): leather from hides and sealskin, hide, fur and scale armor, the
//!   hide pack and the kraken bag, bolas.
//! - **Forge** (Founding): ore into iron (and lode ore into deep-vein iron), charcoal, steel
//!   (the alloy), and casting shot and cannon.
//!
//! Every Crown hub has a Smith, a Tannery and a Forge beside the store. You can put up your
//! own anywhere ashore out of Crown waters: the Smith by hand, the Tannery and Forge at a
//! Smith. Stand at one and its recipes show in the craft menu (K) along with what you make by
//! hand.
//!
//! The Crown is capped at the first ship tier. Its stations make only the starter-tier rows
//! (`Craft::crown`): iron, shot, iron tools, leather and the early armor. The Deep metals
//! (copper, tin, bronze, steel, deep-vein iron), cannon for the bigger hulls and the late armor
//! are made only at a station of your own, so the big ships are harvested for and built out in
//! the world, not in the safe zone.
//!
//! Each recipe unlocks at a captain's level and a level in its station's skill. To add one,
//! add a row to [`CRAFTS`]; a new station is a [`Station`] variant and a row in [`STATIONS`].
//! See docs/CRAFTING.md.

use crate::forage::{Plot, Thing};
use crate::gear::Bag;
use crate::items::Item;
use crate::skills::Skill;
use crate::terrain::{PropKind, Terrain};
use crate::world::{PlayerState, World};
use sg_engine::math::{v2, Vec2};

/// Where something is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Station {
    /// In your own hands, anywhere ashore.
    Hand,
    Smith,
    Tannery,
    Forge,
}

/// Everything the game knows about one station. One row per station in [`STATIONS`].
pub struct StationDef {
    pub station: Station,
    pub name: &'static str,
    /// The skill its recipes train and unlock with (none for hand crafting).
    pub skill: Option<Skill>,
    pub what: &'static str,
}

pub const STATIONS: [StationDef; 4] = [
    StationDef { station: Station::Hand, name: "By hand", skill: None, what: "made anywhere from what you carry" },
    StationDef {
        station: Station::Smith,
        name: "Smith",
        skill: Some(Skill::Smithing),
        what: "an anvil and a bench: metal tools, blades, plate armor, and stone and wood structures",
    },
    StationDef {
        station: Station::Tannery,
        name: "Tannery",
        skill: Some(Skill::Tanning),
        what: "a frame for stretching skins and a tanning pit: hide and fur armor, packs, bolas",
    },
    StationDef {
        station: Station::Forge,
        name: "Forge",
        skill: Some(Skill::Founding),
        what: "a stone furnace and bellows: smelts ore, makes steel, casts shot and cannon",
    },
];

/// How close you must stand to a station to work at it.
pub const STATION_REACH: f32 = 0.6;
/// How far apart stations must stand.
const STATION_GAP: f32 = 0.35;

impl Station {
    pub fn def(self) -> &'static StationDef {
        &STATIONS[self as usize]
    }
    pub fn name(self) -> &'static str {
        self.def().name
    }
    pub fn skill(self) -> Option<Skill> {
        self.def().skill
    }
}

/// What you wear: one suit at a time. Better armor guards more and weighs more.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Armor {
    Cloth,
    Hide,
    Fur,
    /// Crocodile and lizard scales over leather (`wildlife`).
    Scale,
    /// Bronze scales riveted to leather: the first metal suit (`Item::Bronze`).
    Bronze,
    /// Iron rings, riveted shut, over a leather coat.
    Mail,
    Plate,
    /// Plate beaten from deep-vein iron: the best guard there is.
    DeepPlate,
}

pub struct ArmorDef {
    pub armor: Armor,
    pub name: &'static str,
    /// How much it guards: more boarding strength and less hurt in a fight on deck.
    pub guard: u32,
    /// What it weighs against what you can carry.
    pub weight: u32,
}

/// The armor ladder, in [`Armor`] order: cloth and skins, then the metals as you mine them
/// (bronze from copper and tin, iron mail, steel plate, deep-vein plate).
pub const ARMORS: [ArmorDef; 8] = [
    ArmorDef { armor: Armor::Cloth, name: "Cloth armor", guard: 1, weight: 0 },
    ArmorDef { armor: Armor::Hide, name: "Hide armor", guard: 2, weight: 1 },
    ArmorDef { armor: Armor::Fur, name: "Fur armor", guard: 3, weight: 2 },
    ArmorDef { armor: Armor::Scale, name: "Scale armor", guard: 4, weight: 3 },
    ArmorDef { armor: Armor::Bronze, name: "Bronze armor", guard: 5, weight: 4 },
    ArmorDef { armor: Armor::Mail, name: "Mail armor", guard: 6, weight: 4 },
    ArmorDef { armor: Armor::Plate, name: "Plate armor", guard: 7, weight: 5 },
    ArmorDef { armor: Armor::DeepPlate, name: "Deep-iron plate", guard: 8, weight: 6 },
];

impl Armor {
    pub fn def(self) -> &'static ArmorDef {
        &ARMORS[self as usize]
    }
    pub fn name(self) -> &'static str {
        self.def().name
    }
    pub fn guard(self) -> u32 {
        self.def().guard
    }
}

/// What a recipe or a store ware gives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Make {
    /// This many of a thing, into the pack (ship's goods at a hub go to hub storage).
    Thing(Thing, u8),
    /// A bag, worn in place of the one it's made from.
    Bag(Bag),
    /// Arrows into the quiver.
    Arrows(u32),
    /// A suit of armor, worn in place of what you had on.
    Armor(Armor),
    /// A station, put up where you stand.
    Station(Station),
    /// A farm plot, laid out where you stand.
    Plot,
    /// The Cyclops-eye headdress, put straight on your head.
    Headdress,
    /// Your spyglass made over into this tier of `spyglass::GLASSES` (1 to 3).
    Glass(u8),
}

/// One recipe. Everything made on foot is a row in [`CRAFTS`].
pub struct Craft {
    pub name: &'static str,
    /// Where it's made.
    pub at: Station,
    pub make: Make,
    pub cost: &'static [(Thing, u8)],
    /// The captain's level it takes.
    pub level: u32,
    /// The level it takes in the station's skill (`Station::skill`; ignored by hand).
    pub skill: u32,
    /// Ticks it takes.
    pub ticks: u8,
    /// Experience: captain's for hand work, the station's skill (which feeds the captain's
    /// too) at a station.
    pub exp: u32,
    /// Starter tier: the Crown's own stations make it too. The Crown is capped at the first
    /// ship tier, so anything past it (the Deep metals, guns for bigger hulls, late armor) is made
    /// only at a station you put up yourself, out of Crown waters.
    pub crown: bool,
    pub what: &'static str,
}

const fn g(i: Item) -> Thing {
    Thing::Goods(i)
}

/// Every recipe, grouped by station (the craft menu shows them in this order).
pub const CRAFTS: [Craft; 50] = [
    // ---------------------------------------------------------------- by hand
    Craft {
        name: "Wooden axe",
        at: Station::Hand,
        make: Make::Thing(Thing::WoodAxe, 1),
        cost: &[(Thing::Branch, 2), (Thing::Grass, 1)],
        level: 1,
        skill: 0,
        ticks: 2,
        exp: 2,
        crown: true,
        what: "split a branch to a wedge and lash it to another. Fells trees slowly and soon splits.",
    },
    Craft {
        name: "Wooden pick",
        at: Station::Hand,
        make: Make::Thing(Thing::WoodPick, 1),
        cost: &[(Thing::Branch, 2), (Thing::Grass, 2)],
        level: 1,
        skill: 0,
        ticks: 2,
        exp: 2,
        crown: true,
        what: "a fire-hardened branch point on a haft. Chips plain rock for stone, never ore.",
    },
    Craft {
        name: "Stone axe",
        at: Station::Hand,
        make: Make::Thing(Thing::StoneAxe, 1),
        cost: &[(Thing::Branch, 2), (Thing::Stone, 1), (Thing::Grass, 2)],
        level: 1,
        skill: 0,
        ticks: 3,
        exp: 3,
        crown: true,
        what: "knap a stone to an edge, lash it between two branches with grass twine. Fells trees, hunts.",
    },
    Craft {
        name: "Stone pick",
        at: Station::Hand,
        make: Make::Thing(Thing::StonePick, 1),
        cost: &[(Thing::Branch, 2), (Thing::Stone, 2), (Thing::Grass, 3)],
        level: 1,
        skill: 0,
        ticks: 4,
        exp: 4,
        crown: true,
        what: "a pointed stone lashed across a branch. Breaks rock and iron veins, nothing harder.",
    },
    Craft {
        name: "Farm plot",
        at: Station::Hand,
        make: Make::Plot,
        cost: &[(Thing::Branch, 4), (Thing::Stone, 2), (Thing::Grass, 3)],
        level: 1,
        skill: 0,
        ticks: 5,
        exp: 3,
        crown: true,
        what: "edge a bed with branches and stones and turn the soil, right where you stand. Grows food.",
    },
    Craft {
        name: "Wheelbarrow",
        at: Station::Hand,
        make: Make::Thing(Thing::Wheelbarrow, 1),
        cost: &[(Thing::Branch, 6), (Thing::Stone, 2), (Thing::Grass, 3)],
        level: 1,
        skill: 0,
        ticks: 6,
        exp: 3,
        crown: true,
        what: "a branch frame on a stone wheel. Logs and iron are too heavy to shoulder: barrow them.",
    },
    // Shot isn't free: knap your own (see docs/CREW.md). Iron shot is cast at the Forge.
    Craft {
        name: "Round shot",
        at: Station::Hand,
        make: Make::Thing(g(Item::RoundShot), crate::crew::KNAP_SHOT as u8),
        cost: &[(Thing::Stone, 3)],
        level: 1,
        skill: 0,
        ticks: 4,
        exp: 3,
        crown: true,
        what: "knap three stones round against a harder one: 2 balls of stone shot, stowed in the hold.",
    },
    Craft {
        name: "Grapeshot",
        at: Station::Hand,
        make: Make::Thing(g(Item::Grape), 3),
        cost: &[(Thing::Stone, 2), (Thing::Grass, 2)],
        level: 1,
        skill: 0,
        ticks: 3,
        exp: 3,
        crown: true,
        what: "bag two stones' worth of chips in a twine net: 3 rounds of grape, stowed in the hold.",
    },
    Craft {
        name: "Grass satchel",
        at: Station::Hand,
        make: Make::Bag(Bag::GrassSatchel),
        cost: &[(Thing::Grass, 8), (Thing::Branch, 1)],
        level: 1,
        skill: 0,
        ticks: 4,
        exp: 10,
        crown: true,
        what: "plait twine into a satchel on a branch toggle: +4 slots, +6 weight.",
    },
    Craft {
        name: "Sailcloth rucksack",
        at: Station::Hand,
        make: Make::Bag(Bag::SailclothRucksack),
        cost: &[(g(Item::Canvas), 3), (g(Item::Rope), 2), (Thing::Hide, 2)],
        level: 10,
        skill: 0,
        ticks: 8,
        exp: 60,
        crown: true,
        what: "sailcloth and rope round your hide pack: +12 slots, +20 weight.",
    },
    Craft {
        name: "Cloth armor",
        at: Station::Hand,
        make: Make::Armor(Armor::Cloth),
        cost: &[(g(Item::Canvas), 2), (Thing::Grass, 3)],
        level: 2,
        skill: 0,
        ticks: 5,
        exp: 14,
        crown: true,
        what: "quilt two layers of sailcloth and stitch them with twine. Light: a little guard.",
    },
    Craft {
        name: "Bow",
        at: Station::Hand,
        make: Make::Thing(Thing::Bow, 1),
        cost: &[(Thing::Branch, 2), (Thing::Grass, 3)],
        level: 2,
        skill: 0,
        ticks: 4,
        exp: 12,
        crown: true,
        what: "bend a springy branch and string it with twine. Hunts from a distance with arrows.",
    },
    Craft {
        name: "Spear",
        at: Station::Hand,
        make: Make::Thing(Thing::Spear, 1),
        cost: &[(Thing::Branch, 2), (Thing::Stone, 1), (Thing::Grass, 2)],
        level: 2,
        skill: 0,
        ticks: 4,
        exp: 12,
        crown: true,
        what: "harden a long branch in the fire and lash a knapped stone head on. Reaches further than a blade, and works under water.",
    },
    Craft {
        name: "Arrows x10",
        at: Station::Hand,
        make: Make::Arrows(10),
        cost: &[(Thing::Branch, 2), (Thing::Stone, 1), (Thing::Grass, 1)],
        level: 2,
        skill: 0,
        ticks: 3,
        exp: 6,
        crown: true,
        what: "split shafts, knap a stone into heads, bind them: 10 arrows in your quiver.",
    },
    Craft {
        name: "Salt meat",
        at: Station::Hand,
        make: Make::Thing(Thing::SaltedMeat, 3),
        cost: &[(Thing::Meat, 3), (g(Item::Salt), 1)],
        level: 1,
        skill: 0,
        ticks: 3,
        exp: 6,
        crown: true,
        what: "rub three meat down with Crown salt: salted meat keeps ten times as long.",
    },
    Craft {
        name: "Smith",
        at: Station::Hand,
        make: Make::Station(Station::Smith),
        cost: &[(g(Item::Pine), 2), (Thing::Stone, 6), (Thing::Grass, 4)],
        level: 2,
        skill: 0,
        ticks: 8,
        exp: 20,
        crown: true,
        what: "a stone anvil block and a timber bench, right where you stand. Metal tools, armor, structures.",
    },
    // ---------------------------------------------------------------- smith
    Craft {
        name: "Iron axe",
        at: Station::Smith,
        make: Make::Thing(Thing::IronAxe, 1),
        cost: &[(g(Item::Iron), 2), (Thing::Branch, 1)],
        level: 3,
        skill: 1,
        ticks: 5,
        exp: 20,
        crown: true,
        what: "an iron head on a branch haft: fells trees faster, hunts better than stone.",
    },
    Craft {
        name: "Iron pick",
        at: Station::Smith,
        make: Make::Thing(Thing::IronPick, 1),
        cost: &[(g(Item::Iron), 2), (Thing::Branch, 1)],
        level: 3,
        skill: 2,
        ticks: 5,
        exp: 20,
        crown: true,
        what: "an iron point on a branch haft: breaks copper, tin, sulfur and saltpeter, and finds more ore.",
    },
    Craft {
        name: "Sword",
        at: Station::Smith,
        make: Make::Thing(Thing::Sword, 1),
        cost: &[(g(Item::Iron), 3), (Thing::Hide, 1)],
        level: 5,
        skill: 4,
        ticks: 6,
        exp: 30,
        crown: true,
        what: "beat out a cutlass and wrap the grip in hide: the surest blade to hunt with.",
    },
    // the spyglass: every captain has the brass one free; these make it over, one after another
    Craft {
        name: "Long glass",
        at: Station::Smith,
        make: Make::Glass(1),
        cost: &[(g(Item::Copper), 3), (Thing::Leather, 1)],
        level: 3,
        skill: 3,
        ticks: 5,
        exp: 25,
        crown: true,
        what: "draw your spyglass out with a longer copper tube: you see further through it [I].",
    },
    Craft {
        name: "Bronze-bound glass",
        at: Station::Smith,
        make: Make::Glass(2),
        cost: &[(g(Item::Bronze), 3), (Thing::Leather, 1), (g(Item::Pearl), 1)],
        level: 6,
        skill: 5,
        ticks: 8,
        exp: 50,
        crown: true,
        what: "rebind your long glass in bronze with a lens ground on pearl grit: further still.",
    },
    Craft {
        name: "Admiral's glass",
        at: Station::Smith,
        make: Make::Glass(3),
        cost: &[(g(Item::Steel), 2), (g(Item::Bronze), 2), (g(Item::Pearl), 2)],
        level: 10,
        skill: 8,
        ticks: 12,
        exp: 100,
        crown: true,
        what: "a steel-jointed draw-tube with a flawless lens: the furthest-seeing glass on the sea.",
    },
    Craft {
        name: "Steel pick",
        at: Station::Smith,
        make: Make::Thing(Thing::SteelPick, 1),
        cost: &[(g(Item::Steel), 2), (Thing::Branch, 1), (Thing::Leather, 1)],
        level: 6,
        skill: 9,
        ticks: 6,
        exp: 50,
        crown: false,
        what: "a steel point on a leather-gripped haft: the only pick that opens a deep-vein lode.",
    },
    Craft {
        name: "Bronze armor",
        at: Station::Smith,
        make: Make::Armor(Armor::Bronze),
        cost: &[(g(Item::Bronze), 4), (Thing::Leather, 2)],
        level: 7,
        skill: 6,
        ticks: 10,
        exp: 70,
        crown: false,
        what: "bronze scales riveted to a leather coat: the first metal suit, and no crocodile needed.",
    },
    Craft {
        name: "Mail armor",
        at: Station::Smith,
        make: Make::Armor(Armor::Mail),
        cost: &[(g(Item::Iron), 5), (Thing::Leather, 2)],
        level: 8,
        skill: 9,
        ticks: 12,
        exp: 90,
        crown: false,
        what: "draw iron into wire, ring it and rivet every ring shut over a leather coat.",
    },
    Craft {
        name: "Plate armor",
        at: Station::Smith,
        make: Make::Armor(Armor::Plate),
        cost: &[(g(Item::Steel), 4), (Thing::Hide, 2)],
        level: 10,
        skill: 12,
        ticks: 12,
        exp: 120,
        crown: false,
        what: "steel plates beaten to shape and strapped with hide. A great guard, and heavy.",
    },
    Craft {
        name: "Deep-iron plate",
        at: Station::Smith,
        make: Make::Armor(Armor::DeepPlate),
        cost: &[(g(Item::DeepIron), 4), (g(Item::Steel), 2), (Thing::Leather, 2)],
        level: 14,
        skill: 16,
        ticks: 14,
        exp: 200,
        crown: false,
        what: "plate beaten from deep-vein iron over steel, leather-strapped. The best guard there is.",
    },
    Craft {
        name: "Tannery",
        at: Station::Smith,
        make: Make::Station(Station::Tannery),
        cost: &[(g(Item::Pine), 3), (g(Item::Rope), 2), (Thing::Stone, 2)],
        level: 2,
        skill: 1,
        ticks: 8,
        exp: 30,
        crown: true,
        what: "a timber stretching frame and a stone-lined pit, put up where you stand. Hides, furs, bolas.",
    },
    Craft {
        name: "Forge",
        at: Station::Smith,
        make: Make::Station(Station::Forge),
        cost: &[(Thing::Stone, 12), (g(Item::Pine), 2), (g(Item::Iron), 1)],
        level: 3,
        skill: 2,
        ticks: 10,
        exp: 40,
        crown: true,
        what: "a stone furnace with iron-bound bellows, built where you stand. Smelts ore, casts shot.",
    },
    // ---------------------------------------------------------------- tannery
    Craft {
        name: "Hide pack",
        at: Station::Tannery,
        make: Make::Bag(Bag::HidePack),
        cost: &[(Thing::Hide, 4), (Thing::Grass, 4)],
        level: 5,
        skill: 1,
        ticks: 6,
        exp: 30,
        crown: true,
        what: "sew tanned hides over your grass satchel: +8 slots, +12 weight.",
    },
    Craft {
        name: "Bolas",
        at: Station::Tannery,
        make: Make::Thing(Thing::Bolas, 2),
        cost: &[(Thing::Stone, 3), (Thing::Hide, 1)],
        level: 2,
        skill: 2,
        ticks: 4,
        exp: 14,
        crown: true,
        what: "stones on cured hide thongs, two of them. Thrown, they tangle an animal's legs so it can't run.",
    },
    Craft {
        name: "Hide armor",
        at: Station::Tannery,
        make: Make::Armor(Armor::Hide),
        cost: &[(Thing::Hide, 5), (Thing::Grass, 2)],
        level: 4,
        skill: 3,
        ticks: 8,
        exp: 40,
        crown: true,
        what: "tanned hides cut and laced into a jerkin. Turns a blade better than cloth.",
    },
    Craft {
        name: "Fur armor",
        at: Station::Tannery,
        make: Make::Armor(Armor::Fur),
        cost: &[(Thing::Fur, 4), (Thing::Hide, 2)],
        level: 6,
        skill: 6,
        ticks: 10,
        exp: 60,
        crown: false,
        what: "cured furs over a hide jerkin: thick enough to stop a cut. Goats and deer give the fur.",
    },
    Craft {
        name: "Tan leather",
        at: Station::Tannery,
        make: Make::Thing(Thing::Leather, 1),
        cost: &[(Thing::Hide, 2), (Thing::Branch, 1)],
        level: 2,
        skill: 1,
        ticks: 5,
        exp: 12,
        crown: true,
        what: "steep two hides in a pit of bark liquor till they cure: one hide of supple leather.",
    },
    Craft {
        name: "Tan sealskin",
        at: Station::Tannery,
        make: Make::Thing(Thing::Leather, 1),
        cost: &[(Thing::Sealskin, 1)],
        level: 2,
        skill: 2,
        ticks: 4,
        exp: 12,
        crown: true,
        what: "a seal's skin is oily enough to cure without bark: one sealskin, one leather.",
    },
    Craft {
        name: "Scale armor",
        at: Station::Tannery,
        make: Make::Armor(Armor::Scale),
        cost: &[(Thing::ScaledHide, 4), (Thing::Leather, 2)],
        level: 8,
        skill: 8,
        ticks: 12,
        exp: 80,
        crown: false,
        what: "crocodile and lizard scales laced over a leather coat: turns a blade better than fur. Heavier, too.",
    },
    Craft {
        name: "Cyclops-eye headdress",
        at: Station::Tannery,
        make: Make::Headdress,
        cost: &[(g(Item::CyclopsEye), 1), (Thing::Leather, 2), (Thing::Hide, 1), (Thing::Grass, 4)],
        level: 8,
        skill: 5,
        ticks: 10,
        exp: 120,
        crown: false,
        what: "a slain Cyclops's eye set in a leather band, with a fringe of plaited grass. Worn ashore, every beast nearby bolts from it. [V] puts it on and off.",
    },
    Craft {
        name: "Kraken bag",
        at: Station::Tannery,
        make: Make::Bag(Bag::KrakenBag),
        cost: &[(g(Item::KrakenHead), 1), (g(Item::Silk), 2), (g(Item::Rope), 4)],
        level: 20,
        skill: 5,
        ticks: 12,
        exp: 200,
        crown: false,
        what: "the kraken's hide, cured round your rucksack: +20 slots, +36 weight. Needs its head.",
    },
    // ---------------------------------------------------------------- forge
    Craft {
        name: "Burn charcoal",
        at: Station::Forge,
        make: Make::Thing(g(Item::Charcoal), 3),
        cost: &[(g(Item::Pine), 2)],
        level: 1,
        skill: 1,
        ticks: 4,
        exp: 8,
        crown: true,
        what: "bank two logs of pine under turf and let them smoulder: 3 charcoal to fire the furnace.",
    },
    Craft {
        name: "Smelt iron",
        at: Station::Forge,
        make: Make::Thing(g(Item::Iron), 1),
        cost: &[(g(Item::IronOre), 2), (g(Item::Charcoal), 1)],
        level: 1,
        skill: 1,
        ticks: 5,
        exp: 12,
        crown: true,
        what: "roast two ore over charcoal till the iron runs: one ingot.",
    },
    Craft {
        name: "Smelt deep iron",
        at: Station::Forge,
        make: Make::Thing(g(Item::DeepIron), 1),
        cost: &[(g(Item::DeepOre), 2), (g(Item::Charcoal), 2)],
        level: 8,
        skill: 10,
        ticks: 8,
        exp: 50,
        crown: false,
        what: "the lode ore wants a hotter fire: two ore over two charcoal for one bar of deep-vein iron.",
    },
    Craft {
        name: "Smelt copper",
        at: Station::Forge,
        make: Make::Thing(g(Item::Copper), 1),
        cost: &[(g(Item::CopperOre), 2), (g(Item::Charcoal), 1)],
        level: 3,
        skill: 3,
        ticks: 5,
        exp: 14,
        crown: false,
        what: "roast two green copper ore over charcoal: one ingot of copper.",
    },
    Craft {
        name: "Smelt tin",
        at: Station::Forge,
        make: Make::Thing(g(Item::Tin), 1),
        cost: &[(g(Item::TinOre), 2), (g(Item::Charcoal), 1)],
        level: 3,
        skill: 3,
        ticks: 5,
        exp: 14,
        crown: false,
        what: "melt the tin out of two ore at a low heat: one bar of tin.",
    },
    Craft {
        name: "Make bronze",
        at: Station::Forge,
        make: Make::Thing(g(Item::Bronze), 2),
        cost: &[(g(Item::Copper), 2), (g(Item::Tin), 1), (g(Item::Charcoal), 1)],
        level: 4,
        skill: 5,
        ticks: 6,
        exp: 24,
        crown: false,
        what: "melt two copper with one tin: two bars of bronze, for armor, sheathing and guns.",
    },
    Craft {
        name: "Make steel",
        at: Station::Forge,
        make: Make::Thing(g(Item::Steel), 1),
        cost: &[(g(Item::Iron), 2), (g(Item::Charcoal), 2)],
        level: 5,
        skill: 8,
        ticks: 8,
        exp: 40,
        crown: false,
        what: "fold iron through hot charcoal again and again: one bar of steel, the alloy plate is made of.",
    },
    Craft {
        name: "Cast round shot",
        at: Station::Forge,
        make: Make::Thing(g(Item::RoundShot), 6),
        cost: &[(g(Item::Iron), 1)],
        level: 1,
        skill: 1,
        ticks: 4,
        exp: 10,
        crown: true,
        what: "pour iron into ball moulds: 6 round shot.",
    },
    Craft {
        name: "Cast grapeshot",
        at: Station::Forge,
        make: Make::Thing(g(Item::Grape), 6),
        cost: &[(g(Item::Iron), 1)],
        level: 1,
        skill: 1,
        ticks: 4,
        exp: 10,
        crown: true,
        what: "cast iron pellets and bag them: 6 rounds of grape.",
    },
    Craft {
        name: "Make chain shot",
        at: Station::Forge,
        make: Make::Thing(g(Item::ChainShot), 4),
        cost: &[(g(Item::Iron), 1), (g(Item::Rope), 1)],
        level: 1,
        skill: 3,
        ticks: 5,
        exp: 10,
        crown: true,
        what: "cast half-balls and chain them in pairs: 4 chain shot, for cutting rigging.",
    },
    Craft {
        name: "Found a cannon",
        at: Station::Forge,
        make: Make::Thing(g(Item::Cannon), 1),
        cost: &[(g(Item::Iron), 6), (g(Item::Pine), 1)],
        level: 1,
        skill: 1,
        ticks: 10,
        exp: 10,
        crown: false,
        what: "pour a gun in a sand mould round a core and mount it on a timber carriage.",
    },
    Craft {
        name: "Found a bronze gun",
        at: Station::Forge,
        make: Make::Thing(g(Item::Cannon), 1),
        cost: &[(g(Item::Bronze), 4), (g(Item::Pine), 1)],
        level: 6,
        skill: 6,
        ticks: 10,
        exp: 30,
        crown: false,
        what: "bronze pours cleaner than iron: a gun from four bars instead of six.",
    },
];

/// Find a recipe by name.
pub fn craft_index(name: &str) -> Option<usize> {
    CRAFTS.iter().position(|c| c.name == name)
}

/// A station standing on the land: at a Crown hub, or one you put up.
#[derive(Clone, Debug)]
pub struct Site {
    pub station: Station,
    /// Terrain island it stands on.
    pub island: usize,
    pub pos: Vec2,
    /// The Crown's (at a hub) rather than one you built.
    pub crown: bool,
}

/// Every station standing in the world.
#[derive(Clone, Debug, Default)]
pub struct Workshops {
    pub sites: Vec<Site>,
}

impl Workshops {
    /// A Smith, a Tannery and a Forge beside the store at every Crown hub.
    pub fn new(t: &Terrain) -> Workshops {
        let mut sites = Vec::new();
        for (k, h) in t.harbors.iter().enumerate() {
            let Some(&isl) = t.hubs.get(k) else { continue };
            let d = h.facing.vec();
            let side = v2(-d.y, d.x);
            let houses: Vec<(Vec2, f32)> = t
                .props
                .iter()
                .filter(|p| p.island == Some(isl))
                .filter_map(|p| match p.kind {
                    PropKind::House { w, d, .. } | PropKind::Store { w, d, .. } => Some((p.pos, w.max(d) * 0.75 + 0.35)),
                    PropKind::Lighthouse => Some((p.pos, 0.9)),
                    _ => None,
                })
                .collect();
            let mut placed: Vec<Vec2> = Vec::new();
            'station: for st in [Station::Smith, Station::Tannery, Station::Forge] {
                for back in [1.6f32, 2.2, 2.8, 3.4, 4.0] {
                    for s in [1.4f32, -1.4, 2.2, -2.2, 0.6, -0.6, 3.0, -3.0] {
                        let p = h.store - d * back + side * s;
                        let ht = t.height_at(p);
                        let clear = ht > 0.05
                            && ht < 0.6
                            && p.dist(h.slip) > 2.4
                            && p.dist(h.wright) > 0.7
                            && p.dist(h.door) > 0.6
                            && houses.iter().all(|&(q, r)| q.dist(p) > r)
                            && placed.iter().all(|q| q.dist(p) > 1.1);
                        if clear {
                            placed.push(p);
                            sites.push(Site { station: st, island: isl, pos: p, crown: true });
                            continue 'station;
                        }
                    }
                }
            }
        }
        Workshops { sites }
    }
}

/// Where you are when you make something: which island and where on it (for the stations in
/// reach, and to put up a plot or station), and the Crown hub if you're ashore at one (its
/// storage and your moored hold count toward ship's goods, and ship's goods made go there).
#[derive(Clone, Copy, Debug, Default)]
pub struct CraftAt {
    pub hub: Option<usize>,
    pub island: Option<usize>,
    pub pos: Option<Vec2>,
}

impl CraftAt {
    /// Nowhere in particular: only what you can make by hand from your pack.
    pub fn anywhere() -> CraftAt {
        CraftAt::default()
    }
    /// At a Crown hub, but at no station (storage and the hold count).
    pub fn hub(h: usize) -> CraftAt {
        CraftAt { hub: Some(h), ..Default::default() }
    }
    /// Standing at `pos` on `island`.
    pub fn at(island: usize, pos: Vec2, hub: Option<usize>) -> CraftAt {
        CraftAt { hub, island: Some(island), pos: Some(pos) }
    }
}

/// Where ship's goods come from (after the pack) when you make something, and where the
/// ship's goods it makes go. At a Crown hub: its storage and your moored hold. Ashore on an
/// island you rowed to: your ship's hold, anchored off the beach (your hands ferry goods up and
/// down in the boat), and the warehouse if the island is your cove.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CraftStores {
    pub storage: Option<usize>,
    pub warehouse: Option<usize>,
    pub hold: Option<u32>,
}

impl CraftStores {
    pub fn any(&self) -> bool {
        self.storage.is_some() || self.warehouse.is_some() || self.hold.is_some()
    }
}

impl World {
    /// The stores you can draw ship's goods from at `at` (see [`CraftStores`]).
    pub fn craft_stores(&self, at: &CraftAt) -> CraftStores {
        if let Some(h) = at.hub {
            return CraftStores { storage: Some(h), warehouse: None, hold: self.moored(h).map(|s| s.id) };
        }
        let Some(isl) = at.island else { return CraftStores::default() };
        if self.pstate != PlayerState::Ashore(isl) {
            return CraftStores::default();
        }
        CraftStores {
            storage: None,
            warehouse: self.coves.iter().any(|c| c.island == isl).then_some(isl),
            hold: self.player_ship().filter(|s| !s.is_longboat()).map(|s| s.id),
        }
    }

    /// How many of ship's good `i` the stores `st` hold between them.
    pub fn stores_have(&self, st: &CraftStores, i: Item) -> u32 {
        let mut n = 0;
        if let Some(h) = st.storage {
            n += self.captain.storage[h].get(i);
        }
        if let Some(c) = st.warehouse.and_then(|isl| self.coves.iter().find(|c| c.island == isl)) {
            n += c.warehouse.get(i);
        }
        if let Some(s) = st.hold.and_then(|id| self.ship(id)) {
            n += s.hold.get(i);
        }
        n
    }

    /// Take `n` of `i` from the stores `st`: storage, then the warehouse, then the hold.
    fn stores_take(&mut self, st: &CraftStores, i: Item, n: u32) {
        let mut left = n;
        if let Some(h) = st.storage {
            left -= self.captain.storage[h].take(i, left);
        }
        if let Some(isl) = st.warehouse {
            if let Some(c) = self.cove_mut(isl) {
                left -= c.warehouse.take(i, left);
            }
        }
        if let Some(id) = st.hold {
            if let Some(s) = self.ship_mut(id) {
                s.hold.take(i, left);
            }
        }
    }
}

impl World {
    /// The stations in reach from `at`: always your hands, and any station standing close by.
    pub fn stations_at(&self, at: &CraftAt) -> Vec<Station> {
        let mut out = vec![Station::Hand];
        if let (Some(isl), Some(p)) = (at.island, at.pos) {
            for s in &self.workshops.sites {
                if s.island == isl && s.pos.dist(p) < STATION_REACH && !out.contains(&s.station) {
                    out.push(s.station);
                }
            }
        }
        out.sort();
        out
    }

    /// Stations in reach from `at` that you put up yourself (not the Crown's).
    pub fn own_stations_at(&self, at: &CraftAt) -> Vec<Station> {
        let mut out = Vec::new();
        if let (Some(isl), Some(p)) = (at.island, at.pos) {
            for s in &self.workshops.sites {
                if !s.crown && s.island == isl && s.pos.dist(p) < STATION_REACH && !out.contains(&s.station) && !self.crown_land(s.island, s.pos) {
                    out.push(s.station);
                }
            }
        }
        out
    }

    /// Crown land: a hub island, or anywhere ashore in Crown waters. No stations of your own go
    /// up here, so the Crown stays a starting point rather than a place to camp.
    pub fn crown_land(&self, island: usize, p: Vec2) -> bool {
        self.terrain.islands[island].kind == crate::atlas::Tier::Hub || self.terrain.in_crown(p.x as i32, p.y as i32)
    }

    /// Why recipe `k` isn't made here even though its station is in reach: the Crown's stations
    /// make starter-tier things only, and the rest wants a station of your own out in the world.
    pub fn craft_capped(&self, k: usize, at: &CraftAt) -> Option<String> {
        let c = &CRAFTS[k];
        if c.at == Station::Hand || c.crown || self.own_stations_at(at).contains(&c.at) || !self.stations_at(at).contains(&c.at) {
            return None;
        }
        Some(format!("not at the Crown: put up your own {} out of Crown waters", c.at.name().to_lowercase()))
    }

    /// The station standing nearest `p` on `island`, within reach.
    pub fn site_near(&self, island: usize, p: Vec2) -> Option<usize> {
        self.workshops
            .sites
            .iter()
            .enumerate()
            .filter(|(_, s)| s.island == island && s.pos.dist(p) < STATION_REACH)
            .min_by(|a, b| a.1.pos.dist(p).partial_cmp(&b.1.pos.dist(p)).unwrap())
            .map(|(i, _)| i)
    }

    /// Where a Crown hub's station stands (for tests and screenshots).
    pub fn crown_station(&self, hub: usize, st: Station) -> Option<CraftAt> {
        let isl = *self.terrain.hubs.get(hub)?;
        let s = self.workshops.sites.iter().find(|s| s.crown && s.island == isl && s.station == st)?;
        Some(CraftAt::at(isl, s.pos, Some(hub)))
    }

    /// The recipes in the craft menu from `at`: the station you stand at first, then what
    /// you make by hand.
    pub fn crafts_at(&self, at: &CraftAt) -> Vec<usize> {
        let near = self.stations_at(at);
        let mut out: Vec<usize> = (0..CRAFTS.len()).filter(|&k| near.contains(&CRAFTS[k].at)).collect();
        out.sort_by_key(|&k| (CRAFTS[k].at == Station::Hand, CRAFTS[k].at));
        out
    }

    /// Your level in the skill a station's recipes need (99 by hand: no skill needed).
    pub fn station_level(&self, st: Station) -> u32 {
        st.skill().map(|s| self.captain.skills.level(s)).unwrap_or(99)
    }

    /// Whether a recipe is still locked: the captain's level, or the station's skill.
    pub fn craft_locked(&self, c: &Craft) -> Option<String> {
        if self.level() < c.level {
            return Some(format!("needs captain's level {}", c.level));
        }
        if let Some(sk) = c.at.skill() {
            if self.captain.skills.level(sk) < c.skill {
                return Some(format!("needs {} {}", sk.name(), c.skill));
            }
        }
        None
    }

    /// Why recipe `k` can't be made from `at` right now, if it can't.
    pub fn craft_refuse(&self, k: usize, at: &CraftAt) -> Option<String> {
        self.craft_refuse_but_makings(k, at).or_else(|| self.craft_short(k, at))
    }

    /// Why recipe `k` can't be made from `at` for any reason but the makings: the station, the
    /// Crown's cap, the levels, what you have on, the ground.
    fn craft_refuse_but_makings(&self, k: usize, at: &CraftAt) -> Option<String> {
        let c = &CRAFTS[k];
        let lname = c.name.to_lowercase();
        if !self.stations_at(at).contains(&c.at) {
            let more = if c.crown { "every Crown hub has one by the store" } else { "put up your own, out of Crown waters" };
            return Some(format!("A {} is made at a {}: {}", lname, c.at.name().to_lowercase(), more));
        }
        if !c.crown && c.at != Station::Hand && !self.own_stations_at(at).contains(&c.at) {
            return Some(format!(
                "The Crown's {} makes starter goods only. A {} is made at a {} of your own, out of Crown waters",
                c.at.name().to_lowercase(),
                lname,
                c.at.name().to_lowercase()
            ));
        }
        if self.level() < c.level {
            return Some(format!("A {} takes captain's level {} (you're {})", lname, c.level, self.level()));
        }
        if let Some(sk) = c.at.skill() {
            let have = self.captain.skills.level(sk);
            if have < c.skill {
                return Some(format!("A {} takes {} {} (you're {})", lname, sk.name(), c.skill, have));
            }
        }
        let pack = &self.captain.pack;
        match c.make {
            Make::Bag(b) => {
                let have = pack.bag;
                if have.is_some_and(|h| h >= b) {
                    return Some(format!("You already have a {}", have.unwrap().name().to_lowercase()));
                }
                if let Some(from) = b.from() {
                    if have != Some(from) {
                        return Some(format!("A {} is made from a {}: make that first", b.name().to_lowercase(), from.name().to_lowercase()));
                    }
                }
            }
            Make::Armor(a) => {
                if let Some(h) = pack.armor.filter(|&h| h >= a) {
                    return Some(format!("You already wear {}", h.name().to_lowercase()));
                }
            }
            Make::Headdress if pack.headdress => return Some("You already have the Cyclops-eye headdress".into()),
            Make::Glass(t) => {
                let have = pack.glass;
                if have >= t {
                    return Some(format!("Your {} is as good or better", crate::spyglass::GLASSES[have as usize].name.to_lowercase()));
                }
                if have + 1 < t {
                    let prev = crate::spyglass::GLASSES[t as usize - 1].name.to_lowercase();
                    return Some(format!("The {} is made from a {}: make that first", lname, prev));
                }
            }
            Make::Station(_) | Make::Plot => {
                let (Some(isl), Some(p)) = (at.island, at.pos) else {
                    return Some(format!("A {} has to be put up on the ground ashore", lname));
                };
                if let Make::Station(st) = c.make {
                    if self.crown_land(isl, p) {
                        return Some(format!(
                            "No {} of your own goes up on Crown land: take your tools out into the world and build there",
                            st.name().to_lowercase()
                        ));
                    }
                }
                if self.terrain.height_at(p) < 0.04 {
                    return Some("Not on the wet sand: find firmer ground".into());
                }
                if let Make::Station(_) = c.make {
                    if self.workshops.sites.iter().any(|s| s.island == isl && s.pos.dist(p) < STATION_GAP) {
                        return Some("There's a station here already: step away from it".into());
                    }
                } else if !self.terrain.farmable_at(p) {
                    let z = self.terrain.zone_at(p);
                    return Some(format!("Nothing will grow on the {} here. Find a meadow, woods or marsh", z.name()));
                }
            }
            _ => {}
        }
        None
    }

    /// What recipe `k` is short of from `at`, if anything.
    fn craft_short(&self, k: usize, at: &CraftAt) -> Option<String> {
        let c = &CRAFTS[k];
        let lname = c.name.to_lowercase();
        let short: Vec<String> =
            c.cost.iter().filter(|&&(t, n)| self.gear_have(t, at) < n as u32).map(|&(t, n)| format!("{} {}", n, t.name().to_lowercase())).collect();
        if !short.is_empty() {
            let wh = if !self.craft_stores(at).any() && c.cost.iter().any(|(t, _)| matches!(t, Thing::Goods(_))) {
                " (ashore with your ship anchored off the island, or at a Crown hub, your hold counts too)"
            } else {
                ""
            };
            return Some(format!("A {} needs {}{}", lname, short.join(" and "), wh));
        }
        None
    }

    /// Make recipe `k` from `at`: pay from the pack, then the stores in reach
    /// ([`World::craft_stores`]), and put what it makes on you, in the stores, or on the ground.
    /// Fails, taking nothing, if it can't be made or won't fit.
    pub fn make_craft(&mut self, k: usize, at: &CraftAt) -> Result<String, String> {
        if let Some(why) = self.craft_refuse(k, at) {
            return Err(why);
        }
        let c = &CRAFTS[k];
        let stores = self.craft_stores(at);
        // pay out of a copy of the pack first, so a thing that won't fit costs nothing
        let mut pack = self.captain.pack.clone();
        let mut from_stores: Vec<(Item, u32)> = Vec::new();
        for &(t, n) in c.cost {
            let n = n as u32;
            let mine = (pack.count(t) as u32).min(n);
            pack.take(t, mine as usize);
            if let Thing::Goods(i) = t {
                if n > mine {
                    from_stores.push((i, n - mine));
                }
            }
        }
        // ship's goods made go to hub storage, the cove's warehouse, or the hold if she has room
        // for them once the costs are out of her; otherwise into the pack
        let mut to_store: Option<(Item, u32, &'static str)> = None;
        match c.make {
            Make::Thing(Thing::Goods(i), n) if stores.storage.is_some() => to_store = Some((i, n as u32, "hub storage")),
            Make::Thing(Thing::Goods(i), n) if stores.warehouse.is_some() => to_store = Some((i, n as u32, "your cove's warehouse")),
            Make::Thing(Thing::Goods(i), n)
                if stores.hold.and_then(|id| self.ship(id)).is_some_and(|s| {
                    let freed: u32 = from_stores.iter().map(|&(g, m)| s.hold.get(g).min(m) * g.weight()).sum();
                    s.hold_free() + freed >= n as u32 * i.weight()
                }) =>
            {
                to_store = Some((i, n as u32, "the hold"))
            }
            Make::Armor(a) => {
                let was = pack.armor.replace(a);
                if pack.load() > pack.capacity() {
                    pack.armor = was;
                    return Err(format!("You can't carry {} on top of your load ({}/{} wt)", a.name().to_lowercase(), pack.load(), pack.capacity()));
                }
            }
            Make::Station(_) | Make::Plot => {}
            m => crate::gear::put(&mut pack, m)?,
        }
        for &(i, n) in &from_stores {
            self.stores_take(&stores, i, n);
        }
        if let Some((i, n, _)) = to_store {
            if let Some(h) = stores.storage {
                self.captain.storage[h].add(i, n);
            } else if let Some(c) = stores.warehouse.and_then(|isl| self.cove_mut(isl)) {
                c.warehouse.add(i, n);
            } else if let Some(s) = stores.hold.and_then(|id| self.ship_mut(id)) {
                s.hold.add(i, n);
            }
        }
        self.captain.pack = pack;
        let msg = match c.make {
            Make::Bag(b) => {
                format!("You make a {}: {} slots, {} weight", b.name().to_lowercase(), self.captain.pack.slot_limit(), self.captain.pack.capacity())
            }
            Make::Armor(a) => format!("You put on your {}: guard {}", a.name().to_lowercase(), a.guard()),
            Make::Glass(t) => {
                let gl = &crate::spyglass::GLASSES[t as usize];
                format!("You make your spyglass over into a {}: you see {:.1}x as far through it [I]", gl.name.to_lowercase(), gl.reach)
            }
            Make::Headdress => {
                "You put on the Cyclops-eye headdress. The great eye stares out over your brow: no beast will come near you. [V] takes it off".into()
            }
            Make::Station(st) => {
                let (isl, p) = (at.island.unwrap(), at.pos.unwrap());
                self.workshops.sites.push(Site { station: st, island: isl, pos: p, crown: false });
                format!("You put up a {}. Stand at it and press K to work there", st.name().to_lowercase())
            }
            Make::Plot => {
                let (isl, p) = (at.island.unwrap(), at.pos.unwrap());
                self.land.plots.push(Plot { pos: p, island: isl, compost: 0, sown: None });
                let soil = self.terrain.fertility_at(p);
                let zone = self.terrain.zone_at(p).name();
                let verdict = if soil >= 1.15 {
                    "rich ground: crops will come fast and heavy"
                } else if soil >= 0.8 {
                    "good ground"
                } else if soil >= 0.5 {
                    "thin soil: slow growing, small harvests"
                } else {
                    "poor soil: it will be a struggle"
                };
                format!("You lay out a farm plot on the {} ({}). Sow it with 2 berries [E]", zone, verdict)
            }
            Make::Thing(Thing::Goods(i), n) if to_store.is_some() => {
                let to = to_store.unwrap().2;
                let how = if to == "the hold" { "your hands row it out to" } else { "it goes into" };
                format!("You make {} {}: {} {}", n, i.name().to_lowercase(), how, to)
            }
            m => format!("You make {}", crate::gear::make_name(m)),
        };
        match c.at.skill() {
            Some(sk) => self.xp(sk, c.exp),
            None => self.gain_exp(c.exp),
        }
        Ok(msg)
    }

    /// Recipes a level-up in `skill` (from `before` to `after`) has opened.
    pub(crate) fn unlocked_by_skill(skill: Skill, before: u32, after: u32) -> Vec<&'static str> {
        CRAFTS.iter().filter(|c| c.at.skill() == Some(skill) && c.skill > before && c.skill <= after).map(|c| c.name).collect()
    }

    /// The armor's guard (0 with none): adds to boarding strength and takes the edge off blows.
    pub fn guard(&self) -> u32 {
        self.captain.pack.armor.map(|a| a.guard()).unwrap_or(0)
    }
}

// ------------------------------------------------------------------- the craft menu's model

/// Where a recipe stands for you, from where you are: what the craft menu sorts and colours
/// its rows by. In menu order: what you can make now first, what you're short of next, and
/// what's shut to you last.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CraftStatus {
    /// You can make it now.
    Ready,
    /// You're short of some of the makings.
    Missing,
    /// Something else stands in the way (you already have one, the ground's wrong, ...).
    Blocked(String),
    /// Your captain's level or the station's skill isn't there yet.
    Locked(String),
    /// The Crown's station makes starter-tier things only: it takes a station of your own.
    Capped(String),
    /// No such station in reach.
    Away,
}

impl CraftStatus {
    /// The heading the menu puts over rows of this kind.
    pub fn heading(&self) -> &'static str {
        match self {
            CraftStatus::Ready => "READY TO MAKE",
            CraftStatus::Missing => "SHORT OF MAKINGS",
            CraftStatus::Blocked(_) => "CAN'T MAKE HERE",
            CraftStatus::Locked(_) => "LOCKED",
            CraftStatus::Capped(_) => "NOT AT THE CROWN",
            CraftStatus::Away => "AT ANOTHER STATION",
        }
    }
    /// Its place in the menu's order (a `Blocked`'s reason doesn't count).
    pub fn rank(&self) -> u8 {
        match self {
            CraftStatus::Ready => 0,
            CraftStatus::Missing => 1,
            CraftStatus::Blocked(_) => 2,
            CraftStatus::Locked(_) => 3,
            CraftStatus::Capped(_) => 4,
            CraftStatus::Away => 5,
        }
    }
}

/// One store's share of a making, for the craft menu's breakdown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Pack,
    /// Hub storage at a Crown hub.
    Storage,
    /// Your cove's warehouse.
    Warehouse,
    /// Your ship's hold (moored at the hub, or anchored off the island).
    Hold,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Pack => "pack",
            Source::Storage => "storage",
            Source::Warehouse => "warehouse",
            Source::Hold => "hold",
        }
    }
}

/// Does `query` (lower case, already trimmed) match recipe `k`: its name, what it makes, what
/// it's made from, its station, or what it does.
pub fn craft_matches(k: usize, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let c = &CRAFTS[k];
    let has = |s: &str| s.to_lowercase().contains(query);
    has(c.name) || has(c.at.name()) || has(c.what) || has(&crate::gear::make_name(c.make)) || c.cost.iter().any(|(t, _)| has(t.name()))
}

impl World {
    /// Where recipe `k` stands for you from `at` (see [`CraftStatus`]).
    pub fn craft_status(&self, k: usize, at: &CraftAt) -> CraftStatus {
        let c = &CRAFTS[k];
        if !self.stations_at(at).contains(&c.at) {
            return CraftStatus::Away;
        }
        if let Some(why) = self.craft_capped(k, at) {
            return CraftStatus::Capped(why);
        }
        if let Some(why) = self.craft_locked(c) {
            return CraftStatus::Locked(why);
        }
        if let Some(why) = self.craft_refuse_but_makings(k, at) {
            return CraftStatus::Blocked(why);
        }
        match self.craft_short(k, at) {
            None => CraftStatus::Ready,
            Some(_) => CraftStatus::Missing,
        }
    }

    /// The craft menu's rows: the recipes of `tab` (every station in reach for `None`), that
    /// match `query`, ready ones only if `ready_only`; what you can make first, then what
    /// you're short of, then what's shut to you, each in the recipe table's order.
    pub fn craft_rows(&self, at: &CraftAt, tab: Option<Station>, query: &str, ready_only: bool) -> Vec<(usize, CraftStatus)> {
        let q = query.trim().to_lowercase();
        let near = self.stations_at(at);
        let mut out: Vec<(usize, CraftStatus)> = (0..CRAFTS.len())
            .filter(|&k| match tab {
                Some(st) => CRAFTS[k].at == st,
                None => near.contains(&CRAFTS[k].at),
            })
            .filter(|&k| craft_matches(k, &q))
            .map(|k| (k, self.craft_status(k, at)))
            .filter(|(_, s)| !ready_only || *s == CraftStatus::Ready)
            .collect();
        out.sort_by_key(|(k, s)| (s.rank(), CRAFTS[*k].at == Station::Hand, CRAFTS[*k].at, *k));
        out
    }

    /// Where you'd draw thing `t` from at `at`, store by store (stores holding none left out).
    pub fn craft_sources(&self, t: Thing, at: &CraftAt) -> Vec<(Source, u32)> {
        let mut out = Vec::new();
        let pack = self.captain.pack.count(t) as u32;
        if pack > 0 {
            out.push((Source::Pack, pack));
        }
        if let Thing::Goods(i) = t {
            let st = self.craft_stores(at);
            if let Some(h) = st.storage {
                out.push((Source::Storage, self.captain.storage[h].get(i)));
            }
            if let Some(c) = st.warehouse.and_then(|isl| self.coves.iter().find(|c| c.island == isl)) {
                out.push((Source::Warehouse, c.warehouse.get(i)));
            }
            if let Some(s) = st.hold.and_then(|id| self.ship(id)) {
                out.push((Source::Hold, s.hold.get(i)));
            }
            out.retain(|&(_, n)| n > 0);
        }
        out
    }

    /// Where what recipe `k` makes ends up, made from `at`: "your pack", "hub storage",
    /// "where you stand", ...
    pub fn craft_output_to(&self, k: usize, at: &CraftAt) -> &'static str {
        let st = self.craft_stores(at);
        match CRAFTS[k].make {
            Make::Thing(Thing::Goods(_), _) if st.storage.is_some() => "hub storage",
            Make::Thing(Thing::Goods(_), _) if st.warehouse.is_some() => "your cove's warehouse",
            Make::Thing(Thing::Goods(_), _) if st.hold.is_some() => "the hold (or your pack if she's full)",
            Make::Arrows(_) => "your quiver",
            Make::Armor(_) | Make::Headdress => "worn at once",
            Make::Glass(_) => "your spyglass",
            Make::Bag(_) => "worn in place of your bag",
            Make::Station(_) | Make::Plot => "put up where you stand",
            _ => "your pack",
        }
    }
}
