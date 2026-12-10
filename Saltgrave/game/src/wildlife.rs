//! The beasts on the islands: one row per kind in [`BEASTS`].
//!
//! Each row says how tough the beast is, how it moves, what ground it keeps to, what a kill
//! drops into your pack (meat, hides, furs and the special skins the Tannery cures), and, for
//! the bigger game, which countries it roams and how thick on the ground it is.
//!
//! - The **common herds** (goats, boar, crabs, turtles, deer) come with every island, drawn by
//!   `forage::Land::generate` from the beasts whose `herd` lists the island's country.
//! - The **big game** each roams its own biomes (`roams: Some(..)`) and is laid after
//!   everything else, from its own dice, so adding a row never moves anything already in the
//!   world: bears, wolves and wild oxen in the north and the temperate isles, elk and seals in
//!   the north, crocodiles and jaguars in the tropics, monitor lizards in the dry and volcanic
//!   scrub, hyenas in the dry country.
//!
//! Each beast has a [`Temper`]: **timid** ones only ever run; **wary** ones run first and fight
//! back when you hurt them or corner them; **fierce** ones (bears, wolves, jaguars, crocodiles,
//! hyenas) come for you on sight. And most beasts hold a patch of ground round their home
//! (their [`Guard`]): walk onto it and they don't bolt, they stand, threaten you and then charge,
//! and see you off it. Only the true prey (deer, monitor lizards, sea turtles) always run. The
//! animal AI itself is `forage::Land::roam`; a beast's bite
//! comes off your health ashore (`World::beasts_bite`), the same health the Cyclops knocks
//! about.
//!
//! To add a beast: a [`Beast`] variant, one row in [`BEASTS`] (in enum order: a test checks),
//! its look in `render/models/people.rs` (`draw_animal`) and its voice in
//! `audio/creatures.rs` (`voice`). Both of those are `match`es with no catch-all, so the
//! compiler points you at them. Where it lives, how it fights, what it drops, what it does to
//! you and how its blow sounds all come from the row.

use crate::atlas::{Biome, Tier};
use crate::forage::{Animal, Thing};
use crate::landscape::Zone;
use crate::terrain::Terrain;
use sg_engine::math::v2;
use sg_engine::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Beast {
    Goat,
    Boar,
    Crab,
    /// Sea turtles hauled out on warm beaches: slow, and a lot of meat.
    Turtle,
    /// Red deer in the temperate and northern woods: skittish and quick.
    Deer,
    /// Brown bears in the northern and temperate woods: tough, and the most fur on any beast.
    Bear,
    /// Seals hauled out on cold beaches: slow ashore. Their skin tans to leather without bark.
    Seal,
    /// Wild oxen (aurochs) grazing the open meadows: a lot of hide and meat.
    Ox,
    /// Crocodiles in the tropical marshes and on the river beaches: tough scaled hide.
    Crocodile,
    /// Monitor lizards in the dry and volcanic scrub: quick, and a strip of scaled hide.
    Lizard,
    /// Grey wolves in the northern and temperate woods: they hunt in packs, and come for you.
    Wolf,
    /// Jaguars in the tropical jungle: lie up in cover and spring when you come near.
    Jaguar,
    /// Elk (moose) in the northern woods and bogs: shy, but a cornered or wounded bull is deadly.
    Elk,
    /// Hyenas in the dry scrub: run in packs and will rush anyone who strays among them.
    Hyena,
}

/// How a beast meets you (the animal AI in `forage::Land::roam`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Temper {
    /// Runs from you and never turns, whatever you do to it (sea turtles).
    Timid,
    /// Runs first. Turns and fights when you hurt it or snare it, or when it's run itself into
    /// a corner; breaks off again when it's badly hurt and has somewhere to run.
    Wary,
    /// Comes for you as soon as you come within its `sight`, and fights to the death. Gives up
    /// once you've got well away or it's strayed too far from home.
    Fierce,
}

/// The patch of ground a beast holds, and how it sees off whoever walks into it.
///
/// Inside its territory (you within `territory` of its home) a beast doesn't bolt when you come
/// close: once you're within `warn` of it, it stands its ground, faces you and makes its threat
/// (*"The wild ox bellows and lowers its horns."*). Back off and it settles. Come on within
/// `charge`, or stand about for [`BRISTLE_TICKS`], and it charges, and chases you until you're
/// out of its ground (a fierce one, as ever, until you're well away). Outside its territory it
/// keeps its [`Temper`]: a wary beast away from home runs from you.
///
/// `warn == charge` is a beast that gives no warning (the jaguar springs from cover).
#[derive(Clone, Copy, Debug)]
pub struct Guard {
    /// How far round its home it holds.
    pub territory: f32,
    /// How close you can come, inside its territory, before it stands and threatens you.
    pub warn: f32,
    /// How close you can come before it charges.
    pub charge: f32,
    /// What it does when it threatens you: "The bear *rears up and roars*."
    pub threat: &'static str,
}

