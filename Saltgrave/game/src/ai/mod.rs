//! NPC captains. They stand in for the players a live server would have: pirates who hunt,
//! merchants who run, a galleon that has to sail the lane, and its escort; pirate bands,
//! privateers, bounty hunters and your own consorts.
//!
//! The AI is built from parts, so a new kind of captain, a new way of fighting, or something
//! that changes how a ship fights (an upgrade, a new monster) is a row or a small function,
//! not another branch in a chain:
//!
//! - [`roles`]: every [`Role`] is one row in [`roles::ROLES`]: her brain (what she does each
//!   think), her fighting [`tactics::Doctrine`], and the flags the population code reads.
//! - [`tactics`]: the shared building blocks the brains are made of: keeping or dropping a
//!   target on a [`tactics::Leash`], picking one, fighting a ship by a doctrine (`engage`),
//!   keeping station on a leader, sweeping a band's island.
//! - Monsters: how ships answer them is their `AiAnswer` row in `monsters::MONSTERS`; one
//!   with a claim on a ship takes her helm over whatever her role wanted (`ai_think`).
//! - [`nav`]: steering by the wind and the shoals, and the routes ships follow.
//! - [`population`]: who turns up, who sails off, and what they carry.
//!
//! The order things are decided in each think is fixed here, in [`World::ai_think`]: the role's
//! brain, then the monsters' claim, then getting unstuck, then the plan is put into the ship's
//! hands (sail, shot, helm, guns, boarding). The AI shares `World::rng`, so a brain that rolls
//! dice must roll them in the same order every time to keep a fixed seed playing the same.

pub mod nav;
pub mod population;
pub mod roles;
pub mod tactics;

use crate::ship::{Ammo, Side};
use crate::world::World;
use sg_engine::math::{Dir8, Vec2};

pub use roles::{RoleDef, ROLES};
pub use tactics::{Doctrine, Leash};

/// What an NPC captain is for. Each has one row in [`ROLES`] (in this order: a test checks).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Pirate,
    Merchant,
    /// A Galleon bringing bulk cargo in through the shipping lane.
    Hauler,
    /// Guards the hauler.
    LaneEscort,
    /// Crown courier escort, sailing off after a drop.
    Escort,
    Longboat,
    /// A pirate band's captain (see `pirates.rs`): mustered at a Crown hub, territorial
    /// round its home island, building bigger ships there over time.
    Rover,
    /// One of your consorts (see `holdings.rs`): keeps station on you, or guards your cove.
    Consort,
    /// A Crown privateer hired at a bounty outpost to hunt a band (see `bounty.rs`).
    Hunter,
    /// A ship of a Crown privateer company: supply runs, hunts, laying up (see `privateers.rs`).
    Privateer,
}

#[derive(Clone, Debug)]
pub struct Ai {
    pub ship: u32,
    pub role: Role,
    pub target: Option<u32>,
    pub ignore_player_until: u64,
    pub provoked: bool,
    pub leader: Option<u32>,
    pub(crate) goal: Option<(i32, i32)>,
    pub(crate) path: Vec<(i32, i32)>,
    pub(crate) path_i: usize,
    pub(crate) wait: u32,
    pub(crate) stage: u8,
    pub(crate) stuck: u32,
    pub(crate) lost_target: u32,
    pub(crate) last_pos: (i32, i32),
    /// Ticks spent waiting for the roll to bring the guns level.
    pub(crate) hold_fire: u8,
    /// The Crown hub a hauler is bound for.
    pub hub: usize,
}

impl Ai {
    pub fn new(ship: u32, role: Role) -> Ai {
        Ai {
            ship,
            role,
            target: None,
            ignore_player_until: 0,
            provoked: false,
            leader: None,
            goal: None,
            path: Vec::new(),
            path_i: 0,
            wait: 0,
            stage: 0,
            stuck: 0,
            lost_target: 0,
            last_pos: (0, 0),
            hold_fire: 0,
            hub: 0,
        }
    }
    pub fn provoke(&mut self, by: u32) {
        self.provoked = true;
        if self.role != Role::Escort {
            self.target = Some(by);
        }
    }
}

/// How many ticks a gun captain waits for the roll to bring her guns level before she fires
/// anyway. How level is level is her faction's `lay_tolerance` (`ship::FACTIONS`).
const HOLD_FIRE_MAX: u8 = 4;

/// What the brain decided this tick.
pub(crate) struct Plan {
    pub(crate) steer: Option<Vec2>,
    pub(crate) sail: u8,
    pub(crate) ammo: Ammo,
    pub(crate) fire_at: Option<u32>,
    pub(crate) board: Option<u32>,
}

impl Plan {
    /// Nowhere in particular, under this much sail, round shot loaded, no one to fire at.
    pub(crate) fn under(sail: u8) -> Plan {
        Plan { steer: None, sail, ammo: Ammo::Round, fire_at: None, board: None }
    }

