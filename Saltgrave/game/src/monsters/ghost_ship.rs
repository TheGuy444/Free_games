//! The ghost ship. Late at night (23:00 to 03:00), out on open water away from Crown waters,
//! long low horns sound far off across the black water. Then a ship takes shape out of the
//! mist a hundred metres off: pale rotten canvas, cold green lanterns and nobody at her helm.
//! She lies broadside on and fires a couple of volleys at every ship within reach of her guns,
//! the player, pirates, merchants and privateers alike. Most of what she fires is spectral (ghost rounds that burst
//! into cold green mist against a hull and leave no mark), but some of it is real iron that
//! holes a ship like any other ball. Then her horn sounds once more and she fades away.
//!
//! She can't be fought: she isn't on `World::ships`, so shot goes straight through her. Her
//! dice are her own (`Ghosts::rng`), so her coming and going never shifts the rest of the
//! simulation (only her real balls, once they land, roll damage like any other shot).
//!
//! The horns are told in the log, drawn as a pulse of green light where they come from, and
//! pushed as `Event::Horn`, which `audio` plays as long low horns echoing off the water.

use crate::ship::Ship;
use crate::world::{Event, MsgKind, PlayerState, World, Zone};
use sg_engine::math::{angle_vec, Vec2};
use sg_engine::Rng;

/// Salt for the ghost ship's own dice (`seed ^ DICE`; see `monsters::MONSTERS`).
pub const DICE: u64 = 0x6405_75b1;

/// The id her balls (and her drawn hull) go by: no real ship ever has it.
pub const GHOST_ID: u32 = u32::MAX;
/// The hours she sails: from this hour of the night...
pub const LATE_FROM: f32 = 23.0;
/// ...to this one.
pub const LATE_TO: f32 = 3.0;
/// Chance a tick, while you're out at sea in the late hours, that her horns sound. The late
/// hours are 400 ticks a night, so about one night in three.
pub const RISE_CHANCE: f32 = 1.0 / 1000.0;
/// How far off she appears (world units: ~110 m), out past where a broadside reaches.
pub const APPEAR_R: f32 = 11.0;
/// Her guns reach this far: every ship this close is a target.
pub const FIRE_R: f32 = 12.5;
/// The most ships she fires on in one volley (nearest first).
pub const MAX_TARGETS: usize = 3;
/// Guns in her broadside.
pub const GUNS: usize = 8;
/// Share of her shot that is only spectral.
pub const GHOST_SHARE: f32 = 0.75;
/// Volleys she fires: at least this many...
pub const MIN_VOLLEYS: u8 = 2;
/// ...and at most this many.
pub const MAX_VOLLEYS: u8 = 3;
/// Ticks of horns in the dark before she shows (~8 s).
pub const HORN_TICKS: u16 = 14;
/// Ticks she takes to come up out of the mist.
const RISE_TICKS: u16 = 10;
/// Ticks between her volleys (~5 s).
pub const VOLLEY_GAP: u16 = 8;
/// Ticks she lies there after her last volley, before she fades.
const LINGER_TICKS: u16 = 6;
/// Ticks she takes to fade away.
pub const FADE_TICKS: u16 = 12;
/// If she's had no one to shoot for this long, she goes.
const IDLE_TICKS: u16 = 40;
/// Her drift (world units a tick): steerage way, and no more...
const DRIFT: f32 = 0.05;
/// ...except that she keeps her distance off you however you crack on: no wind drives her, and
/// she glides along at up to this (world units a tick, faster than anything under sail).
const KEEP_PACE: f32 = 1.4;
/// Once she's been, not again for a day.
const LULL_TICKS: u32 = crate::clock::DAY_TICKS as u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Horns far off in the dark; nothing to see yet (ticks left).
    Horns(u16),
    /// Taking shape out of the mist (ticks left).
    Rising(u16),
    /// Lying broadside on, guns run out (ticks to her next volley).
    Firing(u16),
    /// Her volleys fired, lying there a moment longer (ticks left).
    Lingering(u16),
    /// Fading into the mist (ticks left).
    Fading(u16),
}

#[derive(Clone, Debug)]
pub struct GhostShip {
    pub phase: Phase,
    pub pos: Vec2,
    pub prev: Vec2,
    /// Which way her bow points (radians, 0 = north).
    pub heading: f32,
    /// Which way she lies broadside on to you: +1 with you on her port side, -1 starboard.
    pub turn: f32,
    /// Volleys still to fire, and fired.
    pub volleys_left: u8,
    pub fired: u8,
    /// Ticks she's waited with no one in reach.
    pub idle: u16,
    /// Whether the log has told you about a ghost round / a real one this volley.
    pub(crate) told_ghost: bool,
    pub(crate) told_real: bool,
}

