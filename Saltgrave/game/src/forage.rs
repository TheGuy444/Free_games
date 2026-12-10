//! Living off the land ashore: what lies on the ground, what you carry, what you can make
//! with your hands, and felling trees.
//!
//! The first rung of crafting (see docs/CRAFTING.md): pick up **branches** under the trees and
//! **stones** in the grass, pull **tall grass** to twist into twine, lash two branches and a
//! stone together with it into a **stone axe**, and with that fell trees for the timber the
//! shipwright builds hulls from.
//!
//! The wild also feeds you: berry and lime bushes, apple trees and coconut palms (fell one and
//! its fruit is gone for good), and animals to hunt for meat and hides. Bags, weapons and
//! salting live in `gear`.

use crate::gear::{Bag, Kit};
use crate::items::Item;
use crate::landscape::Zone;
use crate::terrain::{PropKind, Terrain};
use sg_engine::math::{hash01, v2, Vec2};
use sg_engine::Rng;
use std::collections::HashMap;

pub use crate::wildlife::Beast;

/// What you can carry on foot with no bag: 20 slots, one thing a slot ...
pub const PACK_SLOTS: usize = 20;
/// ... and no more weight than this (see `Thing::weight`; ship's goods weigh `Item::weight`).
/// A bag adds slots and weight (`gear::Bag`).
pub const CARRY: u32 = 20;
/// The most slots any pack can have (the kraken bag): the HUD grid is drawn this big.
pub const MAX_SLOTS: usize = 40;
/// Pushing a wheelbarrow you can move this much.
pub const BARROW_CARRY: u32 = 48;
/// A single thing this heavy (a log, a pig of iron) can't be shouldered: it goes in a wheelbarrow.
pub const HEAVY: u32 = 3;
/// Food in the pack spoils too (no salt out here): the share lost each tick.
/// (A fifth of what they were: meat now goes off like fish, about 1% a minute.)
const MEAT_SPOIL: f32 = 0.0001;
const BERRY_SPOIL: f32 = 0.00006;
const PRODUCE_SPOIL: f32 = 0.00004;
const APPLE_SPOIL: f32 = 0.000024;
const LIME_SPOIL: f32 = 0.00002;
const COCONUT_SPOIL: f32 = 0.000008;
/// Salted meat keeps at a twentieth of the rate fresh meat goes off (`items::SALTED`).
const SALTED_MEAT_SPOIL: f32 = MEAT_SPOIL * crate::items::SALTED;
/// The food in a pack that goes off, in the order its spoilage is kept (`Pack::rot`, saved by
/// position: add new food at the end). Every `food` row in [`THINGS`] is here (a test checks).
pub const FOODS: [Thing; 7] = [Thing::Meat, Thing::Berries, Thing::Produce, Thing::Apple, Thing::Coconut, Thing::Limes, Thing::SaltedMeat];
/// Ticks a picked-up branch or stone takes to turn up again (a few minutes).
const RESPAWN: (u64, u64) = (300, 700);
/// Logs in a tree, and how long its stump takes to grow back.
const LOGS_PER_TREE: u8 = 3;
const REGROW: u64 = 900;
/// Pieces a rock gives a pick before it's picked clean (it weathers out again in `REGROW`).
pub const PIECES_PER_ROCK: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Thing {
    Branch,
    Stone,
    /// Tall grass, pulled by the handful: twisted, it's the twine that lashes tools together.
    Grass,
    StoneAxe,
    /// Wild berries off a bush: food, and the seed for a farm plot.
    Berries,
    /// From a hunt.
    Meat,
    /// Vegetables from your farm plot.
    Produce,
    /// Lets you move heavy things (logs, iron) and more weight in all. You push it: it weighs
    /// nothing against what you carry, but it takes a slot.
    Wheelbarrow,
    /// Off an apple tree. Fell the tree and there are no more.
    Apple,
    /// Off a coconut palm on a tropical island.
    Coconut,
    /// Off a lime bush on warm islands.
    Limes,
    /// A skin off a hunted goat, boar or deer: what bags and sword grips are made of.
    Hide,
    /// Meat cured with Crown salt: keeps ten times as long.
    SaltedMeat,
    /// Iron-headed: fells trees faster and takes 4 logs a tree's worth sooner.
    IronAxe,
    /// A cutlass: the surest blade to hunt with.
    Sword,
    /// Shoots arrows from the quiver: hunt from a distance.
    Bow,
    /// A fire-hardened shaft with a knapped stone head: reaches a step further than a blade,
    /// and the only weapon that works under water (see `diving.rs`).
    Spear,
    /// Breaks rock for stone and iron ore (see `World::mine`).
    StonePick,
    /// Smith-forged: bites rock faster and turns up more ore.
    IronPick,
    /// A pelt off a goat or deer, hair still on: the Tannery makes fur armor from it.
    Fur,
    /// Stones on hide thongs: thrown, it wraps an animal's legs so it can't run (`Animal::snared`).
    Bolas,
    /// Steel-headed, leather-gripped: the best pick there is (see `mining::PICKS`).
    SteelPick,
    /// Hide tanned at the Tannery: supple, strong, what straps and good armor are made of.
    Leather,
    /// A seal's skin: thick and oily, it tans to leather without bark.
    Sealskin,
    /// The plated hide off a crocodile or monitor lizard: the Tannery makes scale armor of it.
    ScaledHide,
    /// A sharpened branch-end lashed to a haft: fells a tree, slowly, and soon splits.
    WoodAxe,
    /// A fire-hardened branch point: chips plain rock for stone, nothing more.
    WoodPick,
    /// The spyglass as a pack item, from before every captain had one free (`spyglass.rs`):
    /// nothing makes or sells it now, and a save's is cleared from the pack on load. Kept so
    /// older saves still read.
    Spyglass,
    /// Ship's goods, carried a log at a time (timber you felled).
    Goods(Item),
}

