//! The Megalodon. A shark the length of a sloop, out of the abyss under the Deep. It is the
//! most feared thing in the sea: not because it's clever, but because almost nothing hurts it.
//! It soaks up broadsides that would kill the kraken several times over, and it keeps coming
//! back, from below, until there's nothing left afloat round it. A band of five pirate ships that
//! stands and fights it is a band of five wrecks about 6 times in 10.
//!
//! It's a creature in the world, not an event: when it's up it swims about the Deep on its own,
//! only ever in deep water (it never comes into the shallows, so shoal water is the one sure way
//! to get clear of it), and goes after what it can smell:
//!
//! - **Blood in the water** (see `blood.rs`) most of all, from a long way off. The bigger and
//!   fresher the slick, the further it smells it. Above all, a **dead kraken**: when the kraken
//!   dies it always comes, rising up through the blood where it went down.
//! - **Fishing**: a ship at anchor over a shoal in deep water, with fish coming up over her side
//!   and guts going back into the sea.
//! - **People in the water**, worst of all near fishing.
//! - Any ship that passes close by it in deep water.
//!
//! It hunts a ship by circling her with its fin up, then rushing in from below and breaching
//! alongside with its jaws in her (a huge bite out of the hull, and hands with it), then sounding
//! and coming round again. Every ship it sinks feeds it, heals it a little and puts more blood in
//! the water, so it turns straight on the next ship nearby: a feeding frenzy. Glutted after seven
//! ships, it goes back down to the abyss.
//!
//! Its dice are its own (`Megalodons::rng`), so it never shifts the rest of the simulation.

use crate::blood;
use crate::damage::{DamageSource, Hit};
use crate::engage::Stake;
use crate::items::{Inv, Item};
use crate::monsters::MonsterKind;
use crate::ship::Side;
use crate::world::{Crate, MsgKind, PlayerState, World, Zone};
use sg_engine::math::{angle_vec, lerp_angle, v2, v3, Dir8, Vec2};
use sg_engine::Rng;

/// Salt for the Megalodon's own dice (`seed ^ DICE`; see `monsters::MONSTERS`).
pub const DICE: u64 = 0x3e9a_10d0;

/// Its hit points: the kraken has 240. Tuned so a band of five that stands and fights it is
/// wiped out about 6 times in 10 (see `game/tests/megalodon.rs`).
pub const MEG_HP: f32 = 460.0;
/// The share of a broadside's harm that gets through its hide, even square on.
pub const HIDE: f32 = 0.55;
/// Its length, in world units (~22 m).
pub const MEG_LEN: f32 = 2.2;
/// Only water at least this deep (terrain height) is deep enough for it.
pub const DEEP: f32 = -0.6;
/// Cruising (world units a tick, ~5 m/s).
pub const CRUISE: f32 = 0.3;
/// Hunting: a fast hull under full sail on her best point can just stay ahead of it.
pub const HUNT: f32 = 1.0;
/// Hunting in a frenzy: faster than anything afloat.
pub const FRENZY_HUNT: f32 = 1.3;
/// Its last rush in from below.
pub const BURST: f32 = 1.6;
/// Broadsides fired from this close hit it.
pub const HIT_R: f32 = 9.0;
/// A ship in deep water this close catches its eye.
pub const NOTICE_R: f32 = 14.0;
/// It smells a ship fishing in deep water this far off.
pub const FISHING_R: f32 = 70.0;
/// It notices someone in the water this far off; near fishing, much further.
pub const SWIMMER_R: f32 = 18.0;
pub const SWIMMER_FISHING_R: f32 = 45.0;
/// After a kill, it turns on any other ship this close in deep water.
pub const FRENZY_R: f32 = 30.0;
/// Ships it sinks before it's glutted and goes back down.
pub const GLUT: u32 = 7;
/// How long it roams before it goes back down on its own (ticks, ~30 minutes), unless it's
/// in the middle of a hunt.
pub const LIFETIME: u32 = 3000;
/// Chance a tick, while you're out sailing in the Deep, that it comes up somewhere near (about
/// once in two hours at sea), multiplied up by fishing and blood about.
pub const RISE_CHANCE: f32 = 1.0 / 12000.0;
/// Fishing in deep water makes it this many times likelier to come.
pub const FISHING_DRAW: f32 = 4.0;
/// After it goes down, the quiet before it can come up again on its own (~20 minutes). A dead
/// kraken calls it whatever.
pub const LULL_TICKS: u32 = 2000;
/// Ticks between the kraken dying and it coming up through the blood (~18 s).
pub const KRAKEN_CALL_TICKS: u16 = 30;
/// It rises this far from what called it.
const RISE_R: (f32, f32) = (40.0, 70.0);