impl GhostShip {
    /// How much of her shows, 0 (not there) .. 1 (as solid as she gets).
    pub fn shown(&self) -> f32 {
        match self.phase {
            Phase::Horns(_) => 0.0,
            Phase::Rising(t) => 1.0 - t as f32 / RISE_TICKS as f32,
            Phase::Firing(_) | Phase::Lingering(_) => 1.0,
            Phase::Fading(t) => t as f32 / FADE_TICKS as f32,
        }
    }
    /// How loud her horn is right now, 0..1 (for drawing the pulse of light it comes from).
    pub fn horn(&self) -> f32 {
        match self.phase {
            Phase::Horns(t) => {
                // two long blasts
                let k = (HORN_TICKS - t) as f32;
                let blast = |at: f32| (1.0 - ((k - at) / 3.0).abs()).max(0.0);
                blast(1.5).max(blast(8.5))
            }
            Phase::Fading(t) if t + 3 > FADE_TICKS => 1.0,
            _ => 0.0,
        }
    }
    /// Her guns are run out and she's here.
    pub fn present(&self) -> bool {
        matches!(self.phase, Phase::Firing(_) | Phase::Lingering(_))
    }
}

/// The ghost ship's state on `World`.
#[derive(Clone, Debug)]
pub struct Ghosts {
    pub ship: Option<GhostShip>,
    /// Ticks before she can come again.
    pub lull: u32,
    /// How many times she's been seen this game.
    pub sightings: u32,
    pub(crate) rng: Rng,
}

impl Ghosts {
    pub fn new(seed: u64) -> Ghosts {
        Ghosts { ship: None, lull: 0, sightings: 0, rng: Rng::new(seed ^ DICE) }
    }
}

/// Is this hour one she sails in?
pub fn late_hour(hour: f32) -> bool {
    let h = hour.rem_euclid(24.0);
    h >= LATE_FROM || h < LATE_TO
}

/// Where something at `at` lies from a ship at `c` heading `fwd`: "off the port bow".
pub fn bearing(c: Vec2, fwd: Vec2, at: Vec2) -> &'static str {
    let d = (at - c).norm();
    let ahead = d.dot(fwd);
    let stbd = d.dot(sg_engine::math::v2(-fwd.y, fwd.x)) > 0.0;
    match (ahead > 0.5, ahead < -0.5, stbd) {
        (true, _, true) => "off the starboard bow",
        (true, _, false) => "off the port bow",
        (_, true, true) => "off the starboard quarter",
        (_, true, false) => "off the port quarter",
        (_, _, true) => "off the starboard beam",
        (_, _, false) => "off the port beam",
    }
}

impl World {
    /// The late hours, when she sails.
    pub fn late_night(&self) -> bool {
        late_hour(self.hour())
    }

    /// Water she'll sail: open sea out of Crown waters.
    pub fn ghost_water(&self, p: Vec2) -> bool {
        self.terrain.height_at(p) < -0.3 && !matches!(self.zone_at(p), Zone::Harbor | Zone::Crown)
    }

    /// Sound her horns off the player's ship (the debug menu and tests; on her own she only
    /// comes in the late hours). Needs night, the player at sea out of Crown waters, and open
    /// water somewhere round them for her. False if she won't come.
    pub fn raise_ghost_ship(&mut self) -> bool {
        if self.ghost.ship.is_some() || !self.is_night() || self.pstate != PlayerState::Sailing {
            return false;
        }
        let Some(p) = self.player_ship().filter(|s| s.alive && s.sinking.is_none()) else { return false };
        if !self.ghost_water(p.center()) {
            return false;
        }
        self.summon_ghost_ship(false)
    }

    /// Bring her out round the player's ship at sea, by day or night (the debug panel). She
    /// still fades in Crown waters, so `force` only drops the night and open-water checks.
    pub fn force_ghost_ship(&mut self) -> bool {
        if self.ghost.ship.is_some() || self.pstate != PlayerState::Sailing {
            return false;
        }
        self.summon_ghost_ship(true)
    }

