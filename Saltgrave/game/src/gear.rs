//! What the captain wears and wields ashore, how they grow into it, and the Crown general store.
//!
//! - **Bags**: a grass satchel first, then a hide pack, a sailcloth rucksack, and at the top the
//!   kraken bag, which can't be sewn without a **kraken head** from a slain kraken's salvage.
//!   Each one is made from the one before it and adds slots and carrying weight.
//! - **Weapons**: the stone axe (by hand), an iron axe, a sword, a spear (thrust, or thrown
//!   with R and picked back up), and a bow with arrows in a quiver. Each hunts differently
//!   (`Kit`). A bolas (from the Tannery) snares an animal so it can't run off. The bow and the
//!   spear fight on deck too (`crew::deck_round`).
//! - **Salting**: three meat and a salt from the Crown make salted meat that keeps.
//! - **Level**: the captain's own level, earned by everything you do (every skill's experience
//!   counts toward it, and so do foraging, felling, hunting and making things). Better bags
//!   and weapons need a higher level.
//!
//! The recipes for all of it are rows in `crafting::CRAFTS`: some by hand, some at the Smith
//! or the Tannery. They take what they need from your pack first and then, at a Crown hub,
//! from hub storage and the hold of your ship at the berth (iron and rope are too heavy, or
//! too many, to lug about). See docs/GEAR.md and docs/CRAFTING.md.

use crate::forage::Thing;
use crate::items::{Inv, Item};
use crate::skills::{level_for_xp, DEMO_XP_RATE};
use crate::world::{MsgKind, World};

/// The bags, smallest first. Each is sewn from the one before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Bag {
    GrassSatchel,
    HidePack,
    SailclothRucksack,
    KrakenBag,
}

/// Everything the game knows about one bag. One row per [`Bag`] in [`BAGS`]; its recipe is a
/// row in `crafting::CRAFTS`.
#[derive(Clone, Copy, Debug)]
pub struct BagDef {
    pub bag: Bag,
    pub name: &'static str,
    /// Slots it adds to the pack's 20.
    pub slots: usize,
    /// Weight it lets you carry over the usual 20.
    pub carry: u32,
    /// The bag it's made from.
    pub from: Option<Bag>,
}

/// Every bag, smallest first, in [`Bag`] order (a test checks).
pub const BAGS: [BagDef; 4] = [
    BagDef { bag: Bag::GrassSatchel, name: "Grass satchel", slots: 4, carry: 6, from: None },
    BagDef { bag: Bag::HidePack, name: "Hide pack", slots: 8, carry: 12, from: Some(Bag::GrassSatchel) },
    BagDef { bag: Bag::SailclothRucksack, name: "Sailcloth rucksack", slots: 12, carry: 20, from: Some(Bag::HidePack) },
    BagDef { bag: Bag::KrakenBag, name: "Kraken bag", slots: 20, carry: 36, from: Some(Bag::SailclothRucksack) },
];

pub const ALL_BAGS: [Bag; 4] = [Bag::GrassSatchel, Bag::HidePack, Bag::SailclothRucksack, Bag::KrakenBag];

impl Bag {
    /// Its row in [`BAGS`].
    #[inline]
    pub fn def(self) -> &'static BagDef {
        &BAGS[self as usize]
    }
    pub fn name(self) -> &'static str {
        self.def().name
    }
    /// Slots it adds to the pack's 20.
    pub fn slots(self) -> usize {
        self.def().slots
    }
    /// Weight it lets you carry over the usual 20.
    pub fn carry(self) -> u32 {
        self.def().carry
    }
    /// The bag it's made from.
    pub fn from(self) -> Option<Bag> {
        self.def().from
    }
}

/// How a weapon hunts: what it takes off an animal, how often it lands, and how far it reaches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kit {
    pub thing: Thing,
    pub dmg: u8,
    pub chance: f32,
    pub reach: f32,
}

