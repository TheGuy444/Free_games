//! The sea serpent. It only hunts at night, and only on calm water: when the wind has died
//! and the sea lies flat and black, a long pale back breaks the surface, circles a ship, and
//! closes in. Then it rears up off one beam and strikes over the rail: stoving in planks,
//! snatching a hand off the deck, and sounding to come up again somewhere else.
//!
//! Fighting it is about timing and the right battery: it's hard to hurt while it's circling,
//! barely touched once it has sounded, and wide open while it's reared up alongside. Hurt it
//! badly enough and it flees; kill it and it floats up dead with what it had swallowed. It
//! gives up the hunt at first light, when the wind gets up, or if you run into Crown waters.
//!
//! Now and then, instead of rearing up off a beam, it sounds deep and comes back in a run
//! under every ship lying in a row with its prey, bucking up under each keel in turn: a blow
//! to the bottom planks that does far more harm than a strike over the rail. Ships bunched up
//! in line abreast make the best target for it.

use crate::damage::{DamageSource, Hit};
use crate::items::{Inv, Item};
use crate::monsters::MonsterKind;
use crate::ship::Side;
use crate::world::{Crate, MsgKind, PlayerState, World, Zone};
use sg_engine::math::{angle_vec, v2, v3, Vec2};

/// The wind (Beaufort) at or under which the sea is calm enough for it.
pub const CALM_FORCE: f32 = 3.0;
/// It gives up the hunt once the wind gets up past this.
const ROUGH_FORCE: f32 = 4.5;
/// Chance a tick, per ship on calm water at night, that it comes for her.
const RISE_CHANCE: f32 = 1.0 / 500.0;
pub const SERPENT_HP: f32 = 120.0;
/// Below this share of its life it gives up and flees.
const FLEE_FRAC: f32 = 0.3;
const SURFACE_TICKS: u16 = 6;
const STALK_TICKS: u16 = 30;
const REAR_TICKS: u16 = 5;
const STRIKE_TICKS: u16 = 2;
const SOUND_TICKS: u16 = 10;
const FLEE_TICKS: u16 = 16;
const DEATH_TICKS: u16 = 30;
/// After this many strikes it's glutted and goes back down.
const MAX_STRIKES: u8 = 7;
/// How far out it first shows, and how close it circles before it strikes.
const FAR_R: f32 = 11.0;
const NEAR_R: f32 = 3.2;
/// Broadsides fired from this close (and out over the side it's on) hit it.
pub const HIT_R: f32 = 7.5;
/// No land within this of where it hunts (it needs room to circle).
const ROOM: f32 = 6.0;
/// The run under the keels: ships within this of its prey can be caught in it...
pub const RUN_R: f32 = 14.0;
/// ...if they lie within this of the line it runs along.
pub const RUN_LANE: f32 = 4.0;
/// The most keels it bucks under in one run.
pub const RUN_MAX: usize = 4;
/// How fast it swims under them (world units a tick), and the longest a run lasts.
pub const RUN_SPEED: f32 = 1.2;
const RUN_TICKS: u16 = 40;
/// How far out it starts the run (and ticks it shows its wake coming before it's under them).
const RUN_LEAD: f32 = 6.0;
/// Ticks it's up out of the water under a keel when it bucks (the body arching up).
pub const BUCK_TICKS: u16 = 3;
/// Chance, coming up from sounding, that it makes a run instead of rearing: with other ships
/// in the row, and with only its prey.
const RUN_CHANCE: f32 = 0.7;
const RUN_CHANCE_ALONE: f32 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Its back breaking the surface far out (ticks left).
    Surfacing(u16),
    /// Circling closer (ticks left before it rears).
    Stalking(u16),
    /// Up out of the water off her beam, swaying (ticks left before it strikes).
    Rearing(u16),
    /// Lunging over the rail (ticks left: the blow lands at 0).
    Striking(u16),
    /// Gone under, to come up somewhere else (ticks left).
    Sounding(u16),
    /// Running under a row of ships, bucking up under each keel (ticks left before it gives
    /// the run up). The ships it's going for are `Serpent::run`.
    Running(u16),
    /// Giving up the hunt: swimming away under the surface (ticks left).
    Fleeing(u16),
    /// Killed: floating up pale (ticks left).
    Dying(u16),
}