/// Food in the pack: how fast it goes off, and how many make one of the crew's rations when
/// you hand it in.
#[derive(Clone, Copy, Debug)]
pub struct Food {
    /// The share of a stack lost each tick.
    pub spoil: f32,
    /// How many make a ration (`food_to_rations`).
    pub per_ration: u32,
}

/// Everything the game knows about one thing you can carry. One row per [`Thing`] in
/// [`THINGS`] (ship's goods, `Thing::Goods`, come from `items::ITEMS` instead).
#[derive(Clone, Copy, Debug)]
pub struct ThingDef {
    pub thing: Thing,
    pub name: &'static str,
    /// What it weighs against what you can carry ([`HEAVY`] or more takes a wheelbarrow).
    pub weight: u32,
    /// Its swatch in the pack.
    pub color: u32,
    /// Food: it spoils in the pack and the crew eat it (it must be in [`FOODS`] too: a test
    /// checks).
    pub food: Option<Food>,
    /// A weapon: how it hunts (`gear::KitDef`).
    pub kit: Option<crate::gear::KitDef>,
    /// Wild forage: the ground it turns up on. Empty: any ground above the sea.
    pub grows: &'static [Zone],
}

const fn thing(thing: Thing, name: &'static str, weight: u32, color: u32) -> ThingDef {
    ThingDef { thing, name, weight, color, food: None, kit: None, grows: &[] }
}
const fn food(def: ThingDef, spoil: f32, per_ration: u32) -> ThingDef {
    ThingDef { food: Some(Food { spoil, per_ration }), ..def }
}
const fn kit(def: ThingDef, class: crate::gear::KitClass, dmg: u8, chance: f32) -> ThingDef {
    ThingDef { kit: Some(crate::gear::KitDef { class, dmg, chance }), ..def }
}
const fn grows(def: ThingDef, zones: &'static [Zone]) -> ThingDef {
    ThingDef { grows: zones, ..def }
}

pub const THING_COUNT: usize = 28;

/// Every thing you can carry, in [`Thing`] order (a test checks). To add one: a [`Thing`]
/// variant, its row here, its name in `save/types.rs` (`persist_enum!(forage::Thing ..)`) and
/// its pack icon in `game/screens.rs` (`draw_thing`). If it's food, add it to the end of
/// [`FOODS`] too. A weapon is a `kit(..)`: its class says how it's used and how far it
/// reaches, and the best of each class in your pack is the one you hunt with.
pub const THINGS: [ThingDef; THING_COUNT] = {
    use crate::gear::KitClass::{Blade, Bolas, Bow, Spear};
    [
        thing(Thing::Branch, "Branch", 1, 0x8a6238),
        thing(Thing::Stone, "Stone", 1, 0x9a968c),
        grows(thing(Thing::Grass, "Grass twine", 0, 0x9ac25a), &[Zone::Meadow, Zone::Marsh, Zone::Dunes, Zone::Highland, Zone::Heath, Zone::Scrub]),
        kit(thing(Thing::StoneAxe, "Stone axe", 1, 0xb0a080), Blade, 1, 0.6),
        grows(food(thing(Thing::Berries, "Berries", 0, 0xc0304a), BERRY_SPOIL, 2), &[Zone::Meadow, Zone::Woods, Zone::Heath, Zone::Jungle, Zone::Marsh]),
        food(thing(Thing::Meat, "Meat", 1, 0xb0524a), MEAT_SPOIL, 1),
        food(thing(Thing::Produce, "Produce", 0, 0xe08a2a), PRODUCE_SPOIL, 1),
        thing(Thing::Wheelbarrow, "Wheelbarrow", 0, 0x9a7a4a),
        food(thing(Thing::Apple, "Apple", 0, 0xd0302a), APPLE_SPOIL, 2),
        food(thing(Thing::Coconut, "Coconut", 1, 0x6a4a2a), COCONUT_SPOIL, 1),
        grows(food(thing(Thing::Limes, "Limes", 0, 0x9ad040), LIME_SPOIL, 2), &[Zone::Meadow, Zone::Jungle, Zone::Scrub, Zone::Woods]),
        thing(Thing::Hide, "Hide", 1, 0xa07a52),
        food(thing(Thing::SaltedMeat, "Salted meat", 1, 0xd8a8a0), SALTED_MEAT_SPOIL, 1),
        kit(thing(Thing::IronAxe, "Iron axe", 2, 0x8a8f98), Blade, 1, 0.7),
        kit(thing(Thing::Sword, "Sword", 2, 0xc8ccd4), Blade, 2, 0.75),
        kit(thing(Thing::Bow, "Bow", 1, 0x9a6a3a), Bow, 2, 0.65),
        kit(thing(Thing::Spear, "Spear", 1, 0xb89a68), Spear, 2, 0.7),
        thing(Thing::StonePick, "Stone pick", 1, 0xa09888),
        thing(Thing::IronPick, "Iron pick", 2, 0x7c828c),
        thing(Thing::Fur, "Fur", 1, 0x8a6a4a),
        kit(thing(Thing::Bolas, "Bolas", 1, 0x9a8a70), Bolas, 0, 0.7),
        thing(Thing::SteelPick, "Steel pick", 2, 0xb4bcc8),
        thing(Thing::Leather, "Leather", 1, 0x7a4a2a),
        thing(Thing::Sealskin, "Sealskin", 1, 0x6a6e72),
        thing(Thing::ScaledHide, "Scaled hide", 1, 0x5a6a3a),
        kit(thing(Thing::WoodAxe, "Wooden axe", 1, 0xa07a48), Blade, 1, 0.5),
        thing(Thing::WoodPick, "Wooden pick", 1, 0xa07a48),
        thing(Thing::Spyglass, "Spyglass", 1, 0xc8a048),
    ]
};

