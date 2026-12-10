//! The kraken. Far out in open deep water, in the worst weather, rarely, something rises
//! under a ship (yours, or a pirate's): arms come up round the hull, grip and squeeze, and if
//! it isn't fought off it rolls her over and takes her down. Broadsides fired into it from
//! close by wound it, and pirate crews nearby come about and fight it. Enough guns kill it.
//!
//! It doesn't just squeeze. Some while after the first arms close round her, a second set
//! comes reaching up the other side. Blow enough of them away while they're coming up and they
//! fall back; let them get a hold and it has her in both sets of arms, heaves, and more often
//! than not rolls her clean over in one go. So a ship it holds is on a clock: kill it, or get
//! guns into the second set in time.

use crate::damage::{DamageSource, Hit};
use crate::items::{Inv, Item};
use crate::monsters::MonsterKind;
use crate::ship::Side;
use crate::world::{Crate, MsgKind, PlayerState, World};
use sg_engine::math::{v2, Dir8, Vec2};

/// Wind force (Beaufort) at the ship it takes to call it up.
pub const KRAKEN_FORCE: f32 = 9.0;
/// Chance a tick, per ship in such a sea, that it comes for her.
const RISE_CHANCE: f32 = 1.0 / 400.0;
const RISE_TICKS: u16 = 8;
const GRIP_TICKS: u16 = 90;
const DIVE_TICKS: u16 = 8;
const DEATH_TICKS: u16 = 24;
pub const KRAKEN_HP: f32 = 300.0;
/// Ticks from the first grip (or from beating back the last try) to the second set reaching.
pub const SECOND_TICKS: u16 = 12;
/// Ticks the second set takes to come up the side: the window to beat it back.
pub const REACH_TICKS: u16 = 6;
/// Damage dealt into it while the second set comes up that drives it back down.
pub const REPEL_DMG: f32 = 50.0;
/// The ship it holds can barely bring a gun to bear past the arms over her rail: her own
/// broadsides count for this much toward beating the second set back.
pub const HELD_REPEL: f32 = 0.5;
/// Pirates fighting it hold their fire this many ticks before the second set reaches, so their
/// guns are loaded to blow it off.
const SAVE_TICKS: u16 = 4;
/// Ticks it holds her in both sets before it heaves.
pub const HEAVE_TICKS: u16 = 4;
/// Chance the heave rolls her over (and down she goes).
pub const TOPPLE_CHANCE: f32 = 0.75;
/// It only lives where the sea is deep and open: no land within this far (world units, ~10 m).
pub const DEEP_CLEAR: f32 = 18.0;
/// Broadsides fired from this close hit it.
const HIT_R: f32 = 8.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Arms breaking the surface round her (ticks left).
    Rising(u16),
    /// Wrapped round the hull, squeezing (ticks left before it drags her under anyway).
    Gripping(u16),
    /// Going back down, having taken its prey (ticks left).
    Diving(u16),
    /// Killed: arms going limp and sinking (ticks left).
    Dying(u16),
}

/// How it holds the ship, while it's gripping her.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// One set of arms on her (ticks left before the second set reaches).
    One(u16),
    /// The second set coming up her other side (ticks left before it closes).
    Reaching(u16),
    /// Both sets on her (ticks left before it heaves to roll her over).
    Both(u16),
}

#[derive(Clone, Debug)]
pub struct Kraken {
    pub target: u32,
    pub hp: f32,
    pub phase: Phase,
    /// Which side its body lies off (+1 starboard, -1 port), and where it sits along her.
    pub side: f32,
    pub offset: f32,
    /// Last volley id seen (to count the broadsides fired into it).
    pub(crate) last_volley: u32,
    /// Where its prey was last (she may sink out from under it).
    pub at: Vec2,
    /// How it holds her (only means anything while `Gripping`).
    pub hold: Hold,
    /// Damage done into it while the second set has been coming up.
    pub repel: f32,
}