#[derive(Clone, Debug)]
pub struct Serpent {
    pub target: u32,
    pub hp: f32,
    pub phase: Phase,
    /// Where its head is (and was last tick), and which way it's swimming (radians, 0 = north).
    pub pos: Vec2,
    pub prev: Vec2,
    pub heading: f32,
    pub prev_heading: f32,
    /// Where it is round its prey while circling (radians), and which way it goes round.
    pub orbit: f32,
    pub spin: f32,
    /// Which beam it rears off (+1 starboard, -1 port) and where along her.
    pub side: f32,
    pub along: f32,
    pub strikes: u8,
    /// The ships still ahead of it on a run under their keels, in order.
    pub run: Vec<u32>,
    /// Ticks left of its back arched up out of the water under a keel it just bucked.
    pub buck: u16,
    /// Whether its last attack was a run (it doesn't make two in a row).
    pub ran: bool,
    pub(crate) last_volley: u32,
    /// Where its prey was last.
    pub at: Vec2,
}

impl Serpent {
    /// How far its head and neck are up out of the water, 0..1.
    pub fn rear(&self) -> f32 {
        match self.phase {
            Phase::Rearing(t) => 0.55 + 0.45 * (1.0 - t as f32 / REAR_TICKS as f32),
            Phase::Striking(_) => 1.0,
            _ => 0.0,
        }
    }
    /// How much of its back shows above the surface, 0..1.
    pub fn shown(&self) -> f32 {
        match self.phase {
            Phase::Surfacing(t) => 1.0 - t as f32 / SURFACE_TICKS as f32,
            Phase::Stalking(_) | Phase::Rearing(_) | Phase::Striking(_) => 1.0,
            Phase::Sounding(t) => {
                let k = t as f32 / SOUND_TICKS as f32;
                // goes down, then starts coming up again
                if k > 0.7 {
                    (k - 0.7) / 0.3
                } else if k < 0.2 {
                    (0.2 - k) / 0.2 * 0.6
                } else {
                    0.0
                }
            }
            Phase::Running(_) => 0.0,
            Phase::Fleeing(t) => (t as f32 / FLEE_TICKS as f32 - 0.5).max(0.0) * 2.0,
            Phase::Dying(t) => (t as f32 / DEATH_TICKS as f32 * 1.6).min(1.0),
        }
    }
    /// Still hunting (and still worth shooting).
    pub fn active(&self) -> bool {
        !matches!(self.phase, Phase::Fleeing(_) | Phase::Dying(_))
    }
    pub fn dead(&self) -> bool {
        matches!(self.phase, Phase::Dying(_))
    }
    /// How far its back is arched up under a keel it's bucking, 0..1.
    pub fn bucking(&self) -> f32 {
        match self.phase {
            Phase::Running(_) => self.buck as f32 / BUCK_TICKS as f32,
            _ => 0.0,
        }
    }
    /// How much a broadside hurts it now: wide open reared up, hard to hit circling, barely
    /// touched once it's gone under.
    pub fn exposed(&self) -> f32 {
        match self.phase {
            Phase::Rearing(_) | Phase::Striking(_) => 1.0,
            Phase::Stalking(_) => 0.45,
            Phase::Surfacing(_) => 0.3,
            Phase::Sounding(_) => 0.12,
            Phase::Running(_) if self.buck > 0 => 0.7,
            Phase::Running(_) => 0.12,
            _ => 0.0,
        }
    }
}

fn side_name(side: f32) -> &'static str {
    if side > 0.0 {
        "starboard"
    } else {
        "port"
    }
}

impl World {
    /// Water the serpent will hunt: calm, deep enough, out of Crown waters, and with room
    /// round it. Says nothing about the hour.
    pub fn serpent_water(&self, p: Vec2) -> bool {
        if self.in_storm(p) || self.sea.force_at(p) > CALM_FORCE || self.terrain.height_at(p) > -0.3 {
            return false;
        }
        if matches!(self.zone_at(p), Zone::Harbor | Zone::Crown) {
            return false;
        }
        (1..=3).all(|k| {
            let r = ROOM * k as f32 / 3.0;
            (0..16).all(|i| self.terrain.height_at(p + angle_vec(i as f32 / 16.0 * std::f32::consts::TAU) * r) < 0.0)
        })
    }