impl Thing {
    /// Its row in [`THINGS`]; `None` for ship's goods (their row is in `items::ITEMS`).
    pub fn def(self) -> Option<&'static ThingDef> {
        match self {
            Thing::Goods(_) => None,
            t => Some(THINGS.iter().find(|d| d.thing == t).expect("every Thing has a row in THINGS")),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Thing::Goods(i) => i.name(),
            t => t.def().unwrap().name,
        }
    }
    /// What it weighs against what you can carry.
    pub fn weight(self) -> u32 {
        match self {
            Thing::Goods(i) => i.weight(),
            t => t.def().unwrap().weight,
        }
    }
    /// Too heavy to carry without a wheelbarrow.
    pub fn heavy(self) -> bool {
        self.weight() >= HEAVY
    }
    /// The share of a stack that goes off each tick in the pack, if it's food.
    pub fn spoil_rate(self) -> Option<f32> {
        self.def().and_then(|d| d.food).map(|f| f.spoil)
    }
    pub fn color(self) -> u32 {
        match self {
            Thing::Goods(i) => i.color(),
            t => t.def().unwrap().color,
        }
    }
    /// Tools and gear (everything that wears, and the barrow): a knock-out or a blackout under
    /// water never takes these off you.
    pub fn kept(self) -> bool {
        self == Thing::Wheelbarrow || crate::tools::uses(self).is_some()
    }
}

/// Rations a stack of food makes for the crew: (rations, food left over).
pub fn food_to_rations(t: Thing, n: u32) -> Option<(u32, u32)> {
    let per = t.def()?.food?.per_ration;
    Some((n / per, n % per))
}

/// What you're carrying.
#[derive(Clone, Debug, Default)]
pub struct Pack {
    pub slots: Vec<Thing>,
    /// Spoilage built up on each food (`FOODS`), short of a whole one.
    pub(crate) rot: [f32; FOODS.len()],
    /// The bag you wear, if any: more slots and more weight (it takes no slot itself).
    pub bag: Option<Bag>,
    /// Arrows in the quiver (they take no slot and weigh nothing).
    pub quiver: u32,
    /// The armor you wear, if any (it takes no slot, but it weighs: `crafting::Armor`).
    pub armor: Option<crate::crafting::Armor>,
    /// You have a Cyclops-eye headdress (it takes no slot), and whether it's on your head:
    /// worn ashore, animals keep well away from you (`monsters::cyclops::DREAD_R`).
    pub headdress: bool,
    pub headdress_on: bool,
    /// Your spyglass: its row in `spyglass::GLASSES` (0, the free one, to 3). It takes no slot
    /// and, like what you wear, isn't lost when you die.
    pub glass: u8,
    /// Uses taken off the one of each tool you're using (`tools::TOOLS`): at its uses it
    /// shatters and the next is fresh.
    pub wear: HashMap<Thing, u32>,
}