/// Reach of a blade or axe (you must be next to it), of the spear (a step further), and of
/// the bow.
pub const MELEE_REACH: f32 = 0.3;
pub const SPEAR_REACH: f32 = 0.48;
pub const BOW_REACH: f32 = 1.6;
/// How far you can throw a spear (R), and what a throw adds to its blow and takes off its aim:
/// it hits harder than a thrust, but it leaves your hand.
pub const SPEAR_THROW_REACH: f32 = 1.1;
pub const THROW_DMG: u8 = 1;
pub const THROW_AIM: f32 = 0.05;
/// How close you must be to pick a thrown spear back up.
pub const PICK_UP_REACH: f32 = 0.3;
/// How far you can throw a bolas, and how long it holds an animal.
pub const BOLAS_REACH: f32 = 1.0;
pub const SNARE_TICKS: u64 = 40;

/// What kind of weapon it is: how it's used, how far it reaches, and what you hear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KitClass {
    /// Axes and swords: swung at something next to you.
    Blade,
    /// Thrust: a step further than a blade, and the only weapon that works under water.
    Spear,
    /// Thrown to snare: it holds an animal rather than hurting it.
    Bolas,
    /// Shot from a distance, an arrow from the quiver a shot.
    Bow,
}

impl KitClass {
    /// Which weapon you reach for, closest first: a blade if it's in reach, else the spear,
    /// else the bolas (at a beast that isn't snared already), else the bow. The first class
    /// you carry that reaches is the one you use (`World::hunt_kit`).
    pub const HUNT_ORDER: [KitClass; 4] = [KitClass::Blade, KitClass::Spear, KitClass::Bolas, KitClass::Bow];

    pub fn reach(self) -> f32 {
        match self {
            KitClass::Blade => MELEE_REACH,
            KitClass::Spear => SPEAR_REACH,
            KitClass::Bolas => BOLAS_REACH,
            KitClass::Bow => BOW_REACH,
        }
    }
    /// It's no use without arrows in the quiver.
    pub fn needs_arrows(self) -> bool {
        self == KitClass::Bow
    }
    /// It snares rather than wounds.
    pub fn snares(self) -> bool {
        self == KitClass::Bolas
    }
    /// What strikes, for the messages: "Your arrow glances off its hide".
    pub fn verb(self) -> &'static str {
        match self {
            KitClass::Blade => "Your blow",
            KitClass::Spear => "Your spear",
            KitClass::Bolas => "Your bolas",
            KitClass::Bow => "Your arrow",
        }
    }
}

/// A weapon's row in `forage::THINGS`: its class, what it takes off an animal, and how often
/// it lands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KitDef {
    pub class: KitClass,
    pub dmg: u8,
    pub chance: f32,
}

impl Kit {
    /// How `t` hunts, if it's a weapon (its `kit` in `forage::THINGS`).
    pub fn of(t: Thing) -> Option<Kit> {
        let k = t.def()?.kit?;
        Some(Kit { thing: t, dmg: k.dmg, chance: k.chance, reach: k.class.reach() })
    }
    pub fn class(&self) -> KitClass {
        self.thing.def().and_then(|d| d.kit).expect("a kit has a row").class
    }
    /// The chance it lands for a captain of this level (a little better each level).
    pub fn chance_at(&self, level: u32) -> f32 {
        (self.chance + 0.01 * level.saturating_sub(1) as f32).min(0.95)
    }
}

/// What a recipe or a store ware gives (see `crafting`).
pub use crate::crafting::Make;

/// Something the Crown general store sells, for goods out of hub storage (and your hold).
pub struct Ware {
    pub name: &'static str,
    pub make: Make,
    pub cost: &'static [(Item, u32)],
    pub level: u32,
}

pub const WARES: [Ware; 10] = [
    Ware { name: "Salt x2 (to your pack)", make: Make::Thing(Thing::Goods(Item::Salt), 2), cost: &[(Item::Pine, 3)], level: 1 },
    Ware { name: "Arrows x20", make: Make::Arrows(20), cost: &[(Item::Pine, 2)], level: 1 },
    Ware { name: "Bow", make: Make::Thing(Thing::Bow, 1), cost: &[(Item::Pine, 3)], level: 2 },
    Ware { name: "Spear", make: Make::Thing(Thing::Spear, 1), cost: &[(Item::Pine, 2), (Item::Iron, 1)], level: 2 },
    Ware { name: "Iron axe", make: Make::Thing(Thing::IronAxe, 1), cost: &[(Item::Iron, 2), (Item::Pine, 1)], level: 3 },
    Ware { name: "Sword", make: Make::Thing(Thing::Sword, 1), cost: &[(Item::Iron, 4), (Item::Pine, 1)], level: 5 },
    Ware { name: "Hides x2", make: Make::Thing(Thing::Hide, 2), cost: &[(Item::Fish, 4)], level: 1 },
    Ware { name: "Wheelbarrow", make: Make::Thing(Thing::Wheelbarrow, 1), cost: &[(Item::Pine, 4)], level: 1 },
    Ware { name: "Salted meat x4", make: Make::Thing(Thing::SaltedMeat, 4), cost: &[(Item::Fish, 4), (Item::Salt, 1)], level: 1 },
    // seed for the fields of your cove (see `holdings.rs`)
    Ware { name: "Seed grain x4", make: Make::Thing(Thing::Goods(Item::Grain), 4), cost: &[(Item::Pine, 2)], level: 1 },
];