const RISE_TICKS: u16 = 10;
/// Circling a ship with its fin up before it goes in (fewer in a frenzy).
pub const STALK_TICKS: u16 = 10;
const FRENZY_STALK: u16 = 4;
/// The rush can't last longer than this.
const CHARGE_TICKS: u16 = 10;
/// Breached alongside, its jaws in her: the bite lands at `BITE_AT` ticks left.
pub const STRIKE_TICKS: u16 = 5;
const BITE_AT: u16 = 3;
/// Down under, coming round for another go.
pub const SOUND_TICKS: u16 = 7;
const LEAVE_TICKS: u16 = 14;
pub const DEATH_TICKS: u16 = 40;
/// Feeding at a slick before it looks round again.
const FEED_TICKS: u16 = 60;
/// What a bite takes out of a hull: this much, plus a share of the whole.
pub const BITE_HULL: f32 = 16.0;
pub const BITE_FRAC: f32 = 0.18;
/// Breath a bite knocks out of a swimmer (a reef shark's is 24).
pub const SWIMMER_BITE: u32 = 90;
/// A kill heals it this share of its strength.
pub const FEED_HEAL: f32 = 0.06;
/// Lost a ship into shallow water: it circles the edge this long, then gives up on her.
const SPURNED_TICKS: u16 = 30;
/// A ship that gets this far ahead of it has outrun it.
pub const LOST_R: f32 = 45.0;
/// Pirates whose band-mate it's on come this far to fight it.
pub const RALLY_R: f32 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prey {
    Ship(u32),
    /// The captain, in the water.
    Swimmer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Coming up out of the abyss: a great fin breaks the surface (ticks left).
    Rising(u16),
    /// Swimming about the Deep: toward whatever it smells, or wandering.
    Roaming,
    /// Circling a slick of blood, mouthing at it (ticks left).
    Feeding(u16),
    /// Circling its prey with its fin up (ticks before it goes in).
    Stalking(u16),
    /// Rushing in from below (ticks before it gives up the rush).
    Charging(u16),
    /// Breached alongside, jaws in her (ticks left).
    Striking(u16),
    /// Gone under to come round again (ticks left).
    Sounding(u16),
    /// Going back down to the abyss (ticks left).
    Leaving(u16),
    /// Killed: rolls belly up and sinks away (ticks left).
    Dying(u16),
}

#[derive(Clone, Debug)]
pub struct Megalodon {
    pub pos: Vec2,
    pub prev: Vec2,
    /// Which way it swims (radians, 0 = north), and last tick's.
    pub heading: f32,
    pub prev_heading: f32,
    pub hp: f32,
    pub phase: Phase,
    pub prey: Option<Prey>,
    /// Where it's swimming to while roaming: a slick, a ship fishing, or just somewhere.
    pub goal: Option<Vec2>,
    /// Which way round it circles (+1 / -1), and where on the circle it is.
    pub spin: f32,
    pub orbit: f32,
    /// Ships it has sunk this time up.
    pub kills: u32,
    /// Ticks it's been up.
    pub age: u32,
    /// Ticks spent circling the edge of shoal water its prey ran into.
    pub spurned: u16,
    /// A ship it has given up on (she ran into the shallows), and until when.
    pub(crate) shy: Option<(u32, u64)>,
    pub(crate) last_volley: u32,
    pub seed: u32,
}

impl Megalodon {
    /// Still a danger (and still worth shooting).
    pub fn active(&self) -> bool {
        !matches!(self.phase, Phase::Dying(_) | Phase::Leaving(_))
    }
    pub fn dead(&self) -> bool {
        matches!(self.phase, Phase::Dying(_))
    }
    /// After a ship (or a swimmer) right now.
    pub fn hunting(&self) -> bool {
        self.prey.is_some() && matches!(self.phase, Phase::Stalking(_) | Phase::Charging(_) | Phase::Striking(_) | Phase::Sounding(_))
    }
    /// How much of it is above water for shot to strike: all of it breached alongside, its
    /// back and fin awash while it cruises and circles, next to nothing once it's under.
    pub fn exposed(&self) -> f32 {
        match self.phase {
            Phase::Striking(_) => 1.0,
            Phase::Roaming | Phase::Stalking(_) | Phase::Feeding(_) => 0.35,
            Phase::Rising(_) => 0.3,
            Phase::Charging(_) => 0.2,
            Phase::Sounding(_) | Phase::Leaving(_) => 0.05,
            Phase::Dying(_) => 0.0,
        }
    }
    /// How far it's up out of the water, 0 (deep under) .. 1 (breached, jaws over the rail).
    pub fn breach(&self) -> f32 {
        match self.phase {
            Phase::Striking(t) => {
                let k = (STRIKE_TICKS - t) as f32 / STRIKE_TICKS as f32;
                (k * std::f32::consts::PI).sin().max(0.35)
            }
            _ => 0.0,
        }
    }
    /// How much of its back and fin shows at the surface, 0..1.
    pub fn shown(&self) -> f32 {
        match self.phase {
            Phase::Rising(t) => 1.0 - t as f32 / RISE_TICKS as f32,
            Phase::Roaming | Phase::Stalking(_) | Phase::Feeding(_) | Phase::Striking(_) => 1.0,
            Phase::Charging(_) => 0.55,
            Phase::Sounding(t) => 1.0 - ((SOUND_TICKS - t) as f32 / 2.0).min(1.0) * 0.85,
            Phase::Leaving(t) => t as f32 / LEAVE_TICKS as f32,
            Phase::Dying(_) => 1.0,
        }
    }
    /// Belly up and sinking, 0..1 (1 when it has just died).
    pub fn death(&self) -> f32 {
        match self.phase {
            Phase::Dying(t) => t as f32 / DEATH_TICKS as f32,
            _ => 0.0,
        }
    }
    /// The ship it's after, if it's after a ship.
    pub fn target(&self) -> Option<u32> {
        match self.prey {
            Some(Prey::Ship(id)) => Some(id),
            _ => None,
        }
    }
}