impl Kraken {
    /// How far out of the water its arms are, 0..1.
    pub fn reach(&self) -> f32 {
        match self.phase {
            Phase::Rising(t) => 1.0 - t as f32 / RISE_TICKS as f32,
            Phase::Gripping(_) => 1.0,
            Phase::Diving(t) => t as f32 / DIVE_TICKS as f32,
            Phase::Dying(t) => (t as f32 / DEATH_TICKS as f32) * 0.8,
        }
    }
    /// Still a danger (and still worth shooting).
    pub fn active(&self) -> bool {
        matches!(self.phase, Phase::Rising(_) | Phase::Gripping(_))
    }
    pub fn dead(&self) -> bool {
        matches!(self.phase, Phase::Dying(_))
    }
    /// How far its second set of arms is up round her, 0..1.
    pub fn second(&self) -> f32 {
        match (self.phase, self.hold) {
            (Phase::Gripping(_), Hold::Reaching(t)) => 1.0 - t as f32 / REACH_TICKS as f32,
            (Phase::Gripping(_), Hold::Both(_)) => 1.0,
            (Phase::Diving(t), Hold::Both(_)) => t as f32 / DIVE_TICKS as f32,
            _ => 0.0,
        }
    }
    /// It has her in both sets and is heaving to roll her over: how far into the heave, 0..1.
    pub fn heave(&self) -> f32 {
        match (self.phase, self.hold) {
            (Phase::Gripping(_), Hold::Both(t)) => 1.0 - t as f32 / HEAVE_TICKS as f32,
            _ => 0.0,
        }
    }
}

impl World {
    /// Open deep water: deep under the keel and no land for a good way round.
    pub fn open_deep(&self, p: Vec2) -> bool {
        if self.terrain.height_at(p) > -0.45 || self.terrain.sd_at(p) < 0.0 {
            return false;
        }
        (1..=6).all(|k| {
            let r = DEEP_CLEAR * k as f32 / 6.0;
            (0..24).all(|i| {
                let a = i as f32 / 24.0 * std::f32::consts::TAU;
                self.terrain.height_at(p + v2(a.cos(), a.sin()) * r) < -0.2
            })
        })
    }

    /// Whether the sea at a point is wild and deep enough to wake it.
    pub fn kraken_weather(&self, p: Vec2) -> bool {
        self.in_storm(p) && self.sea.force_at(p) >= KRAKEN_FORCE && self.open_deep(p)
    }

    /// The kraken's great body, off its prey's side.
    pub fn kraken_body(&self) -> Option<Vec2> {
        let k = self.kraken.as_ref()?;
        Some(match self.ship(k.target) {
            Some(s) => {
                let f = s.facing.vec();
                let r = v2(-f.y, f.x);
                let sp = s.spec();
                // where its head shows (see render::models::kraken_head_uv)
                s.center() + f * (sp.length * 0.5 + 3.4 + k.offset * 0.6) + r * (k.side * (sp.beam * 0.5 + 1.3))
            }
            None => k.at,
        })
    }

    /// Send the kraken back down (debug). False if none is up.
    pub fn banish_kraken(&mut self) -> bool {
        match self.kraken.as_mut() {
            Some(k) if k.active() => {
                k.phase = Phase::Diving(DIVE_TICKS);
                true
            }
            _ => false,
        }
    }

    /// Call the kraken up under a ship. It only comes in open deep water; false if it won't.
    pub fn raise_kraken(&mut self, target: u32) -> bool {
        if self.kraken.is_some() {
            return false;
        }
        let Some(s) = self.ship(target) else { return false };
        if !self.open_deep(s.center()) {
            return false;
        }
        self.force_kraken(target)
    }

    /// Call the kraken up under a ship wherever she is, deep water or not (the debug panel).
    /// False only if it's already up or there's no such ship.
    pub fn force_kraken(&mut self, target: u32) -> bool {
        if self.kraken.is_some() {
            return false;
        }
        let Some(s) = self.ship(target) else { return false };
        let at = s.center();
        let side = if self.kraken_rng.chance(0.5) { 1.0 } else { -1.0 };
        let offset = self.kraken_rng.range_f(-0.3, 0.3);
        self.kraken = Some(Kraken {
            target,
            hp: KRAKEN_HP,
            phase: Phase::Rising(RISE_TICKS),
            side,
            offset,
            last_volley: self.next_volley,
            at,
            hold: Hold::One(SECOND_TICKS),
            repel: 0.0,
        });
        if target == self.player {
            self.msg("The sea heaves under the keel. Something vast is rising... KRAKEN!", MsgKind::Bad);
        } else if self.player_ship().map(|p| p.center().dist(at) < 30.0).unwrap_or(false) {
            let n = self.ship(target).map(|s| s.name.clone()).unwrap_or_default();
            self.msg(format!("Arms rise out of the sea round the {}: KRAKEN!", n), MsgKind::Bad);
        }
        true
    }