/// The name of what a recipe or ware makes, for messages.
pub fn make_name(m: Make) -> String {
    match m {
        Make::Thing(t, 1) => t.name().to_lowercase(),
        Make::Thing(t, n) => format!("{} {}", n, t.name().to_lowercase()),
        Make::Bag(b) => b.name().to_lowercase(),
        Make::Arrows(n) => format!("{} arrows", n),
        Make::Armor(a) => a.name().to_lowercase(),
        Make::Station(st) => format!("a {}", st.name().to_lowercase()),
        Make::Plot => "a farm plot".into(),
        Make::Headdress => "the Cyclops-eye headdress".into(),
        Make::Glass(t) => crate::spyglass::GLASSES[t as usize].name.to_lowercase(),
    }
}

impl World {
    /// The captain's level, from all the experience they've earned.
    pub fn level(&self) -> u32 {
        level_for_xp(self.captain.exp)
    }

    /// Earn captain's experience (every skill's experience feeds this too: see `World::xp`).
    pub fn gain_exp(&mut self, amount: u32) {
        let before = self.level();
        self.captain.exp = self.captain.exp.saturating_add(amount * DEMO_XP_RATE);
        let after = self.level();
        if after > before {
            let unlocked: Vec<&str> = crate::crafting::CRAFTS.iter().filter(|r| r.level > before && r.level <= after).map(|r| r.name).collect();
            let more = if unlocked.is_empty() { String::new() } else { format!(": you can make {} now", unlocked.join(", ").to_lowercase()) };
            self.msg(format!("You reach captain's level {}{}", after, more), MsgKind::Good);
        }
    }

    /// How many of `t` you can lay hands on from `at`: in the pack, and for ship's goods the
    /// stores in reach too (`World::craft_stores`: hub storage and the moored hold at a hub, or
    /// your anchored hold and your cove's warehouse ashore on an island).
    pub fn gear_have(&self, t: Thing, at: &crate::crafting::CraftAt) -> u32 {
        let mut n = self.captain.pack.count(t) as u32;
        if let Thing::Goods(i) = t {
            n += self.stores_have(&self.craft_stores(at), i);
        }
        n
    }

    /// Buy ware `k` at hub `hub`'s general store, paying from storage and then the moored hold.
    pub fn buy_ware(&mut self, hub: usize, k: usize) -> Result<String, String> {
        let wr = &WARES[k];
        if self.level() < wr.level {
            return Err(format!("\"Come back when you've a bit more salt on you\" ({}: captain's level {})", wr.name, wr.level));
        }
        let moored = self.moored(hub).map(|s| s.id);
        let hold = moored.and_then(|id| self.ship(id)).map(|s| s.hold.clone()).unwrap_or_else(Inv::new);
        let short: Vec<String> = wr
            .cost
            .iter()
            .filter(|&&(i, n)| self.captain.storage[hub].get(i) + hold.get(i) < n)
            .map(|&(i, n)| format!("{} {}", n, i.name().to_lowercase()))
            .collect();
        if !short.is_empty() {
            return Err(format!("{} costs {} (from storage or your hold)", wr.name, short.join(" and ")));
        }
        // the store makes it out of its own stock (`privateers.rs`): when that's run out, it's out
        let draw = crate::privateers::ware_draw(wr.make);
        self.store_can_make(hub, &draw)?;
        let mut pack = self.captain.pack.clone();
        put(&mut pack, wr.make)?;
        for &(i, n) in wr.cost {
            let got = self.captain.storage[hub].take(i, n);
            if got < n {
                if let Some(s) = moored.and_then(|id| self.ship_mut(id)) {
                    s.hold.take(i, n - got);
                }
            }
        }
        self.captain.pack = pack;
        self.store_sale(hub, &draw, wr.cost);
        Ok(format!("You buy {} for {}", make_name(wr.make), crate::items::cost_str(wr.cost).to_lowercase()))
    }
}