/// The Megalodon's state on `World`.
#[derive(Clone, Debug)]
pub struct Megalodons {
    pub beast: Option<Megalodon>,
    /// A dead kraken calling it up: where, and ticks till it comes.
    pub called: Option<(Vec2, u16)>,
    /// Ticks before it can come up on its own again.
    pub lull: u32,
    pub slain: u32,
    /// Ships it has sunk, all told.
    pub ships_taken: u32,
    pub(crate) rng: Rng,
}

impl Megalodons {
    pub fn new(seed: u64) -> Megalodons {
        Megalodons { beast: None, called: None, lull: 0, slain: 0, ships_taken: 0, rng: Rng::new(seed ^ DICE) }
    }
}

fn heading_to(v: Vec2) -> f32 {
    v.x.atan2(-v.y)
}

impl World {
    /// Water deep enough for it: well off the shoals, out of the harbors and Crown waters.
    pub fn megalodon_water(&self, p: Vec2) -> bool {
        self.terrain.height_at(p) < DEEP && !matches!(self.zone_at(p), Zone::Harbor | Zone::Crown)
    }

    /// Bring it up near a point (debug, tests, and what a dead kraken does). It comes up in deep
    /// water somewhere round the spot; false if there's none near or it's already up.
    pub fn raise_megalodon_near(&mut self, at: Vec2, r: (f32, f32)) -> bool {
        if self.megs.beast.is_some() {
            return false;
        }
        for _ in 0..24 {
            let a = self.megs.rng.range_f(0.0, std::f32::consts::TAU);
            let p = at + angle_vec(a) * self.megs.rng.range_f(r.0, r.1);
            if self.megalodon_water(p) {
                self.raise_megalodon_at(p);
                return true;
            }
        }
        false
    }

    /// Bring it up right here (tests and the debug menu). False if it's already up or the water
    /// isn't deep enough.
    pub fn raise_megalodon_at(&mut self, p: Vec2) -> bool {
        if !self.megalodon_water(p) {
            return false;
        }
        self.spawn_megalodon(p)
    }

    /// Bring it up round the player's ship whatever the water (the debug panel): deep water
    /// near you if there's any within reach, else any open water round you. False if it's
    /// already up, or you've no ship.
    pub fn force_megalodon(&mut self) -> bool {
        if self.megs.beast.is_some() {
            return false;
        }
        let Some(c) = self.player_ship().map(|s| s.center()) else { return false };
        if self.raise_megalodon_near(c, (16.0, 26.0)) || self.raise_megalodon_near(c, (10.0, 70.0)) {
            return true;
        }
        let a0 = self.megs.rng.range_f(0.0, std::f32::consts::TAU);
        let spot = (0..48)
            .map(|k| c + angle_vec(a0 + k as f32 * 0.9) * (14.0 + k as f32 * 0.5))
            .find(|&q| self.terrain.height_at(q) < -0.3)
            .unwrap_or(c + angle_vec(a0) * 16.0);
        self.spawn_megalodon(spot)
    }

    fn spawn_megalodon(&mut self, p: Vec2) -> bool {
        if self.megs.beast.is_some() {
            return false;
        }
        let heading = self.megs.rng.range_f(0.0, std::f32::consts::TAU);
        let spin = if self.megs.rng.chance(0.5) { 1.0 } else { -1.0 };
        let seed = self.megs.rng.next_u32();
        self.megs.beast = Some(Megalodon {
            pos: p,
            prev: p,
            heading,
            prev_heading: heading,
            hp: MEG_HP,
            phase: Phase::Rising(RISE_TICKS),
            prey: None,
            goal: None,
            spin,
            orbit: 0.0,
            kills: 0,
            age: 0,
            spurned: 0,
            shy: None,
            last_volley: self.next_volley,
            seed,
        });
        if self.player_ship().is_some_and(|s| s.center().dist(p) < 40.0) {
            self.msg("A fin the height of a man cuts the water, and keeps coming up... MEGALODON!", MsgKind::Bad);
        }
        true
    }

    /// Summon it (debug menu): it comes up out in the deep water round you.
    pub fn summon_megalodon(&mut self) -> bool {
        let Some(p) = self.player_ship().map(|s| s.center()) else { return false };
        self.raise_megalodon_near(p, (16.0, 26.0))
    }

    /// Send it back down (debug). False if it isn't up.
    pub fn banish_megalodon(&mut self) -> bool {
        match self.megs.beast.as_mut() {
            Some(m) if m.active() => {
                m.phase = Phase::Leaving(LEAVE_TICKS);
                m.prey = None;
                true
            }
            _ => false,
        }
    }