    /// Steer for `to` under `sail`, round shot loaded, no one to fire at.
    pub(crate) fn steer(to: Vec2, sail: u8) -> Plan {
        Plan { steer: Some(to), ..Plan::under(sail) }
    }
}

impl World {
    pub fn ai_think(&mut self) {
        for k in 0..self.ais.len() {
            let ai = self.ais[k].clone();
            let Some(si) = self.ship_idx(ai.ship) else { continue };
            if !self.ships[si].alive || self.ships[si].sinking.is_some() {
                continue;
            }
            self.ships[si].ctl_turn = 0;
            self.ships[si].ctl_fire = [false, false];
            if self.ships[si].boarding.is_some() {
                continue;
            }
            let mut ai = ai;
            // her role's brain (`roles::ROLES`)
            let plan = (ai.role.def().think)(self, si, &mut ai);
            // a monster on her or near: she leaves off whatever she was doing and answers it.
            // Each monster's answer runs out the guns that bear on it; which one takes the helm
            // is its declared `AiAnswer::priority` in `monsters::MONSTERS`.
            let answer = self.monster_answer(si);
            let fighting = answer.is_some();
            let plan = match answer {
                Some((steer, sail)) => Plan::steer(steer, sail),
                None => plan,
            };
            // stuck detection
            let pos = self.ships[si].pos;
            if pos == ai.last_pos && plan.sail > 0 {
                ai.stuck += 1;
            } else {
                ai.stuck = 0;
            }
            ai.last_pos = pos;
            if ai.stuck > 12 && plan.board.is_none() {
                ai.path.clear();
                ai.goal = None;
                // shake loose: turn, and if still wedged, sidestep a tile
                self.ships[si].ctl_turn = if self.rng.chance(0.5) { 1 } else { -1 };
                if ai.stuck > 24 && !fighting {
                    // (her own hull mustn't count as what's in the way: a big hull wedged on a
                    // shoal's edge could never sidestep off it, as the lane galleon couldn't.
                    // Not in a monster fight, though: held in its grip or jostling round it,
                    // she stays where the fight has her.)
                    let (id, kind, f) = (self.ships[si].id, self.ships[si].kind, self.ships[si].facing);
                    'side: for step in [4, 8] {
                        for d in 0..8u8 {
                            let (dx, dy) = Dir8(d).delta();
                            let np = (pos.0 + dx * step, pos.1 + dy * step);
                            if self.fits(kind, np, f) && !self.blocked(id, kind, np, f) {
                                self.ships[si].pos = np;
                                break 'side;
                            }
                        }
                    }
                    ai.stuck = 0;
                }
            }
            // apply
            let s = &mut self.ships[si];
            s.sail = plan.sail;
            if s.hold.get(plan.ammo.item()) > 0 {
                s.ammo = plan.ammo;
            } else {
                // out of what she wanted: load whatever shot is left, round first
                s.ammo = Ammo::all().into_iter().find(|a| s.hold.get(a.item()) > 0).unwrap_or(Ammo::Round);
            }
            if let Some(p) = plan.steer {
                if self.ships[si].ctl_turn == 0 {
                    self.ships[si].ctl_turn = self.steer_turn(si, p);
                }
            }
            if let Some(t) = plan.fire_at {
                if let Some(tc) = self.ship(t).map(|t| t.center()) {
                    let s = &self.ships[si];
                    let sides: Vec<Side> = [Side::Port, Side::Starboard]
                        .into_iter()
                        .filter(|&side| s.reload[side.idx()] == 0 && self.in_arc(s, side, tc, s.gun_range()))
                        .collect();
                    // Good gun captains wait for the roll; everyone fires eventually.
                    let tick = self.tick;
                    let s = &self.ships[si];
                    let thresh = s.faction.def().lay_tolerance;
                    let (c, a) = (s.center(), s.facing.angle());
                    let level: Vec<Side> = sides.iter().copied().filter(|&sd| self.lay_error_at(s, sd, tick, c, a).abs() <= thresh).collect();
                    let any = !sides.is_empty();
                    let fire_now = if !level.is_empty() {
                        level
                    } else if ai.hold_fire >= HOLD_FIRE_MAX {
                        sides
                    } else {
                        Vec::new()
                    };
                    if fire_now.is_empty() && any {
                        ai.hold_fire += 1;
                    } else if !fire_now.is_empty() {
                        ai.hold_fire = 0;
                    }
                    for side in fire_now {
                        self.ships[si].ctl_fire[side.idx()] = true;
                    }
                }
            }
            if let Some(t) = plan.board {
                let ok = {
                    let (a, b) = (&self.ships[si], self.ship(t));
                    b.map(|b| World::adjacent(a, b) && self.hostile(a, b) && self.can_board(a, b).is_ok() && b.boarding.is_none() && !b.is_longboat())
                        .unwrap_or(false)
                };
                if ok {
                    let id = self.ships[si].id;
                    self.start_boarding(id, t);
                }
            }
            if let Some(slot) = self.ais.iter_mut().find(|a| a.ship == ai.ship) {
                *slot = ai;
            }
        }
    }
}
