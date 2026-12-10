//! Which parts of the `World` are saved, the file around them, and reading and writing it.

use super::{corrupt, patch_struct, persist_struct, In, LoadError, Out, Res, Tables};
use crate::world::World;
use sg_engine::math::Vec2;
use std::path::Path;

/// The save the menu writes and loads (next to where the game runs, like `saltgrave.cfg`).
pub const SAVE_FILE: &str = "saltgrave.sav";
/// Where the game saves itself: when you quit, and every few minutes of play.
pub const AUTOSAVE_FILE: &str = "saltgrave_auto.sav";

// Every field of `World`: saved whole, laid over the seed's copy, or not saved. A new field
// won't compile until it's in one of the three lists.
patch_struct!(World {
    // ships and the captains sailing them
    ships, ais, next_id, balls, next_ball, volleys, next_volley, gun_stats, boardings, wrecks, crates,
    // time and dice (time of day is `tick + clock_shift`)
    tick, clock_shift, rng, wild_rng,
    // (the kraken's and serpent's own dice: a save from before they had them keeps the seed's)
    kraken_rng, serpent_rng,
    // (the weather's and the raids' own dice: older saves keep the seed's)
    weather_rng, raid_rng,
    // weather
    fog, storm, open_wave, wave_timer,
    // monsters and wild things
    kraken, krakens_slain, serpent, serpents_slain, giants, ghost, megs, blood, sealife, dolphin_lull, fishery, diver, reef,
    // the captain, their goods, and where they are
    captain, player, pstate, work, work_timer, flare_wait, escort_wait, dock_ticks, was_safe, spoil_msg_at, crew, voyage,
    // hubs, coves and the yard
    boards, coves, workshops, projects,
    // pirates
    bands, musters, swept, next_band, band_cd, spawn_cd, hauler_cd,
} patch {
    // the seed makes these; only what changes is saved
    terrain, sea, land,
    // these carry tuning (`cfg`) that a loaded game takes from this build
    prizes, factions, estate, outpost, afterlife,
    // (a save from before the Crown stores keeps the fresh stores and companies the seed makes)
    crown,
} unsaved {
    // settings (put back from `Settings` by the game) and tuning
    monsters, pirate_cfg,
    // what happened this tick, and the keys held: gone by the next one
    events, intent,
    // the spyglass at your eye: a loaded game starts with it lowered
    glass_up,
    // the debug panel's god mode: a loaded game starts mortal
    god_mode,
});

/// What a save says about itself (shown before it's loaded).
#[derive(Clone, Debug, PartialEq)]
pub struct SaveInfo {
    pub seed: u64,
    /// Ticks played.
    pub tick: u64,
    /// The day (from 1) and time ("Day 3, 14:20").
    pub when: String,
    pub level: u32,
    /// Where the captain is ("Docked at Vell", "At sea"...).
    pub place: String,
}
persist_struct!(SaveInfo { seed, tick, when, level, place });

/// Where the person playing stands, for the client to put them back (the world itself doesn't
/// know where you're walking ashore or on deck).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClientState {
    /// On foot ashore, or swimming over the side.
    pub walker: Option<WalkerAt>,
    /// Walking your own deck at sea: (ship id, tile, facing).
    pub deck: Option<(u32, (i32, i32), f32)>,
}
persist_struct!(ClientState { walker, deck });

#[derive(Clone, Debug, PartialEq)]
pub struct WalkerAt {
    pub hub: usize,
    pub at_hub: bool,
    pub island: usize,
    pub landing: Option<Vec2>,
    pub open_sea: bool,
    pub tile: (i32, i32),
    pub facing: f32,
}
persist_struct!(WalkerAt { hub, at_hub, island, landing, open_sea, tile, facing });

/// A cheap check that this build makes the same world from the seed as the one saved: the
/// number of islands, their names and where they lie.
fn world_check(w: &World) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |b: &[u8]| {
        for &x in b {
            h ^= x as u64;
            h = h.wrapping_mul(0x100_0000_01b3);
        }
    };
    eat(&(w.terrain.islands.len() as u64).to_le_bytes());
    eat(&(w.terrain.hubs.len() as u64).to_le_bytes());
    for isl in &w.terrain.islands {
        eat(isl.name.as_bytes());
        eat(&isl.center.x.to_bits().to_le_bytes());
        eat(&isl.center.y.to_bits().to_le_bytes());
    }
    h
}