    /// The kraken is dead and the sea is red with it: the Megalodon smells it, wherever it is.
    pub(crate) fn kraken_blood_calls(&mut self, at: Vec2) {
        if !self.monsters.megalodon {
            return;
        }
        let near_me = self.player_ship().is_some_and(|s| s.center().dist(at) < 60.0);
        match self.megs.beast.as_mut() {
            Some(m) if m.active() => {
                if !m.hunting() {
                    m.goal = Some(at);
                    m.phase = Phase::Roaming;
                }
                if near_me {
                    self.msg("Far off, something huge turns toward the kraken's blood...", MsgKind::Warn);
                }
            }
            _ => {
                self.megs.called = Some((at, KRAKEN_CALL_TICKS));
                if near_me {
                    self.msg("The sea round the dead kraken runs red for a long way. Something below has smelled it...", MsgKind::Warn);
                }
            }
        }
    }

    /// How AI captains answer it when it's on one of theirs (who answers, and from how far, is
    /// `engage::ENGAGEMENTS`). The ship it's after cracks on and runs for it, unless her own
    /// are about her. They come in, lie broadside on a little way from it and fire into it as
    /// the guns bear: they don't wait for it to breach, so most of what they fire only bruises it.
    /// Returns (steer to, sail) if this ship is in the fight.
    pub(crate) fn megalodon_fight(&mut self, si: usize) -> Option<(Vec2, u8)> {
        let m = self.megs.beast.as_ref()?;
        if !m.active() {
            return None;
        }
        let target = m.target()?;
        if !m.hunting() {
            return None;
        }
        let body = m.pos;
        let s = &self.ships[si];
        let c = s.center();
        let d = c.dist(body);
        // who comes to fight it for one of theirs, and from how far, is its rows in
        // `engage::ENGAGEMENTS`
        let me_prey = self.monster_stake(s, MonsterKind::Megalodon, target, d)? == Stake::Prey;
        // with her own (band, company, fleet) round her she stands and fights; alone, she runs
        let company = self
            .ships
            .iter()
            .any(|o| o.id != s.id && o.alive && o.sinking.is_none() && !o.is_longboat() && o.center().dist(c) < RALLY_R && self.own_side(s, o));
        let (facing, reload) = (s.facing, s.reload);
        let range = s.gun_range().min(HIT_R);
        let fire: Vec<Side> =
            [Side::Port, Side::Starboard].into_iter().filter(|&side| reload[side.idx()] == 0 && self.in_arc(&self.ships[si], side, body, range)).collect();
        for side in fire {
            self.ships[si].ctl_fire[side.idx()] = true;
        }
        if me_prey && company {
            // hold a steady course under easy sail so they can come up and fire into it
            return Some((c + facing.vec() * 8.0, 1));
        }
        if me_prey {
            // run: away from it, for shoal water if there's any
            let away = (c - body).norm();
            let away = if away.len() < 0.5 { facing.vec() } else { away };
            return Some((c + away * 10.0, 2));
        }
        // broadside on, ~5 off it
        let rel = body - c;
        if d > 7.0 {
            return Some((body, 2));
        }
        let h1 = Dir8::from_vec(rel.perp());
        let h = if Dir8::steps_between(h1, facing) <= Dir8::steps_between(h1.rot(4), facing) { h1 } else { h1.rot(4) };
        let mut v = h.vec();
        if d < 3.5 {
            v = (v - rel.norm() * 0.8).norm();
        } else if d > 5.5 {
            v = (v + rel.norm() * 0.5).norm();
        }
        Some((c + v * 6.0, 1))
    }