    /// The pirates' answer when it's up nearby (and your consorts', when it has hold of you or
    /// one of them). The ship it holds runs out both batteries and fires into the arms round her
    /// as each loads (they're on every side). Her band-mates (her fleet, for you and your
    /// consorts) come from anywhere in sight, and any other pirate close by joins in: each takes
    /// her own berth round its head, so they don't foul each other, lies broadside on and fires
    /// as the guns bear. Returns (steer to, sail) if this ship is fighting it.
    pub(crate) fn kraken_fight(&mut self, si: usize) -> Option<(Vec2, u8)> {
        let k = self.kraken.as_ref()?;
        if !k.active() {
            return None;
        }
        let target = k.target;
        let body = self.kraken_body()?;
        let s = &self.ships[si];
        let c = s.center();
        let d = c.dist(body);
        // who comes about for it, and from how far, is its rows in `engage::ENGAGEMENTS`
        self.monster_stake(s, MonsterKind::Kraken, target, d)?;
        let prey = self.ship(target).map(|t| (t.center(), t.band)).filter(|_| target != s.id);
        let (facing, id) = (s.facing, s.id);
        // the second set is about to come up her side: keep a loaded broadside to blow it off
        let save = matches!(k.hold, Hold::One(n) if n <= SAVE_TICKS);
        if id == target {
            if save {
                return Some((c, 0));
            }
            // held fast with arms all round her: every battery that's loaded fires
            let reload = s.reload;
            for side in [Side::Port, Side::Starboard] {
                if reload[side.idx()] == 0 {
                    self.ships[si].ctl_fire[side.idx()] = true;
                }
            }
            return Some((c, 0));
        }
        // guns that bear on its head, or on the arms wrapped round her, fire into it
        let range = s.gun_range().min(HIT_R);
        let prey_c = prey.map(|p| p.0).unwrap_or(body);
        let fire: Vec<Side> = [Side::Port, Side::Starboard]
            .into_iter()
            .filter(|&side| !save && s.reload[side.idx()] == 0 && d < HIT_R && (self.in_arc(s, side, body, range) || self.in_arc(s, side, prey_c, range)))
            .collect();
        for side in fire {
            self.ships[si].ctl_fire[side.idx()] = true;
        }
        // her own berth round it, on the side away from the ship it holds, spread by slot
        let slot = self.kraken_slot(id, target, body);
        let back = (body - prey_c).norm();
        let back = if back.len() < 0.5 { (c - body).norm() } else { back };
        let a = back.y.atan2(back.x) + (slot as f32 - 1.5) * 0.75;
        // (clear of the ship it holds: the berths stand off with the size of the hulls)
        let k = crate::ship::HULL_SCALE;
        let berth = body + v2(a.cos(), a.sin()) * 4.2 * k;
        let to_berth = berth.dist(c);
        let rel = body - c;
        let steer = if to_berth > 1.6 && d > 3.0 * k {
            berth
        } else {
            // broadside on, easing in or out to hold ~4 (x the hull scale)
            let h1 = Dir8::from_vec(rel.perp());
            let h = if Dir8::steps_between(h1, facing) <= Dir8::steps_between(h1.rot(4), facing) { h1 } else { h1.rot(4) };
            let mut v = h.vec();
            if d < 2.8 * k {
                v = (v - rel.norm() * 0.8).norm();
            } else if d > 5.0 * k {
                v = (v + rel.norm() * 0.5).norm();
            }
            c + v * 6.0
        };
        Some((steer, if to_berth > 4.0 && d > 5.0 * k { 2 } else { 1 }))
    }

    /// Which berth round the kraken a pirate (or a consort) takes: her place among the others
    /// fighting it.
    fn kraken_slot(&self, id: u32, target: u32, body: Vec2) -> usize {
        let others = self.monster_crowd(MonsterKind::Kraken, target, |s| s.center().dist(body));
        others.iter().position(|&x| x == id).unwrap_or(0) % 4
    }