    /// Whether the serpent could come for a ship here right now.
    pub fn serpent_weather(&self, p: Vec2) -> bool {
        self.is_night() && self.serpent_water(p)
    }

    /// Call the serpent up round a ship. Only at night, on calm water: false if it won't come.
    pub fn raise_serpent(&mut self, target: u32) -> bool {
        if self.serpent.is_some() {
            return false;
        }
        let Some(s) = self.ship(target) else { return false };
        if !self.serpent_weather(s.center()) {
            return false;
        }
        self.force_serpent(target)
    }

    /// Call the serpent up round a ship whatever the water (the debug panel). It still only
    /// hunts at night and leaves at first light, so the panel winds the clock on first.
    pub fn force_serpent(&mut self, target: u32) -> bool {
        if self.serpent.is_some() {
            return false;
        }
        let Some(s) = self.ship(target) else { return false };
        let at = s.center();
        let orbit = self.serpent_rng.range_f(0.0, std::f32::consts::TAU);
        let spin = if self.serpent_rng.chance(0.5) { 1.0 } else { -1.0 };
        let pos = at + angle_vec(orbit) * FAR_R;
        let heading = orbit + spin * std::f32::consts::FRAC_PI_2;
        self.serpent = Some(Serpent {
            target,
            hp: SERPENT_HP,
            phase: Phase::Surfacing(SURFACE_TICKS),
            pos,
            prev: pos,
            heading,
            prev_heading: heading,
            orbit,
            spin,
            side: 1.0,
            along: 0.0,
            strikes: 0,
            run: Vec::new(),
            buck: 0,
            ran: false,
            last_volley: self.next_volley,
            at,
        });
        if target == self.player {
            self.msg("Something long and pale breaks the black water off the bow... and goes under again.", MsgKind::Bad);
        } else if self.player_ship().map(|p| p.center().dist(at) < 30.0).unwrap_or(false) {
            let n = self.ship(target).map(|s| s.name.clone()).unwrap_or_default();
            self.msg(format!("A great pale back is circling the {} in the dark: SEA SERPENT!", n), MsgKind::Bad);
        }
        true
    }

    /// Send the serpent away (debug). False if none is hunting.
    pub fn banish_serpent(&mut self) -> bool {
        match self.serpent.as_mut() {
            Some(s) if s.active() => {
                s.phase = Phase::Fleeing(FLEE_TICKS);
                true
            }
            _ => false,
        }
    }

    /// Send it on a run under the keels of the ships in a row with its prey right now (debug,
    /// and for tests and screenshots). False if it isn't hunting.
    pub fn serpent_run_now(&mut self) -> bool {
        let Some(mut sp) = self.serpent.clone() else { return false };
        if !sp.active() {
            return false;
        }
        let Some(prey) = self.ship_idx(sp.target).filter(|&i| self.ships[i].alive && self.ships[i].sinking.is_none()) else { return false };
        let mine = sp.target == self.player;
        let ok = self.serpent_try_run(&mut sp, prey, mine, true);
        self.serpent = Some(sp);
        ok
    }