/// Where a big-game beast roams, and how many there are to an island.
#[derive(Clone, Copy, Debug)]
pub struct Roams {
    /// The countries it lives in.
    pub biomes: &'static [Biome],
    /// Beasts per unit of island area (radius squared), rounded ...
    pub per_area: f32,
    /// ... and no more than this to an island.
    pub max: usize,
}

/// Everything the game knows about one kind of beast. One row per beast in [`BEASTS`].
#[derive(Clone, Copy, Debug)]
pub struct BeastDef {
    pub beast: Beast,
    pub name: &'static str,
    /// Blows (of 1 damage) it takes to bring down.
    pub hp: u8,
    /// (wandering, fleeing) speed in world units a tick; you run at 0.3.
    pub speed: (f32, f32),
    /// How close you can get before it bolts (or, if it's [`Temper::Fierce`], squares up).
    pub wary: f32,
    /// Whether it runs, fights back, or comes for you.
    pub temper: Temper,
    /// Health a bite, kick or goring takes off you (out of `cyclops::YOU_HP`, before armor).
    /// 0: it has no fight in it.
    pub bite: f32,
    /// Fierce beasts: how close you can come before it charges (0 for the rest).
    pub sight: f32,
    /// When one turns on you, the rest of its kind close by join in.
    pub pack: bool,
    /// The ground height it keeps between.
    pub height: (f32, f32),
    /// The kinds of ground it ranges over on a Deep island (hubs aren't zoned).
    pub zones: &'static [Zone],
    /// What a kill drops into the pack, in this order, as far as it fits.
    pub drops: &'static [(Thing, u8)],
    /// Big game: where it roams. `None` for the common herds.
    pub roams: Option<Roams>,
    /// The common herds: the countries whose islands it comes with, and its share of each
    /// island's herd there (out of the shares of every beast listed for that country). Empty
    /// for big game. Every island is laid with at least one herd beast for its country (a test
    /// checks).
    pub herd: &'static [(Biome, u8)],
    /// The ground round its home it holds, and how it meets you there (see [`Guard`]).
    /// `None`: it's prey, and only ever runs until you hurt or corner it.
    pub guard: Option<Guard>,
    /// What it does to you, in the message when it lands one: "The bear *mauls* you!"
    pub verb: &'static str,
    /// What that sounds like (`audio::creatures::blow`).
    pub blow: Blow,
}

/// How a beast's blow lands, for its sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blow {
    /// Jaws snapping shut: bears, wolves, big cats, crocodiles.
    Jaws,
    /// Hooves and a heavy body: the grazers and the boar.
    Hooves,
    /// A pinch.
    Pincers,
}

pub const BEAST_COUNT: usize = 14;