impl Pack {
    /// How many slots you have: more with a bag.
    pub fn slot_limit(&self) -> usize {
        PACK_SLOTS + self.bag.map(|b| b.slots()).unwrap_or(0)
    }
    /// An axe of any kind, to fell trees.
    pub fn has_axe(&self) -> bool {
        self.axe().is_some()
    }
    /// Your best pick, to break rock (`mining::PICKS`, best first).
    pub fn pick(&self) -> Option<Thing> {
        crate::mining::PICKS.iter().map(|p| p.thing).find(|&t| self.count(t) > 0)
    }
    /// The best weapon of this class you carry (most damage, then surest), if you can use it
    /// (a bow needs arrows in the quiver).
    pub fn kit(&self, class: crate::gear::KitClass) -> Option<Kit> {
        if class.needs_arrows() && self.quiver == 0 {
            return None;
        }
        THINGS
            .iter()
            .filter(|d| d.kit.is_some_and(|k| k.class == class) && self.count(d.thing) > 0)
            .filter_map(|d| Kit::of(d.thing))
            .max_by(|a, b| (a.dmg, a.chance).partial_cmp(&(b.dmg, b.chance)).unwrap())
    }
    /// A bolas to throw, if you carry one.
    pub fn bolas(&self) -> Option<Kit> {
        self.kit(crate::gear::KitClass::Bolas)
    }
    /// Your best blade or axe for a swing at an animal in reach.
    pub fn melee(&self) -> Option<Kit> {
        self.kit(crate::gear::KitClass::Blade)
    }
    /// The spear, if you carry one.
    pub fn spear(&self) -> Option<Kit> {
        self.kit(crate::gear::KitClass::Spear)
    }
    /// The bow, if you have one and arrows for it.
    pub fn ranged(&self) -> Option<Kit> {
        self.kit(crate::gear::KitClass::Bow)
    }
    pub fn has_barrow(&self) -> bool {
        self.slots.contains(&Thing::Wheelbarrow)
    }
    /// The weight you're carrying.
    pub fn load(&self) -> u32 {
        self.slots.iter().map(|t| t.weight()).sum::<u32>() + self.armor.map(|a| a.def().weight).unwrap_or(0)
    }
    /// The most you can carry: more with a wheelbarrow.
    pub fn capacity(&self) -> u32 {
        let bag = self.bag.map(|b| b.carry()).unwrap_or(0);
        if self.has_barrow() {
            BARROW_CARRY + bag
        } else {
            CARRY + bag
        }
    }
    /// Why `t` won't go in the pack, if it won't.
    pub fn refuse(&self, t: Thing) -> Option<String> {
        if t.heavy() && !self.has_barrow() {
            return Some(format!("{} is too heavy to shoulder: you need a wheelbarrow [K] craft", t.name()));
        }
        let (load, cap) = (self.load(), self.capacity());
        if load + t.weight() > cap {
            return Some(if self.has_barrow() {
                format!("Your barrow is loaded to the brim ({}/{} wt)", load, cap)
            } else {
                format!("You can't carry any more ({}/{} wt): a wheelbarrow takes {}", load, cap, BARROW_CARRY + (cap - CARRY))
            });
        }
        if self.full() {
            return Some(match self.bag {
                Some(b) => format!("Your {} is full ({} slots)", b.name().to_lowercase(), self.slot_limit()),
                None => format!("Your pack is full ({} slots): a grass satchel holds more [K] craft", self.slot_limit()),
            });
        }
        None
    }
    /// Put something back in the pack that was in it a moment ago, limits or no.
    pub fn put_back(&mut self, t: Thing) {
        self.slots.push(t);
    }
    /// Let `ticks` pass: the food you carry goes off (salted meat slowly). Returns what spoiled.
    pub fn spoil(&mut self, ticks: u32) -> Vec<(Thing, u32)> {
        let mut out = Vec::new();
        for (k, t) in FOODS.into_iter().enumerate() {
            let n = self.count(t) as u32;
            if n == 0 {
                self.rot[k] = 0.0;
                continue;
            }
            self.rot[k] += n as f32 * t.spoil_rate().unwrap_or(0.0) * ticks as f32;
            let lost = (self.rot[k].floor() as u32).min(n);
            self.rot[k] -= lost as f32;
            if lost > 0 {
                self.take(t, lost as usize);
                out.push((t, lost));
            }
        }
        out
    }
    pub fn count(&self, t: Thing) -> usize {
        self.slots.iter().filter(|&&s| s == t).count()
    }
    pub fn full(&self) -> bool {
        self.slots.len() >= self.slot_limit()
    }
    /// Add `t` if there's a slot for it and you can bear the weight (see `refuse`).
    pub fn add(&mut self, t: Thing) -> bool {
        if self.refuse(t).is_some() {
            return false;
        }
        self.slots.push(t);
        true
    }
    pub fn take(&mut self, t: Thing, n: usize) -> bool {
        if self.count(t) < n {
            return false;
        }
        for _ in 0..n {
            let i = self.slots.iter().position(|&s| s == t).unwrap();
            self.slots.remove(i);
        }
        if self.count(t) == 0 {
            // the last one gone: the next you get is fresh
            self.wear.remove(&t);
        }
        true
    }
    /// Ship's goods in the pack (to hand over at the store or stow in the hold), removed. Food
    /// goes in as rations for the crew (two handfuls of berries to a ration).
    pub fn unload_goods(&mut self) -> Vec<(Item, u32)> {
        let mut out: HashMap<Item, u32> = HashMap::new();
        self.slots.retain(|t| match t {
            Thing::Goods(i) => {
                *out.entry(*i).or_default() += 1;
                false
            }
            _ => true,
        });
        for food in FOODS {
            let n = self.count(food) as u32;
            if let Some((r, left)) = food_to_rations(food, n) {
                if r > 0 {
                    self.take(food, (n - left) as usize);
                    *out.entry(Item::Rations).or_default() += r;
                }
            }
        }
        let mut v: Vec<_> = out.into_iter().collect();
        v.sort_by_key(|(i, _)| *i as u8);
        v
    }
}

/// A branch or stone lying on the ground.
#[derive(Clone, Debug)]
pub struct Forage {
    pub pos: Vec2,
    pub thing: Thing,
    /// Lying at an angle (branches), and a size factor.
    pub angle: f32,
    pub size: f32,
    /// Picked up: back on this tick.
    pub gone_until: Option<u64>,
}

/// One of your own weapons lying on the ground (a thrown spear), with the uses already taken
/// off it, so it comes back as worn as it went.
#[derive(Clone, Debug, PartialEq)]
pub struct Dropped {
    pub pos: Vec2,
    pub thing: Thing,
    pub wear: u32,
}