    /// How AI captains fight it (who joins in is `engage::ENGAGEMENTS`). The ship
    /// it's hunting holds a steady course (there's no outrunning it) so her band-mates (her
    /// fleet, for you and your consorts) can box her in: one off each beam, a little further out, so
    /// wherever it rears up alongside her it's between two batteries. Everyone holds fire while
    /// it's under or too far round to hurt, and once one more hit would only drive it off, they
    /// wait to fire together and finish it, if there are guns enough near to do it. Returns
    /// (steer to, sail) if this ship is in the fight.
    pub(crate) fn serpent_fight(&mut self, si: usize) -> Option<(Vec2, u8)> {
        let sp = self.serpent.as_ref()?;
        if !sp.active() {
            return None;
        }
        let (head, target) = (sp.pos, sp.target);
        let s = &self.ships[si];
        let prey = self.ship(target)?;
        let me_prey = s.id == target;
        // who comes to stand by its prey, and from how far, is its rows in `engage::ENGAGEMENTS`
        self.monster_stake(s, MonsterKind::Serpent, target, s.center().dist(prey.center()))?;
        let fire: Vec<Side> = [Side::Port, Side::Starboard]
            .into_iter()
            .filter(|&side| s.reload[side.idx()] == 0 && self.in_arc(s, side, head, s.gun_range().min(HIT_R)) && self.serpent_fire_ok())
            .collect();
        for side in fire {
            self.ships[si].ctl_fire[side.idx()] = true;
        }
        let s = &self.ships[si];
        let prey = self.ship(target)?;
        let (pc, pf) = (prey.center(), prey.facing.vec());
        if me_prey {
            // a steady course so the others can keep their stations on her: hove to while
            // they come up, under easy sail when she's on her own
            let company = !self.monster_crowd(MonsterKind::Serpent, target, |o| o.center().dist(pc)).is_empty();
            return Some((pc + pf * 8.0, if company { 0 } else { 1 }));
        }
        // her station: off one beam or the other, the second pair a little ahead and astern
        let slot = self.serpent_slot(s.id, target);
        let side = if slot % 2 == 0 { -1.0 } else { 1.0 };
        let along = match slot / 2 {
            0 => 0.0,
            _ => {
                if slot % 4 < 2 {
                    -2.6 * crate::ship::HULL_SCALE
                } else {
                    2.6 * crate::ship::HULL_SCALE
                }
            }
        };
        let right = v2(-pf.y, pf.x);
        let station = pc + right * (side * (prey.spec().beam * 0.5 + 3.6)) + pf * along;
        let d = station.dist(s.center());
        Some(if d > 1.5 { (station + pf * 1.5, if d > 3.0 { 2 } else { 1 }) } else { (s.center() + pf * 6.0, 1) })
    }

    /// Which station a band-mate (or a consort) takes round the ship it's hunting.
    fn serpent_slot(&self, id: u32, target: u32) -> usize {
        let Some(pc) = self.ship(target).map(|t| t.center()) else { return 0 };
        let mates = self.monster_crowd(MonsterKind::Serpent, target, |s| s.center().dist(pc));
        let slot = mates.iter().position(|&x| x == id).unwrap_or(0) % 4;
        // consorts keep station off your quarter on the opposite beams to these: swap the pairs
        // so each comes up on the side she's already on, rather than crossing your stern
        if self.in_fleet(target) {
            slot ^ 1
        } else {
            slot
        }
    }

    /// Whether it's worth a broadside now. Not while it's under, or circling with the guns not
    /// going to be loaded again before it rears. And if what can hit it now would only drive it
    /// off, hold until enough guns bear together to kill it, when there are guns enough in
    /// company to do it and the ship it's on can take another strike.
    fn serpent_fire_ok(&self) -> bool {
        let Some(sp) = self.serpent.as_ref() else { return false };
        let exp = sp.exposed();
        match sp.phase {
            Phase::Rearing(_) | Phase::Striking(_) => {}
            // a reload takes ~6 ticks: only fire while circling if they'll be ready when it rears
            Phase::Stalking(t) if t > 8 => {}
            _ => return false,
        }
        let dmg = |s: &crate::ship::Ship| (10.0 + s.spec().guns as f32 * 4.0) * s.gun_def().punch;
        let pc = self.ship(sp.target).map(|t| t.center()).unwrap_or(sp.pos);
        let fighting = |s: &&crate::ship::Ship| s.id != self.player && self.monster_stake(s, MonsterKind::Serpent, sp.target, s.center().dist(pc)).is_some();
        // what every battery that bears and is loaded would do right now
        let now: f32 = self
            .ships
            .iter()
            .filter(fighting)
            .map(|s| {
                [Side::Port, Side::Starboard]
                    .into_iter()
                    .filter(|&side| s.reload[side.idx()] == 0 && self.in_arc(s, side, sp.pos, s.gun_range().min(HIT_R)))
                    .count() as f32
                    * dmg(s)
                    * exp
            })
            .sum();
        let flee = SERPENT_HP * FLEE_FRAC;
        let left = sp.hp - now;
        if left <= 0.0 || left >= flee {
            return true;
        }
        // it would only run: is there a killing blow in company?
        let Some(prey) = self.ship(sp.target) else { return true };
        let near: f32 = self.ships.iter().filter(fighting).filter(|s| s.center().dist(sp.pos) < HIT_R + 2.0).map(dmg).sum();
        let prey_ok = prey.hull_hp / prey.spec().hull > 0.4 && sp.strikes + 2 < MAX_STRIKES;
        !(near >= sp.hp && prey_ok)
    }

