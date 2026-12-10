//! The authoritative simulation. Everything here advances in fixed 0.6s ticks and is
//! deterministic for a given seed and command stream, the way a server would run it.

use crate::ai::Ai;
use crate::combat::Volley;
use crate::economy::Board;
use crate::forage::{Land, Pack};
use crate::gunnery::Ball;
use crate::items::{Inv, Item, ALL_ITEMS};
use crate::sea::Sea;
use crate::ship::{tile_center, tile_of, Ammo, Faction, HullKind, Ship, Side, POINT_OF_SAIL, SAIL_LEVELS, TILE};
use crate::skills::{Skill, Skills};
use crate::terrain::{in_bounds, IslandKind, Owner, PropKind, Terrain, DEMO_START_WAVE, MAP, NPC_CREWS};
use sg_engine::math::{angle_vec, smoothstep, v2, Dir8, Vec2};
use sg_engine::Rng;

mod battle;
mod boarding;
pub use boarding::{deck_foes, DECK_FOES_MAX, DECK_FOES_MIN};
mod building;
mod courier;
mod docking;
pub use docking::{FAIRWAY_HW, FAIRWAY_LEN};
mod movement;
pub use movement::{gather_way, steerage, turn_rate, DEAD_STEERAGE, FULL_STEERAGE, RUDDER_BITE, STEERAGE_WAY, TURN_SCRUB};
mod salvage;

pub use crate::events::{Event, MsgKind};
pub use building::{build_cost, claim_cost, yard_hulls, Recipe, RECIPES};
pub use courier::EscortRun;

pub const TICK_SECS: f32 = 0.6;
/// GDD: one courier trip per 4 hours. Demo: 4 minutes.
pub const COURIER_COOLDOWN: u64 = 400;
/// GDD: ~60 seconds of cover on arrival.
pub const COURIER_COVER: u32 = 100;
/// GDD: attackable for 5 minutes after leaving a lane. Demo: 30 seconds.
pub const LANE_FLAG: u32 = 50;
/// How long you wait for a Crown escort you've called (a flare home, or one out from Crown
/// waters): ~5 seconds.
pub const ESCORT_WAIT: u32 = 9;
/// No escort for a ship that's been hit this recently (ticks: ~30 seconds).
pub const ESCORT_FIGHT_GRACE: u64 = 50;
/// GDD: the courier carries at most a Schooner's hold.
pub const COURIER_HOLD_CAP: u32 = 150;
/// GDD: big hulls may stay docked about an hour. Demo: 6 minutes.
pub const BIG_HULL_DOCK_LIMIT: u32 = 600;
/// How long before a big hull is sent out the harbor master warns you (ticks: ~1 minute).
pub const BIG_HULL_WARN_TICKS: u32 = 100;
pub const DOCK_RADIUS: f32 = 4.6;
/// Where a turning hull may slide to (in tiles, nearest first) if she can't pivot in place.
const TURN_SLIDE: [(i32, i32); 25] = [
    (0, 0),
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (-1, 1),
    (1, -1),
    (-1, -1),
    (2, 0),
    (-2, 0),
    (0, 2),
    (0, -2),
    (2, 1),
    (-2, 1),
    (2, -1),
    (-2, -1),
    (1, 2),
    (-1, 2),
    (1, -2),
    (-1, -2),
    (3, 0),
    (-3, 0),
    (0, 3),
    (0, -3),
];
pub const SINK_TICKS: u32 = 6;
/// GDD: fog lifts on a new ring every few weeks. Demo: every 15 minutes.
pub const WAVE_TICKS: u32 = 1500;

#[derive(Clone, Debug)]
pub struct Wreck {
    pub pos: Vec2,
    pub stash: Inv,
    pub ttl: u32,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct Crate {
    pub pos: Vec2,
    pub items: Inv,
    pub ttl: u32,
    pub seed: u32,
}

pub use crate::weather::{FogBank, Storm};

#[derive(Clone, Debug)]
pub struct Boarding {
    pub a: u32,
    pub b: u32,
    pub ticks: u32,
    /// Hands each side had when the grapples went across.
    pub a0: f32,
    pub b0: f32,
    /// When you're on either side and both are manned, the fight on deck that decides it
    /// (see `boarding.rs`). Boardings between other ships are fought out by the numbers.
    pub fight: Option<DeckFight>,
}

/// A boarding you fight yourself: you at the head of your hands against the men who come at
/// you, with the swing and guard of a mutiny (`crew::Mutiny`). Cut them all down and the deck
/// is yours; fall and it's theirs.
#[derive(Clone, Debug)]
pub struct DeckFight {
    pub melee: crate::crew::Mutiny,
    /// Their names, by `Mutineer::mate`.
    pub names: Vec<String>,
    /// Hands of theirs who fall with each man you cut down.
    pub hands_each: f32,
    /// Hands of yours who fall each time a blade cuts you.
    pub hands_per_cut: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Charm {
    SeaGlass,
    CompassRose,
}

impl Charm {
    pub fn name(self) -> &'static str {
        match self {
            Charm::SeaGlass => "Sea-glass charm",
            Charm::CompassRose => "Compass-rose tattoo",
        }
    }
    pub fn desc(self) -> &'static str {
        match self {
            Charm::SeaGlass => "reload -10%",
            Charm::CompassRose => "+2 vision",
        }
    }
}