    pub(crate) fn megalodon_tick(&mut self) {
        if let Some((at, t)) = self.megs.called {
            if t == 0 {
                self.megs.called = None;
                if self.megs.beast.is_none() && self.raise_megalodon_near(at, (6.0, 14.0)) {
                    if let Some(m) = self.megs.beast.as_mut() {
                        m.goal = Some(at);
                    }
                    if self.player_ship().is_some_and(|s| s.center().dist(at) < 80.0) {
                        self.msg("Something far bigger than the kraken is coming up through its blood. MEGALODON!", MsgKind::Bad);
                    }
                }
            } else {
                self.megs.called = Some((at, t - 1));
            }
        }
        let Some(mut m) = self.megs.beast.take() else {
            self.megalodon_wake();
            return;
        };
        m.prev = m.pos;
        m.prev_heading = m.heading;
        m.age = m.age.saturating_add(1);
        let near_me = self.player_ship().is_some_and(|p| p.center().dist(m.pos) < 40.0);

        // shot fired into it, from close by, out over the side it's on
        if m.active() {
            let new: Vec<(u32, Vec2, Vec2)> = self.volleys.iter().filter(|v| v.id > m.last_volley).map(|v| (v.shooter, v.origin, v.dir)).collect();
            m.last_volley = self.next_volley;
            let (mut dmg, mut yours, mut by) = (0.0, false, None);
            for (shooter, origin, dir) in new {
                let Some(s) = self.ship(shooter) else { continue };
                let to = m.pos - origin;
                if to.len() < HIT_R && dir.dot(to.norm()) > 0.45 {
                    dmg += (12.0 + s.spec().guns as f32 * 4.0) * s.gun_def().punch * m.exposed() * HIDE;
                    yours |= shooter == self.player;
                    by = Some(shooter);
                }
            }
            if dmg > 0.0 {
                m.hp -= dmg;
                // it bleeds too, and the sharks come for that
                self.spill_blood(m.pos, dmg / 25.0);
                if m.hp <= 0.0 {
                    m.hp = 0.0;
                    m.phase = Phase::Dying(DEATH_TICKS);
                    m.prey = None;
                    self.megalodon_slain(m.pos, near_me);
                } else {
                    if yours {
                        let how = if m.exposed() >= 1.0 { "Square into it as it breaches" } else { "Shot glances off its hide" };
                        self.msg(format!("{}! The Megalodon barely flinches. ({:.0}%)", how, m.hp / MEG_HP * 100.0), MsgKind::Warn);
                    }
                    // whoever's shooting it, it turns on (if it isn't already busy with someone)
                    if let Some(id) = by {
                        if m.prey.is_none() && self.ship(id).is_some_and(|s| self.megalodon_water(s.center())) {
                            m.prey = Some(Prey::Ship(id));
                            m.phase = Phase::Stalking(STALK_TICKS);
                            m.orbit = heading_to(m.pos - self.ship(id).unwrap().center());
                        }
                    }
                }
            }
        }

        m.phase = match m.phase {
            Phase::Rising(0) => Phase::Roaming,
            Phase::Rising(t) => Phase::Rising(t - 1),
            Phase::Leaving(0) | Phase::Dying(0) => {
                self.megs.lull = LULL_TICKS;
                return;
            }
            Phase::Leaving(t) => {
                self.swim(&mut m, None, CRUISE);
                Phase::Leaving(t - 1)
            }
            Phase::Dying(t) => Phase::Dying(t - 1),
            Phase::Roaming | Phase::Feeding(_) => self.megalodon_roam(&mut m),
            Phase::Stalking(_) | Phase::Charging(_) | Phase::Striking(_) | Phase::Sounding(_) => self.megalodon_hunt(&mut m, near_me),
        };
        // glutted, or it has been up long enough and isn't busy: back down to the abyss
        if m.active() && !m.hunting() && (m.kills >= GLUT || m.age > LIFETIME) {
            if near_me {
                let why = if m.kills >= GLUT { "glutted" } else { "done with these waters" };
                self.msg(format!("The Megalodon, {}, sinks away into the deep. The sea goes quiet.", why), MsgKind::Good);
            }
            m.phase = Phase::Leaving(LEAVE_TICKS);
            m.prey = None;
        }
        self.megs.beast = Some(m);
    }

    /// Swim toward `goal` (or straight on) at `speed`, keeping to deep water.
    fn swim(&self, m: &mut Megalodon, goal: Option<Vec2>, speed: f32) {
        if let Some(g) = goal {
            let to = g - m.pos;
            if to.len() > 1e-3 {
                m.heading = lerp_angle(m.heading, heading_to(to), 0.3);
            }
        }
        let step = goal.map(|g| speed.min(g.dist(m.pos))).unwrap_or(speed);
        for turn in [0.0f32, 0.5, -0.5, 1.1, -1.1, 2.0, -2.0, std::f32::consts::PI] {
            let h = m.heading + turn * m.spin;
            let next = m.pos + angle_vec(h) * step;
            if self.megalodon_water(next) {
                m.heading = h;
                m.pos = next;
                return;
            }
        }
    }