    pub(crate) fn serpent_tick(&mut self) {
        let Some(mut sp) = self.serpent.clone() else {
            self.serpent_wake();
            return;
        };
        sp.prev = sp.pos;
        sp.prev_heading = sp.heading;
        let prey = self.ship_idx(sp.target).filter(|&i| self.ships[i].alive && self.ships[i].sinking.is_none());
        if let Some(i) = prey {
            sp.at = self.ships[i].center();
        }
        let mine = sp.target == self.player;
        let near_me = self.player_ship().map(|p| p.center().dist(sp.pos) < 30.0).unwrap_or(false);

        // broadsides fired into it, from close by, out over the side it's on
        if sp.active() {
            let new: Vec<(u32, Vec2, Vec2)> = self.volleys.iter().filter(|v| v.id > sp.last_volley).map(|v| (v.shooter, v.origin, v.dir)).collect();
            sp.last_volley = self.next_volley;
            let (mut dmg, mut yours) = (0.0, false);
            for (shooter, origin, dir) in new {
                let Some(s) = self.ship(shooter) else { continue };
                let to = sp.pos - origin;
                if to.len() < HIT_R && dir.dot(to.norm()) > 0.45 {
                    dmg += (10.0 + s.spec().guns as f32 * 4.0) * s.gun_def().punch * sp.exposed();
                    yours |= shooter == self.player;
                }
            }
            if dmg > 0.0 {
                sp.hp -= dmg;
                if sp.hp <= 0.0 {
                    sp.phase = Phase::Dying(DEATH_TICKS);
                    self.serpent_slain(sp.pos, near_me);
                } else if sp.hp < SERPENT_HP * FLEE_FRAC {
                    sp.phase = Phase::Fleeing(FLEE_TICKS);
                    if near_me {
                        self.msg("The serpent screams, bleeding black, and sounds for the deep. It's fled!", MsgKind::Good);
                    }
                } else if yours {
                    let how = if sp.exposed() >= 1.0 {
                        "Square hit"
                    } else if sp.exposed() < 0.2 {
                        "Barely touched it, it's under"
                    } else {
                        "A glancing hit"
                    };
                    self.msg(format!("{}! The serpent thrashes. ({:.0}%)", how, sp.hp / SERPENT_HP * 100.0), MsgKind::Good);
                }
            }
        }

        // it gives up the hunt at first light, when the wind gets up, or in Crown waters
        if sp.active() {
            let reason = if prey.is_none() {
                Some("")
            } else if !self.is_night() {
                Some("First light: the serpent slides back down into the deep.")
            } else if self.sea.force_at(sp.at) > ROUGH_FORCE || self.in_storm(sp.at) {
                Some("The wind is up and the sea breaks: the serpent sinks away.")
            } else if matches!(self.zone_at(sp.at), Zone::Harbor | Zone::Crown) {
                Some("The serpent won't follow you into Crown waters. It turns back.")
            } else if sp.strikes >= MAX_STRIKES {
                Some("Glutted, the serpent sinks back into the black water.")
            } else {
                None
            };
            if let Some(why) = reason {
                if (mine || near_me) && !why.is_empty() {
                    self.msg(why, MsgKind::Info);
                }
                sp.phase = Phase::Fleeing(FLEE_TICKS);
            }
        }

        // where the ship is, and her bearings
        let (c, fwd, right, half_len, half_beam) = match prey.map(|i| &self.ships[i]) {
            Some(s) => {
                let f = s.facing.vec();
                (s.center(), f, v2(-f.y, f.x), s.spec().length * 0.5, s.spec().beam * 0.5)
            }
            None => (sp.at, angle_vec(sp.heading), angle_vec(sp.heading).perp(), 1.0, 0.4),
        };
        let circle = |sp: &mut Serpent, r: f32, rate: f32| {
            sp.orbit += rate * sp.spin;
            sp.pos = c + angle_vec(sp.orbit) * r;
            sp.heading = sp.orbit + sp.spin * std::f32::consts::FRAC_PI_2;
        };
        let alongside = |sp: &Serpent| c + right * (sp.side * (half_beam + 1.15)) + fwd * sp.along;
        let rear_up = |sp: &mut Serpent| {
            let head = alongside(sp);
            sp.pos = head;
            // facing her
            let to = c - head;
            sp.heading = to.x.atan2(-to.y);
            sp.phase = Phase::Rearing(REAR_TICKS);
        };

        sp.phase = match sp.phase {
            Phase::Surfacing(0) => Phase::Stalking(STALK_TICKS),
            Phase::Surfacing(t) => {
                circle(&mut sp, FAR_R, 0.05);
                Phase::Surfacing(t - 1)
            }
            Phase::Stalking(0) => {
                // up on whichever beam it's come round to
                let rel = sp.pos - c;
                sp.side = if rel.dot(right) >= 0.0 { 1.0 } else { -1.0 };
                sp.along = rel.dot(fwd).clamp(half_len * 0.1, half_len * 0.8);
                rear_up(&mut sp);
                if mine {
                    self.msg(
                        format!(
                            "SEA SERPENT! It rears up out of the water off the {} beam! Fire [{}]!",
                            side_name(sp.side),
                            if sp.side > 0.0 { "E" } else { "Q" }
                        ),
                        MsgKind::Bad,
                    );
                }
                sp.phase
            }
            Phase::Stalking(t) => {
                let k = t as f32 / STALK_TICKS as f32;
                circle(&mut sp, NEAR_R + (FAR_R - NEAR_R) * k, 0.09 + 0.06 * (1.0 - k));
                if mine && t == STALK_TICKS - 4 {
                    self.msg("Humps rise and fall in the black water, circling closer. Run out the guns!", MsgKind::Warn);
                }
                Phase::Stalking(t - 1)
            }
            Phase::Rearing(0) => Phase::Striking(STRIKE_TICKS),
            Phase::Rearing(t) => {
                // it sways with her as she moves
                sp.pos = alongside(&sp);
                Phase::Rearing(t - 1)
            }
            Phase::Striking(0) => {
                sp.strikes += 1;
                if let Some(i) = prey {
                    let (dmg, fb, crew) = {
                        let s = &self.ships[i];
                        (6.0 + s.spec().hull * 0.07, s.spec().freeboard, s.crew)
                    };
                    let snatched = self.serpent_rng.chance(0.45) && crew > 1.0;
                    // the jaws come down on the rail on the beam it reared up on
                    let at = v3(sp.along, sp.side * half_beam, fb * 0.8);
                    let hit = Hit::new(DamageSource::Serpent).hull(dmg).crew(if snatched { 1.0 } else { 0.0 }).at(at);
                    let sunk = self.apply_damage(i, hit);
                    let name = self.ships[i].name.clone();
                    if mine {
                        self.msg(
                            if snatched {
                                "The serpent strikes over the rail, stoves in the bulwark and snatches a hand off the deck!"
                            } else {
                                "The serpent strikes! Its jaws splinter the rail!"
                            },
                            MsgKind::Bad,
                        );
                    }
                    if sunk {
                        self.ships[i].hull_hp = 0.0;
                        self.begin_sinking(i);
                        if mine {
                            self.msg("Her side is stove in. She's going down...", MsgKind::Bad);
                        } else if near_me {
                            self.msg(format!("The serpent breaks the {} open and she goes down!", name), MsgKind::Bad);
                        }
                    }
                }
                // and down it goes, to come up somewhere else
                let d = sp.pos - c;
                sp.orbit = d.x.atan2(-d.y);
                Phase::Sounding(SOUND_TICKS)
            }
            Phase::Striking(t) => {
                sp.pos = alongside(&sp);
                Phase::Striking(t - 1)
            }
            Phase::Sounding(0) => {
                let ran = !sp.ran && sp.strikes > 0 && prey.is_some() && self.serpent_try_run(&mut sp, prey.unwrap(), mine, false);
                if ran {
                    self.serpent = Some(sp);
                    return;
                }
                sp.ran = false;
                // up again: as often as not on the other beam
                if self.serpent_rng.chance(0.55) {
                    sp.side = -sp.side;
                }
                sp.along = self.serpent_rng.range_f(0.1, 0.8) * half_len;
                rear_up(&mut sp);
                if mine {
                    self.msg(format!("It's up again off the {} beam!", side_name(sp.side)), MsgKind::Bad);
                }
                sp.phase
            }
            Phase::Sounding(t) => {
                circle(&mut sp, NEAR_R + 1.0, 0.18);
                Phase::Sounding(t - 1)
            }
            Phase::Running(t) => {
                if self.serpent_run(&mut sp, near_me) || t == 0 {
                    // through them: down it goes, to come up by its prey again
                    sp.run.clear();
                    sp.buck = 0;
                    let d = sp.pos - c;
                    sp.orbit = d.x.atan2(-d.y);
                    Phase::Sounding(SOUND_TICKS)
                } else {
                    Phase::Running(t - 1)
                }
            }
            Phase::Fleeing(0) | Phase::Dying(0) => {
                self.serpent = None;
                return;
            }
            Phase::Fleeing(t) => {
                let away = (sp.pos - c).norm();
                let away = if away.len() < 0.5 { angle_vec(sp.heading) } else { away };
                sp.pos += away * 0.5;
                sp.heading = away.x.atan2(-away.y);
                Phase::Fleeing(t - 1)
            }
            Phase::Dying(t) => Phase::Dying(t - 1),
        };
        self.serpent = Some(sp);
    }