/// What came of a hunting shot or swing.
#[derive(Clone, Debug, PartialEq)]
pub struct Hunt {
    pub hit: bool,
    pub killed: bool,
    pub meat: u32,
    pub hides: u32,
    pub furs: u32,
    /// Special skins: sealskin, scaled hide (`wildlife::BEASTS`).
    pub skins: u32,
    pub text: String,
}

impl World {
    /// The weapon you'd hunt animal `i` with from `from`: the first class in
    /// [`KitClass::HUNT_ORDER`] you carry that reaches it, the best of that class.
    pub fn hunt_kit(&self, i: usize, from: sg_engine::math::Vec2) -> Option<Kit> {
        let d = self.land.animals[i].pos.dist(from);
        let pack = &self.captain.pack;
        let loose = !self.land.animals[i].snared(self.tick);
        KitClass::HUNT_ORDER.into_iter().filter(|c| loose || !c.snares()).filter_map(|c| pack.kit(c)).find(|k| d < k.reach)
    }

    /// Hunt animal `i` from `from`: a swing, or an arrow off the string. A kill puts its meat
    /// and hide in your pack (as far as they fit) and earns experience.
    pub fn hunt(&mut self, i: usize, from: sg_engine::math::Vec2) -> Result<Hunt, String> {
        let kind = self.land.animals[i].kind;
        let kit = self.hunt_kit(i, from).ok_or_else(|| format!("The {} is out of reach of anything you carry", kind.name()))?;
        let class = kit.class();
        if class == KitClass::Bow {
            self.captain.pack.quiver -= 1;
        }
        let chance = kit.chance_at(self.level());
        let now = self.tick;
        let at = self.land.animals[i].pos;
        if class == KitClass::Bolas {
            self.captain.pack.take(kit.thing, 1);
            let hit = self.land.rng.chance(chance);
            let to = if hit { at } else { self.wide_of(from, at) };
            self.loose(from, to, crate::events::Missile::Bolas, hit);
            let text = if hit {
                self.land.animals[i].snared_until = Some(now + SNARE_TICKS);
                // (it can't run, so a beast with any fight in it turns on you)
                self.land.provoke(i, now);
                self.xp(crate::skills::Skill::Tanning, 2);
                if kind.fights() {
                    format!("Your bolas wraps the {}'s legs: it can't run, but it'll snap at you. Close in!", kind.name())
                } else {
                    format!("Your bolas wraps the {}'s legs: it can't run. Close in!", kind.name())
                }
            } else {
                format!("Your bolas whirls past the {}", kind.name())
            };
            return Ok(Hunt { hit, killed: false, meat: 0, hides: 0, furs: 0, skins: 0, text });
        }
        let (hit, killed) = self.land.strike_with(i, now, kit.dmg, chance);
        if class == KitClass::Bow {
            let to = if hit { at } else { self.wide_of(from, at) };
            self.loose(from, to, crate::events::Missile::Arrow, hit);
        }
        self.wear_tool(kit.thing);
        let verb = class.verb();
        let mut out = Hunt { hit, killed, meat: 0, hides: 0, furs: 0, skins: 0, text: String::new() };
        if killed {
            self.take_kill(i, &mut out);
        } else if hit {
            out.text = format!("{} strikes the {}!", verb, kind.name());
        } else {
            out.text = format!("{} misses: the {} dodges away", verb, kind.name());
        }
        Ok(out)
    }

    /// The animal you'd throw your spear at from `from`: the nearest within a throw, if you
    /// carry a spear.
    pub fn spear_throw_target(&self, from: sg_engine::math::Vec2) -> Option<usize> {
        self.captain.pack.spear()?;
        self.land.animal_near(from, SPEAR_THROW_REACH)
    }

