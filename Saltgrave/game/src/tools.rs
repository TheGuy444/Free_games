//! Tools wear out: every axe, pick, blade, spear and bow has so many uses in it ([`TOOLS`]),
//! shown as a bar under it in the pack. Each swing or shot takes one; at zero it shatters and
//! is gone, and you make another.
//!
//! The ladder runs wood, stone, iron, steel: a wooden tool is a branch and twine and breaks
//! soon, a stone one lasts longer, metal far longer. Better tools also work better: axes in
//! [`AXES`] fell faster, picks in `mining::PICKS` open harder veins.
//!
//! Wear is kept on the one of each kind you're using (`Pack::wear`): carry a spare and it
//! comes out fresh when the first one breaks. To give a new thing wear, add a row to
//! [`TOOLS`].

use crate::forage::{Pack, Thing};
use crate::items::Item;
use crate::skills::Skill;
use crate::world::{Event, MsgKind, World};

/// One kind of tool and the uses in it.
#[derive(Clone, Copy, Debug)]
pub struct ToolDef {
    pub thing: Thing,
    /// Swings, strikes or shots before it shatters.
    pub uses: u32,
}

/// Everything that wears, roughly wood, stone, iron, steel.
pub const TOOLS: [ToolDef; 10] = [
    ToolDef { thing: Thing::WoodAxe, uses: 30 },
    ToolDef { thing: Thing::WoodPick, uses: 30 },
    ToolDef { thing: Thing::StoneAxe, uses: 80 },
    ToolDef { thing: Thing::StonePick, uses: 80 },
    ToolDef { thing: Thing::Spear, uses: 60 },
    ToolDef { thing: Thing::Bow, uses: 120 },
    ToolDef { thing: Thing::IronAxe, uses: 200 },
    ToolDef { thing: Thing::IronPick, uses: 200 },
    ToolDef { thing: Thing::Sword, uses: 250 },
    ToolDef { thing: Thing::SteelPick, uses: 400 },
];

/// The uses a fresh one of `t` has, if it wears at all.
pub fn uses(t: Thing) -> Option<u32> {
    TOOLS.iter().find(|d| d.thing == t).map(|d| d.uses)
}

/// One kind of axe, best first in [`AXES`].
#[derive(Clone, Copy, Debug)]
pub struct AxeDef {
    pub thing: Thing,
    /// Chance a swing cuts a log (before Shipwrighting).
    pub bite: f32,
}

pub const AXES: [AxeDef; 3] =
    [AxeDef { thing: Thing::IronAxe, bite: 0.5 }, AxeDef { thing: Thing::StoneAxe, bite: 0.3 }, AxeDef { thing: Thing::WoodAxe, bite: 0.18 }];

pub fn axe_def(t: Thing) -> Option<&'static AxeDef> {
    AXES.iter().find(|a| a.thing == t)
}

impl Pack {
    /// Your best axe (`AXES`, best first).
    pub fn axe(&self) -> Option<Thing> {
        AXES.iter().map(|a| a.thing).find(|&t| self.count(t) > 0)
    }
    /// Uses left in the `t` you'd use next (None: you carry none, or it doesn't wear).
    pub fn uses_left(&self, t: Thing) -> Option<u32> {
        let max = uses(t)?;
        (self.count(t) > 0).then(|| max.saturating_sub(self.wear.get(&t).copied().unwrap_or(0)))
    }
    /// The bar under slot `k`: the share of uses left in the thing there, if it wears. Only the
    /// first of a kind is the one in use; any spare behind it is fresh.
    pub fn slot_wear(&self, k: usize) -> Option<f32> {
        let t = *self.slots.get(k)?;
        let max = uses(t)?;
        let first = self.slots.iter().position(|&s| s == t) == Some(k);
        Some(if first { self.uses_left(t).unwrap_or(max) as f32 / max as f32 } else { 1.0 })
    }
    /// Take one use off the `t` you carry. Returns true if that was its last: it shatters and
    /// is gone from the pack.
    pub fn wear_out(&mut self, t: Thing) -> bool {
        let Some(max) = uses(t) else { return false };
        if self.count(t) == 0 {
            return false;
        }
        let w = self.wear.entry(t).or_insert(0);
        *w += 1;
        if *w < max {
            return false;
        }
        self.wear.remove(&t);
        self.take(t, 1);
        true
    }
}

/// What one swing of an axe at a tree did.
#[derive(Clone, Debug, PartialEq)]
pub struct Chop {
    /// The log it cut, if it bit.
    pub log: Option<Item>,
    /// The tree came down.
    pub felled: bool,
    /// The fruit that came down with it, for good.
    pub fruit: Option<Thing>,
}

impl World {
    /// Use `t` once: it wears, and if that was its last use it shatters and says so.
    pub fn wear_tool(&mut self, t: Thing) {
        if self.captain.pack.wear_out(t) {
            let more = if self.captain.pack.count(t) > 0 { ": you take up your spare" } else { ". Make another" };
            self.events.push(Event::Msg(format!("Your {} shatters{}", t.name().to_lowercase(), more), MsgKind::Bad));
        }
    }

    /// One swing of your best axe at tree `prop`: maybe a log into your pack, and the axe wears.
    pub fn chop(&mut self, prop: usize) -> Result<Chop, String> {
        let axe = self.captain.pack.axe().ok_or("You need an axe to fell a tree")?;
        let kind = self.terrain.props[prop].kind;
        let item = crate::forage::timber(kind).ok_or("That won't give timber")?;
        if let Some(why) = self.captain.pack.refuse(Thing::Goods(item)) {
            return Err(why);
        }
        let bite = axe_def(axe).map(|a| a.bite).unwrap_or(0.3);
        let chance = bite + 0.02 * self.captain.skills.level(Skill::Shipwrighting) as f32;
        let fruit = self.land.fruit.get(&prop).map(|f| f.fruit);
        let now = self.tick;
        let (log, felled) = self.land.chop(prop, now, chance);
        self.wear_tool(axe);
        if log {
            self.captain.pack.add(Thing::Goods(item));
            self.xp(Skill::Logging, 4);
        }
        Ok(Chop { log: log.then_some(item), felled, fruit: if felled { fruit } else { None } })
    }
}