/// Every beast, in [`Beast`] order.
pub const BEASTS: [BeastDef; BEAST_COUNT] = [
    BeastDef {
        beast: Beast::Goat,
        guard: Some(Guard { territory: 1.5, warn: 0.7, charge: 0.35, threat: "lowers its horns at you" }),
        herd: &[(Biome::Temperate, 1), (Biome::Boreal, 1), (Biome::Volcanic, 1), (Biome::Arid, 1)],
        verb: "charges into",
        blow: Blow::Hooves,
        name: "goat",
        hp: 2,
        speed: (0.035, 0.22),
        wary: 0.9,
        temper: Temper::Wary,
        bite: 4.0,
        sight: 0.0,
        pack: false,
        height: (0.08, 0.9),
        zones: &[Zone::Highland, Zone::Heath, Zone::Scrub, Zone::Ash, Zone::Peak, Zone::Meadow],
        drops: &[(Thing::Meat, 2), (Thing::Hide, 1), (Thing::Fur, 1)],
        roams: None,
    },
    BeastDef {
        beast: Beast::Boar,
        guard: Some(Guard { territory: 2.0, warn: 1.2, charge: 0.6, threat: "squeals and paws the ground" }),
        herd: &[(Biome::Temperate, 1), (Biome::Tropical, 1), (Biome::Boreal, 1)],
        verb: "gores",
        blow: Blow::Hooves,
        name: "boar",
        hp: 3,
        speed: (0.03, 0.18),
        wary: 0.9,
        temper: Temper::Wary,
        bite: 7.0,
        sight: 0.0,
        pack: false,
        height: (0.08, 0.9),
        zones: &[Zone::Woods, Zone::Jungle, Zone::Marsh, Zone::Meadow],
        drops: &[(Thing::Meat, 3), (Thing::Hide, 1)],
        roams: None,
    },
    BeastDef {
        beast: Beast::Crab,
        guard: Some(Guard { territory: 0.8, warn: 0.5, charge: 0.32, threat: "raises its claws" }),
        herd: &[(Biome::Temperate, 1), (Biome::Tropical, 2), (Biome::Volcanic, 1), (Biome::Arid, 1)],
        verb: "pinches",
        blow: Blow::Pincers,
        name: "crab",
        hp: 1,
        speed: (0.015, 0.07),
        wary: 0.9,
        temper: Temper::Wary,
        bite: 2.0,
        sight: 0.0,
        pack: false,
        height: (0.02, 0.2),
        zones: &[Zone::Beach, Zone::Dunes, Zone::Marsh],
        drops: &[(Thing::Meat, 1)],
        roams: None,
    },
    BeastDef {
        beast: Beast::Turtle,
        guard: None,
        herd: &[(Biome::Tropical, 1), (Biome::Volcanic, 1), (Biome::Arid, 1)],
        verb: "bites",
        blow: Blow::Jaws,
        name: "sea turtle",
        hp: 4,
        speed: (0.008, 0.03),
        wary: 0.9,
        temper: Temper::Timid,
        bite: 0.0,
        sight: 0.0,
        pack: false,
        height: (0.02, 0.16),
        zones: &[Zone::Beach, Zone::Dunes],
        drops: &[(Thing::Meat, 4)],
        roams: None,
    },
    BeastDef {
        beast: Beast::Deer,
        guard: None,
        herd: &[(Biome::Temperate, 1), (Biome::Boreal, 2)],
        verb: "charges into",
        blow: Blow::Hooves,
        name: "deer",
        hp: 2,
        speed: (0.03, 0.28),
        wary: 1.6,
        temper: Temper::Wary,
        bite: 4.0,
        sight: 0.0,
        pack: false,
        height: (0.12, 0.9),
        zones: &[Zone::Woods, Zone::Meadow, Zone::Heath],
        drops: &[(Thing::Meat, 3), (Thing::Hide, 2), (Thing::Fur, 1)],
        roams: None,
    },
    // ---------------------------------------------------------------- big game
    BeastDef {
        beast: Beast::Bear,
        guard: Some(Guard { territory: 3.0, warn: 2.6, charge: 1.5, threat: "rears up and roars" }),
        herd: &[],
        verb: "mauls",
        blow: Blow::Jaws,
        name: "bear",
        hp: 6,
        speed: (0.022, 0.2),
        wary: 0.8,
        temper: Temper::Fierce,
        bite: 14.0,
        sight: 1.5,
        pack: false,
        height: (0.12, 0.95),
        zones: &[Zone::Woods, Zone::Highland, Zone::Heath],
        drops: &[(Thing::Meat, 5), (Thing::Hide, 2), (Thing::Fur, 3)],
        roams: Some(Roams { biomes: &[Biome::Boreal, Biome::Temperate], per_area: 0.006, max: 4 }),
    },
    BeastDef {
        beast: Beast::Seal,
        guard: Some(Guard { territory: 1.2, warn: 0.7, charge: 0.4, threat: "barks and rears up" }),
        herd: &[],
        verb: "bites",
        blow: Blow::Jaws,
        name: "seal",
        hp: 3,
        speed: (0.008, 0.045),
        wary: 0.9,
        temper: Temper::Wary,
        bite: 4.0,
        sight: 0.0,
        pack: false,
        height: (0.02, 0.16),
        zones: &[Zone::Beach, Zone::Dunes],
        drops: &[(Thing::Meat, 3), (Thing::Sealskin, 2)],
        roams: Some(Roams { biomes: &[Biome::Boreal], per_area: 0.02, max: 8 }),
    },
    BeastDef {
        beast: Beast::Ox,
        guard: Some(Guard { territory: 2.5, warn: 1.6, charge: 0.9, threat: "bellows and lowers its horns" }),
        herd: &[],
        verb: "charges into",
        blow: Blow::Hooves,
        name: "wild ox",
        hp: 5,
        speed: (0.025, 0.2),
        wary: 1.1,
        temper: Temper::Wary,
        bite: 10.0,
        sight: 0.0,
        pack: false,
        height: (0.08, 0.8),
        zones: &[Zone::Meadow, Zone::Heath, Zone::Highland],
        drops: &[(Thing::Meat, 5), (Thing::Hide, 3)],
        roams: Some(Roams { biomes: &[Biome::Temperate, Biome::Boreal], per_area: 0.012, max: 8 }),
    },
    BeastDef {
        beast: Beast::Crocodile,
        guard: Some(Guard { territory: 1.6, warn: 1.4, charge: 0.9, threat: "hisses, jaws agape" }),
        herd: &[],
        verb: "bites",
        blow: Blow::Jaws,
        name: "crocodile",
        hp: 5,
        speed: (0.01, 0.13),
        wary: 0.7,
        temper: Temper::Fierce,
        bite: 16.0,
        sight: 0.9,
        pack: false,
        height: (0.02, 0.3),
        zones: &[Zone::Marsh, Zone::Beach, Zone::Jungle],
        drops: &[(Thing::Meat, 3), (Thing::ScaledHide, 2)],
        roams: Some(Roams { biomes: &[Biome::Tropical], per_area: 0.01, max: 5 }),
    },
    BeastDef {
        beast: Beast::Lizard,
        guard: None,
        herd: &[],
        verb: "bites",
        blow: Blow::Jaws,
        name: "monitor lizard",
        hp: 2,
        speed: (0.03, 0.25),
        wary: 1.2,
        temper: Temper::Wary,
        bite: 4.0,
        sight: 0.0,
        pack: false,
        height: (0.05, 0.9),
        zones: &[Zone::Scrub, Zone::Dunes, Zone::Ash, Zone::Highland],
        drops: &[(Thing::Meat, 1), (Thing::ScaledHide, 1)],
        roams: Some(Roams { biomes: &[Biome::Arid, Biome::Volcanic], per_area: 0.015, max: 8 }),
    },
    BeastDef {
        beast: Beast::Wolf,
        guard: Some(Guard { territory: 3.5, warn: 3.0, charge: 1.8, threat: "snarls, hackles up" }),
        herd: &[],
        verb: "bites",
        blow: Blow::Jaws,
        name: "wolf",
        hp: 3,
        speed: (0.03, 0.26),
        wary: 1.0,
        temper: Temper::Fierce,
        bite: 8.0,
        sight: 1.8,
        pack: true,
        height: (0.1, 0.95),
        zones: &[Zone::Woods, Zone::Heath, Zone::Highland, Zone::Meadow],
        drops: &[(Thing::Meat, 2), (Thing::Hide, 1), (Thing::Fur, 2)],
        roams: Some(Roams { biomes: &[Biome::Boreal, Biome::Temperate], per_area: 0.01, max: 6 }),
    },
    BeastDef {
        beast: Beast::Jaguar,
        guard: Some(Guard { territory: 2.2, warn: 2.0, charge: 2.0, threat: "" }),
        herd: &[],
        verb: "bites",
        blow: Blow::Jaws,
        name: "jaguar",
        hp: 4,
        speed: (0.025, 0.28),
        wary: 1.0,
        temper: Temper::Fierce,
        bite: 12.0,
        sight: 1.3,
        pack: false,
        height: (0.05, 0.9),
        zones: &[Zone::Jungle, Zone::Woods, Zone::Marsh],
        drops: &[(Thing::Meat, 2), (Thing::Hide, 1), (Thing::Fur, 2)],
        roams: Some(Roams { biomes: &[Biome::Tropical], per_area: 0.006, max: 3 }),
    },
    BeastDef {
        beast: Beast::Elk,
        guard: Some(Guard { territory: 2.5, warn: 1.6, charge: 0.9, threat: "snorts and swings its antlers" }),
        herd: &[],
        verb: "charges into",
        blow: Blow::Hooves,
        name: "elk",
        hp: 5,
        speed: (0.025, 0.24),
        wary: 1.4,
        temper: Temper::Wary,
        bite: 12.0,
        sight: 0.0,
        pack: false,
        height: (0.05, 0.9),
        zones: &[Zone::Woods, Zone::Marsh, Zone::Heath],
        drops: &[(Thing::Meat, 6), (Thing::Hide, 3), (Thing::Fur, 1)],
        roams: Some(Roams { biomes: &[Biome::Boreal], per_area: 0.008, max: 4 }),
    },
    BeastDef {
        beast: Beast::Hyena,
        guard: Some(Guard { territory: 3.0, warn: 2.4, charge: 1.2, threat: "whoops and circles" }),
        herd: &[],
        verb: "bites",
        blow: Blow::Jaws,
        name: "hyena",
        hp: 3,
        speed: (0.03, 0.25),
        wary: 1.0,
        temper: Temper::Fierce,
        bite: 7.0,
        sight: 1.2,
        pack: true,
        height: (0.05, 0.9),
        zones: &[Zone::Scrub, Zone::Dunes, Zone::Highland, Zone::Ash],
        drops: &[(Thing::Meat, 2), (Thing::Hide, 1), (Thing::Fur, 1)],
        roams: Some(Roams { biomes: &[Biome::Arid], per_area: 0.01, max: 6 }),
    },
];