    fn summon_ghost_ship(&mut self, force: bool) -> bool {
        let Some(p) = self.player_ship().filter(|s| s.alive && s.sinking.is_none()) else { return false };
        let (c, fwd) = (p.center(), p.facing.vec());
        // somewhere round you with open water under her (forced: any water at all)
        let a0 = self.ghost.rng.range_f(0.0, std::f32::consts::TAU);
        let ring: Vec<Vec2> = (0..16).map(|k| c + angle_vec(a0 + k as f32 / 16.0 * std::f32::consts::TAU) * APPEAR_R).collect();
        let found = ring.iter().copied().find(|&q| self.ghost_water(q));
        let found = if force { found.or_else(|| ring.iter().copied().find(|&q| self.terrain.height_at(q) < 0.0)).or(Some(ring[0])) } else { found };
        let Some(pos) = found else {
            return false;
        };
        // broadside on to you, bow one way or the other
        let to = c - pos;
        let turn = if self.ghost.rng.chance(0.5) { 1.0 } else { -1.0 };
        let heading = to.x.atan2(-to.y) + turn * std::f32::consts::FRAC_PI_2;
        let volleys = self.ghost.rng.range_i(MIN_VOLLEYS as i32, MAX_VOLLEYS as i32) as u8;
        self.ghost.ship = Some(GhostShip {
            phase: Phase::Horns(HORN_TICKS),
            pos,
            prev: pos,
            heading,
            turn,
            volleys_left: volleys,
            fired: 0,
            idle: 0,
            told_ghost: false,
            told_real: false,
        });
        self.ghost.sightings += 1;
        self.ghost.lull = LULL_TICKS;
        self.events.push(Event::Horn { pos });
        self.msg(format!("A horn sounds far off {} across the black water... long, and low, and cold.", bearing(c, fwd, pos)), MsgKind::Warn);
        true
    }

    /// Send her away (debug). False if she isn't here.
    pub fn banish_ghost_ship(&mut self) -> bool {
        match self.ghost.ship.as_mut() {
            Some(g) if !matches!(g.phase, Phase::Fading(_)) => {
                g.phase = Phase::Fading(FADE_TICKS);
                true
            }
            _ => false,
        }
    }

    /// Ships within reach of her guns that she'll fire on: every ship at sea (but longboats),
    /// nearest first.
    pub fn ghost_targets(&self, at: Vec2) -> Vec<u32> {
        let mut t: Vec<(f32, u32)> = self
            .ships
            .iter()
            .filter(|s| s.alive && s.sinking.is_none() && !s.is_longboat() && self.attackable(s))
            // everyone: you, pirates, merchants, privateers, your consorts (the Crown's ships
            // are never in her waters, and `attackable` leaves them out anyway)
            .filter(|s| s.id != self.player || self.pstate == PlayerState::Sailing)
            .map(|s| (s.center().dist(at), s.id))
            .filter(|&(d, _)| d < FIRE_R)
            .collect();
        t.sort_by(|a, b| a.0.total_cmp(&b.0));
        t.into_iter().take(MAX_TARGETS).map(|x| x.1).collect()
    }

    pub(crate) fn ghost_ship_tick(&mut self) {
        self.ghost.lull = self.ghost.lull.saturating_sub(1);
        let Some(mut g) = self.ghost.ship.clone() else {
            self.ghost_wake();
            return;
        };
        g.prev = g.pos;
        // she only haunts open water: once you're in Crown waters, docked, ashore, taken or
        // gone, her horns fall silent and she fades (rather than gliding after you into port)
        let out_there = self.pstate == PlayerState::Sailing
            && self.player_ship().is_some_and(|s| s.alive && !matches!(self.zone_at(s.center()), Zone::Harbor | Zone::Crown));
        if !out_there {
            match g.phase {
                Phase::Horns(_) => {
                    self.ghost.ship = None;
                    return;
                }
                Phase::Rising(_) | Phase::Firing(_) | Phase::Lingering(_) => g.phase = Phase::Fading(FADE_TICKS),
                Phase::Fading(_) => {}
            }
        }
        let you = self.player_ship().map(|s| (s.center(), s.facing.vec()));
        if g.shown() > 0.0 {
            g.pos += angle_vec(g.heading) * DRIFT;
            // she keeps her distance off you, lying broadside on, however you sail
            if let Some((c, _)) = you.filter(|_| !matches!(g.phase, Phase::Fading(_))) {
                let d = g.pos.dist(c);
                if d > APPEAR_R {
                    g.pos += (c - g.pos).norm() * (d - APPEAR_R).min(KEEP_PACE);
                }
                let to = c - g.pos;
                let want = to.x.atan2(-to.y) + g.turn * std::f32::consts::FRAC_PI_2;
                g.heading = sg_engine::math::lerp_angle(g.heading, want, 0.15);
            }
        }
        g.phase = match g.phase {
            Phase::Horns(0) => {
                if let Some((c, fwd)) = you {
                    self.msg(
                        format!(
                            "A ship takes shape out of the mist {}: pale torn canvas, green lanterns, and no one at her helm. GHOST SHIP!",
                            bearing(c, fwd, g.pos)
                        ),
                        MsgKind::Bad,
                    );
                }
                Phase::Rising(RISE_TICKS)
            }
            Phase::Horns(t) => {
                if t == HORN_TICKS / 2 {
                    self.events.push(Event::Horn { pos: g.pos });
                    self.msg("Again the horn, louder now. Something is out there in the dark.", MsgKind::Warn);
                }
                Phase::Horns(t - 1)
            }
            Phase::Rising(0) => {
                if self.player_ship().map(|s| s.center().dist(g.pos) < FIRE_R).unwrap_or(false) {
                    self.msg("Her gunports swing open all along her side...", MsgKind::Warn);
                }
                Phase::Firing(3)
            }
            Phase::Rising(t) => Phase::Rising(t - 1),
            Phase::Firing(0) => {
                let targets = self.ghost_targets(g.pos);
                if targets.is_empty() {
                    g.idle += 1;
                    if g.idle >= IDLE_TICKS {
                        Phase::Fading(FADE_TICKS)
                    } else {
                        Phase::Firing(0)
                    }
                } else {
                    self.ghost_volley(&mut g, &targets);
                    g.volleys_left -= 1;
                    g.fired += 1;
                    if g.volleys_left == 0 {
                        Phase::Lingering(LINGER_TICKS)
                    } else {
                        Phase::Firing(VOLLEY_GAP)
                    }
                }
            }
            Phase::Firing(t) => Phase::Firing(t - 1),
            Phase::Lingering(0) => {
                self.events.push(Event::Horn { pos: g.pos });
                if you.map(|(c, _)| c.dist(g.pos) < 40.0).unwrap_or(false) {
                    self.msg("Her horn sounds once more, and the ghost ship fades into the mist. Gone, as if she was never there.", MsgKind::Info);
                }
                Phase::Fading(FADE_TICKS)
            }
            Phase::Lingering(t) => Phase::Lingering(t - 1),
            Phase::Fading(0) => {
                self.ghost.ship = None;
                return;
            }
            Phase::Fading(t) => Phase::Fading(t - 1),
        };
        self.ghost.ship = Some(g);
    }