/// Whether wild forage of this kind turns up on this ground (its `grows` in [`THINGS`]).
fn grows_on(t: Thing, z: Zone) -> bool {
    match t.def().map(|d| d.grows) {
        Some(zones) if !zones.is_empty() => zones.contains(&z),
        _ => z != Zone::Sea,
    }
}

/// What can be felled, and what it gives. The Crown's woods are young second growth: every
/// tree there, oak included, cuts as Pine timber. Old-growth Hardwood stays a Deep good, so a
/// Brigantine still means sailing out for it.
pub fn timber(kind: PropKind) -> Option<Item> {
    match kind {
        PropKind::Pine | PropKind::Palm | PropKind::Oak => Some(Item::Pine),
        _ => None,
    }
}

/// The ground and woods of the Crown hubs: loose branches and stones, and trees being felled.
#[derive(Clone, Debug)]
pub struct Land {
    pub forage: Vec<Forage>,
    /// Trees (prop index) with logs taken: (logs left, felled until tick).
    pub trees: HashMap<usize, (u8, Option<u64>)>,
    /// Rocks (prop index) being broken with a pick: (pieces left, picked clean until tick).
    pub rocks: HashMap<usize, (u8, Option<u64>)>,
    /// Rocks (prop index) that are ore veins: what they hold (`mining::ORES`).
    pub veins: HashMap<usize, crate::mining::Ore>,
    pub animals: Vec<Animal>,
    pub plots: Vec<Plot>,
    /// Fruit trees (prop index): apple trees in the temperate and northern woods, coconut
    /// palms on tropical islands. Felling one takes it out of here for good.
    pub fruit: HashMap<usize, FruitTree>,
    /// Where the captain is on foot (animals shy away), set each tick by the game.
    pub walker_at: Option<Vec2>,
    /// How far off animals bolt from you whatever they are, while you wear the Cyclops-eye
    /// headdress (0 otherwise; set each tick by the world).
    pub dread: f32,
    /// What the beasts did to you this tick, for the world to act on (`World::beasts_bite`).
    pub brawl: Vec<crate::wildlife::Brawl>,
    /// Your own weapons lying where they came down: a thrown spear that didn't bring its beast
    /// down. E beside one picks it back up (`World::pick_up_dropped`).
    pub dropped: Vec<Dropped>,
    /// The shore's own dice: the beasts roaming, and everything done to the land on foot
    /// (hunting, felling, mining, picking up). Nothing at sea rolls these, and nothing ashore
    /// rolls `World::rng` or `World::wild_rng`, so a new beast or a day's hunting never shifts
    /// the AI, the markets or the sea life (`tests/shore_dice.rs`).
    pub rng: Rng,
}

/// The salt on the shore's dice (`Land::rng`).
pub const SHORE_DICE: u64 = 0x5_40e_d1ce;

/// A tree that bears fruit: how much hangs on it now, and when the next one ripens.
#[derive(Clone, Debug)]
pub struct FruitTree {
    pub fruit: Thing,
    pub left: u8,
    pub next: u64,
}

/// Fruit a tree holds at most, and the ticks between one ripening and the next (~2.4 min).
pub const FRUIT_MAX: u8 = 4;
pub const FRUIT_REGROW: u64 = 240;

/// A wild animal on an island: wanders, runs from you or comes for you (by its
/// `wildlife::Temper`), can be hunted for meat.
#[derive(Clone, Debug)]
pub struct Animal {
    pub kind: Beast,
    pub island: usize,
    pub pos: Vec2,
    pub prev: Vec2,
    pub heading: f32,
    pub hp: u8,
    pub home: Vec2,
    pub dead_until: Option<u64>,
    /// Tangled in a bolas until this tick: it can't run (`World::hunt`).
    pub snared_until: Option<u64>,
    /// It's turned on you and fights until this tick (renewed while the fight goes on).
    pub fury_until: Option<u64>,
    /// Ticks till it can bite again.
    pub bite_cd: u8,
    /// Ticks in a row its flight has been blocked: run into a corner, it turns.
    pub stuck: u8,
    pub(crate) timer: u16,
    /// Ticks it's stood its ground threatening you, inside its territory (`wildlife::Guard`).
    pub bristle: u8,
    /// It charged to see you off its ground (rather than because you hurt or cornered it), so
    /// it breaks off once you're off it.
    pub defending: bool,
}

impl Animal {
    pub fn new(kind: Beast, island: usize, pos: Vec2, heading: f32) -> Animal {
        Animal {
            kind,
            island,
            pos,
            prev: pos,
            heading,
            hp: kind.hp(),
            home: pos,
            dead_until: None,
            snared_until: None,
            fury_until: None,
            bite_cd: 0,
            stuck: 0,
            timer: 0,
            bristle: 0,
            defending: false,
        }
    }
    /// Whether it's standing its ground at you, about to charge.
    pub fn bristling(&self) -> bool {
        self.dead_until.is_none() && self.bristle > 0
    }
    /// Whether it has turned on you and is fighting.
    pub fn fighting(&self, now: u64) -> bool {
        self.dead_until.is_none() && self.fury_until.is_some_and(|t| now < t)
    }
    pub fn snared(&self, now: u64) -> bool {
        self.snared_until.is_some_and(|t| now < t)
    }
}

/// A farm plot you laid out: seed and compost go in, food comes out.
#[derive(Clone, Debug)]
pub struct Plot {
    pub pos: Vec2,
    pub island: usize,
    pub compost: u8,
    /// When it was sown and when it's ripe (ticks); `None` lies fallow.
    pub sown: Option<(u64, u64)>,
}