/// Every beast, in [`Beast`] order.
pub const ALL_BEASTS: [Beast; BEAST_COUNT] = {
    let mut out = [Beast::Goat; BEAST_COUNT];
    let mut k = 0;
    while k < BEAST_COUNT {
        out[k] = BEASTS[k].beast;
        k += 1;
    }
    out
};

/// The common herd beasts for an island of this country, each listed as many times as its
/// share (in [`BEASTS`] order). An island's herd is drawn from this list.
pub fn herd_for(biome: Biome) -> Vec<Beast> {
    let mut out = Vec::new();
    for def in &BEASTS {
        for &(b, n) in def.herd {
            if b == biome {
                out.extend(std::iter::repeat_n(def.beast, n as usize));
            }
        }
    }
    out
}

impl Beast {
    /// This beast's row in [`BEASTS`].
    #[inline]
    pub fn def(self) -> &'static BeastDef {
        &BEASTS[self as usize]
    }
    pub fn name(self) -> &'static str {
        self.def().name
    }
    pub fn hp(self) -> u8 {
        self.def().hp
    }
    /// How many of `t` a kill drops.
    pub fn drops(self, t: Thing) -> usize {
        self.def().drops.iter().filter(|(d, _)| *d == t).map(|&(_, n)| n as usize).sum()
    }
    /// Furs off a kill (pelts with the hair on).
    pub fn fur(self) -> usize {
        self.drops(Thing::Fur)
    }
    /// Hides off a kill: what bags are sewn from.
    pub fn hide(self) -> usize {
        self.drops(Thing::Hide)
    }
    pub fn meat(self) -> usize {
        self.drops(Thing::Meat)
    }
    /// (wandering, fleeing) in world units a tick.
    pub fn speed(self) -> (f32, f32) {
        self.def().speed
    }
    /// Whether it ranges over this kind of ground.
    pub fn likes(self, z: Zone) -> bool {
        self.def().zones.contains(&z)
    }
    /// Whether it can stand at this ground height.
    pub fn habitable(self, h: f32) -> bool {
        let (lo, hi) = self.def().height;
        h > lo && h < hi
    }
}