    /// Coming up from sounding: maybe, instead of rearing, it makes a run under the keels of
    /// the ships lying in a row with its prey. Sets the run up and returns true if it does.
    fn serpent_try_run(&mut self, sp: &mut Serpent, prey: usize, mine: bool, force: bool) -> bool {
        let c = self.ships[prey].center();
        let near: Vec<(u32, Vec2)> = self
            .ships
            .iter()
            .filter(|s| s.alive && s.sinking.is_none() && !s.is_longboat() && s.center().dist(c) < RUN_R)
            .map(|s| (s.id, s.center()))
            .collect();
        // the line through its prey that lies under the most keels (across her beam, alone)
        let on_line = |axis: Vec2| near.iter().filter(|(_, p)| (*p - c).dot(axis.perp()).abs() < RUN_LANE).count();
        let pf = self.ships[prey].facing.vec();
        let mut axis = v2(-pf.y, pf.x);
        let mut best = on_line(axis);
        for &(id, p) in &near {
            let d = p - c;
            if id != sp.target && d.len() > 0.5 && on_line(d.norm()) > best {
                axis = d.norm();
                best = on_line(axis);
            }
        }
        let chance = if best > 1 { RUN_CHANCE } else { RUN_CHANCE_ALONE };
        if !force && !self.serpent_rng.chance(chance) {
            return false;
        }
        // in from whichever end of the row it's nearest
        if (sp.pos - c).dot(axis) > 0.0 {
            axis = -axis;
        }
        let mut row: Vec<(f32, u32)> =
            near.iter().filter(|(_, p)| (*p - c).dot(axis.perp()).abs() < RUN_LANE).map(|(id, p)| ((*p - c).dot(axis), *id)).collect();
        row.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        // no more than it can get under in one go: the ones nearest its prey
        while row.len() > RUN_MAX {
            if row[0].0.abs() > row[row.len() - 1].0.abs() {
                row.remove(0);
            } else {
                row.pop();
            }
        }
        let first = self.ship(row[0].1).map(|s| s.center()).unwrap_or(c);
        sp.pos = first - axis * RUN_LEAD;
        sp.prev = sp.pos;
        sp.heading = axis.x.atan2(-axis.y);
        sp.prev_heading = sp.heading;
        sp.run = row.into_iter().map(|(_, id)| id).collect();
        sp.buck = 0;
        sp.ran = true;
        sp.strikes += 1;
        let you = sp.run.contains(&self.player);
        if you || mine {
            self.msg("The serpent sounds deep... and a wake comes racing in under the water, straight at the keel!", MsgKind::Bad);
        }
        sp.phase = Phase::Running(RUN_TICKS);
        true
    }

