//! Monsters of the deep. Each one is its own module: when and where it appears, how it hunts,
//! how it can be fought and killed. How they look is `render::monsters`.
//!
//! - `kraken`: rises in the heart of a storm, in open deep water, under the player or a pirate.
//! - `serpent`: hunts at night on calm water: circles, rears up off a beam and strikes.
//! - `cyclops`: a one-eyed giant ashore on the islands: hurls boulders, then trees, at you.
//! - `megalodon`: a shark the length of a sloop that roams the Deep, drawn by blood, fishing
//!   and people in the water; it soaks up broadsides and can sink a whole pirate band.
//! - `ghost_ship`: late at night, horns in the dark, then a ship out of the mist that fires a
//!   couple of volleys (ghost rounds and real iron) at every ship near, and fades.
//!
//! Everything the rest of the game needs to know about a monster is its row in [`MONSTERS`]:
//! its names and chart colour, its settings key and menu text, its dice, where it ticks, how the
//! AI captains answer it (and how that ranks against the others), and the handful of calls
//! the HUD, the music, the spyglass, the chart and the debug panel make on it. Those all loop
//! over the table, so a new monster is its behaviour module, its look in `render::monsters`,
//! and one row here (`docs/ADDING_FEATURES.md` has the whole list).
//!
//! `MonsterCfg` holds the knobs a player (or a debugging dev) can turn from the settings menu.

pub mod cyclops;
pub mod ghost_ship;
pub mod kraken;
pub mod megalodon;
pub mod serpent;

use crate::world::World;
use sg_engine::math::Vec2;

/// Every monster, in the order the table below lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MonsterKind {
    Kraken,
    Serpent,
    Cyclops,
    GhostShip,
    Megalodon,
}

/// Where in `World::step` a monster ticks. Both are in the wild block at the top of the tick,
/// before anyone moves; within a slot they go in table order. (The split is where each one
/// was added, and is kept so a fixed seed plays out exactly as it did.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TickSlot {
    /// Before the blood in the water spreads and the sea life moves.
    BeforeBlood,
    /// After the diver and the reef.
    AfterDiver,
}

/// How the AI captains answer a monster. Every ship evaluates every monster's answer each
/// think (each one runs out the guns that bear on it), and the one with the highest
/// `priority` that wants her decides where she steers and how much sail she carries.
#[derive(Clone, Copy)]
pub struct AiAnswer {
    /// Higher wins the helm. Ties are not allowed (`tests/monster_dice.rs` checks).
    pub priority: u8,
    /// (steer to, sail) if this ship (by index) is in the fight. May set her `ctl_fire`.
    pub fight: fn(&mut World, usize) -> Option<(Vec2, u8)>,
    /// Why it ranks where it does (for the docs and whoever changes it next).
    pub why: &'static str,
}

/// How the debug panel calls a monster up for the player.
#[derive(Clone, Copy)]
pub struct Summon {
    /// It only comes at night: the panel winds the clock on to dark first.
    pub night: bool,
    /// It only comes on calm water: the panel calms the sea round you first.
    pub calm: bool,
    /// It comes for you ashore, not for your ship (the panel won't wait for you to put to sea).
    pub ashore: bool,
    /// It turns back in Crown waters (the panel warns you).
    pub shuns_crown: bool,
    /// Call it up for this ship (the player's), whatever the rules; false if it won't come.
    pub call: fn(&mut World, u32) -> bool,
    /// What the panel says when `call` refuses.
    pub refused: &'static str,
    /// Send it away; false if it isn't up.
    pub banish: fn(&mut World) -> bool,
}