/// Ticks from sowing to harvest with no compost (about 7 minutes); compost cuts it.
pub const GROW_TICKS: u64 = 700;
pub const MAX_COMPOST: u8 = 6;

impl Plot {
    /// 0 fallow, then 0..1 as the crop grows; 1 is ripe.
    pub fn growth(&self, now: u64) -> Option<f32> {
        self.sown.map(|(a, b)| ((now.saturating_sub(a)) as f32 / (b - a).max(1) as f32).min(1.0))
    }
    pub fn ripe(&self, now: u64) -> bool {
        self.growth(now) == Some(1.0)
    }
    /// What a harvest yields: more for a well-fed bed.
    pub fn yield_n(&self) -> usize {
        (4 + self.compost as usize / 2).min(8)
    }
    pub fn grow_ticks(compost: u8) -> u64 {
        (GROW_TICKS as f32 * (1.0 - 0.08 * compost as f32)) as u64
    }
}

impl Land {
    /// Scatter branches under the hubs' trees and stones in their grass.
    pub fn generate(t: &Terrain, seed: u64) -> Land {
        let mut rng = Rng::new(seed ^ 0xf0a6e);
        let mut forage = Vec::new();
        for &hi in &t.hubs {
            let trees: Vec<Vec2> = t.props.iter().filter(|p| p.island == Some(hi) && timber(p.kind).is_some()).map(|p| p.pos).collect();
            // branches fall under trees
            for (k, &tp) in trees.iter().enumerate() {
                if hash01(k as i32, hi as i32, 0xb7) > 0.55 {
                    continue;
                }
                let a = rng.range_f(0.0, std::f32::consts::TAU);
                let p = tp + v2(a.cos(), a.sin()) * rng.range_f(0.25, 0.7);
                if t.height_at(p) > 0.05 {
                    forage.push(Forage { pos: p, thing: Thing::Branch, angle: rng.range_f(0.0, 6.28), size: rng.range_f(0.8, 1.2), gone_until: None });
                }
            }
            // stones lie anywhere in the grass, more on the high ground and the shore
            let isl = &t.islands[hi];
            let mut placed = 0;
            for _ in 0..600 {
                if placed >= 70 {
                    break;
                }
                let a = rng.range_f(0.0, std::f32::consts::TAU);
                let p = isl.center + v2(a.cos(), a.sin()) * rng.range_f(0.05, 1.3) * isl.radius;
                let h = t.height_at(p);
                if h > 0.05 && h < 0.9 && rng.chance(0.3 + h * 0.5) {
                    forage.push(Forage { pos: p, thing: Thing::Stone, angle: rng.range_f(0.0, 6.28), size: rng.range_f(0.7, 1.3), gone_until: None });
                    placed += 1;
                }
            }
        }
        // tall grass in the open meadows, away from the trees' shade
        for &hi in &t.hubs {
            let isl = &t.islands[hi];
            let trees: Vec<Vec2> = t.props.iter().filter(|p| p.island == Some(hi) && timber(p.kind).is_some()).map(|p| p.pos).collect();
            let mut placed = 0;
            for _ in 0..900 {
                if placed >= 90 {
                    break;
                }
                let a = rng.range_f(0.0, std::f32::consts::TAU);
                let p = isl.center + v2(a.cos(), a.sin()) * rng.range_f(0.05, 1.2) * isl.radius;
                let h = t.height_at(p);
                if h > 0.07 && h < 0.6 && !trees.iter().any(|q| q.dist(p) < 0.5) {
                    forage.push(Forage { pos: p, thing: Thing::Grass, angle: rng.range_f(0.0, 6.28), size: rng.range_f(0.8, 1.25), gone_until: None });
                    placed += 1;
                }
            }
        }
        // every other island: branches, stones, tall grass and berry bushes, by area
        let mut animals = Vec::new();
        for (ii, isl) in t.islands.iter().enumerate() {
            if isl.kind == crate::atlas::Tier::Rock {
                continue;
            }
            let area = (isl.radius * isl.radius).max(4.0);
            let hub = isl.kind == crate::atlas::Tier::Hub;
            if !hub {
                let trees: Vec<Vec2> = t.props.iter().filter(|p| p.island == Some(ii) && timber(p.kind).is_some()).map(|p| p.pos).collect();
                for (k, &tp) in trees.iter().enumerate() {
                    if hash01(k as i32, ii as i32, 0xb8) > 0.35 {
                        continue;
                    }
                    let a = rng.range_f(0.0, std::f32::consts::TAU);
                    let p = tp + v2(a.cos(), a.sin()) * rng.range_f(0.25, 0.7);
                    if t.height_at(p) > 0.05 {
                        forage.push(Forage { pos: p, thing: Thing::Branch, angle: rng.range_f(0.0, 6.28), size: rng.range_f(0.8, 1.2), gone_until: None });
                    }
                }
            }
            let n = |per: f32, cap: usize| ((area * per) as usize).clamp(2, cap);
            let kinds: [(Thing, usize); 3] = if hub {
                [(Thing::Berries, 30), (Thing::Stone, 0), (Thing::Grass, 0)]
            } else {
                [(Thing::Stone, n(0.15, 70)), (Thing::Grass, n(0.2, 90)), (Thing::Berries, n(0.08, 40))]
            };
            for (thing, count) in kinds {
                let mut placed = 0;
                for _ in 0..count * 12 {
                    if placed >= count {
                        break;
                    }
                    let a = rng.range_f(0.0, std::f32::consts::TAU);
                    let p = isl.center + v2(a.cos(), a.sin()) * rng.range_f(0.05, 1.25) * isl.radius;
                    let h = t.height_at(p);
                    if h > 0.07 && h < 0.85 && t.island_at(p) == Some(ii) && (hub || grows_on(thing, t.zone_at(p))) {
                        forage.push(Forage { pos: p, thing, angle: rng.range_f(0.0, 6.28), size: rng.range_f(0.8, 1.25), gone_until: None });
                        placed += 1;
                    }
                }
            }
            // animals by the island's country
            // (each beast's `herd` in `wildlife::BEASTS`)
            let herd = crate::wildlife::herd_for(isl.biome);
            let count = if hub { 6 } else { ((area * 0.04) as usize).clamp(2, 24) };
            let mut placed = 0;
            for _ in 0..count * 20 {
                if placed >= count {
                    break;
                }
                let kind = herd[rng.range_i(0, herd.len() as i32 - 1) as usize];
                let a = rng.range_f(0.0, std::f32::consts::TAU);
                let p = isl.center + v2(a.cos(), a.sin()) * rng.range_f(0.1, 1.2) * isl.radius;
                if kind.habitable(t.height_at(p)) && t.island_at(p) == Some(ii) && (hub || kind.likes(t.zone_at(p))) {
                    animals.push(Animal::new(kind, ii, p, a));
                    placed += 1;
                }
            }
        }
        // fruit trees: some oaks bear apples (not in the tropics), some tropical palms coconuts.
        // Picked by hash, and lime bushes laid last, so nothing above moves.
        let mut fruit = HashMap::new();
        for (pi, p) in t.props.iter().enumerate() {
            let Some(ii) = p.island else { continue };
            let biome = t.islands[ii].biome;
            let roll = hash01(pi as i32, ii as i32, 0xa991e);
            let kind = match p.kind {
                PropKind::Oak if biome.def().apples && roll < 0.4 => Thing::Apple,
                PropKind::Palm if biome.def().coconuts && roll < 0.35 => Thing::Coconut,
                _ => continue,
            };
            fruit.insert(pi, FruitTree { fruit: kind, left: FRUIT_MAX, next: 0 });
        }
        for (ii, isl) in t.islands.iter().enumerate() {
            let warm = isl.biome.def().limes;
            if isl.kind == crate::atlas::Tier::Rock || !warm {
                continue;
            }
            let count = ((isl.radius * isl.radius * 0.05) as usize).clamp(2, 24);
            let mut placed = 0;
            for _ in 0..count * 12 {
                if placed >= count {
                    break;
                }
                let a = rng.range_f(0.0, std::f32::consts::TAU);
                let p = isl.center + v2(a.cos(), a.sin()) * rng.range_f(0.05, 1.2) * isl.radius;
                let h = t.height_at(p);
                if h > 0.07 && h < 0.7 && t.island_at(p) == Some(ii) && (isl.kind == crate::atlas::Tier::Hub || grows_on(Thing::Limes, t.zone_at(p))) {
                    forage.push(Forage { pos: p, thing: Thing::Limes, angle: rng.range_f(0.0, 6.28), size: rng.range_f(0.85, 1.3), gone_until: None });
                    placed += 1;
                }
            }
        }
        // the big game, from its own dice (see `wildlife`), and the ore veins in the rocks
        animals.extend(crate::wildlife::lay_big_game(t, seed));
        let veins = crate::mining::lay_veins(t);
        Land {
            forage,
            trees: HashMap::new(),
            rocks: HashMap::new(),
            veins,
            animals,
            plots: Vec::new(),
            fruit,
            walker_at: None,
            dread: 0.0,
            brawl: Vec::new(),
            dropped: Vec::new(),
            rng: Rng::new(seed ^ SHORE_DICE),
        }
    }