    pub(crate) fn kraken_tick(&mut self) {
        let Some(mut k) = self.kraken.clone() else {
            self.kraken_wake();
            return;
        };
        if let Some(s) = self.ship(k.target) {
            k.at = s.center();
        }
        let body = self.kraken_body().unwrap_or(k.at);
        let near_me = self.player_ship().map(|p| p.center().dist(body) < 30.0).unwrap_or(false);
        let mine = k.target == self.player;
        // every broadside fired from close by tears into it
        if k.active() {
            let new: Vec<u32> = self.volleys.iter().filter(|v| v.id > k.last_volley).map(|v| v.shooter).collect();
            k.last_volley = self.next_volley;
            let mut dmg = 0.0;
            let mut yours = false;
            for shooter in new {
                if let Some(s) = self.ship(shooter) {
                    if s.center().dist(body) < HIT_R {
                        let d = (12.0 + s.spec().guns as f32 * 4.0) * s.gun_def().punch;
                        dmg += d;
                        yours |= shooter == self.player;
                        if matches!(k.hold, Hold::Reaching(_)) {
                            k.repel += if shooter == k.target { d * HELD_REPEL } else { d };
                        }
                    }
                }
            }
            if dmg > 0.0 {
                k.hp -= dmg;
                if yours && k.hp > 0.0 {
                    self.msg(format!("Your guns tear into the kraken! ({:.0}%)", (k.hp / KRAKEN_HP) * 100.0), MsgKind::Good);
                }
                if k.hp <= 0.0 {
                    k.phase = Phase::Dying(DEATH_TICKS);
                    self.kraken_slain(body, near_me);
                }
            }
        }
        let held = self.ship_idx(k.target).filter(|&ti| self.ships[ti].alive && self.ships[ti].sinking.is_none());
        k.phase = match k.phase {
            Phase::Rising(_) if held.is_none() => Phase::Diving(DIVE_TICKS),
            Phase::Rising(0) => {
                if mine {
                    self.msg("Its arms come over the rail! Fire into them [Q/E], or it will drag her under!", MsgKind::Bad);
                }
                Phase::Gripping(GRIP_TICKS)
            }
            Phase::Rising(t) => Phase::Rising(t - 1),
            Phase::Gripping(t) => match held {
                // she's gone down under it: it sinks back with her
                None => Phase::Diving(DIVE_TICKS),
                Some(ti) => {
                    // it holds her fast, squeezes the hull and plucks men off the deck
                    self.ships[ti].move_acc = 0.0;
                    self.ships[ti].way = 0.0;
                    let both = matches!(k.hold, Hold::Both(_));
                    let squeeze = (0.6 + self.ships[ti].spec().hull * 0.009) * if both { 1.6 } else { 1.0 };
                    self.apply_damage(ti, Hit::new(DamageSource::Kraken).hull(squeeze));
                    if self.kraken_rng.chance(if both { 0.14 } else { 0.08 }) && self.ships[ti].crew > 1.0 {
                        self.ships[ti].crew -= 1.0;
                        let c = self.ships[ti].center();
                        self.spill_blood(c, crate::blood::PER_HAND);
                        if mine {
                            self.msg("An arm sweeps a hand over the side!", MsgKind::Bad);
                        }
                    }
                    let name = self.ships[ti].name.clone();
                    // the second set of arms: reaching up her other side, or beaten back
                    let mut heave = false;
                    k.hold = match k.hold {
                        Hold::One(0) => {
                            k.repel = 0.0;
                            if mine {
                                self.msg("More arms come reaching up the other side! Blow them off [Q/E] or it will roll her!", MsgKind::Bad);
                            } else if near_me {
                                self.msg(format!("More arms reach up round the {}! Fire into them before it rolls her!", name), MsgKind::Bad);
                            }
                            Hold::Reaching(REACH_TICKS)
                        }
                        Hold::One(n) => Hold::One(n - 1),
                        Hold::Reaching(_) if k.repel >= REPEL_DMG => {
                            if mine || near_me {
                                self.msg("Shot tears into the reaching arms and they fall back into the sea!", MsgKind::Good);
                            }
                            Hold::One(SECOND_TICKS)
                        }
                        Hold::Reaching(0) => {
                            if mine {
                                self.msg("It has her in both sets of arms! It's heaving her over...", MsgKind::Bad);
                            } else if near_me {
                                self.msg(format!("The kraken has the {} in both sets of arms and heaves!", name), MsgKind::Bad);
                            }
                            Hold::Both(HEAVE_TICKS)
                        }
                        Hold::Reaching(n) => Hold::Reaching(n - 1),
                        Hold::Both(0) => {
                            heave = true;
                            Hold::Both(0)
                        }
                        Hold::Both(n) => Hold::Both(n - 1),
                    };
                    // heaving: she's dragged over toward its head
                    if let Hold::Both(n) = k.hold {
                        let pull = 1.0 - n as f32 / HEAVE_TICKS as f32;
                        self.ships[ti].heel = k.side * (0.15 + 0.55 * pull);
                    }
                    let toppled = heave && self.kraken_rng.chance(TOPPLE_CHANCE);
                    if toppled {
                        // over she goes, on her beam ends, and keeps going as she founders
                        self.ships[ti].heel = k.side * 1.0;
                    }
                    if heave && !toppled {
                        // she heels right over, hangs there, and comes back up: the second set tears loose
                        let wrench = self.ships[ti].spec().hull * 0.12;
                        self.apply_damage(ti, Hit::new(DamageSource::Kraken).hull(wrench));
                        if mine || near_me {
                            self.msg(format!("The {} heels over... hangs... and rights herself! The second arms tear loose.", name), MsgKind::Warn);
                        }
                        k.hold = Hold::One(SECOND_TICKS);
                    }
                    let s = &self.ships[ti];
                    let frac = s.hull_hp / s.spec().hull;
                    // and if she's weak enough, or it heaves her right over, down she goes
                    if toppled || frac < 0.3 && self.kraken_rng.chance(0.07 + (0.3 - frac)) || s.hull_hp <= 0.0 || t == 0 {
                        self.ships[ti].hull_hp = 0.0;
                        self.begin_sinking(ti);
                        if mine {
                            self.msg("The kraken heaves and the ship rolls over! She's going down...", MsgKind::Bad);
                        } else if near_me {
                            self.msg(format!("The kraken rolls the {} over and drags her under!", name), MsgKind::Bad);
                        }
                        Phase::Diving(DIVE_TICKS)
                    } else {
                        Phase::Gripping(t - 1)
                    }
                }
            },
            Phase::Diving(0) | Phase::Dying(0) => {
                self.kraken = None;
                return;
            }
            Phase::Diving(t) => Phase::Diving(t - 1),
            Phase::Dying(t) => Phase::Dying(t - 1),
        };
        self.kraken = Some(k);
    }

