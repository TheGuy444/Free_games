//! Swimming and diving from the shore.
//!
//! Ashore on an island, walk down the beach into the sea and you swim (one step a tick, no
//! running). Press **Space** to dive: you go down and swim along the seabed among the reef life
//! (`reef.rs`) until you come up again or run out of breath.
//!
//! - **Breath** is counted in ticks. It runs down one a tick under water and comes back
//!   quickly at the surface. A captain starts with [`BREATH_BASE`] ticks (about 25 s) and gets
//!   [`BREATH_PER_LEVEL`] more for each Diving level.
//! - **Running out** blacks you out: you come to at the surface with no breath at all, and
//!   something from your pack (never your tools) has slipped away into the deep.
//! - Eels, jellyfish and sharks don't wound you: they cost you breath (`World::lose_breath`).
//! - **Oysters** lie here and there on the seabed between [`OYSTER_DEPTH`]; prise one open
//!   for a chance of a [`Item::Pearl`]. A picked bed grows back after a while.
//! - You can't swim out where the water is deeper than [`SWIM_MAX_DEPTH`]: open sea.
//!
//! The diver's state lives on `World::diver`; the client tells the world where the swimmer is
//! each tick (`swim_enter`, `swim_to`, `swim_leave`). Everything here rolls the reef's own
//! dice (`Reef::rng`), so diving never shifts the rest of the simulation.

use crate::forage::Thing;
use crate::items::Item;
use crate::skills::Skill;
use crate::walk::{tile_center, tile_of};
use crate::world::{Event, MsgKind, PlayerState, World};
use sg_engine::math::{hash01, Vec2};

/// Breath a new diver has, in ticks (0.6 s each).
pub const BREATH_BASE: u32 = 40;
/// More breath for each Diving level past the first.
pub const BREATH_PER_LEVEL: u32 = 2;
/// Breath back each tick you're at the surface.
pub const BREATH_REGAIN: u32 = 5;
/// "Your lungs burn": the warning, this many ticks before you black out.
pub const BREATH_WARN: u32 = 12;
/// Breath it takes to go down at all.
pub const BREATH_TO_DIVE: u32 = 10;
/// Water shallower than this (terrain units, about 1.5 m) is wading depth: nothing to dive into.
pub const MIN_DIVE_DEPTH: f32 = 0.12;
/// Water deeper than this is open sea: you won't swim out over it.
pub const SWIM_MAX_DEPTH: f32 = 1.6;
/// How far above the seabed you swim, in world units.
pub const SWIM_OVER_BED: f32 = 0.06;
/// Oyster beds lie between these depths (terrain units).
pub const OYSTER_DEPTH: (f32, f32) = (0.14, 0.8);
/// Share of seabed tiles in that band with an oyster.
const OYSTER_SHARE: f32 = 0.03;
/// Ticks for a picked oyster bed to come back (about 15 minutes).
pub const OYSTER_REGROW: u64 = 1500;
/// Reach for things on the seabed (oysters, crabs): next to you.
pub const HAND_REACH: f32 = 0.26;

/// The captain in the water.
#[derive(Clone, Debug)]
pub struct Diver {
    /// In the water at all.
    pub swimming: bool,
    /// Down under the surface.
    pub under: bool,
    /// Where the swimmer is (the client keeps this up to date).
    pub pos: Vec2,
    /// Breath left, in ticks.
    pub breath: u32,
    /// Ticks to show the last hurt (a sting, a bite) on screen.
    pub hurt: u32,
    /// Times you've blacked out.
    pub blackouts: u32,
    /// Pearls found this game.
    pub pearls: u32,
    /// How far the sea has carried the swimmer this tick (a whirlpool's drag, a rogue wave
    /// breaking over them), world units. The client moves the swimmer by it and clears it
    /// with `take_swim_drift`.
    pub drift: Vec2,
}

impl Default for Diver {
    fn default() -> Self {
        Diver { swimming: false, under: false, pos: Vec2::default(), breath: BREATH_BASE, hurt: 0, blackouts: 0, pearls: 0, drift: Vec2::default() }
    }
}

impl World {
    /// How deep the water is here (terrain units; 0 on land).
    pub fn water_depth(&self, p: Vec2) -> f32 {
        (-self.terrain.height_at(p)).max(0.0)
    }