/// One monster: everything the game outside its own module needs.
#[derive(Clone, Copy)]
pub struct MonsterDef {
    pub kind: MonsterKind,
    /// Its name on the debug panel ("Sea serpent").
    pub name: &'static str,
    /// Its tag on the debug chart ("Serpent"), and the tag's colour.
    pub chart_tag: &'static str,
    pub chart_color: u32,
    /// What the spyglass calls it ("A sea serpent").
    pub sighting: &'static str,
    /// Its key in `saltgrave.cfg` (`<key>` and `<key>_rarity`).
    pub cfg_key: &'static str,
    /// The settings menu: its switch, and the top rarity's name.
    pub toggle_label: &'static str,
    pub most_label: &'static str,
    /// Salt for its own dice (`seed ^ salt`). Unique per monster (`tests/monster_dice.rs`).
    pub dice: u64,
    pub slot: TickSlot,
    pub tick: fn(&mut World),
    /// How AI captains answer it, if they do at all.
    pub ai: Option<AiAnswer>,
    /// Whether it's up at all (rising, hunting, dying or leaving).
    pub up: fn(&World) -> bool,
    /// Where it is, if it's up.
    pub at: fn(&World) -> Option<Vec2>,
    /// Whether it's after this ship right now and still a danger: her crew go to the guns and
    /// the bosun shouts over the log.
    pub on_ship: fn(&World, u32) -> bool,
    /// Whether it should set the music to danger for someone here (`me`).
    pub menace: fn(&World, Vec2) -> bool,
    pub summon: Summon,
}

/// The kraken's and the serpent's dice salts (the others' are in their rows too, and were
/// picked when those monsters were made; changing any changes how a fixed seed plays out).
pub const KRAKEN_DICE: u64 = 0x6b7a_4e11_d1ce;
pub const SERPENT_DICE: u64 = 0x5e49_e470_d1ce;

