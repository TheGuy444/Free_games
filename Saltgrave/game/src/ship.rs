//! Hulls, ships and how they move on the tile grid.
//!
//! The grid is **person-sized**: one tile is 1.5 m ([`TILE`] world units, a world unit being
//! ~10 m), the same tiles you walk on ashore. A ship's `pos` is the tile at the middle of her
//! hull; her footprint is the real hull shape, so a sloop covers ~22 x 8 tiles and a galleon
//! ~41 x 14 (see [`HULL_SCALE`]). She still moves in whole tiles, 8 facings, on 0.6 s ticks.

use crate::damage::Damage;
use crate::items::{Inv, Item};
use sg_engine::math::{lerp_angle, v2, Dir8, Vec2};

/// One grid tile in world units: 1.5 m, a person's step.
pub const TILE: f32 = 0.15;

/// Every ship's size (length, beam, freeboard and rig) against the people aboard her and the
/// world around her; the longboat stays a rowing boat. At 1.0 the crew looked like giants on a
/// toy. Pushing it past ~1.3 upsets the monster fights (checked over 24 nights against the old
/// sizes): pirate fleets take longer to box the serpent in and it gets away far more often.
pub const HULL_SCALE: f32 = 1.3;

/// How near an island's shore your ship's middle has to lie to claim it, dock at its cove or
/// put a landing party ashore (world units). It grows with the hulls: a bigger ship can't
/// come in as close.
pub const SHORE_REACH: f32 = 4.0 * HULL_SCALE;
/// The same for working an island from offshore (gathering, salvage).
pub const WORK_REACH: f32 = 3.2 * HULL_SCALE;

/// The world point at the middle of a tile.
#[inline]
pub fn tile_center(t: (i32, i32)) -> Vec2 {
    v2((t.0 as f32 + 0.5) * TILE, (t.1 as f32 + 0.5) * TILE)
}