impl SaveInfo {
    pub fn of(w: &World) -> SaveInfo {
        use crate::world::{DockSite, PlayerState};
        let t = w.tick + w.clock_shift;
        // the clock starts at 09:00 on day 1
        let hours = crate::clock::START_HOUR as f64 + t as f64 / crate::clock::DAY_TICKS as f64 * 24.0;
        let day = (hours / 24.0).floor() as u64 + 1;
        let when = format!("Day {}, {}", day, crate::clock::hhmm(w.hour()));
        let place = match &w.pstate {
            PlayerState::Sailing => "At sea".to_string(),
            PlayerState::Docked(DockSite::Hub(h)) => format!("Docked at {}", w.terrain.hub_name(*h)),
            PlayerState::Docked(DockSite::Cove(i)) => format!("At your cove on {}", w.terrain.islands[*i].name),
            PlayerState::Ashore(i) => format!("Ashore on {}", w.terrain.islands[*i].name),
            PlayerState::Captive { .. } => "Held captive".to_string(),
            PlayerState::Captor { .. } => "Holding a prisoner".to_string(),
        };
        SaveInfo { seed: w.terrain.atlas.seed, tick: w.tick, when, level: w.level(), place }
    }
}

const TOP: &str = "Save";
const TOP_FIELDS: &[&str] = &["seed", "check", "info", "world", "client"];

/// The whole game as bytes (`client`: where the player stands, from the game's client).
pub fn encode(w: &World, client: Option<&ClientState>) -> Vec<u8> {
    let mut o = Out::new();
    o.begin_struct(TOP, TOP_FIELDS);
    o.field(&w.terrain.atlas.seed);
    o.field(&world_check(w));
    o.field(&SaveInfo::of(w));
    o.field_patch(w);
    o.field(&client.cloned());
    o.finish()
}

/// What a save says about itself, without loading the world.
pub fn peek(bytes: &[u8]) -> Res<SaveInfo> {
    let (tables, body) = Tables::read(bytes)?;
    let f = tables.reader(body).begin_struct()?;
    f.req(TOP, "info")
}

/// Make the world from the save's seed and lay the save over it.
pub fn decode(bytes: &[u8]) -> Res<(World, Option<ClientState>)> {
    let (tables, body) = Tables::read(bytes)?;
    let mut i: In = tables.reader(body);
    let f = i.begin_struct()?;
    let seed: u64 = f.req(TOP, "seed")?;
    let check: u64 = f.req(TOP, "check")?;
    let mut w = World::new(seed);
    if world_check(&w) != check {
        return Err(LoadError::WorldChanged(format!("seed {seed} makes different islands in this build")));
    }
    f.patch(TOP, "world", &mut w)?;
    // a spyglass bought or made before every captain had one free: it's the free one now
    w.captain.pack.slots.retain(|&t| t != crate::forage::Thing::Spyglass);
    if w.player != 0 && w.ship(w.player).is_none() {
        return corrupt("the ship you command isn't in the save");
    }
    let client: Option<ClientState> = f.opt::<Option<ClientState>>(TOP, "client")?.flatten();
    Ok((w, client))
}

/// Write the save next to `path` and move it into place, so a crash mid-write never leaves a
/// half-written save where the good one was.
pub fn write_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = std::path::PathBuf::from(tmp);
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

pub fn read_file(path: &Path) -> Res<Vec<u8>> {
    std::fs::read(path).map_err(|e| LoadError::Io(format!("couldn't read {}: {e}", path.display())))
}

impl World {
    /// The whole game as bytes (see `save`).
    pub fn save_bytes(&self) -> Vec<u8> {
        encode(self, None)
    }

    /// A game from `save_bytes`.
    pub fn load_bytes(bytes: &[u8]) -> Res<World> {
        decode(bytes).map(|(w, _)| w)
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        write_file(path, &self.save_bytes())
    }

    pub fn load_from(path: &Path) -> Res<World> {
        World::load_bytes(&read_file(path)?)
    }
}