/// Every monster. Table order is tick order within a slot, and the order of the settings rows,
/// the debug panel and the chart.
pub const MONSTERS: [MonsterDef; 5] = [
    MonsterDef {
        kind: MonsterKind::Kraken,
        name: "Kraken",
        chart_tag: "Kraken",
        chart_color: 0xd070ff,
        sighting: "The Kraken",
        cfg_key: "kraken",
        toggle_label: "Kraken rises in storms",
        most_label: "Every storm (debug)",
        dice: KRAKEN_DICE,
        slot: TickSlot::BeforeBlood,
        tick: World::kraken_tick,
        ai: Some(AiAnswer {
            priority: 10,
            fight: World::kraken_fight,
            why: "lowest: it holds one ship and can't chase, so anyone also hunted by the serpent or the Megalodon answers that first",
        }),
        up: |w| w.kraken.is_some(),
        at: |w| w.kraken.as_ref().map(|k| k.at),
        on_ship: |w, id| w.kraken.as_ref().is_some_and(|k| k.target == id && k.active()),
        menace: |w, me| w.kraken.as_ref().is_some_and(|k| k.at.dist(me) < 40.0),
        summon: Summon {
            night: false,
            calm: false,
            ashore: false,
            shuns_crown: false,
            call: World::force_kraken,
            refused: "It won't come.",
            banish: World::banish_kraken,
        },
    },
    MonsterDef {
        kind: MonsterKind::Serpent,
        name: "Sea serpent",
        chart_tag: "Serpent",
        chart_color: 0x70f0c0,
        sighting: "A sea serpent",
        cfg_key: "serpent",
        toggle_label: "Serpent hunts calm nights",
        most_label: "Every calm night (debug)",
        dice: SERPENT_DICE,
        slot: TickSlot::BeforeBlood,
        tick: World::serpent_tick,
        ai: Some(AiAnswer {
            priority: 20,
            fight: World::serpent_fight,
            why: "over the kraken: it strikes again and again until it's driven off, so her band boxes it in first",
        }),
        up: |w| w.serpent.is_some(),
        at: |w| w.serpent.as_ref().map(|s| s.pos),
        on_ship: |w, id| w.serpent.as_ref().is_some_and(|s| s.target == id && s.active()),
        menace: |w, me| w.serpent.as_ref().is_some_and(|s| s.pos.dist(me) < 40.0),
        summon: Summon {
            night: true,
            calm: true,
            ashore: false,
            shuns_crown: true,
            call: World::force_serpent,
            refused: "It won't come.",
            banish: World::banish_serpent,
        },
    },
    MonsterDef {
        kind: MonsterKind::Cyclops,
        name: "Cyclops",
        chart_tag: "Cyclops",
        chart_color: 0xffd040,
        sighting: "The Cyclops",
        cfg_key: "cyclops",
        toggle_label: "Cyclops wakes on the islands",
        most_label: "Every landing (debug)",
        dice: cyclops::DICE,
        slot: TickSlot::AfterDiver,
        tick: World::cyclops_tick,
        // ashore: no ship answers it
        ai: None,
        up: |w| w.giants.cyclops.is_some(),
        at: |w| w.giants.cyclops.as_ref().map(|c| c.pos),
        on_ship: |_, _| false,
        menace: |w, me| w.giants.cyclops.as_ref().is_some_and(|c| c.active() && c.pos.dist(me) < 30.0),
        summon: Summon {
            night: false,
            calm: false,
            ashore: true,
            shuns_crown: false,
            call: |w, _| w.raise_cyclops(),
            refused: "The Cyclops only wakes for you ashore on an island, with firm ground round you. Land first.",
            banish: World::banish_cyclops,
        },
    },
    MonsterDef {
        kind: MonsterKind::GhostShip,
        name: "Ghost ship",
        chart_tag: "Ghost ship",
        chart_color: 0xc8f0ff,
        sighting: "The ghost ship",
        cfg_key: "ghost_ship",
        toggle_label: "Ghost ship sails late at night",
        most_label: "Every late night (debug)",
        dice: ghost_ship::DICE,
        slot: TickSlot::AfterDiver,
        tick: World::ghost_ship_tick,
        // she fires her volleys and fades: nobody turns to fight her
        ai: None,
        up: |w| w.ghost.ship.is_some(),
        at: |w| w.ghost.ship.as_ref().map(|g| g.pos),
        on_ship: |_, _| false,
        menace: |w, me| w.ghost.ship.as_ref().is_some_and(|g| !matches!(g.phase, ghost_ship::Phase::Horns(_)) && g.pos.dist(me) < 60.0),
        summon: Summon {
            night: true,
            calm: false,
            ashore: false,
            shuns_crown: true,
            call: |w, _| w.force_ghost_ship(),
            refused: "It won't come.",
            banish: World::banish_ghost_ship,
        },
    },
    MonsterDef {
        kind: MonsterKind::Megalodon,
        name: "Megalodon",
        chart_tag: "Megalodon",
        chart_color: 0xff9040,
        sighting: "The Megalodon",
        cfg_key: "megalodon",
        toggle_label: "Megalodon roams the Deep",
        most_label: "Constantly (debug)",
        dice: megalodon::DICE,
        slot: TickSlot::AfterDiver,
        tick: World::megalodon_tick,
        ai: Some(AiAnswer {
            priority: 30,
            fight: World::megalodon_fight,
            why: "highest: it can take a whole band, and a ship it's after runs from it whatever else is up",
        }),
        up: |w| w.megs.beast.is_some(),
        at: |w| w.megs.beast.as_ref().map(|m| m.pos),
        on_ship: |w, id| w.megs.beast.as_ref().is_some_and(|m| m.target() == Some(id) && m.hunting()),
        menace: |w, me| w.megs.beast.as_ref().is_some_and(|m| m.pos.dist(me) < 30.0 && !matches!(m.phase, megalodon::Phase::Leaving(_))),
        summon: Summon {
            night: false,
            calm: false,
            ashore: false,
            shuns_crown: true,
            call: |w, _| w.force_megalodon(),
            refused: "It won't come.",
            banish: World::banish_megalodon,
        },
    },
];

impl MonsterKind {
    /// Every monster, in table order.
    pub const ALL: [MonsterKind; MONSTERS.len()] = {
        let mut all = [MonsterKind::Kraken; MONSTERS.len()];
        let mut i = 0;
        while i < MONSTERS.len() {
            all[i] = MONSTERS[i].kind;
            i += 1;
        }
        all
    };

    /// Its row in [`MONSTERS`].
    pub fn def(self) -> &'static MonsterDef {
        MONSTERS.iter().find(|d| d.kind == self).expect("every monster has a row in MONSTERS")
    }
}

impl World {
    /// Tick every monster in this slot, in table order. Each rolls only its own dice.
    pub(crate) fn monsters_tick(&mut self, slot: TickSlot) {
        for d in MONSTERS.iter().filter(|d| d.slot == slot) {
            (d.tick)(self);
        }
    }

    /// Tick one monster on its own (tests and tools; `step` ticks them all).
    pub fn monster_tick(&mut self, kind: MonsterKind) {
        (kind.def().tick)(self);
    }