/// The tile a world point falls in.
#[inline]
pub fn tile_of(p: Vec2) -> (i32, i32) {
    ((p.x / TILE).floor() as i32, (p.y / TILE).floor() as i32)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HullKind {
    Longboat,
    Cutter,
    /// A beamy little lug-rigged trader: slow and lightly armed, but she carries.
    Lugger,
    Sloop,
    /// A lean two-masted fore-and-aft hull: the fastest thing on the water short of a cutter.
    Schooner,
    Brigantine,
    Frigate,
    Galleon,
}

pub struct HullSpec {
    pub kind: HullKind,
    pub name: &'static str,
    /// Hull length in tiles (for reference; the footprint is the hull shape itself).
    pub len: i32,
    pub hull: f32,
    pub sails: f32,
    pub crew: f32,
    /// Cannons per broadside.
    pub guns: u32,
    /// Haul: the weight of goods she can carry (see `Item::weight`).
    pub hold: u32,
    /// World units per tick on the best point of sail (divide by [`TILE`] for tiles).
    pub speed: f32,
    /// Ticks per 45-degree turn.
    pub turn_ticks: u8,
    pub vision: f32,
    /// Deep draft: cannot cross the shallows, lanes only in Crown waters.
    pub deep: bool,
    pub courier_ok: bool,
    /// 3D body, in world units (a tile ~ 10 m), already multiplied by [`HULL_SCALE`]. These are
    /// the drawn model, the volume cannonballs collide with and the footprint she navigates
    /// with, so what you see is what you hit and what runs aground.
    pub length: f32,
    pub beam: f32,
    /// Height of the deck above the waterline.
    pub freeboard: f32,
    /// Height of the rig (masts and sails) above the deck.
    pub rig_h: f32,
    /// Resistance to rolling and heeling (bigger, beamier hulls are steadier gun platforms).
    pub stability: f32,
    /// Masts she steps (matches the drawn rig in `render/models`).
    pub masts: u8,
    /// Rowed, not sailed: no canvas, and she goes where only a longboat can.
    pub rowed: bool,
    /// Fit to fight: a privateer company sends her to its wars (a trader stays on the runs).
    pub warship: bool,
    /// What she takes to build (`world::build_cost`). Small hulls are starter-grade (pine,
    /// rope, sailcloth); big ones need Deep hardwood and iron, and the biggest rare goods that
    /// only rich Isles, Strongholds and the Wilds yield.
    pub cost: &'static [(Item, u32)],
    /// Quarter-days on a privateer company's slip once her materials are in.
    pub slip_quarter_days: u64,
    /// How often NPCs put to sea in her.
    pub spawn: Spawn,
}

/// How often each kind of NPC captain puts to sea in her, in percent of that role's ships
/// (each column adds up to 100: a test checks).
#[derive(Clone, Copy, Debug)]
pub struct Spawn {
    /// Free pirates (`ai::Role::Pirate`).
    pub pirate: u8,
    /// Merchants and every other NPC that isn't a pirate (`World::spawn_npc`).
    pub merchant: u8,
}

pub const HULL_COUNT: usize = 8;

/// Every hull, in [`HullKind`] order (a test checks). To add a hull: a [`HullKind`] variant,
/// its row here, its model in `render/models/mod.rs` (`model`), its name in `save/types.rs`,
/// and the yards that build her in `world::yard_hulls`.
pub const HULLS: [HullSpec; HULL_COUNT] = [
    HullSpec {
        kind: HullKind::Longboat,
        name: "Longboat",
        len: 1,
        hull: 12.0,
        sails: 1.0,
        crew: 1.0,
        guns: 0,
        hold: 0,
        speed: 0.62,
        turn_ticks: 1,
        vision: 8.0,
        deep: false,
        courier_ok: true,
        length: 1.19,
        beam: 0.53,
        freeboard: 0.125,
        rig_h: 0.00,
        stability: 0.80,
        masts: 0,
        rowed: true,
        warship: false,
        cost: &[],
        slip_quarter_days: 4,
        spawn: Spawn { pirate: 0, merchant: 0 },
    },
    HullSpec {
        kind: HullKind::Cutter,
        name: "Cutter",
        len: 2,
        hull: 60.0,
        sails: 40.0,
        crew: 6.0,
        guns: 2,
        hold: 80,
        speed: 1.2,
        turn_ticks: 1,
        vision: 10.0,
        deep: false,
        courier_ok: true,
        length: 2.19 * HULL_SCALE,
        beam: 0.80 * HULL_SCALE,
        freeboard: 0.250 * HULL_SCALE,
        rig_h: 1.81 * HULL_SCALE,
        stability: 1.00,
        masts: 1,
        rowed: false,
        warship: true,
        cost: &[(Item::Pine, 20), (Item::Rope, 6), (Item::Canvas, 4)],
        slip_quarter_days: 1,
        spawn: Spawn { pirate: 30, merchant: 15 },
    },
    HullSpec {
        kind: HullKind::Lugger,
        name: "Lugger",
        len: 2,
        hull: 75.0,
        sails: 40.0,
        crew: 5.0,
        guns: 1,
        hold: 180,
        speed: 1.02,
        turn_ticks: 1,
        vision: 10.0,
        deep: false,
        courier_ok: true,
        length: 2.3 * HULL_SCALE,
        beam: 1.0 * HULL_SCALE,
        freeboard: 0.27 * HULL_SCALE,
        rig_h: 1.7 * HULL_SCALE,
        stability: 1.2,
        masts: 2,
        rowed: false,
        warship: false,
        cost: &[(Item::Pine, 26), (Item::Rope, 8), (Item::Canvas, 6)],
        slip_quarter_days: 1,
        spawn: Spawn { pirate: 0, merchant: 25 },
    },
    HullSpec {
        kind: HullKind::Sloop,
        name: "Sloop",
        len: 2,
        hull: 95.0,
        sails: 55.0,
        crew: 12.0,
        guns: 3,
        hold: 120,
        speed: 1.1,
        turn_ticks: 1,
        vision: 11.0,
        deep: false,
        courier_ok: true,
        length: 2.56 * HULL_SCALE,
        beam: 0.95 * HULL_SCALE,
        freeboard: 0.300 * HULL_SCALE,
        rig_h: 2.13 * HULL_SCALE,
        stability: 1.15,
        masts: 1,
        rowed: false,
        warship: true,
        cost: &[(Item::Pine, 40), (Item::Rope, 12), (Item::Canvas, 8), (Item::Cannon, 3)],
        slip_quarter_days: 2,
        spawn: Spawn { pirate: 30, merchant: 30 },
    },
    HullSpec {
        kind: HullKind::Schooner,
        name: "Schooner",
        len: 3,
        hull: 125.0,
        sails: 75.0,
        crew: 16.0,
        guns: 4,
        hold: 150,
        speed: 1.25,
        turn_ticks: 1,
        vision: 12.0,
        deep: false,
        courier_ok: true,
        length: 3.05 * HULL_SCALE,
        beam: 0.98 * HULL_SCALE,
        freeboard: 0.31 * HULL_SCALE,
        rig_h: 2.45 * HULL_SCALE,
        stability: 1.3,
        masts: 2,
        rowed: false,
        warship: true,
        cost: &[(Item::Pine, 45), (Item::Hardwood, 15), (Item::Rope, 16), (Item::Canvas, 12), (Item::Tar, 4), (Item::Cannon, 4)],
        slip_quarter_days: 2,
        spawn: Spawn { pirate: 25, merchant: 0 },
    },
    HullSpec {
        kind: HullKind::Brigantine,
        name: "Brigantine",
        len: 3,
        hull: 170.0,
        sails: 90.0,
        crew: 24.0,
        guns: 5,
        hold: 260,
        speed: 1.0,
        turn_ticks: 2,
        vision: 12.0,
        deep: false,
        courier_ok: true,
        length: 3.56 * HULL_SCALE,
        beam: 1.20 * HULL_SCALE,
        freeboard: 0.350 * HULL_SCALE,
        rig_h: 2.56 * HULL_SCALE,
        stability: 1.60,
        masts: 2,
        rowed: false,
        warship: true,
        cost: &[(Item::Hardwood, 50), (Item::Iron, 10), (Item::Rope, 20), (Item::Canvas, 16), (Item::Tar, 6), (Item::Cannon, 4)],
        slip_quarter_days: 4,
        spawn: Spawn { pirate: 15, merchant: 30 },
    },
    HullSpec {
        kind: HullKind::Frigate,
        name: "Frigate",
        len: 4,
        hull: 240.0,
        sails: 120.0,
        crew: 36.0,
        guns: 7,
        hold: 320,
        speed: 0.86,
        turn_ticks: 2,
        vision: 12.5,
        deep: true,
        courier_ok: false,
        length: 4.20 * HULL_SCALE,
        beam: 1.42 * HULL_SCALE,
        freeboard: 0.440 * HULL_SCALE,
        rig_h: 2.90 * HULL_SCALE,
        stability: 2.0,
        masts: 3,
        rowed: false,
        warship: true,
        cost: &[(Item::Hardwood, 70), (Item::Ironwood, 20), (Item::Iron, 20), (Item::Rope, 30), (Item::Canvas, 24), (Item::Tar, 10), (Item::Cannon, 6)],
        slip_quarter_days: 4,
        spawn: Spawn { pirate: 0, merchant: 0 },
    },
    HullSpec {
        kind: HullKind::Galleon,
        name: "Galleon",
        len: 4,
        hull: 340.0,
        sails: 150.0,
        crew: 50.0,
        guns: 8,
        hold: 600,
        speed: 0.72,
        turn_ticks: 3,
        vision: 13.0,
        deep: true,
        courier_ok: false,
        length: 4.75 * HULL_SCALE,
        beam: 1.63 * HULL_SCALE,
        freeboard: 0.500 * HULL_SCALE,
        rig_h: 3.19 * HULL_SCALE,
        stability: 2.40,
        masts: 3,
        rowed: false,
        warship: true,
        cost: &[
            (Item::Hardwood, 90),
            (Item::Ironwood, 40),
            (Item::DeepIron, 20),
            (Item::Rope, 40),
            (Item::Canvas, 24),
            (Item::Silk, 12),
            (Item::Tar, 16),
            (Item::Cannon, 8),
        ],
        slip_quarter_days: 4,
        spawn: Spawn { pirate: 0, merchant: 0 },
    },
];

impl HullKind {
    /// Masts she steps (matches the drawn rig).
    pub fn masts(self) -> u8 {
        self.spec().masts
    }

    /// Her row in [`HULLS`].
    #[inline]
    pub fn spec(self) -> &'static HullSpec {
        &HULLS[self as usize]
    }

    /// Every hull, in order.
    pub fn all() -> impl Iterator<Item = HullKind> {
        HULLS.iter().map(|h| h.kind)
    }

    /// The hull an NPC of this kind puts to sea in, for a roll `r` in 0..1: the rows' shares
    /// for that role, walked in [`HULLS`] order.
    pub fn roll_for(pirate: bool, r: f32) -> HullKind {
        let share = |h: &HullSpec| if pirate { h.spawn.pirate } else { h.spawn.merchant };
        let mut upto = 0u32;
        let mut last = HullKind::Cutter;
        for h in HULLS.iter().filter(|h| share(h) > 0) {
            upto += share(h) as u32;
            last = h.kind;
            if r < upto as f32 / 100.0 {
                return h.kind;
            }
        }
        last
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faction {
    Player,
    Pirate,
    Merchant,
    /// Crown escort ships: neutral, untouchable scenery.
    Crown,
    /// Crown privateers hired at a bounty outpost to hunt a pirate band (`bounty.rs`).
    Hunter,
}

/// Everything the game knows about one faction. One row per [`Faction`] in [`FACTIONS`].
#[derive(Clone, Copy, Debug)]
pub struct FactionDef {
    pub faction: Faction,
    /// What the HUD and the spyglass call her: "a pirate sloop".
    pub label: &'static str,
    /// Her colours on the chart and the flag she flies.
    pub color: u32,
    /// The gunnery level behind her guns (`None`: the player's own Gunnery skill).
    pub gun_skill: Option<f32>,
    /// How level an AI gun captain of hers waits for the roll to bring the guns before she
    /// fires (radians of lay error; smaller is pickier). She fires anyway after a few ticks.
    pub lay_tolerance: f32,
    /// The factions she fights on sight. It goes both ways (a test checks every row agrees
    /// with the others). This is the last word in `World::hostile`, after the privateer
    /// companies' wars and the pirate bands' feuds, which decide first.
    pub fights: &'static [Faction],
}

pub const FACTION_COUNT: usize = 5;

/// Every faction, in [`Faction`] order (a test checks). To add one: a [`Faction`] variant, its
/// row here (and its name in the others' `fights` if it's at war with them), its name in
/// `save/types.rs`, and its HUD colour in `render/hud.rs`.
pub const FACTIONS: [FactionDef; FACTION_COUNT] = [
    FactionDef {
        faction: Faction::Player,
        label: "yours",
        color: 0x2f7cf0,
        gun_skill: None,
        lay_tolerance: 0.06,
        fights: &[Faction::Pirate, Faction::Merchant],
    },
    // pirates fight each other by band (`World::hostile`), not by faction
    FactionDef {
        faction: Faction::Pirate,
        label: "pirate",
        color: 0x151515,
        gun_skill: Some(30.0),
        lay_tolerance: 0.025,
        fights: &[Faction::Player, Faction::Hunter],
    },
    // pirates and merchants leave each other be
    FactionDef { faction: Faction::Merchant, label: "merchant", color: 0xeeeeee, gun_skill: Some(12.0), lay_tolerance: 0.06, fights: &[Faction::Player] },
    // neutral, untouchable scenery
    FactionDef { faction: Faction::Crown, label: "Crown escort", color: 0xe3b341, gun_skill: Some(40.0), lay_tolerance: 0.06, fights: &[] },
    // Crown privateers hunt pirates, and nobody else
    FactionDef { faction: Faction::Hunter, label: "Crown privateer", color: 0x24446e, gun_skill: Some(36.0), lay_tolerance: 0.06, fights: &[Faction::Pirate] },
];

impl Faction {
    /// Its row in [`FACTIONS`].
    #[inline]
    pub fn def(self) -> &'static FactionDef {
        &FACTIONS[self as usize]
    }
    pub fn color(self) -> u32 {
        self.def().color
    }
    pub fn label(self) -> &'static str {
        self.def().label
    }
    /// Whether ships of these two factions fight on sight (their `fights` in [`FACTIONS`]).
    pub fn fights(self, other: Faction) -> bool {
        self.def().fights.contains(&other)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ammo {
    Round,
    Chain,
    Grape,
}

/// Everything the game knows about one kind of shot. One row per [`Ammo`] in [`AMMO`]. What
/// it does when it strikes (chain tears sails, grape cuts down crew) is in `combat` and
/// `damage`, `match`es over every kind.
#[derive(Clone, Copy, Debug)]
pub struct AmmoDef {
    pub ammo: Ammo,
    pub name: &'static str,
    /// The good it's loaded from.
    pub item: Item,
    pub range: f32,
    /// Muzzle velocity in tiles/s.
    pub muzzle_speed: f32,
    /// How hard a crosswind pushes it (tiles/s^2 per Beaufort). Light, draggy shot drifts more.
    pub windage: f32,
    /// Balls per gun. Grape is a canister of small shot that spreads.
    pub pellets: u32,
}

/// Every kind of shot, in [`Ammo`] order (a test checks); the order the guns cycle through.
pub const AMMO: [AmmoDef; 3] = [
    AmmoDef { ammo: Ammo::Round, name: "Round", item: Item::RoundShot, range: 7.5, muzzle_speed: 7.2, windage: 0.02, pellets: 1 },
    AmmoDef { ammo: Ammo::Chain, name: "Chain", item: Item::ChainShot, range: 6.0, muzzle_speed: 6.4, windage: 0.045, pellets: 1 },
    AmmoDef { ammo: Ammo::Grape, name: "Grape", item: Item::Grape, range: 4.5, muzzle_speed: 6.0, windage: 0.05, pellets: 4 },
];

impl Ammo {
    /// Its row in [`AMMO`].
    #[inline]
    pub fn def(self) -> &'static AmmoDef {
        &AMMO[self as usize]
    }
    pub fn item(self) -> Item {
        self.def().item
    }
    pub fn range(self) -> f32 {
        self.def().range
    }
    /// Muzzle velocity in tiles/s.
    pub fn muzzle_speed(self) -> f32 {
        self.def().muzzle_speed
    }
    /// How hard a crosswind pushes it (tiles/s^2 per Beaufort).
    pub fn windage(self) -> f32 {
        self.def().windage
    }
    /// Balls per gun.
    pub fn pellets(self) -> u32 {
        self.def().pellets
    }
    pub fn name(self) -> &'static str {
        self.def().name
    }
    pub fn all() -> [Ammo; 3] {
        AMMO.map(|d| d.ammo)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Port,
    Starboard,
}

impl Side {
    pub fn dir(self, facing: Dir8) -> Dir8 {
        match self {
            Side::Port => facing.rot(-2),
            Side::Starboard => facing.rot(2),
        }
    }
    pub fn idx(self) -> usize {
        match self {
            Side::Port => 0,
            Side::Starboard => 1,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Side::Port => "port",
            Side::Starboard => "starboard",
        }
    }
}

pub const SAIL_LEVELS: [f32; 3] = [0.0, 0.55, 1.0];

/// Point-of-sail factor by 45-degree steps between heading and the direction the wind blows toward.
/// 0 = running downwind, 4 = straight into the wind (in irons).
pub const POINT_OF_SAIL: [f32; 5] = [0.82, 1.0, 0.9, 0.5, 0.08];

#[derive(Clone, Debug)]
pub struct Ship {
    pub id: u32,
    pub kind: HullKind,
    pub faction: Faction,
    pub name: String,
    pub captain: String,
    pub pos: (i32, i32),
    pub facing: Dir8,
    pub prev_pos: (i32, i32),
    pub prev_facing: Dir8,
    pub sail: u8,
    pub hull_hp: f32,
    pub sails_hp: f32,
    pub crew: f32,
    pub hold: Inv,
    pub ammo: Ammo,
    pub reload: [u32; 2],
    pub move_acc: f32,
    pub drift_acc: f32,
    /// Sideways drift to leeward, accumulated until it moves the hull a tile.
    pub leeway_acc: f32,
    pub turn_cd: u8,
    /// Way on her: her speed through the water (world units per tick). A hull has weight, so
    /// this builds up and bleeds off over a few ticks instead of jumping to what the wind
    /// and canvas would give (`World::effective_speed`): she gathers way when you set sail and
    /// carries it when you strike.
    pub way: f32,
    /// Her swing through a turn, so she comes round smoothly over the ticks the turn takes
    /// rather than snapping 45 degrees: the heading she swung from (radians), how many ticks
    /// the swing takes, and how many have gone (`u8::MAX` = no swing under way).
    pub swing_from: f32,
    pub swing_len: u8,
    pub swing_age: u8,
    /// Your own ship sails on any heading, not just the eight (see `world::movement`): her
    /// heading in radians (0 = north, clockwise). `facing` is always the nearest of the eight,
    /// and is what her footprint, broadsides arcs and the AI go by. Every other ship keeps this
    /// equal to `facing`.
    pub heading: f32,
    /// Steered on a free heading (your ship), rather than by the eight.
    pub free: bool,
    /// How far the helm is over (-1 hard a-port .. 1 hard a-starboard). It goes over and comes
    /// back amidships over a tick or two, so she starts and stops turning smoothly.
    pub rudder: f32,
    /// How far the wheel was held over this tick, as a share of the tick (-1..1), so a tap is
    /// a small correction and holding it puts the helm hard over. Set from the orders.
    pub ctl_helm: f32,
    /// A heading the mate is steering for this tick (charted courses), in place of the wheel.
    pub ctl_heading: Option<f32>,
    /// Where she is between tiles on her own heading (in tiles, each axis -0.5..0.5 from the
    /// middle of `pos`): she sails a straight line at any angle, a tile at a time.
    pub sub: Vec2,
    /// For drawing her moving smoothly (and cannonballs hitting her where she's drawn): where
    /// she was at the start of this tick, how far she went the tick before, and her heading
    /// at the start of this tick and how far she turned the tick before.
    pub prev_exact: Vec2,
    pub prev_step: Vec2,
    pub prev_heading: f32,
    pub prev_turn: f32,
    /// Last tick's speed in tiles/tick (for boarding checks and HUD).
    pub speed_now: f32,
    /// Courier cover: can't attack or be attacked.
    pub cover: u32,
    /// Ticks you stay attackable after leaving the shipping lane.
    pub lane_flag: u32,
    pub sinking: Option<u32>,
    pub boarding: Option<u32>,
    pub last_hit_tick: u64,
    pub last_hit_by: Option<u32>,
    /// Crew fed this voyage? Hungry crews work at reduced efficiency.
    pub fed: bool,
    pub alive: bool,
    /// Derelict prize (no captain aboard). Can be re-crewed by its owner.
    pub derelict: bool,
    /// Crown escorts and similar despawn after this many ticks.
    pub ttl: Option<u32>,
    pub aground_cd: u32,
    /// Control inputs for this tick (player or AI).
    pub ctl_turn: i8,
    pub ctl_fire: [bool; 2],
    /// The pirate band she sails for (0 = none). See `pirates.rs`.
    pub band: u32,
    /// The privateer company she sails for (0 = none). See `privateers.rs`.
    pub company: u32,
    /// The scars she carries and how her hurt shows. See `damage.rs`.
    pub damage: Damage,
    /// Ticks before another collision can hurt her (so a hull pressed against another
    /// isn't ground down every tick).
    pub ram_cd: u32,
    /// How she's being thrown about by something under her (for show only): extra heel,
    /// radians (+ = starboard down), and how far she's lifted out of the water. Monsters set
    /// them; they ease off by themselves (see `Ship::ease_jolt`), except that a ship rolled
    /// over keeps going over as she sinks.
    pub heel: f32,
    pub lift: f32,
    /// Refits your cove's shipwrights have done to her, by `holdings::Refit` (level 0..=2 each).
    pub refits: [u8; crate::holdings::REFIT_COUNT],
    /// The casting of her guns: her row in `upgrades::GUNS` (0 stock, then bronze, iron, steel).
    pub guns: u8,
    /// The plate over her hull: her row in `upgrades::PLATES` (0 none, then bronze, iron, steel).
    pub plate: u8,
}

impl Ship {
    /// A tick of easing back from being heaved or bucked; one rolled well over as she
    /// founders keeps rolling until she's on her beam ends.
    pub fn ease_jolt(&mut self) {
        if self.sinking.is_some() && self.heel.abs() > 0.45 {
            self.heel = (self.heel + self.heel.signum() * 0.22).clamp(-2.4, 2.4);
        } else {
            self.heel *= 0.6;
        }
        self.lift *= 0.45;
        if self.heel.abs() < 1e-3 {
            self.heel = 0.0;
        }
        if self.lift < 1e-3 {
            self.lift = 0.0;
        }
    }

    pub fn new(id: u32, kind: HullKind, faction: Faction, name: &str, captain: &str, pos: (i32, i32), facing: Dir8) -> Ship {
        let sp = kind.spec();
        Ship {
            id,
            kind,
            faction,
            name: name.into(),
            captain: captain.into(),
            pos,
            facing,
            prev_pos: pos,
            prev_facing: facing,
            sail: 0,
            hull_hp: sp.hull,
            sails_hp: sp.sails,
            crew: sp.crew,
            hold: Inv::new(),
            ammo: Ammo::Round,
            reload: [0, 0],
            move_acc: 0.0,
            drift_acc: 0.0,
            leeway_acc: 0.0,
            turn_cd: 0,
            way: 0.0,
            swing_from: facing.angle(),
            swing_len: 1,
            swing_age: u8::MAX,
            heading: facing.angle(),
            free: false,
            rudder: 0.0,
            ctl_helm: 0.0,
            ctl_heading: None,
            sub: Vec2::ZERO,
            prev_exact: tile_center(pos),
            prev_step: Vec2::ZERO,
            prev_heading: facing.angle(),
            prev_turn: 0.0,
            speed_now: 0.0,
            cover: 0,
            lane_flag: 0,
            sinking: None,
            boarding: None,
            last_hit_tick: 0,
            last_hit_by: None,
            fed: true,
            alive: true,
            derelict: false,
            ttl: None,
            aground_cd: 0,
            ctl_turn: 0,
            ctl_fire: [false, false],
            band: 0,
            company: 0,
            damage: Damage::default(),
            ram_cd: 0,
            heel: 0.0,
            lift: 0.0,
            refits: [0; crate::holdings::REFIT_COUNT],
            guns: 0,
            plate: 0,
        }
    }

    #[inline]
    pub fn spec(&self) -> &'static HullSpec {
        self.kind.spec()
    }

    /// The hull's footprint: world points along the keel and both sides, tapering to the bow.
    /// Terrain and other hulls are checked against these.
    pub fn footprint_at(kind: HullKind, pos: (i32, i32), facing: Dir8) -> Vec<Vec2> {
        let sp = kind.spec();
        let c = tile_center(pos);
        let f = facing.vec();
        let r = v2(-f.y, f.x);
        let half_l = sp.length * 0.46;
        let half_b = sp.beam * 0.42;
        let n = ((2.0 * half_l) / 0.2).ceil().max(2.0) as i32;
        let mut pts = Vec::with_capacity(n as usize * 3 + 3);
        for i in 0..=n {
            let u = -half_l + 2.0 * half_l * i as f32 / n as f32;
            let k = u / half_l;
            let b = half_b * (1.0 - 0.75 * k.max(0.0).powi(2));
            let m = c + f * u;
            pts.push(m);
            if b > 0.06 {
                pts.push(m + r * b);
                pts.push(m - r * b);
            }
        }
        pts
    }

    pub fn footprint(&self) -> Vec<Vec2> {
        Ship::footprint_at(self.kind, self.pos, self.facing)
    }

    /// Whether a world point is inside this hull's outline (a rectangle, `pad` larger).
    pub fn covers(kind: HullKind, pos: (i32, i32), facing: Dir8, p: Vec2, pad: f32) -> bool {
        let sp = kind.spec();
        let d = p - tile_center(pos);
        let f = facing.vec();
        d.dot(f).abs() < sp.length * 0.5 + pad && (d.x * -f.y + d.y * f.x).abs() < sp.beam * 0.5 + pad
    }

    pub fn center(&self) -> Vec2 {
        tile_center(self.pos)
    }

    /// Center a tick ago (start of the current tick's motion).
    pub fn prev_center(&self) -> Vec2 {
        tile_center(self.prev_pos)
    }

    /// Exactly where she is now, between tiles: on her own heading (your ship, `sub`) or
    /// partway to her next step (everyone else, `move_acc`).
    pub fn exact(&self) -> Vec2 {
        if self.sub != Vec2::ZERO {
            self.center() + self.sub * TILE
        } else {
            self.center() + self.facing.vec() * (self.move_acc.clamp(0.0, 1.5) * TILE)
        }
    }

    /// Where the hull is a fraction `f` (0..1) through the current tick: center and heading.
    /// The renderer draws exactly this, and cannonballs collide with exactly this.
    ///
    /// Your own ship (on a free heading) moves along a smooth curve: each tick's path starts
    /// the way the last one ended (cubic Hermite between where she was and where she is,
    /// leaving at last tick's velocity and arriving at this one's), so there's no kink at the
    /// tick, a turn is a curve, and gathering way is a smooth surge. Her heading eases the same
    /// way. Everyone else steps along the eight as before (the fleets' fights are tuned on it).
    pub fn pose(&self, f: f32) -> (Vec2, f32) {
        let f = f.clamp(0.0, 1.0);
        if !self.free {
            // everyone else steps along the eight, drawn tile to tile through the tick
            let (c_now, c_prev) = (self.center(), self.prev_center());
            let pos = if c_prev.dist(c_now) > 3.0 { c_now } else { c_prev.lerp(c_now, f) };
            let angle = if self.swing_age < self.swing_len {
                // coming round: sweep steadily from where she was pointing, over the whole turn
                let t = ((self.swing_age as f32 + f) / self.swing_len as f32).clamp(0.0, 1.0);
                lerp_angle(self.swing_from, self.facing.angle(), t)
            } else {
                lerp_angle(self.prev_facing.angle(), self.facing.angle(), (f * 1.4).min(1.0))
            };
            return (pos, angle);
        }
        let (p0, p1) = (self.prev_exact, self.exact());
        let d = p1 - p0;
        let pos = if d.len() > 3.0 || self.prev_center().dist(self.center()) > 3.0 {
            // put somewhere new (moored, towed, a fresh load): no sweep across the map
            p1
        } else {
            // the tick before carries in, unless she's stopped short (a bump, aground)
            let short = self.prev_step.dot(d) < 0.0 || d.len() < 0.4 * self.prev_step.len();
            let t0 = if self.prev_step.len() < 3.0 && !short { self.prev_step } else { d };
            hermite(p0, t0, p1, d, f)
        };
        let angle = {
            let da = wrap(self.heading - self.prev_heading);
            // (she starts and stops swinging smoothly, and a swing carries into the next tick)
            let r0 = if self.prev_turn.abs() < std::f32::consts::FRAC_PI_2 { self.prev_turn } else { da };
            let (h10, h01, h11) = (f * f * f - 2.0 * f * f + f, -2.0 * f * f * f + 3.0 * f * f, f * f * f - f * f);
            self.prev_heading + h10 * r0 + h01 * da + h11 * da
        };
        (pos, angle)
    }

    /// Start drawing her afresh where she is (moored, towed, put somewhere): no sweep there.
    pub fn settle(&mut self) {
        self.prev_pos = self.pos;
        self.prev_facing = self.facing;
        self.prev_exact = self.exact();
        self.prev_step = Vec2::ZERO;
        self.prev_heading = self.heading;
        self.prev_turn = 0.0;
    }

    /// Put her on a new heading at once (moored, towed, thrown about): no swing to draw.
    pub fn set_facing(&mut self, d: Dir8) {
        self.facing = d;
        self.heading = d.angle();
        self.swing_age = u8::MAX;
    }

    pub fn max_hull(&self) -> f32 {
        self.spec().hull * (1.0 + crate::holdings::refit_bonus(&self.refits, |d| d.hull))
    }
    /// The weight of goods she can carry: the spec, plus a refitted, enlarged hold.
    pub fn haul(&self) -> u32 {
        (self.spec().hold as f32 * (1.0 + crate::holdings::refit_bonus(&self.refits, |d| d.haul))) as u32
    }
    pub fn hull_ratio(&self) -> f32 {
        (self.hull_hp / self.max_hull()).clamp(0.0, 1.0)
    }
    pub fn sail_ratio(&self) -> f32 {
        (self.sails_hp / self.spec().sails).clamp(0.0, 1.0)
    }
    pub fn crew_ratio(&self) -> f32 {
        (self.crew / self.spec().crew).clamp(0.0, 1.0)
    }
    pub fn hold_free(&self) -> u32 {
        self.haul().saturating_sub(self.hold.load())
    }
    pub fn is_longboat(&self) -> bool {
        self.kind == HullKind::Longboat
    }
    pub fn can_fight(&self) -> bool {
        self.alive && self.sinking.is_none() && !self.derelict && self.faction != Faction::Crown
    }
    /// Add to the hold, limited by what she can haul. Returns how much fit.
    pub fn stow(&mut self, item: Item, n: u32) -> u32 {
        // weightless goods (pearls) always fit
        let fit = match item.weight() {
            0 => n,
            w => (self.hold_free() / w).min(n),
        };
        self.hold.add(item, fit);
        fit
    }
}

/// An angle brought into -PI..PI.
#[inline]
pub fn wrap(a: f32) -> f32 {
    let t = std::f32::consts::TAU;
    let mut d = a.rem_euclid(t);
    if d > std::f32::consts::PI {
        d -= t;
    }
    d
}

/// Cubic Hermite from `p0` (leaving at `t0`) to `p1` (arriving at `t1`), `f` of the way.
#[inline]
pub fn hermite(p0: Vec2, t0: Vec2, p1: Vec2, t1: Vec2, f: f32) -> Vec2 {
    let (f2, f3) = (f * f, f * f * f);
    p0 * (2.0 * f3 - 3.0 * f2 + 1.0) + t0 * (f3 - 2.0 * f2 + f) + p1 * (-2.0 * f3 + 3.0 * f2) + t1 * (f3 - f2)
}