    /// The seabed's height here, in world units (as drawn).
    pub fn seabed_z(&self, p: Vec2) -> f32 {
        self.terrain.height_at(p) * crate::render::LAND_Z
    }

    /// Whether a swimmer can go here: water, not open sea, and not through a ship's hull.
    pub fn swimmable(&self, p: Vec2) -> bool {
        let h = self.terrain.height_at(p);
        h <= 0.03 && h > -SWIM_MAX_DEPTH && !self.ships.iter().any(|s| s.alive && crate::ship::Ship::covers(s.kind, s.pos, s.facing, p, 0.05))
    }

    /// The most breath you have, from your Diving level.
    pub fn breath_max(&self) -> u32 {
        let lvl = self.captain.skills.level(Skill::Diving).max(1);
        BREATH_BASE + BREATH_PER_LEVEL * (lvl - 1).min(40)
    }

    /// Wade in and start swimming at `at`.
    pub fn swim_enter(&mut self, at: Vec2) {
        if self.diver.swimming || !matches!(self.pstate, PlayerState::Ashore(_)) {
            return;
        }
        self.diver.swimming = true;
        self.diver.under = false;
        self.diver.pos = at;
        self.diver.breath = self.diver.breath.max(self.breath_max() / 2);
        self.msg("You wade in and swim. [Space] to dive", MsgKind::Info);
    }

    /// The swimmer has moved to `at`.
    pub fn swim_to(&mut self, at: Vec2) {
        if self.diver.swimming {
            self.diver.pos = at;
        }
    }

    /// How far the sea has carried the swimmer since the client last asked (and clear it).
    pub fn take_swim_drift(&mut self) -> Vec2 {
        std::mem::take(&mut self.diver.drift)
    }

    /// Out of the water (back up the beach).
    pub fn swim_leave(&mut self) {
        if !self.diver.swimming {
            return;
        }
        self.diver.drift = Vec2::default();
        self.diver.swimming = false;
        self.diver.under = false;
        self.reef.life.clear();
    }

    /// Take a breath and go down. Says why not, if you can't.
    pub fn dive(&mut self) -> Result<String, String> {
        if !self.diver.swimming {
            return Err("You need to be in the water to dive".into());
        }
        if self.diver.under {
            return Err("You're already under".into());
        }
        if self.water_depth(self.diver.pos) > SWIM_MAX_DEPTH {
            return Err("Too deep to dive here: the bottom's far below. Anchor over shallower water".into());
        }
        if self.water_depth(self.diver.pos) < MIN_DIVE_DEPTH {
            return Err("It's too shallow to dive here: swim out a little".into());
        }
        if self.diver.breath < BREATH_TO_DIVE {
            return Err("You're still gasping: catch your breath first".into());
        }
        self.diver.under = true;
        Ok("You fill your lungs and dive".into())
    }

    /// Kick up to the surface.
    pub fn come_up(&mut self) -> Option<String> {
        if !self.diver.under {
            return None;
        }
        self.diver.under = false;
        Some("You break the surface and gulp air".into())
    }

    /// Space: dive if you're at the surface, come up if you're under.
    pub fn dive_toggle(&mut self) {
        let r = if self.diver.under { self.come_up().ok_or_else(String::new) } else { self.dive() };
        match r {
            Ok(m) => self.msg(m, MsgKind::Info),
            Err(e) if !e.is_empty() => self.msg(e, MsgKind::Warn),
            Err(_) => {}
        }
    }

    /// A sting, a bite, a fright: it knocks the breath out of you.
    pub fn lose_breath(&mut self, n: u32, why: impl Into<String>) {
        self.diver.breath = self.diver.breath.saturating_sub(n);
        self.diver.hurt = 8;
        self.msg(why, MsgKind::Bad);
    }