    /// What it smells from where it is, best first: someone in the water, a ship fishing, blood,
    /// a bleeding ship, any ship close by. Returns prey to go for, or somewhere to swim to.
    fn megalodon_sense(&self, m: &Megalodon) -> (Option<Prey>, Option<Vec2>) {
        let shy = |id: u32| m.shy.is_some_and(|(s, until)| s == id && self.tick < until);
        let fishing = self.fishery.anchor.and_then(|a| self.ship(a.ship)).map(|s| s.center()).filter(|&c| self.megalodon_water(c));
        let mut best: Option<(f32, Option<Prey>, Vec2)> = None;
        let mut consider = |w: f32, prey: Option<Prey>, at: Vec2| {
            let score = w / (1.0 + at.dist(m.pos) / 20.0);
            if best.as_ref().map(|b| score > b.0).unwrap_or(true) {
                best = Some((score, prey, at));
            }
        };
        // the captain in the water
        if self.diver.swimming && matches!(self.pstate, PlayerState::Sailing | PlayerState::Ashore(_)) {
            let p = self.diver.pos;
            let by_fishing = fishing.is_some_and(|f| f.dist(p) < 12.0);
            let r = if by_fishing { SWIMMER_FISHING_R } else { SWIMMER_R };
            if p.dist(m.pos) < r && self.megalodon_water(p) {
                consider(if by_fishing { 160.0 } else { 80.0 }, Some(Prey::Swimmer), p);
            }
        }
        // a ship fishing in deep water
        if let (Some(f), Some(a)) = (fishing, self.fishery.anchor) {
            if f.dist(m.pos) < FISHING_R && !shy(a.ship) {
                let prey = (f.dist(m.pos) < NOTICE_R).then_some(Prey::Ship(a.ship));
                consider(50.0, prey, f);
            }
        }
        // blood
        if let Some(s) = self.strongest_blood(m.pos, blood::megalodon_reach) {
            consider(10.0 + s.amount, None, s.pos);
        }
        // ships: bleeding ones from further off, any ship that comes close
        for s in &self.ships {
            if !s.alive || s.sinking.is_some() || shy(s.id) || !self.monster_prey(MonsterKind::Megalodon, s) {
                continue;
            }
            let c = s.center();
            let d = c.dist(m.pos);
            if d > 40.0 || !self.megalodon_water(c) {
                continue;
            }
            let bleeding = self.ship_bleeding(s.id);
            if d < NOTICE_R || bleeding {
                consider(if bleeding { 40.0 } else { 15.0 }, Some(Prey::Ship(s.id)), c);
            }
        }
        match best {
            Some((_, prey, at)) => (prey, Some(at)),
            None => (None, None),
        }
    }

    fn megalodon_roam(&mut self, m: &mut Megalodon) -> Phase {
        if self.tick % 5 == 0 || m.goal.is_none() {
            let (prey, at) = self.megalodon_sense(m);
            if let Some(p) = prey {
                // close enough to go in: start circling it
                let near = match p {
                    Prey::Ship(id) => self.ship(id).map(|s| s.center()),
                    Prey::Swimmer => Some(self.diver.pos),
                };
                if let Some(c) = near.filter(|c| c.dist(m.pos) < NOTICE_R) {
                    m.prey = Some(p);
                    m.orbit = heading_to(m.pos - c);
                    if p == Prey::Ship(self.player) {
                        self.msg("A fin as tall as a man is circling the ship. MEGALODON! Crack on for shoal water, or fight it [Q/E]!", MsgKind::Bad);
                    } else if p == Prey::Swimmer {
                        self.msg("A shadow the size of a ship is rising under you. GET OUT OF THE WATER [E]!", MsgKind::Bad);
                    }
                    return Phase::Stalking(STALK_TICKS);
                }
                m.goal = near;
            } else if at.is_some() {
                m.goal = at;
            }
        }
        // at the blood: circle it and feed
        if let Phase::Feeding(t) = m.phase {
            let c = m.goal.unwrap_or(m.pos);
            m.orbit += 0.12 * m.spin;
            let want = c + angle_vec(m.orbit) * 2.5;
            self.swim(m, Some(want), CRUISE);
            if t == 0 {
                m.goal = None;
                return Phase::Roaming;
            }
            return Phase::Feeding(t - 1);
        }
        match m.goal {
            Some(g) if g.dist(m.pos) < 2.5 => {
                if self.blood_near(g, 4.0) > 1.0 {
                    m.orbit = heading_to(m.pos - g);
                    Phase::Feeding(FEED_TICKS)
                } else {
                    m.goal = None;
                    Phase::Roaming
                }
            }
            Some(g) => {
                // swims faster when it smells blood
                let speed = if self.blood_near(g, 4.0) > 5.0 { HUNT * 0.8 } else { CRUISE * 1.6 };
                let before = m.pos;
                self.swim(m, Some(g), speed);
                if m.pos == before {
                    m.goal = None;
                }
                Phase::Roaming
            }
            None => {
                // wander the Deep: pick somewhere a good way off in deep water
                for _ in 0..8 {
                    let a = self.megs.rng.range_f(0.0, std::f32::consts::TAU);
                    let p = m.pos + angle_vec(a) * self.megs.rng.range_f(30.0, 80.0);
                    if self.megalodon_water(p) {
                        m.goal = Some(p);
                        break;
                    }
                }
                self.swim(m, m.goal, CRUISE);
                Phase::Roaming
            }
        }
    }