    /// Rarely, in open deep water in a severe storm, it rises under a ship: yours or a pirate's.
    fn kraken_wake(&mut self) {
        if !self.monsters.kraken {
            return;
        }
        let chance = (RISE_CHANCE * self.monsters.kraken_rarity).clamp(0.0, 1.0);
        let candidates: Vec<u32> = self
            .ships
            .iter()
            .filter(|s| s.alive && s.sinking.is_none() && !s.is_longboat())
            .filter(|s| if s.id == self.player { self.pstate == PlayerState::Sailing } else { self.monster_prey(MonsterKind::Kraken, s) })
            .map(|s| s.id)
            .collect();
        for id in candidates {
            let at = self.ship(id).unwrap().center();
            if self.in_storm(at) && self.sea.force_at(at) >= KRAKEN_FORCE && self.kraken_rng.chance(chance) && self.open_deep(at) {
                self.raise_kraken(id);
                return;
            }
        }
    }

    /// It's dead: its arms go limp and it sinks, and the sea gives up what it had swallowed.
    fn kraken_slain(&mut self, at: Vec2, near_me: bool) {
        if near_me {
            self.msg("The kraken shudders, lets go, and sinks away dead. KRAKEN SLAIN!", MsgKind::Good);
        }
        self.krakens_slain += 1;
        // the sea runs red for a long way round, and that calls up something worse
        self.spill_blood(at, crate::blood::KRAKEN_DEATH);
        self.kraken_blood_calls(at);
        // its head always comes up with the salvage: the kraken bag is sewn round it
        let mut items = Inv::with(&[(Item::KrakenHead, 1)]);
        for (item, lo, hi) in [(Item::Iron, 4, 10), (Item::Rum, 3, 8), (Item::RoundShot, 10, 30), (Item::Silk, 0, 4)] {
            let n = self.kraken_rng.range_i(lo, hi) as u32;
            if n > 0 {
                items.add(item, n);
            }
        }
        let seed = self.kraken_rng.range_i(0, 1 << 30) as u32;
        self.crates.push(Crate { pos: at, items, ttl: 1500, seed });
    }
}