    pub(crate) fn dive_tick(&mut self) {
        if self.diver.hurt > 0 {
            self.diver.hurt -= 1;
        }
        let off_ship = self.pstate == PlayerState::Sailing && self.voyage.station == crate::voyage::Station::Overboard;
        if self.diver.swimming && !matches!(self.pstate, PlayerState::Ashore(_)) && !off_ship {
            self.swim_leave();
        }
        if !self.diver.swimming {
            // breath comes back on land too
            self.diver.breath = (self.diver.breath + BREATH_REGAIN).min(self.breath_max());
            return;
        }
        if self.diver.under {
            self.diver.breath = self.diver.breath.saturating_sub(1);
            if self.tick % 10 == 0 {
                self.xp(Skill::Diving, 2);
            }
            if self.diver.breath == BREATH_WARN {
                self.msg("Your lungs burn: get to the surface! [Space]", MsgKind::Bad);
            }
            if self.diver.breath == 0 {
                self.black_out();
            }
        } else if !self.sharks_at_you() {
            // (with sharks round you off your ship you can't catch your breath)
            self.diver.breath = (self.diver.breath + BREATH_REGAIN).min(self.breath_max());
        }
        self.reef_tick();
    }

    /// Out of breath: everything goes dark, and you come to at the surface.
    pub(crate) fn black_out(&mut self) {
        self.diver.under = false;
        self.diver.blackouts += 1;
        let loose: Vec<usize> = (0..self.captain.pack.slots.len()).filter(|&i| !self.captain.pack.slots[i].kept()).collect();
        let lost = if loose.is_empty() {
            None
        } else {
            let k = loose[self.reef.rng.range_i(0, loose.len() as i32 - 1) as usize];
            Some(self.captain.pack.slots.remove(k))
        };
        let what = match lost {
            Some(t) => format!(", and your {} slipped from your pack into the deep", t.name().to_lowercase()),
            None => String::new(),
        };
        self.events.push(Event::Msg(format!("Everything goes black... You come to coughing at the surface{}", what), MsgKind::Bad));
    }

    // ------------------------------------------------------------------ oysters

    /// Whether there's an oyster on the seabed at this person tile (and it isn't picked).
    pub fn oyster_at(&self, t: (i32, i32)) -> bool {
        if self.reef.picked.get(&t).map(|&back| self.tick < back).unwrap_or(false) {
            return false;
        }
        let d = self.water_depth(tile_center(t));
        d >= OYSTER_DEPTH.0 && d <= OYSTER_DEPTH.1 && hash01(t.0, t.1, 0x0157_e2) < OYSTER_SHARE
    }

    /// Oysters within `r` of `p`, nearest first.
    pub fn oysters_near(&self, p: Vec2, r: f32) -> Vec<(i32, i32)> {
        let c = tile_of(p);
        let n = (r / crate::walk::STEP).ceil() as i32;
        let mut v: Vec<(i32, i32)> = Vec::new();
        for dy in -n..=n {
            for dx in -n..=n {
                let t = (c.0 + dx, c.1 + dy);
                if tile_center(t).dist(p) <= r && self.oyster_at(t) {
                    v.push(t);
                }
            }
        }
        v.sort_by(|a, b| tile_center(*a).dist(p).total_cmp(&tile_center(*b).dist(p)));
        v
    }

    /// The chance an oyster holds a pearl, at your Diving level.
    pub fn pearl_chance(&self) -> f32 {
        (0.2 + 0.01 * self.captain.skills.level(Skill::Diving) as f32).min(0.5)
    }

    /// Prise open the oyster at tile `t` (you must be down beside it).
    pub fn open_oyster(&mut self, t: (i32, i32)) -> Result<String, String> {
        if !self.diver.under {
            return Err("Dive down to reach the oysters".into());
        }
        if !self.oyster_at(t) || tile_center(t).dist(self.diver.pos) > HAND_REACH {
            return Err("There's no oyster in reach".into());
        }
        let pearl = self.reef.rng.chance(self.pearl_chance());
        if pearl {
            if let Some(why) = self.captain.pack.refuse(Thing::Goods(Item::Pearl)) {
                return Err(why);
            }
        }
        self.reef.picked.insert(t, self.tick + OYSTER_REGROW);
        if pearl {
            self.captain.pack.add(Thing::Goods(Item::Pearl));
            self.diver.pearls += 1;
            self.xp(Skill::Diving, 25);
            Ok("You prise the oyster open: a pearl!".into())
        } else {
            self.xp(Skill::Diving, 5);
            Ok("You prise the oyster open: no pearl, just a salty mouthful".into())
        }
    }
}