    /// After a ship or a swimmer: circle, rush, breach and bite, sound, and round again.
    fn megalodon_hunt(&mut self, m: &mut Megalodon, near_me: bool) -> Phase {
        // where the prey is, and how big a ring to circle her on
        let prey = match m.prey {
            Some(Prey::Ship(id)) => {
                self.ship(id).filter(|s| s.alive && s.sinking.is_none()).map(|s| (s.center(), s.spec().length * 0.5, s.spec().beam * 0.5, s.facing.vec()))
            }
            Some(Prey::Swimmer) => {
                (self.diver.swimming && matches!(self.pstate, PlayerState::Sailing | PlayerState::Ashore(_))).then(|| (self.diver.pos, 0.2, 0.2, v2(0.0, -1.0)))
            }
            None => None,
        };
        let Some((pc, half, beam, fwd)) = prey else {
            // she's gone (sunk, or out of the water): turn on whatever else is near
            m.prey = None;
            return self.megalodon_frenzy(m);
        };
        // she's made the shallows: it can't follow her in
        if !self.megalodon_water(pc) {
            m.spurned += 1;
            if m.spurned > SPURNED_TICKS {
                if let Some(Prey::Ship(id)) = m.prey {
                    m.shy = Some((id, self.tick + 600));
                    if id == self.player {
                        self.msg("The fin turns away from the shoal water and slides off into the deep.", MsgKind::Good);
                    }
                }
                m.prey = None;
                m.spurned = 0;
                m.goal = None;
                return Phase::Roaming;
            }
            // circle the edge, waiting
            self.swim(m, Some(pc), CRUISE);
            return Phase::Stalking(STALK_TICKS);
        }
        m.spurned = 0;
        // she's outrun it
        if m.pos.dist(pc) > LOST_R {
            if let Some(Prey::Ship(id)) = m.prey {
                m.shy = Some((id, self.tick + 600));
                if id == self.player {
                    self.msg("The fin falls astern and sinks from sight. You've outrun it... for now.", MsgKind::Good);
                }
            }
            m.prey = None;
            m.goal = None;
            return Phase::Roaming;
        }
        let ring = half + 3.0;
        let frenzy = m.kills > 0 || self.blood_near(pc, 6.0) > 8.0;
        match m.phase {
            Phase::Stalking(t) => {
                let d = m.pos.dist(pc);
                if d > ring + 2.0 {
                    // closing on her: she may be running. In a frenzy, with blood in the water
                    // and ships already gone down, it runs down anything under sail.
                    self.swim(m, Some(pc), if frenzy { FRENZY_HUNT } else { HUNT });
                    return Phase::Stalking(t);
                }
                m.orbit += 0.16 * m.spin;
                let want = pc + angle_vec(m.orbit) * ring;
                self.swim(m, Some(want), HUNT);
                if t == 0 {
                    Phase::Charging(CHARGE_TICKS)
                } else {
                    Phase::Stalking(t - 1)
                }
            }
            Phase::Charging(t) => {
                // in at her side, from below
                let right = v2(-fwd.y, fwd.x);
                let side = if (m.pos - pc).dot(right) >= 0.0 { 1.0 } else { -1.0 };
                let along = (m.pos - pc).dot(fwd).clamp(-half * 0.6, half * 0.6);
                let hit = pc + fwd * along + right * (side * (beam + 0.6));
                self.swim(m, Some(hit), BURST);
                if m.pos.dist(hit) < 0.8 || t == 0 {
                    // turn to bite in at her
                    m.heading = heading_to(pc - m.pos);
                    Phase::Striking(STRIKE_TICKS)
                } else {
                    Phase::Charging(t - 1)
                }
            }
            Phase::Striking(t) => {
                if t == BITE_AT {
                    self.megalodon_bite(m, pc, near_me);
                }
                if t == 0 {
                    // down and away under her, to come round again
                    m.orbit = heading_to(m.pos - pc) + std::f32::consts::PI;
                    Phase::Sounding(SOUND_TICKS)
                } else {
                    Phase::Striking(t - 1)
                }
            }
            Phase::Sounding(t) => {
                let want = pc + angle_vec(m.orbit) * ring;
                self.swim(m, Some(want), HUNT);
                if t == 0 {
                    Phase::Stalking(if frenzy { FRENZY_STALK } else { STALK_TICKS })
                } else {
                    Phase::Sounding(t - 1)
                }
            }
            other => other,
        }
    }

    /// The bite: a huge piece out of her hull, and hands with it; or the swimmer.
    fn megalodon_bite(&mut self, m: &mut Megalodon, pc: Vec2, near_me: bool) {
        match m.prey {
            Some(Prey::Swimmer) => {
                if self.diver.pos.dist(m.pos) < 1.6 {
                    self.lose_breath(SWIMMER_BITE, "The Megalodon's jaws close on you and drag you under!");
                    self.swimmer_bitten(self.diver.pos);
                    if self.diver.breath == 0 {
                        self.black_out();
                    }
                }
            }
            Some(Prey::Ship(id)) => {
                let Some(ti) = self.ship_idx(id) else { return };
                let s = &self.ships[ti];
                let (hull_max, crew, name, longboat) = (s.spec().hull, s.crew, s.name.clone(), s.is_longboat());
                let mine = id == self.player;
                let right = v2(-s.facing.vec().y, s.facing.vec().x);
                let side = if (m.pos - pc).dot(right) >= 0.0 { 1.0 } else { -1.0 };
                // it's angrier the more it's been hurt
                let rage = if m.hp < MEG_HP * 0.35 { 1.25 } else { 1.0 };
                let dmg = if longboat { hull_max * 2.0 } else { (BITE_HULL + hull_max * BITE_FRAC) * rage };
                let hands = if crew > 1.0 { self.megs.rng.range_i(1, 2) as f32 } else { 0.0 };
                let beam = s.spec().beam;
                let hit = Hit::new(DamageSource::Megalodon).hull(dmg).crew(hands).at(v3(0.0, side * beam * 0.5, 0.0));
                self.apply_damage(ti, hit);
                self.ships[ti].way = 0.0;
                self.ships[ti].move_acc = 0.0;
                self.ships[ti].heel = side * -0.45;
                self.spill_blood(pc, blood::PER_HAND);
                let spent = self.ships[ti].hull_hp <= 0.0;
                if mine {
                    let text = if longboat {
                        "The Megalodon comes up under the longboat and bites her in two!".to_string()
                    } else if hands > 0.0 {
                        format!(
                            "It breaches alongside and tears a piece out of her the size of a door! {} hand{} gone!",
                            hands as u32,
                            if hands > 1.0 { "s" } else { "" }
                        )
                    } else {
                        "It breaches alongside and tears a piece out of her the size of a door!".to_string()
                    };
                    self.msg(text, MsgKind::Bad);
                } else if near_me {
                    self.msg(format!("The Megalodon breaches and tears into the {}!", name), MsgKind::Bad);
                }
                if spent {
                    self.begin_sinking(ti);
                    // a longboat is a mouthful: it doesn't go toward glutting it
                    if !longboat {
                        m.kills += 1;
                        self.megs.ships_taken += 1;
                    }
                    m.hp = (m.hp + MEG_HP * FEED_HEAL).min(MEG_HP);
                    let sinking = blood::SINKING + crew * 0.5;
                    self.spill_blood(pc, sinking);
                    if near_me && !mine {
                        self.msg(format!("The {} goes down in a welter of blood. The fin turns, looking for more.", name), MsgKind::Bad);
                    }
                }
            }
            None => {}
        }
    }