    /// How an AI ship (by index) answers the monsters up now: every answer runs out the guns
    /// that bear on its monster, and the highest-priority one that wants her takes the helm.
    /// A ship in none of the fights bears away from any monster her crew shies from. `None` if
    /// no monster has a claim on her.
    pub(crate) fn monster_answer(&mut self, si: usize) -> Option<(Vec2, u8)> {
        let mut best: Option<(u8, (Vec2, u8))> = None;
        for a in MONSTERS.iter().filter_map(|d| d.ai) {
            if let Some(plan) = (a.fight)(self, si) {
                if best.is_none_or(|(p, _)| a.priority > p) {
                    best = Some((a.priority, plan));
                }
            }
        }
        // in none of the fights: keep clear of what her crew shies from (`engage::ENGAGEMENTS`)
        best.map(|(_, plan)| plan).or_else(|| self.monster_shy(si))
    }

    /// Whether any monster is after this ship and still a danger (crew to the guns).
    pub fn monster_on(&self, ship: u32) -> bool {
        MONSTERS.iter().any(|d| (d.on_ship)(self, ship))
    }

    /// The monsters that are up, and where.
    pub fn monsters_up(&self) -> impl Iterator<Item = (&'static MonsterDef, Vec2)> + '_ {
        MONSTERS.iter().filter_map(move |d| (d.at)(self).map(|p| (d, p)))
    }

    /// Whether any monster should set the music to danger for someone at `me`.
    pub fn monster_menace(&self, me: Vec2) -> bool {
        MONSTERS.iter().any(|d| (d.menace)(self, me))
    }
}

/// Monster settings (part of the world, so the simulation stays deterministic for a given set).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MonsterCfg {
    /// Whether the kraken can rise on its own in a storm.
    pub kraken: bool,
    /// Multiplier on how often it rises (1 = as designed).
    pub kraken_rarity: f32,
    /// Whether the sea serpent can come on its own on calm nights.
    pub serpent: bool,
    /// Multiplier on how often it comes (1 = as designed).
    pub serpent_rarity: f32,
    /// Whether the Cyclops can wake on its own while you're ashore on an island.
    pub cyclops: bool,
    /// Multiplier on how often it wakes (1 = as designed).
    pub cyclops_rarity: f32,
    /// Whether the ghost ship can come on her own in the late hours.
    pub ghost_ship: bool,
    /// Multiplier on how often she comes (1 = as designed).
    pub ghost_ship_rarity: f32,
    /// Whether the Megalodon can come up on its own in the Deep (a dead kraken calls it anyway
    /// while this is on).
    pub megalodon: bool,
    /// Multiplier on how often it comes (1 = as designed).
    pub megalodon_rarity: f32,
}

impl Default for MonsterCfg {
    fn default() -> Self {
        MonsterCfg {
            kraken: true,
            kraken_rarity: 1.0,
            serpent: true,
            serpent_rarity: 1.0,
            cyclops: true,
            cyclops_rarity: 1.0,
            ghost_ship: true,
            ghost_ship_rarity: 1.0,
            megalodon: true,
            megalodon_rarity: 1.0,
        }
    }
}

impl MonsterCfg {
    /// Whether this monster comes on its own, and how often (1 = as designed).
    pub fn knobs(&self, k: MonsterKind) -> (bool, f32) {
        let mut c = *self;
        let (on, rarity) = c.knobs_mut(k);
        (*on, *rarity)
    }

    /// The two knobs of one monster, to turn.
    pub fn knobs_mut(&mut self, k: MonsterKind) -> (&mut bool, &mut f32) {
        match k {
            MonsterKind::Kraken => (&mut self.kraken, &mut self.kraken_rarity),
            MonsterKind::Serpent => (&mut self.serpent, &mut self.serpent_rarity),
            MonsterKind::Cyclops => (&mut self.cyclops, &mut self.cyclops_rarity),
            MonsterKind::GhostShip => (&mut self.ghost_ship, &mut self.ghost_ship_rarity),
            MonsterKind::Megalodon => (&mut self.megalodon, &mut self.megalodon_rarity),
        }
    }
}