    /// The nearest fruit tree within `r` of `p` with fruit on it, still standing.
    pub fn fruit_tree_near(&self, t: &Terrain, p: Vec2, r: f32) -> Option<usize> {
        self.fruit
            .iter()
            .filter(|(&i, f)| f.left > 0 && !self.felled(i) && !t.cleared(i) && t.props[i].pos.dist(p) < r)
            .min_by(|a, b| t.props[*a.0].pos.dist(p).partial_cmp(&t.props[*b.0].pos.dist(p)).unwrap())
            .map(|(&i, _)| i)
    }

    /// Pick one fruit off a tree, if there's any on it.
    pub fn pick_fruit(&mut self, prop: usize, now: u64) -> Option<Thing> {
        let f = self.fruit.get_mut(&prop)?;
        if f.left == 0 {
            return None;
        }
        if f.left == FRUIT_MAX {
            f.next = now + FRUIT_REGROW;
        }
        f.left -= 1;
        Some(f.fruit)
    }

    /// The nearest live animal within `r` of `p`.
    pub fn animal_near(&self, p: Vec2, r: f32) -> Option<usize> {
        self.animals
            .iter()
            .enumerate()
            .filter(|(_, a)| a.dead_until.is_none() && a.pos.dist(p) < r)
            .min_by(|a, b| a.1.pos.dist(p).partial_cmp(&b.1.pos.dist(p)).unwrap())
            .map(|(i, _)| i)
    }