/// Beasts before this index share the original big-game dice (see [`lay_big_game`]).
const OLD_DICE: usize = 10;

/// Lay the big game (every row with `roams`) over the Deep islands. Uses its own dice, after
/// everything else on the land is laid, so nothing already in the world moves.
pub fn lay_big_game(t: &Terrain, seed: u64) -> Vec<Animal> {
    let mut rng = Rng::new(seed ^ 0xb16_9a3e);
    let mut out = Vec::new();
    // the first ten beasts share the old dice, so their herds lie where they always did; every
    // beast after them rolls its own, so a new row never moves one already in the world
    let mut late: Vec<Rng> = BEASTS.iter().enumerate().map(|(k, _)| Rng::new(seed ^ 0xb16_9a3e ^ (k as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15))).collect();
    for (ii, isl) in t.islands.iter().enumerate() {
        if matches!(isl.kind, Tier::Rock | Tier::Hub) {
            continue;
        }
        let area = isl.radius * isl.radius;
        for (k, def) in BEASTS.iter().enumerate() {
            let Some(r) = def.roams else { continue };
            let rng = if k < OLD_DICE { &mut rng } else { &mut late[k] };
            if !r.biomes.contains(&isl.biome) {
                continue;
            }
            let count = ((area * r.per_area).round() as usize).min(r.max);
            let mut placed = 0;
            for _ in 0..count * 30 {
                if placed >= count {
                    break;
                }
                let a = rng.range_f(0.0, std::f32::consts::TAU);
                let p = isl.center + v2(a.cos(), a.sin()) * rng.range_f(0.1, 1.2) * isl.radius;
                if def.beast.habitable(t.height_at(p)) && t.island_at(p) == Some(ii) && def.beast.likes(t.zone_at(p)) {
                    out.push(Animal::new(def.beast, ii, p, a));
                    placed += 1;
                }
            }
        }
    }
    out
}