    /// A tick of a run under the keels: on to the next ship in the row and up under her.
    /// Returns true when it's through them all.
    fn serpent_run(&mut self, sp: &mut Serpent, near_me: bool) -> bool {
        if sp.buck > 0 {
            // arched up under her, carried on through
            sp.buck -= 1;
            sp.pos += angle_vec(sp.heading) * 0.35;
            return false;
        }
        loop {
            let Some(&id) = sp.run.first() else { return true };
            let Some(ti) = self.ship_idx(id).filter(|&i| self.ships[i].alive && self.ships[i].sinking.is_none()) else {
                sp.run.remove(0);
                continue;
            };
            let to = self.ships[ti].center() - sp.pos;
            if to.len() > RUN_SPEED {
                sp.pos += to.norm() * RUN_SPEED;
                sp.heading = to.x.atan2(-to.y);
                return false;
            }
            // right under her keel: it bucks up into the bottom of her
            sp.pos = self.ships[ti].center();
            sp.run.remove(0);
            sp.buck = BUCK_TICKS;
            let (hull, beam, crew, name) = {
                let s = &self.ships[ti];
                (s.spec().hull, s.spec().beam, s.crew, s.name.clone())
            };
            let dmg = 8.0 + hull * 0.2;
            let thrown = self.serpent_rng.chance(0.5) && crew > 1.0;
            let side = if self.serpent_rng.chance(0.5) { 1.0 } else { -1.0 };
            let hit = Hit::new(DamageSource::Serpent).hull(dmg).crew(if thrown { 1.0 } else { 0.0 }).at(v3(0.0, side * beam * 0.5, 0.05));
            let sunk = self.apply_damage(ti, hit);
            // flung up out of the water and thrown over
            self.ships[ti].lift = 0.9;
            self.ships[ti].heel = -side * 0.4;
            if id == self.player {
                self.msg(
                    if thrown {
                        "It bucks up under the keel! She's flung up, her bottom planks burst, and a hand goes over the side!"
                    } else {
                        "It bucks up under the keel! She's flung up and her bottom planks burst!"
                    },
                    MsgKind::Bad,
                );
            } else if near_me {
                self.msg(format!("The serpent bursts up under the {}!", name), MsgKind::Bad);
            }
            if sunk {
                self.ships[ti].hull_hp = 0.0;
                self.begin_sinking(ti);
                if id == self.player {
                    self.msg("Her bottom is stove in. She's going down...", MsgKind::Bad);
                } else if near_me {
                    self.msg(format!("The serpent breaks the {}'s back and she goes down!", name), MsgKind::Bad);
                }
            }
            return false;
        }
    }