    /// Throw your spear at animal `i` from `from` (R): a heavier blow than a thrust, from
    /// further off, but it leaves your hand. Bring the beast down and you pull it out of the
    /// carcass; otherwise it lies where it fell, to pick up again (E), as worn as it went.
    pub fn throw_spear(&mut self, i: usize, from: sg_engine::math::Vec2) -> Result<Hunt, String> {
        let kind = self.land.animals[i].kind;
        let kit = self.captain.pack.spear().ok_or("You've no spear to throw: 2 branches, a stone and 2 grass twine [K]")?;
        let a = &self.land.animals[i];
        if a.dead_until.is_some() {
            return Err(format!("The {} is already down", kind.name()));
        }
        let at = a.pos;
        if at.dist(from) >= SPEAR_THROW_REACH {
            return Err(format!("The {} is beyond a spear's throw", kind.name()));
        }
        // the one in your hand goes, with its wear; a spare comes out fresh
        let (spear, worn) = self.let_go_of(kit.thing);
        let now = self.tick;
        let chance = (kit.chance_at(self.level()) - THROW_AIM).max(0.05);
        let (hit, killed) = self.land.strike_with(i, now, kit.dmg + THROW_DMG, chance);
        let to = if hit { at } else { self.wide_of(from, at) };
        self.loose(from, to, crate::events::Missile::Spear, hit);
        let mut out = Hunt { hit, killed, meat: 0, hides: 0, furs: 0, skins: 0, text: String::new() };
        if killed {
            self.take_kill(i, &mut out);
        } else if hit {
            out.text = format!("Your spear takes the {}", kind.name());
        } else {
            out.text = format!("Your spear flies wide of the {}", kind.name());
        }
        let shattered = worn.is_none();
        if shattered {
            out.text.push_str(&format!(". Your {} shatters as it strikes", spear.name().to_lowercase()));
        } else if killed && self.take_back(spear, worn.unwrap()) {
            out.text.push_str(". You pull your spear free");
        } else {
            let d = self.land.rng.range_f(-0.06, 0.06);
            let pos = to + sg_engine::math::v2(d, -d * 0.5);
            self.land.dropped.push(crate::forage::Dropped { pos, thing: spear, wear: worn.unwrap() });
            if !killed {
                out.text.push_str(". Go and fetch it [E]");
            }
        }
        Ok(out)
    }

    /// The nearest of your dropped weapons within `r` of `p`.
    pub fn dropped_near(&self, p: sg_engine::math::Vec2, r: f32) -> Option<usize> {
        self.land
            .dropped
            .iter()
            .enumerate()
            .filter(|(_, d)| d.pos.dist(p) < r)
            .min_by(|a, b| a.1.pos.dist(p).partial_cmp(&b.1.pos.dist(p)).unwrap())
            .map(|(k, _)| k)
    }

    /// Pick dropped weapon `k` back up.
    pub fn pick_up_dropped(&mut self, k: usize) -> Result<String, String> {
        let d = self.land.dropped.get(k).cloned().ok_or("Nothing lying here")?;
        if let Some(why) = self.captain.pack.refuse(d.thing) {
            return Err(why);
        }
        self.land.dropped.remove(k);
        self.take_back(d.thing, d.wear);
        Ok(format!("You pick up your {}", d.thing.name().to_lowercase()))
    }

    /// Take the one of `t` in use out of your pack to throw it: returns it, with the uses it
    /// has taken counting this one (`None` if that was its last: it shatters). The spare you
    /// take up next is fresh.
    pub(crate) fn let_go_of(&mut self, t: Thing) -> (Thing, Option<u32>) {
        let pack = &mut self.captain.pack;
        let worn = pack.wear.remove(&t).unwrap_or(0) + 1;
        pack.take(t, 1);
        let fresh = crate::tools::uses(t).is_none_or(|max| worn < max);
        if !fresh {
            self.events.push(crate::world::Event::Msg(format!("Your {} shatters", t.name().to_lowercase()), MsgKind::Bad));
        }
        (t, fresh.then_some(worn))
    }

    /// Put a thrown weapon back in your pack with its wear: it's the one in use again if you've
    /// no other of its kind, else it goes in as the spare. False if there's no room.
    pub(crate) fn take_back(&mut self, t: Thing, wear: u32) -> bool {
        let pack = &mut self.captain.pack;
        let had = pack.count(t);
        if !pack.add(t) {
            return false;
        }
        if had == 0 && wear > 0 {
            pack.wear.insert(t, wear);
        }
        true
    }