// ------------------------------------------------------------------------------ animal AI

/// Ticks a beast keeps fighting after you last hurt it, or a fierce one after it last saw
/// you close (~7 s); each bite renews it too.
pub const FURY_TICKS: u64 = 12;
/// How close a beast has to be to bite you.
pub const BITE_REACH: f32 = 0.3;
/// Ticks between one bite and the next (1.8 s).
pub const BITE_EVERY: u8 = 3;
/// A beast that's just turned on you takes this long before its first bite: your warning.
pub const FIRST_BITE: u8 = 2;
/// A beast in a fight won't chase you further than this from where it lives ...
pub const LEASH: f32 = 5.0;
/// ... nor keep on once you're this far off.
pub const GIVE_UP: f32 = 3.5;
/// The rest of a pack this close join a fight one of them has started.
pub const PACK_R: f32 = 2.5;
/// Its flight blocked this many ticks running, a wary beast is cornered and turns on you.
pub const CORNERED: u8 = 2;
/// Ticks a beast stands its ground threatening you, inside its territory, before it charges
/// (~2.4 s): long enough to see it and back off.
pub const BRISTLE_TICKS: u8 = 4;
/// A beast that charged you off its ground breaks off once you're this many times its
/// territory from its home.
pub const SEEN_OFF: f32 = 1.4;

/// Something a beast did to you this tick, for the world to act on (`World::beasts_bite`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Brawl {
    /// Beast `i` has turned on you: `charge` if it came for you on sight (a fierce beast or
    /// its pack), else it's fighting back (hurt, snared or cornered).
    Turns { i: usize, charge: bool },
    /// Beast `i` bit, kicked or gored you for this much (before armor).
    Bites { i: usize, dmg: f32 },
    /// Beast `i` is standing its ground at you: you've walked into its territory ([`Guard`]).
    Warns { i: usize },
}

impl Beast {
    pub fn temper(self) -> Temper {
        self.def().temper
    }
    /// Whether it ever fights (timid beasts and those with no bite only run).
    pub fn fights(self) -> bool {
        self.def().temper != Temper::Timid && self.def().bite > 0.0
    }
}

fn heading_to(d: sg_engine::math::Vec2) -> f32 {
    d.x.atan2(-d.y)
}

impl crate::forage::Land {
    /// Turn beast `i` on you: you hurt it or snared it. Timid beasts never turn.
    pub fn provoke(&mut self, i: usize, now: u64) {
        let a = &mut self.animals[i];
        if !a.kind.fights() || a.dead_until.is_some() {
            return;
        }
        if !a.fighting(now) {
            a.bite_cd = FIRST_BITE;
            self.brawl.push(Brawl::Turns { i, charge: false });
        }
        // hurt, it fights you for that, not just to see you off its ground
        a.defending = false;
        a.bristle = 0;
        a.fury_until = Some(now + FURY_TICKS);
    }

    /// Settle every beast: you've been knocked flat, or gone.
    pub fn calm(&mut self) {
        for a in &mut self.animals {
            a.fury_until = None;
            a.stuck = 0;
            a.bristle = 0;
            a.defending = false;
        }
    }