    /// Its prey is gone: in a frenzy it turns on the next ship near; otherwise it feeds on what's
    /// in the water where she went down.
    fn megalodon_frenzy(&mut self, m: &mut Megalodon) -> Phase {
        let shy = m.shy;
        let next = self
            .ships
            .iter()
            .filter(|s| s.alive && s.sinking.is_none() && !shy.is_some_and(|(id, until)| id == s.id && self.tick < until))
            .map(|s| (s.id, s.center(), s.is_longboat()))
            .filter(|&(_, c, _)| c.dist(m.pos) < FRENZY_R && self.megalodon_water(c))
            // ships before the longboats rowing away from them
            .min_by(|a, b| (a.2, a.1.dist(m.pos)).partial_cmp(&(b.2, b.1.dist(m.pos))).unwrap())
            .map(|(id, c, _)| (id, c));
        if let (Some((id, c)), true) = (next, m.kills < GLUT) {
            m.prey = Some(Prey::Ship(id));
            m.orbit = heading_to(m.pos - c);
            if id == self.player {
                self.msg("The fin swings round toward you. It's coming for you next!", MsgKind::Bad);
            }
            return Phase::Stalking(FRENZY_STALK);
        }
        m.goal = Some(m.pos);
        m.orbit = m.heading;
        Phase::Feeding(FEED_TICKS)
    }

    /// Now and then, while you're out in the Deep, it comes up somewhere round you, and far
    /// likelier while you're fishing deep water or there's blood in it.
    fn megalodon_wake(&mut self) {
        self.megs.lull = self.megs.lull.saturating_sub(1);
        if !self.monsters.megalodon || self.megs.lull > 0 || self.megs.called.is_some() || self.pstate != PlayerState::Sailing {
            return;
        }
        let Some(p) = self.player_ship().map(|s| s.center()) else { return };
        if self.zone_at(p) != Zone::Deep {
            return;
        }
        let fishing = self.fishery.anchor.is_some() && self.megalodon_water(p);
        let blood = (self.blood_near(p, 30.0) / 10.0).min(4.0);
        let chance = RISE_CHANCE * self.monsters.megalodon_rarity * (1.0 + if fishing { FISHING_DRAW } else { 0.0 } + blood);
        if self.megs.rng.chance(chance.clamp(0.0, 1.0)) {
            self.raise_megalodon_near(p, RISE_R);
        }
    }

    /// Dead: it rolls belly up and sinks, and what it had swallowed comes up with it, its teeth
    /// with them.
    fn megalodon_slain(&mut self, at: Vec2, near_me: bool) {
        if near_me {
            self.msg("The Megalodon shudders the length of its body, rolls belly up and sinks away. MEGALODON SLAIN!", MsgKind::Good);
        }
        self.megs.slain += 1;
        self.spill_blood(at, blood::SERPENT_DEATH * 2.0);
        let teeth = self.megs.rng.range_i(3, 6) as u32;
        let mut items = Inv::with(&[(Item::MegalodonTooth, teeth)]);
        for (item, lo, hi) in [(Item::Iron, 6, 14), (Item::Cannon, 0, 3), (Item::Rum, 4, 10), (Item::Silk, 1, 6), (Item::Pearl, 0, 3)] {
            let n = self.megs.rng.range_i(lo, hi) as u32;
            if n > 0 {
                items.add(item, n);
            }
        }
        let seed = self.megs.rng.next_u32();
        self.crates.push(Crate { pos: at, items, ttl: 2000, seed });
    }
}