    /// A swing at an animal: a hit takes a point off it; the last brings it down. Returns
    /// (hit, killed).
    pub fn strike(&mut self, i: usize, now: u64) -> (bool, bool) {
        self.strike_with(i, now, 1, 0.6)
    }

    /// A blow or an arrow at an animal that lands with chance `chance` and takes `dmg` off it.
    pub fn strike_with(&mut self, i: usize, now: u64, dmg: u8, chance: f32) -> (bool, bool) {
        let a = &mut self.animals[i];
        if a.dead_until.is_some() || !self.rng.chance(chance) {
            return (false, false);
        }
        a.hp = a.hp.saturating_sub(dmg);
        if a.hp == 0 {
            a.dead_until = Some(now + 900);
            a.fury_until = None;
            return (true, true);
        }
        self.provoke(i, now);
        (true, false)
    }

    /// The farm plot within `r` of `p`.
    pub fn plot_near(&self, p: Vec2, r: f32) -> Option<usize> {
        self.plots.iter().position(|q| q.pos.dist(p) < r)
    }

    /// The nearest thing lying within `r` of `p`.
    pub fn forage_near(&self, p: Vec2, r: f32) -> Option<usize> {
        self.forage
            .iter()
            .enumerate()
            .filter(|(_, f)| f.gone_until.is_none() && f.pos.dist(p) < r)
            .min_by(|a, b| a.1.pos.dist(p).partial_cmp(&b.1.pos.dist(p)).unwrap())
            .map(|(i, _)| i)
    }

    /// The nearest standing tree you could fell from `p`.
    pub fn tree_near(&self, t: &Terrain, p: Vec2, r: f32) -> Option<usize> {
        t.props
            .iter()
            .enumerate()
            .filter(|(i, q)| timber(q.kind).is_some() && q.pos.dist(p) < r && !self.felled(*i) && !t.cleared(*i))
            .min_by(|a, b| a.1.pos.dist(p).partial_cmp(&b.1.pos.dist(p)).unwrap())
            .map(|(i, _)| i)
    }

    /// The nearest rock with something left in it that you could break from `p`.
    pub fn rock_near(&self, t: &Terrain, p: Vec2, r: f32) -> Option<usize> {
        t.props
            .iter()
            .enumerate()
            .filter(|(i, q)| matches!(q.kind, PropKind::Rock) && q.island.is_some() && q.pos.dist(p) < r && !self.spent(*i) && !t.cleared(*i))
            .min_by(|a, b| a.1.pos.dist(p).partial_cmp(&b.1.pos.dist(p)).unwrap())
            .map(|(i, _)| i)
    }

    /// A rock picked clean (it weathers out again in a while).
    pub fn spent(&self, prop: usize) -> bool {
        matches!(self.rocks.get(&prop), Some((_, Some(_))))
    }

    /// One swing of a pick at a rock: (broke a piece off, picked it clean).
    pub fn mine(&mut self, prop: usize, now: u64, chance: f32) -> (bool, bool) {
        let pieces = self.veins.get(&prop).map(|o| o.def().pieces).unwrap_or(PIECES_PER_ROCK);
        let e = self.rocks.entry(prop).or_insert((pieces, None));
        if e.1.is_some() || !self.rng.chance(chance) {
            return (false, false);
        }
        e.0 = e.0.saturating_sub(1);
        if e.0 == 0 {
            e.1 = Some(now + REGROW);
            return (true, true);
        }
        (true, false)
    }

    pub fn felled(&self, prop: usize) -> bool {
        matches!(self.trees.get(&prop), Some((_, Some(_))))
    }

    pub fn pick_up(&mut self, i: usize, now: u64) -> Thing {
        let f = &mut self.forage[i];
        f.gone_until = Some(now + self.rng.range_i(RESPAWN.0 as i32, RESPAWN.1 as i32) as u64);
        f.thing
    }

    /// One swing at a tree. Some swings bite deep enough to take a log; the last log fells it.
    pub fn chop(&mut self, prop: usize, now: u64, chance: f32) -> (bool, bool) {
        let e = self.trees.entry(prop).or_insert((LOGS_PER_TREE, None));
        if e.1.is_some() || !self.rng.chance(chance) {
            return (false, false);
        }
        e.0 = e.0.saturating_sub(1);
        if e.0 == 0 {
            e.1 = Some(now + REGROW);
            // a felled fruit tree grows back from the stump barren
            self.fruit.remove(&prop);
            return (true, true);
        }
        (true, false)
    }

    /// Branches and stones turn up again, stumps grow back, animals roam.
    pub fn tick(&mut self, t: &Terrain, now: u64) {
        self.roam(t, now);
        if now % 10 != 0 {
            return;
        }
        for f in &mut self.forage {
            if f.gone_until.is_some_and(|t| now >= t) {
                f.gone_until = None;
            }
        }
        self.trees.retain(|_, (_, until)| until.map(|t| now < t).unwrap_or(true));
        self.rocks.retain(|_, (_, until)| until.map(|t| now < t).unwrap_or(true));
        for f in self.fruit.values_mut() {
            if f.left < FRUIT_MAX && now >= f.next {
                f.left += 1;
                f.next = now + FRUIT_REGROW;
            }
        }
    }
}