    /// On her own: now and then in the late hours, while you're out at sea.
    fn ghost_wake(&mut self) {
        if !self.monsters.ghost_ship || self.ghost.lull > 0 || !self.late_night() || self.pstate != PlayerState::Sailing {
            return;
        }
        let chance = (RISE_CHANCE * self.monsters.ghost_ship_rarity).clamp(0.0, 1.0);
        if self.ghost.rng.chance(chance) {
            self.raise_ghost_ship();
        }
    }

    /// One volley: her guns shared out between the ships in reach, each ball ghost or iron.
    fn ghost_volley(&mut self, g: &mut GhostShip, targets: &[u32]) {
        g.told_ghost = false;
        g.told_real = false;
        let fwd = angle_vec(g.heading);
        let mut rng = std::mem::replace(&mut self.ghost.rng, Rng::new(0));
        for (k, &t) in targets.iter().enumerate() {
            // her guns shared out, the nearest getting any left over
            let n = GUNS / targets.len() + usize::from(k < GUNS % targets.len());
            let ghosts: Vec<bool> = (0..n).map(|_| rng.chance(GHOST_SHARE)).collect();
            self.ghost_broadside(g.pos, fwd, t, &ghosts, &mut rng);
        }
        self.ghost.rng = rng;
        let mine = targets.contains(&self.player);
        let names: Vec<String> = targets.iter().filter(|&&t| t != self.player).filter_map(|&t| self.ship(t)).map(|s| format!("the {}", s.name)).collect();
        let what = match (mine, names.is_empty()) {
            (true, true) => "The ghost ship fires! Pale fire runs down her side...".to_string(),
            (true, false) => format!("The ghost ship fires on you and {}! Pale fire runs down her side...", names.join(" and ")),
            (false, _) => format!("The ghost ship fires on {}!", names.join(" and ")),
        };
        if mine || self.player_ship().map(|s| s.center().dist(g.pos) < 40.0).unwrap_or(false) {
            self.msg(what, MsgKind::Bad);
        }
    }

    /// A ball of hers struck a ship (called from `combat::resolve`): tell the player what it was,
    /// once a volley of each kind.
    pub(crate) fn ghost_ball_struck(&mut self, target: &Ship, ghost: bool) {
        if target.id != self.player {
            return;
        }
        let Some(g) = self.ghost.ship.as_mut() else { return };
        if ghost && !g.told_ghost {
            g.told_ghost = true;
            self.msg("A ball strikes the hull... and bursts into cold green mist. Not a mark on her!", MsgKind::Info);
        } else if !ghost && !g.told_real {
            g.told_real = true;
            self.msg("Splinters fly! That one was real iron!", MsgKind::Bad);
        }
    }
}