#[derive(Clone, Debug)]
pub struct StoredShip {
    /// Which hub's yard it's laid up in.
    pub hub: usize,
    pub kind: HullKind,
    pub name: String,
    pub hold: Inv,
    pub hull_hp: f32,
    pub sails_hp: f32,
    /// Refits she's had (see `holdings::Refit`).
    pub refits: [u8; crate::holdings::REFIT_COUNT],
    /// Her guns and plate (see `upgrades`).
    pub guns: u8,
    pub plate: u8,
}

#[derive(Clone, Debug)]
pub struct Cove {
    pub island: usize,
    pub warehouse: Inv,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockSite {
    /// A Crown hub, by index (`terrain.hubs`).
    Hub(usize),
    Cove(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlayerState {
    Sailing,
    Docked(DockSite),
    /// Rowed ashore on an island (index), your ship riding at anchor offshore.
    Ashore(usize),
    /// Caught in your longboat. The captor offers ransom terms.
    Captive {
        captor: u32,
        ransom: Inv,
    },
    /// You caught an enemy captain in their longboat.
    Captor {
        prisoner: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Gather(usize),
    Dive(usize),
    Fish,
    /// Lying at anchor over a shoal (its id), crew lines over the side.
    Shoal(u32),
}

pub const OBJECTIVES: [&str; 9] = [
    "Take the courier out to the Deep",
    "Sink a ship",
    "Capture a ship by boarding",
    "Gather a Deep resource at an islet",
    "Dive a wreck for salvage",
    "Trade on the barter board",
    "Claim an islet as your cove",
    "Build a Sloop or Brigantine",
    "Survive losing a ship",
];

pub struct Captain {
    pub name: String,
    pub skills: Skills,
    pub charms: Vec<Charm>,
    /// Personal storage at each Crown hub. Goods don't teleport: moving them between hubs
    /// means sailing them.
    pub storage: Vec<Inv>,
    /// Home hub: where you wake up after walking the plank, and where ransoms are paid from.
    pub home: usize,
    pub hangar: Vec<StoredShip>,
    pub courier_ready: u64,
    pub objectives: [bool; 9],
    pub ships_sunk: u32,
    pub ships_lost: u32,
    /// What you carry on foot (20 slots, more with a bag: `gear::Bag`).
    pub pack: Pack,
    /// Captain's experience: everything you do earns it (`World::gain_exp`), and the level it
    /// makes (`World::level`) is what better bags and weapons need.
    pub exp: u32,
}

impl Captain {
    pub fn has(&self, c: Charm) -> bool {
        self.charms.contains(&c)
    }
}

/// Inputs gathered from the keyboard between ticks; consumed by the next tick.
#[derive(Clone, Debug, Default)]
pub struct Intent {
    pub turn: i8,
    /// How long the wheel was held over since the last tick, as a share of a tick (-1 a-port
    /// .. 1 a-starboard): a tap is a touch of helm. 0 goes by `turn`.
    pub helm: f32,
    pub sail: i8,
    pub fire: [bool; 2],
    pub fire_auto: bool,
    pub ammo: Option<Ammo>,
    pub board: bool,
    pub work: bool,
    pub flare: bool,
    pub plant: bool,
    pub take_command: bool,
    pub plunder: bool,
    pub scuttle: bool,
    /// Bring a derelict ship of yours alongside into your fleet; switch your consorts' order.
    pub join_fleet: bool,
    pub fleet_order: bool,
    /// The captain's rod: cast, strike, reel in.
    pub rod: bool,
    /// In a mutiny or a boarding: swing your cutlass, and guard (held); loose an arrow, or
    /// throw your spear.
    pub strike: bool,
    pub guard: bool,
    pub shoot: bool,
    pub throw: bool,
}

impl Intent {
    /// Your move in a fight on deck.
    pub fn deck_move(&self) -> crate::crew::DeckMove {
        crate::crew::DeckMove { strike: self.strike, guard: self.guard, shoot: self.shoot, throw: self.throw }
    }
}

pub struct World {
    pub terrain: Terrain,
    pub ships: Vec<Ship>,
    pub ais: Vec<Ai>,
    pub(crate) next_id: u32,
    pub tick: u64,
    /// Ticks the clock has been wound on past `tick` (see `clock`).
    pub clock_shift: u64,
    /// The shared dice: AI, combat, pirates, markets and the rest of the simulation. No
    /// monster rolls these (see `monsters::MONSTERS`, and `tests/monster_dice.rs`, which
    /// holds every monster to it).
    pub rng: Rng,
    /// Its own dice for the wild things (ground cover, sea life), so they don't shift the
    /// rest of the simulation's rolls.
    pub wild_rng: Rng,
    /// The kraken's own dice: whether it rises, how it lies, what it plucks off the deck and
    /// what it leaves. A kraken fight, or the kraken's settings, never shift anyone else's.
    pub kraken_rng: Rng,
    /// The sea serpent's own dice (it used to share `wild_rng` with the sea life).
    pub serpent_rng: Rng,
    /// The weather's own dice: the wind and swell shifting, the storm's track, what it tears
    /// off the ships caught in it. Weather never shifts the AI's or combat's rolls.
    pub weather_rng: Rng,
    /// The raids on your coves: whether a band comes, which cove, the fields they trample.
    pub raid_rng: Rng,
    /// Wind, swell and chop. `sea.wind` is the wind on the 8-point grid.
    pub sea: Sea,
    /// Cannonballs in flight.
    pub balls: Vec<Ball>,
    /// The hubs' grounds: loose branches and stones, and trees being felled.
    pub land: Land,
    /// Crafting stations standing ashore: the Crown's at every hub, and those you put up.
    pub workshops: crate::crafting::Workshops,
    /// Hulls on the hubs' slipways, growing as you bring materials.
    pub projects: Vec<crate::shipyard::Project>,
    /// The kraken, when it's up.
    pub kraken: Option<crate::kraken::Kraken>,
    /// Monster settings (kraken on/off, how often).
    pub monsters: crate::monsters::MonsterCfg,
    /// Krakens killed this game (by anyone).
    pub krakens_slain: u32,
    /// Shoals with gulls over them, the anchor, and the captain's rod.
    pub fishery: crate::fishing::Fishery,
    /// The sea serpent, when it's hunting.
    pub serpent: Option<crate::monsters::serpent::Serpent>,
    /// Serpents killed this game.
    pub serpents_slain: u32,
    /// The Cyclops and its boulders, ashore on the islands (`monsters::cyclops`).
    pub giants: crate::monsters::cyclops::Giants,
    /// The ghost ship, when her horns are sounding or she's out there (`monsters::ghost_ship`).
    pub ghost: crate::monsters::ghost_ship::Ghosts,
    /// The Megalodon, when it's up, and what calls it (`monsters::megalodon`).
    pub megs: crate::monsters::megalodon::Megalodons,
    /// Blood in the water (`blood.rs`).
    pub blood: crate::blood::Blood,
    /// Whales, dolphins and sharks round the player.
    pub sealife: Vec<crate::sealife::Creature>,
    /// Ticks until another pod of dolphins can come (after one has been and gone).
    pub dolphin_lull: u32,
    /// The spyglass is at your eye (`spyglass.rs`): you see further. Not saved.
    pub glass_up: bool,
    /// Debug: nothing hurts the captain or their ship (`debug_tools.rs`). Not saved.
    pub god_mode: bool,
    /// The captain in the water: swimming, diving, breath (see `diving.rs`).
    pub diver: crate::diving::Diver,
    /// Life on the reef round a diver, and the oyster beds they've picked (see `reef.rs`).
    pub reef: crate::reef::Reef,
    pub(crate) next_ball: u32,
    pub(crate) volleys: Vec<Volley>,
    pub(crate) next_volley: u32,
    /// The player's gunnery record: balls fired, hit, short, over, wide.
    pub gun_stats: [u32; 5],
    pub wrecks: Vec<Wreck>,
    pub crates: Vec<Crate>,
    pub fog: Vec<FogBank>,
    pub storm: Storm,
    /// One barter board per Crown hub, each with its own offers and prices.
    pub boards: Vec<Board>,
    /// Waves of the Deep open so far: archipelagos in later waves are still under fog.
    pub open_wave: u8,
    /// Ticks until the next wave opens.
    pub wave_timer: u32,
    pub captain: Captain,
    /// Ship id the player commands (0 = none: standing on the hub dock).
    pub player: u32,
    pub pstate: PlayerState,
    pub events: Vec<Event>,
    pub boardings: Vec<Boarding>,
    pub intent: Intent,
    pub work: Option<Work>,
    pub(crate) work_timer: u32,
    pub flare_wait: Option<u32>,
    /// Ticks until the escort you called in Crown waters comes alongside to take you out.
    pub escort_wait: Option<u32>,
    pub coves: Vec<Cove>,
    pub dock_ticks: u32,
    pub(crate) was_safe: bool,
    pub spawn_cd: u32,
    pub hauler_cd: u32,
    /// Pirate bands: tuning, the bands at sea, crews walking aboard, and cancelled builds
    /// being swept out to sea.
    pub pirate_cfg: crate::pirates::PirateConfig,
    pub bands: Vec<crate::pirates::Band>,
    pub musters: Vec<crate::pirates::Muster>,
    pub swept: Vec<crate::pirates::Swept>,
    pub next_band: u32,
    /// Ticks until the next band musters.
    pub band_cd: u32,
    /// Sink-or-take decisions, how boardings end, and how bands man their prizes (see `prizes.rs`).
    pub prizes: crate::prizes::Prizes,
    /// Pirate alliances, wars between bands, signal flares and mutinies (see `factions.rs`).
    pub factions: crate::factions::Factions,
    /// Your shipmates: hunger, mutiny, the work you give them (see `crew.rs`).
    pub crew: crate::crew::Crew,
    /// No word of spoiled food again before this tick (see `larder.rs`).
    pub spoil_msg_at: u64,
    /// Your fields, defences and raids on your coves, and your fleet (see `holdings.rs`).
    pub estate: crate::holdings::Estate,
    /// A charted course, the anchor, and where the captain is aboard (see `voyage.rs`).
    pub voyage: crate::voyage::Voyage,
    /// Your log of islands you've been to, and the Crown's bounty outposts (see `bounty.rs`).
    pub outpost: crate::bounty::Outpost,
    /// Death: your lost ships and your contested coves (see `respawn.rs`).
    pub afterlife: crate::respawn::Afterlife,
    /// The Crown stores, their orders, and the privateer companies that supply them (see `privateers.rs`).
    pub crown: crate::privateers::CrownSupply,
}

const SHIP_NAMES: [&str; 24] = [
    "Gull's Folly",
    "Saltpenny",
    "Merry Widow",
    "Kestrel",
    "Brass Monkey",
    "Tern",
    "Lady Ashgrove",
    "Wayward",
    "Cormorant",
    "Second Chance",
    "Bitter Lime",
    "Silver Eel",
    "Hangman's Luck",
    "Dauntless",
    "Old Grudge",
    "Sea Cat",
    "Fortune's Fool",
    "Black Pearl Diver",
    "Quiet Tide",
    "Mollusk",
    "Red Kettle",
    "Swift Return",
    "Whelk",
    "Salt Wife",
];
const CAPTAINS: [&str; 20] = [
    "Anne Rook",
    "Ned Hollis",
    "Silas Crane",
    "Mary Thorne",
    "Jack Vane",
    "Bess Calloway",
    "Ezra Pike",
    "Tom Gunn",
    "Moll Fenwick",
    "Abe Quill",
    "Grace Merrow",
    "Kit Larkin",
    "Hob Teague",
    "Nell Starling",
    "Dirk Hale",
    "Peg Coffin",
    "Rufus Marr",
    "Lettie Bow",
    "Cal Drummond",
    "Wat Fisher",
];

impl World {
    pub fn new(seed: u64) -> World {
        let terrain = Terrain::generate(seed);
        let mut rng = Rng::new(seed ^ 0xa11ce);
        let mut fog = Vec::new();
        let mut tries = 0;
        while fog.len() < 40 && tries < 4000 {
            tries += 1;
            let p = v2(rng.range_f(10.0, MAP as f32 - 10.0), rng.range_f(10.0, MAP as f32 - 10.0));
            if terrain.sd_at(p) > 14.0 && p.dist(terrain.center()) < terrain.atlas.spec.wall_r {
                fog.push(FogBank { pos: p, r: rng.range_f(8.0, 16.0), wave: None });
            }
        }
        let storm = Storm { pos: v2(MAP as f32 * 0.8, MAP as f32 * 0.55), vel: v2(-0.15, 0.17), r: 22.0 };
        for ar in &terrain.atlas.archipelagos {
            if ar.wave > DEMO_START_WAVE {
                fog.push(FogBank { pos: ar.center, r: ar.radius * 1.5 + 4.0, wave: Some(ar.wave) });
            }
        }
        let mut sea = Sea::new(&terrain, seed);
        sea.storm = (storm.pos, storm.r);
        let boards: Vec<Board> = terrain.atlas.crowns.iter().map(|c| Board::new(&mut rng, c.spec().starter)).collect();
        let home = terrain.atlas.crowns.iter().position(|c| c.name() == "Vell").unwrap_or(0);
        let mut storage = vec![Inv::new(); terrain.hubs.len()];
        let captain = Captain {
            name: "You".into(),
            skills: Skills::default(),
            charms: vec![Charm::SeaGlass, Charm::CompassRose],
            storage: {
                storage[home] = Inv::with(&[
                    (Item::Pine, 24),
                    (Item::Hemp, 30),
                    (Item::Fish, 12),
                    (Item::Rum, 10),
                    (Item::Rations, 10),
                    (Item::Powder, 30),
                    (Item::Iron, 6),
                    (Item::Rope, 6),
                    (Item::Canvas, 4),
                ]);
                storage
            },
            home,
            hangar: Vec::new(),
            courier_ready: 0,
            objectives: [false; 9],
            ships_sunk: 0,
            ships_lost: 0,
            pack: Pack::default(),
            exp: 0,
        };
        let outpost = crate::bounty::Outpost::new(seed, terrain.islands.len());
        let land = Land::generate(&terrain, seed);
        let workshops = crate::crafting::Workshops::new(&terrain);
        let hub_names: Vec<String> = (0..terrain.hubs.len()).map(|h| terrain.hub_name(h).to_string()).collect();
        let crown = crate::privateers::CrownSupply::new(seed, &hub_names);
        let mut terrain = terrain;
        terrain.towns = crate::cove::lay_out(&terrain, &workshops);
        let mut w = World {
            terrain,
            ships: Vec::new(),
            ais: Vec::new(),
            next_id: 1,
            tick: 0,
            clock_shift: 0,
            rng,
            wild_rng: Rng::new(seed ^ 0x5e4_11fe),
            kraken_rng: Rng::new(seed ^ crate::monsters::KRAKEN_DICE),
            serpent_rng: Rng::new(seed ^ crate::monsters::SERPENT_DICE),
            weather_rng: Rng::new(seed ^ WEATHER_DICE),
            raid_rng: Rng::new(seed ^ RAID_DICE),
            sea,
            balls: Vec::new(),
            land,
            workshops,
            projects: Vec::new(),
            monsters: crate::monsters::MonsterCfg::default(),
            kraken: None,
            krakens_slain: 0,
            fishery: crate::fishing::Fishery::new(seed),
            serpent: None,
            serpents_slain: 0,
            giants: crate::monsters::cyclops::Giants::new(seed),
            ghost: crate::monsters::ghost_ship::Ghosts::new(seed),
            megs: crate::monsters::megalodon::Megalodons::new(seed),
            blood: crate::blood::Blood::default(),
            sealife: Vec::new(),
            dolphin_lull: 0,
            glass_up: false,
            god_mode: false,
            diver: crate::diving::Diver::default(),
            reef: crate::reef::Reef::new(seed),
            next_ball: 0,
            volleys: Vec::new(),
            next_volley: 0,
            gun_stats: [0; 5],
            wrecks: Vec::new(),
            crates: Vec::new(),
            fog,
            storm,
            boards,
            open_wave: DEMO_START_WAVE,
            wave_timer: WAVE_TICKS,
            captain,
            player: 0,
            pstate: PlayerState::Sailing,
            events: Vec::new(),
            boardings: Vec::new(),
            intent: Intent::default(),
            work: None,
            work_timer: 0,
            flare_wait: None,
            escort_wait: None,
            coves: Vec::new(),
            dock_ticks: 0,
            was_safe: true,
            spawn_cd: 0,
            hauler_cd: 30,
            pirate_cfg: crate::pirates::PirateConfig::default(),
            bands: Vec::new(),
            musters: Vec::new(),
            prizes: Default::default(),
            factions: crate::factions::Factions::new(seed),
            swept: Vec::new(),
            next_band: 1,
            band_cd: 20,
            crew: crate::crew::Crew::default(),
            spoil_msg_at: 0,
            estate: crate::holdings::Estate::default(),
            voyage: crate::voyage::Voyage::default(),
            outpost,
            afterlife: crate::respawn::Afterlife::new(seed),
            crown,
        };
        // Starter cutter in your home hub's harbor.
        let dock = w.dock_tile(w.terrain.hub_dock(home));
        let pos = w.find_spot(dock, HullKind::Cutter, Dir8::SE).unwrap_or(dock);
        let id = w.spawn_ship(HullKind::Cutter, Faction::Player, "Driftwood", "You", pos, Dir8::SE);
        {
            let s = w.ship_mut(id).unwrap();
            // no free shot: you knap it, cast it, or take it (docs/CREW.md)
            s.hold = Inv::with(&[(Item::Powder, 20), (Item::Rations, 3), (Item::Rum, 2)]);
        }
        w.player = id;
        for _ in 0..5 {
            w.spawn_npc(crate::ai::Role::Merchant);
        }
        w
    }

    // ---------------------------------------------------------------- helpers

    pub fn ship(&self, id: u32) -> Option<&Ship> {
        if id == 0 {
            return None;
        }
        self.ships.iter().find(|s| s.id == id)
    }

    pub fn ship_mut(&mut self, id: u32) -> Option<&mut Ship> {
        if id == 0 {
            return None;
        }
        self.ships.iter_mut().find(|s| s.id == id)
    }

    pub fn ship_idx(&self, id: u32) -> Option<usize> {
        self.ships.iter().position(|s| s.id == id)
    }

    pub fn player_ship(&self) -> Option<&Ship> {
        self.ship(self.player)
    }

    pub fn msg(&mut self, text: impl Into<String>, kind: MsgKind) {
        self.events.push(Event::Msg(text.into(), kind));
    }

    pub fn random_ship_name(&mut self) -> String {
        self.rng.pick(&SHIP_NAMES).to_string()
    }

    pub fn random_captain(&mut self) -> String {
        self.rng.pick(&CAPTAINS).to_string()
    }

    pub fn spawn_ship(&mut self, kind: HullKind, faction: Faction, name: &str, captain: &str, pos: (i32, i32), facing: Dir8) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.ships.push(Ship::new(id, kind, faction, name, captain, pos, facing));
        id
    }

    pub fn xp(&mut self, s: Skill, amount: u32) {
        let before = self.captain.skills.level(s);
        if let Some(l) = self.captain.skills.add(s, amount) {
            self.events.push(Event::LevelUp(s, l));
            let opened = World::unlocked_by_skill(s, before, l);
            if !opened.is_empty() {
                self.msg(format!("{} {}: you can make {} now", s.name(), l, opened.join(", ").to_lowercase()), MsgKind::Good);
            }
        }
        self.gain_exp(amount);
    }

    pub fn complete(&mut self, objective: usize) {
        if !self.captain.objectives[objective] {
            self.captain.objectives[objective] = true;
            self.msg(format!("Objective complete: {}", OBJECTIVES[objective]), MsgKind::Good);
        }
    }

    /// Which hub's harbor a point is in, if any.
    pub fn harbor_at(&self, p: Vec2) -> Option<usize> {
        (0..self.terrain.hubs.len()).find(|&k| {
            let (x, y) = self.terrain.hub_dock(k);
            p.dist(v2(x as f32 + 0.5, y as f32 + 0.5)) < DOCK_RADIUS
        })
    }

    pub fn in_dock_zone(&self, p: Vec2) -> bool {
        self.harbor_at(p).is_some()
    }

    /// The hub you're dealing with: where you're docked, else the nearest one.
    pub fn docked_hub(&self) -> usize {
        match self.pstate {
            PlayerState::Docked(DockSite::Hub(h)) => h,
            _ => self.player_ship().map(|s| self.terrain.nearest_hub(s.center())).unwrap_or(self.captain.home),
        }
    }

    /// Can this island be claimed and worked yet (has its fog lifted)?
    pub fn charted(&self, island: usize) -> bool {
        self.terrain.islands[island].wave <= self.open_wave
    }

    /// Zone label for a position: what rules apply here.
    pub fn zone_at(&self, p: Vec2) -> Zone {
        let (x, y) = (p.x as i32, p.y as i32);
        if self.in_dock_zone(p) {
            Zone::Harbor
        } else if self.terrain.in_lane(x, y) {
            Zone::Lane
        } else if self.terrain.in_crown(x, y) {
            Zone::Crown
        } else {
            Zone::Deep
        }
    }

    /// Can this ship be attacked (and therefore attack) right now?
    pub fn attackable(&self, s: &Ship) -> bool {
        if !s.alive || s.sinking.is_some() || s.faction == Faction::Crown || s.cover > 0 {
            return false;
        }
        match self.zone_at(s.center()) {
            Zone::Harbor => false,
            Zone::Lane | Zone::Deep => true,
            Zone::Crown => s.lane_flag > 0,
        }
    }

    pub fn hostile(&self, a: &Ship, b: &Ship) -> bool {
        // Who decides, in order (the first that has a say is the last word):
        // 1. a privateer company's ship fights only who the company is at war with
        //    (`privateers.rs`);
        if self.company_of(a) != 0 || self.company_of(b) != 0 {
            return self.company_hostile(a, b);
        }
        // 2. pirate bands fight anyone flying another band's colours (and the old free
        //    pirates), except their allies (`factions.rs`);
        if a.faction == Faction::Pirate && b.faction == Faction::Pirate {
            return a.band != b.band && (a.band != 0 || b.band != 0) && !self.factions.allied(a.band, b.band);
        }
        // 3. otherwise the factions' `fights` in `ship::FACTIONS`.
        a.faction.fights(b.faction)
    }

    /// Whether a hull at this tile and facing floats clear of the ground (every point of her
    /// footprint in deep enough water).
    pub fn fits(&self, kind: HullKind, pos: (i32, i32), facing: Dir8) -> bool {
        let deep = kind.spec().deep;
        let lb = kind.spec().rowed;
        Ship::footprint_at(kind, pos, facing).into_iter().all(|p| if lb { self.terrain.passable_longboat_at(p) } else { self.terrain.passable_at(p, deep) })
    }

    /// `fits` at a world point.
    pub fn fits_at(&self, kind: HullKind, p: Vec2, facing: Dir8) -> bool {
        self.fits(kind, tile_of(p), facing)
    }

    /// The person-sized tile at the middle of a 10 m navigation cell (docks, AI goals).
    pub fn dock_tile(&self, cell: (i32, i32)) -> (i32, i32) {
        tile_of(v2(cell.0 as f32 + 0.5, cell.1 as f32 + 0.5))
    }

    /// The person-sized tile under a world point.
    pub fn tile_at(&self, p: Vec2) -> (i32, i32) {
        tile_of(p)
    }

    pub(crate) fn blocked(&self, id: u32, kind: HullKind, pos: (i32, i32), facing: Dir8) -> bool {
        self.blocker(id, kind, pos, facing).is_some()
    }

    /// The ship (index) whose hull a hull at this spot would run into, if any.
    pub(crate) fn blocker(&self, id: u32, kind: HullKind, pos: (i32, i32), facing: Dir8) -> Option<usize> {
        // Crown escorts are scenery: they neither block nor get blocked.
        if self.ship(id).map(|s| s.faction == Faction::Crown).unwrap_or(false) {
            return None;
        }
        let c = tile_center(pos);
        let reach = kind.spec().length * 0.5;
        let mut fp: Option<Vec<Vec2>> = None;
        for (oi, o) in self.ships.iter().enumerate() {
            if o.id == id || !o.alive || o.sinking.is_some() || o.faction == Faction::Crown {
                continue;
            }
            if o.center().dist(c) > reach + o.spec().length * 0.5 + 0.2 {
                continue;
            }
            let pts = fp.get_or_insert_with(|| Ship::footprint_at(kind, pos, facing));
            if pts.iter().any(|&p| Ship::covers(o.kind, o.pos, o.facing, p, 0.03)) {
                return Some(oi);
            }
        }
        None
    }

    /// Find a free spot for a hull near `near` (spiral search, a few tiles at a time).
    pub fn find_spot(&self, near: (i32, i32), kind: HullKind, facing: Dir8) -> Option<(i32, i32)> {
        self.find_spot_ignoring(near, kind, facing, 0)
    }

    /// `find_spot`, treating ship `ignore` as already gone (a ship about to be replaced).
    pub fn find_spot_ignoring(&self, near: (i32, i32), kind: HullKind, facing: Dir8, ignore: u32) -> Option<(i32, i32)> {
        const STRIDE: i32 = 3;
        for r in 0..40i32 {
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dy.abs() != r {
                        continue;
                    }
                    let p = (near.0 + dx * STRIDE, near.1 + dy * STRIDE);
                    if self.fits(kind, p, facing) && !self.blocked(ignore, kind, p, facing) {
                        return Some(p);
                    }
                }
            }
        }
        None
    }

    pub fn crew_eff(&self, s: &Ship) -> f32 {
        let mut e = s.crew_ratio();
        if !s.fed {
            e *= 0.75;
        }
        if s.faction == Faction::Player {
            e *= 0.85 + 0.003 * self.captain.skills.level(Skill::Command) as f32;
        } else {
            e *= 0.9;
        }
        e.clamp(0.0, 1.0)
    }

    pub fn wind_factor(&self, facing: Dir8) -> f32 {
        POINT_OF_SAIL[Dir8::steps_between(facing, self.sea.wind) as usize]
    }

    /// The point of sail on any heading (radians), between the eight: she picks up and loses
    /// speed smoothly as she comes round through the wind.
    pub fn wind_factor_at(&self, heading: f32) -> f32 {
        let steps = crate::ship::wrap(heading - self.sea.wind.angle()).abs() / std::f32::consts::FRAC_PI_4;
        let k = (steps.floor() as usize).min(3);
        let t = (steps - k as f32).clamp(0.0, 1.0);
        POINT_OF_SAIL[k] + (POINT_OF_SAIL[k + 1] - POINT_OF_SAIL[k]) * t
    }

    /// Which way she's really pointing: her free heading for your ship, the eight for others.
    pub fn bow(&self, s: &Ship) -> Vec2 {
        if s.free {
            angle_vec(s.heading)
        } else {
            s.facing.vec()
        }
    }

    pub fn effective_speed(&self, s: &Ship) -> f32 {
        let sp = s.spec();
        if sp.rowed {
            return if s.sail > 0 { sp.speed } else { 0.0 };
        }
        if s.derelict || s.crew < 0.5 {
            return 0.0;
        }
        let wf = if s.free { self.wind_factor_at(s.heading) } else { self.wind_factor(s.facing) };
        let mut v = sp.speed * wf * self.sea_speed_factor(s) * SAIL_LEVELS[s.sail as usize];
        v *= 0.25 + 0.75 * s.sail_ratio();
        v *= 0.55 + 0.45 * self.crew_eff(s);
        if s.faction == Faction::Player {
            v *= 1.0 + 0.004 * self.captain.skills.level(Skill::Navigation) as f32;
        }
        v * (1.0 + crate::holdings::refit_bonus(&s.refits, |d| d.speed)) * s.plate_def().speed
    }

    /// How wind strength and the sea change a hull's speed: light airs starve it, a fresh
    /// breeze drives it, head seas stop small hulls dead while big ones shoulder through,
    /// following seas give a little surf, chop slows everyone.
    pub fn sea_speed_factor(&self, s: &Ship) -> f32 {
        let c = s.center();
        let fwd = self.bow(s);
        let f = self.sea.force_at(c);
        let wind = 0.22 + 0.86 * smoothstep(0.0, 4.0, f) + 0.12 * smoothstep(4.0, 8.0, f);
        let (ss, cs) = self.sea.local_scales(c, self.sea.gust01(c));
        let size = (s.spec().length / 2.2).max(0.6);
        let (mut head, mut follow, mut beam) = (0.0, 0.0, 0.0);
        for sw in &self.sea.swells {
            let h = sw.h * ss;
            let d = fwd.dot(angle_vec(sw.angle));
            if d < 0.0 {
                head += h * -d;
            } else {
                follow += h * d;
            }
            beam += h * (1.0 - d * d).max(0.0).sqrt();
        }
        let chop = self.sea.chop_h * cs;
        let waves = 1.0 - ((2.2 * head + 0.5 * beam) / size).min(0.5) + (0.5 * follow / size).min(0.08) - (1.2 * chop / size).min(0.12);
        wind * waves
    }

    pub fn reload_ticks(&self, s: &Ship) -> u32 {
        let mut r = 6.0 * (1.6 - 0.6 * self.crew_eff(s)) * (1.0 - crate::holdings::refit_bonus(&s.refits, |d| d.reload)) * s.gun_def().reload;
        if s.faction == Faction::Player {
            r *= 1.0 - 0.004 * self.captain.skills.level(Skill::Gunnery) as f32;
            if self.captain.has(Charm::SeaGlass) {
                r *= 0.9;
            }
        }
        (r.round() as u32).max(2)
    }

    pub fn vision(&self) -> f32 {
        let Some(s) = self.player_ship() else { return 10.0 };
        let mut v = s.spec().vision + self.captain.skills.level(Skill::Lookout) as f32 / 12.0;
        if self.captain.has(Charm::CompassRose) {
            v += 2.0;
        }
        if self.glass_raised() {
            v *= self.glass_reach();
        }
        if self.in_storm(s.center()) {
            v *= 0.65;
        }
        if self.fog_at(s.center()) > 0.5 {
            v = v.min(4.5);
        }
        v
    }

    /// Whether the player can currently see this ship (vision radius, fog).
    pub fn visible(&self, s: &Ship) -> bool {
        let Some(p) = self.player_ship() else { return true };
        if s.id == p.id || s.faction == Faction::Player {
            return true;
        }
        let d = p.center().dist(s.center());
        if d > self.vision() {
            return false;
        }
        !(self.fog_at(s.center()) > 0.5 && d > 3.5)
    }

    // ---------------------------------------------------------------- the tick

    /// One 0.6 s server tick. Each system is an `impl World` method in its own file; this
    /// is the one place that says in what order they run.
    ///
    /// The order is part of the game: systems share `rng`, so moving a call changes every
    /// roll after it, and the rule tests and replays depend on it. To add a system, write its
    /// `fn x_tick(&mut self)` next to its state and call it here in the phase where it
    /// belongs (usually at the end of a phase, so existing rolls stay where they are).
    pub fn step(&mut self) {
        self.tick += 1;

        // --- the wild: the land (its own dice, `land.rng`), sea life (`wild_rng`), and the monsters.
        // Every monster rolls only its own dice (its `dice` in `monsters::MONSTERS`), never
        // `rng` or `wild_rng`: `tests/monster_dice.rs` holds each one to that.
        self.land.dread = self.dread_r();
        self.land.tick(&self.terrain, self.tick);
        self.beasts_bite();
        for s in &mut self.ships {
            s.ease_jolt();
        }
        self.monsters_tick(crate::monsters::TickSlot::BeforeBlood);
        // (no dice: blood spreads and fades, and the wounded bleed)
        self.blood_tick();
        self.sealife_tick();
        // (the diver and the reef round them roll their own dice: `reef.rng`)
        self.dive_tick();
        self.monsters_tick(crate::monsters::TickSlot::AfterDiver);

        // --- remember where every ship was, for the renderer to interpolate from
        for s in &mut self.ships {
            let e = s.exact();
            s.prev_step = e - s.prev_exact;
            s.prev_exact = e;
            s.prev_turn = crate::ship::wrap(s.heading - s.prev_heading);
            s.prev_heading = s.heading;
            s.prev_pos = s.pos;
            s.prev_facing = s.facing;
            s.swing_age = s.swing_age.saturating_add(1);
        }

        // --- weather (its own dice: `weather_rng`), then orders: the player's, the crew's, the
        // AI captains'
        self.environment();
        self.apply_intent();
        self.crew_tick();
        self.spoil_tick();
        self.ai_think();
        self.voyage_tick();
        // (no dice: captains brace for the freak weather they can see coming)
        self.brace_for_freaks();

        // --- the sea: movement, guns, boarding, sinking
        self.movement();
        self.zones();
        self.firing();
        self.ballistics();
        self.batteries();
        self.boarding_tick();
        self.sinking_tick();

        // --- work, salvage and the slower world systems
        self.work_tick();
        self.fishing_tick();
        self.crates_tick();
        self.storm_tick();
        self.courier_tick();
        self.captive_check();
        if self.tick % 5 == 0 {
            self.markets_tick();
            self.waves_tick();
        }
        self.ai_population();
        // (no dice) the harbor master keeps your way out of harbor clear
        self.keep_fairway();
        self.pirates_tick();
        self.prizes_tick();
        // (raids on your coves roll their own dice: `raid_rng`)
        self.estate_tick();
        // (factions roll their own dice: `factions.rng`)
        self.factions_tick();
        // (the outpost rolls its own dice: `outpost.rng`)
        self.outpost_tick();
        // (death and contested coves roll their own dice: `afterlife.rng`)
        self.afterlife_tick();
        // (the stores and companies roll their own dice: `crown.rng`)
        self.crown_supply_tick();
        // (debug: no dice) god mode tops the captain and their ship back up
        self.god_tick();

        self.tidy();
    }

    /// Every hub's barter board: NPC offers come and go and fill your standing orders.
    fn markets_tick(&mut self) {
        for h in 0..self.boards.len() {
            let msgs = self.boards[h].tick(&mut self.rng, self.tick, &mut self.captain.storage[h]);
            let hub = self.terrain.hub_name(h).to_string();
            for m in msgs {
                self.msg(format!("{}: {}", hub, m), MsgKind::Good);
            }
        }
    }

    /// End of tick: drop sunk ships and their captains' AI, and the player's ship id if she's gone.
    fn tidy(&mut self) {
        self.ships.retain(|s| s.alive);
        let live: Vec<u32> = self.ships.iter().map(|s| s.id).collect();
        self.ais.retain(|a| live.contains(&a.ship));
        if self.player != 0 && self.ship(self.player).is_none() {
            self.player = 0;
        }
    }
}

/// Salts for the weather's and the raids' own dice (`World::weather_rng`, `World::raid_rng`).
pub const WEATHER_DICE: u64 = 0x3ea7_4e12;
pub const RAID_DICE: u64 = 0x2a1d_5e75;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Harbor,
    Crown,
    Lane,
    Deep,
}