    /// Beasts fighting you now.
    pub fn fighting(&self, now: u64) -> impl Iterator<Item = usize> + '_ {
        (0..self.animals.len()).filter(move |&i| self.animals[i].fighting(now))
    }

    /// One tick of the animal AI. Every beast wanders and grazes near home until you come
    /// close; then, by its [`Temper`]:
    /// - a **fierce** beast that sees you (within its `sight`) charges, and bites when it's
    ///   in reach, until you get well away or it has strayed too far from home;
    /// - a **wary** or **timid** beast runs. A wary one turns and fights when you hurt or
    ///   snare it (`provoke`) or when its flight is blocked ([`CORNERED`]), and breaks off
    ///   to run again once it's badly hurt and has room;
    /// - pack beasts (wolves, hyenas) all join in when one of them turns.
    ///
    /// The Cyclops-eye headdress (`dread`) cows them all: within it everything runs, unless
    /// it's cornered.
    pub(crate) fn roam(&mut self, t: &Terrain, now: u64) {
        let rng = &mut self.rng;
        let you = self.walker_at;
        let dread = self.dread;
        for i in 0..self.animals.len() {
            let a = &mut self.animals[i];
            a.prev = a.pos;
            if let Some(until) = a.dead_until {
                if now >= until {
                    a.dead_until = None;
                    a.hp = a.kind.hp();
                    a.pos = a.home;
                    a.prev = a.home;
                    a.snared_until = None;
                    a.fury_until = None;
                    a.stuck = 0;
                    a.bristle = 0;
                    a.defending = false;
                }
                continue;
            }
            a.bite_cd = a.bite_cd.saturating_sub(1);
            let def = a.kind.def();
            let near = you.map(|y| (y, y.dist(a.pos)));
            let dreaded = near.is_some_and(|(_, d)| d < dread);
            // you've walked onto its ground: it stands and threatens you, then charges
            let trespass = match (def.guard, near) {
                (Some(g), Some((y, d))) if a.kind.fights() && !dreaded && !a.fighting(now) && y.dist(a.home) < g.territory && d < g.warn => Some((g, y, d)),
                _ => None,
            };
            match trespass {
                Some((g, y, d)) => {
                    a.bristle = a.bristle.saturating_add(1);
                    if d < g.charge || a.bristle > BRISTLE_TICKS {
                        a.bristle = 0;
                        a.defending = true;
                        a.bite_cd = FIRST_BITE;
                        a.fury_until = Some(now + FURY_TICKS);
                        self.brawl.push(Brawl::Turns { i, charge: true });
                    } else {
                        if a.bristle == 1 {
                            self.brawl.push(Brawl::Warns { i });
                        }
                        a.heading = heading_to(y - a.pos);
                        a.stuck = 0;
                        continue;
                    }
                }
                None => a.bristle = 0,
            }
            // a fierce beast comes for you once you're within its sight
            if let Some((_, d)) = near {
                if def.temper == Temper::Fierce && !dreaded && d < def.sight && a.pos.dist(a.home) < LEASH {
                    if !a.fighting(now) {
                        a.bite_cd = FIRST_BITE;
                        self.brawl.push(Brawl::Turns { i, charge: true });
                    }
                    a.fury_until = Some(now + FURY_TICKS);
                }
            }
            // ... and lets you go when you're gone, it's strayed too far, it's cowed, or (a
            // wary one) it's had enough and has somewhere to run
            if a.fighting(now) {
                let cornered = a.stuck >= CORNERED;
                let gone = near.is_none_or(|(_, d)| d > GIVE_UP);
                let strayed = a.pos.dist(a.home) > LEASH;
                let cowed = dreaded && !cornered;
                let spent = def.temper == Temper::Wary && (a.hp as u32) * 3 <= def.hp as u32 && !cornered;
                // a wary beast seeing you off its ground lets you go once you're off it
                let seen_off =
                    a.defending && def.temper != Temper::Fierce && def.guard.is_some_and(|g| near.is_none_or(|(y, _)| y.dist(a.home) > g.territory * SEEN_OFF));
                if gone || strayed || cowed || spent || seen_off {
                    a.fury_until = None;
                    a.stuck = 0;
                    a.defending = false;
                }
            }
            let (amble, flee) = a.kind.speed();
            if a.fighting(now) {
                let (y, d) = near.expect("fighting only while you're about");
                a.heading = heading_to(y - a.pos);
                if d <= BITE_REACH {
                    if a.bite_cd == 0 {
                        self.brawl.push(Brawl::Bites { i, dmg: def.bite });
                        a.bite_cd = BITE_EVERY;
                        a.fury_until = Some(now + FURY_TICKS);
                    }
                    continue;
                }
                if a.snared(now) {
                    continue;
                }
                // close in, edging round what's in the way
                let step = flee.min(d - BITE_REACH * 0.8);
                for off in [0.0f32, 0.6, -0.6, 1.2, -1.2] {
                    let next = a.pos + sg_engine::math::angle_vec(a.heading + off) * step;
                    if a.kind.habitable(t.height_at(next)) {
                        a.pos = next;
                        break;
                    }
                }
                continue;
            }
            if a.snared(now) {
                continue;
            }
            let wary = def.wary.max(dread);
            let scared = near.filter(|&(_, d)| d < wary).map(|(y, _)| y);
            let speed = if let Some(y) = scared {
                let away = a.pos - y;
                a.heading = away.x.atan2(-away.y) + rng.range_f(-0.4, 0.4);
                flee
            } else {
                a.stuck = 0;
                if a.timer == 0 {
                    a.timer = rng.range_i(4, 14) as u16;
                    a.heading += rng.range_f(-1.2, 1.2);
                    // drift back toward home ground
                    if a.pos.dist(a.home) > 3.0 {
                        let h = a.home - a.pos;
                        a.heading = h.x.atan2(-h.y);
                    }
                }
                a.timer -= 1;
                if a.timer % 3 == 0 {
                    0.0 // grazing
                } else {
                    amble
                }
            };
            if speed == 0.0 {
                continue;
            }
            let next = a.pos + sg_engine::math::angle_vec(a.heading) * speed;
            if a.kind.habitable(t.height_at(next)) {
                a.pos = next;
                a.stuck = 0;
            } else {
                a.heading += std::f32::consts::PI * rng.range_f(0.6, 1.4);
                if scared.is_some() {
                    a.stuck = a.stuck.saturating_add(1);
                    // run into a corner with you on its heels: it turns
                    if a.stuck >= CORNERED && a.kind.fights() {
                        a.defending = false;
                        a.bite_cd = FIRST_BITE;
                        a.fury_until = Some(now + FURY_TICKS);
                        self.brawl.push(Brawl::Turns { i, charge: false });
                    }
                }
            }
        }
        // a pack fights together
        let turned: Vec<(Beast, sg_engine::math::Vec2)> = self
            .brawl
            .iter()
            .filter_map(|b| match *b {
                Brawl::Turns { i, .. } if self.animals[i].kind.def().pack => Some((self.animals[i].kind, self.animals[i].pos)),
                _ => None,
            })
            .collect();
        for (kind, at) in turned {
            for j in 0..self.animals.len() {
                let b = &mut self.animals[j];
                if b.kind == kind && b.dead_until.is_none() && !b.fighting(now) && b.pos.dist(at) < PACK_R {
                    b.bite_cd = FIRST_BITE;
                    b.fury_until = Some(now + FURY_TICKS);
                    self.brawl.push(Brawl::Turns { i: j, charge: true });
                }
            }
        }
    }
}