    /// At night, on calm water, now and then it comes for a ship: yours or a pirate's.
    fn serpent_wake(&mut self) {
        if !self.monsters.serpent || !self.is_night() {
            return;
        }
        let chance = (RISE_CHANCE * self.monsters.serpent_rarity).clamp(0.0, 1.0);
        let candidates: Vec<u32> = self
            .ships
            .iter()
            .filter(|s| s.alive && s.sinking.is_none() && !s.is_longboat())
            .filter(|s| if s.id == self.player { self.pstate == PlayerState::Sailing } else { self.monster_prey(MonsterKind::Serpent, s) })
            .map(|s| s.id)
            .collect();
        for id in candidates {
            let at = self.ship(id).unwrap().center();
            if self.serpent_rng.chance(chance) && self.serpent_water(at) {
                self.raise_serpent(id);
                return;
            }
        }
    }

    /// Dead: it floats up pale, and what it had swallowed comes up with it.
    fn serpent_slain(&mut self, at: Vec2, near_me: bool) {
        if near_me {
            self.msg("The serpent goes rigid, rolls, and floats up pale and dead. SEA SERPENT SLAIN!", MsgKind::Good);
        }
        self.serpents_slain += 1;
        self.spill_blood(at, crate::blood::SERPENT_DEATH);
        let mut items = Inv::new();
        for (item, lo, hi) in [(Item::Fish, 8, 16), (Item::Silk, 1, 4), (Item::DeepIron, 1, 3), (Item::Rum, 0, 4)] {
            let n = self.serpent_rng.range_i(lo, hi) as u32;
            if n > 0 {
                items.add(item, n);
            }
        }
        let seed = self.serpent_rng.range_i(0, 1 << 30) as u32;
        self.crates.push(Crate { pos: at, items, ttl: 1500, seed });
    }
}