    /// A kill: its meat and skins into your pack, as far as they fit, and the experience.
    fn take_kill(&mut self, i: usize, out: &mut Hunt) {
        let kind = self.land.animals[i].kind;
        let mut got: Vec<String> = Vec::new();
        for &(t, n) in kind.def().drops {
            let mut k = 0;
            for _ in 0..n {
                if self.captain.pack.add(t) {
                    k += 1;
                }
            }
            match t {
                Thing::Meat => out.meat += k,
                Thing::Hide => out.hides += k,
                Thing::Fur => out.furs += k,
                _ => out.skins += k,
            }
            if k > 0 {
                got.push(format!("{} {}", k, t.name().to_lowercase()));
            }
        }
        let got = if got.is_empty() { "your pack is too full to take anything".to_string() } else { got.join(", ") };
        out.text = format!("You bring down the {}: {}", kind.name(), got);
        self.gain_exp(8 + 4 * kind.hp() as u32);
    }

    /// Where a miss aimed from `from` at `at` comes down: past it, a little off the line.
    fn wide_of(&mut self, from: sg_engine::math::Vec2, at: sg_engine::math::Vec2) -> sg_engine::math::Vec2 {
        let d = at - from;
        let len = d.len().max(0.01);
        let dir = d * (1.0 / len);
        let side = sg_engine::math::v2(-dir.y, dir.x);
        let off = self.land.rng.range_f(-0.12, 0.12);
        at + dir * self.land.rng.range_f(0.1, 0.3) + side * off
    }

    /// Tell the client something flew from `from` (at chest height) to `to` (on the ground,
    /// or at the beast's flank if it struck).
    fn loose(&mut self, from: sg_engine::math::Vec2, to: sg_engine::math::Vec2, kind: crate::events::Missile, hit: bool) {
        let z0 = self.ground_z(from) + 0.12;
        let z1 = self.ground_z(to) + if hit { 0.07 } else { 0.0 };
        self.events.push(crate::world::Event::Missile { from: sg_engine::math::Vec3::from2(from, z0), to: sg_engine::math::Vec3::from2(to, z1), kind, hit });
    }

    /// How high the ground stands at `p`, as it's drawn.
    pub fn ground_z(&self, p: sg_engine::math::Vec2) -> f32 {
        self.terrain.height_at(p).max(0.0) * crate::render::LAND_Z
    }

    /// Pick a fruit off tree `prop` into your pack.
    pub fn pick_fruit(&mut self, prop: usize) -> Result<String, String> {
        let f = self.land.fruit.get(&prop).ok_or("No fruit grows on that tree")?;
        if f.left == 0 {
            return Err(format!("It's picked bare: more {} ripen in a few minutes", if f.fruit == Thing::Apple { "apples" } else { "coconuts" }));
        }
        if let Some(why) = self.captain.pack.refuse(f.fruit) {
            return Err(why);
        }
        let now = self.tick;
        let t = self.land.pick_fruit(prop, now).unwrap();
        self.captain.pack.add(t);
        self.gain_exp(2);
        let left = self.land.fruit.get(&prop).map(|f| f.left).unwrap_or(0);
        Ok(format!("You pick {} ({} left on the tree)", if t == Thing::Apple { "an apple" } else { "a coconut" }, left))
    }
}

/// Put what's made on the captain, or say why it won't go.
pub(crate) fn put(pack: &mut crate::forage::Pack, m: Make) -> Result<(), String> {
    match m {
        Make::Thing(t, n) => {
            for _ in 0..n {
                if let Some(why) = pack.refuse(t) {
                    return Err(why);
                }
                pack.slots.push(t);
            }
        }
        Make::Bag(b) => pack.bag = Some(b),
        Make::Arrows(n) => pack.quiver += n,
        Make::Armor(a) => pack.armor = Some(a),
        Make::Headdress => {
            pack.headdress = true;
            pack.headdress_on = true;
        }
        Make::Glass(t) => pack.glass = t,
        // put up on the ground, not carried (`World::make_craft`)
        Make::Station(_) | Make::Plot => {}
    }
    Ok(())
}