impl crate::world::World {
    /// Act on what the beasts did this tick (`Land::roam`, `Land::provoke`): a warning when one
    /// turns on you, and its bites off your health ashore (the same health the Cyclops knocks
    /// about; armor helps, and at nothing you're knocked out and come to by your boat).
    pub(crate) fn beasts_bite(&mut self) {
        use crate::world::MsgKind;
        let brawl = std::mem::take(&mut self.land.brawl);
        let ashore = self.land.walker_at.is_some();
        let mut told: Vec<Beast> = Vec::new();
        let knockouts = self.giants.knockouts;
        for b in brawl {
            // knocked flat: the rest of this tick's bites miss you
            if self.giants.knockouts != knockouts {
                break;
            }
            match b {
                Brawl::Turns { i, charge } => {
                    let kind = self.land.animals[i].kind;
                    if !ashore || told.contains(&kind) {
                        continue;
                    }
                    told.push(kind);
                    let text = match (charge, kind.def().pack) {
                        (true, true) => format!("A {} snarls, and the pack comes for you!", kind.name()),
                        (true, false) => format!("A {} has seen you, and comes for you!", kind.name()),
                        (false, _) => format!("The {} turns on you!", kind.name()),
                    };
                    self.msg(text, MsgKind::Bad);
                }
                Brawl::Warns { i } => {
                    let kind = self.land.animals[i].kind;
                    let Some(g) = kind.def().guard else { continue };
                    if !ashore || told.contains(&kind) || g.threat.is_empty() {
                        continue;
                    }
                    told.push(kind);
                    let text = format!("The {} {}. Back off!", kind.name(), g.threat);
                    self.msg(text, MsgKind::Bad);
                }
                Brawl::Bites { i, dmg } => {
                    // (out of the water's reach: you're swimming off, or back aboard)
                    let Some(me) = self.land.walker_at else { continue };
                    if self.giants.you_hp <= 0.0 {
                        continue;
                    }
                    let kind = self.land.animals[i].kind;
                    self.hits_you(dmg, &format!("The {} {} you!", kind.name(), kind.def().verb), me);
                }
            }
        }
    }
}
