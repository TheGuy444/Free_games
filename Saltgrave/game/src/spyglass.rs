//! The spyglass: a brass draw-tube the captain carries in the pack and puts to their eye to
//! scout ships, monsters and islands far beyond plain sight.
//!
//! - **Getting one**: every captain has one, free, from the start and after every death. It
//!   takes no slot and can't be lost.
//! - **Upgrading it**: three better glasses ([`GLASSES`]), each made at a Smith (a Crown hub's
//!   own does them) from the one before, each seeing further. The tier is `Pack::glass`; like
//!   what you wear, it's kept when you die.
//! - **Using it**: [I] raises and lowers it, at the helm, on deck or ashore (the client draws
//!   the magnified view). While it's up you see [`World::glass_reach`] times as far: ships out
//!   there show, and the lookout calls things they'd never have made out.
//! - **Fog** beats it: in a fog bank you see no further through the glass than without.
//!
//! The raised glass is not saved: a loaded game starts with it down.

use crate::ship::Faction;
use crate::world::World;
use sg_engine::math::Vec2;
use std::f32::consts::{PI, TAU};

/// One spyglass: what it's called and how much further you see with it to your eye.
#[derive(Clone, Copy, Debug)]
pub struct GlassDef {
    pub name: &'static str,
    /// Times your plain sight.
    pub reach: f32,
}

/// Every spyglass, the free one first, best last. `Pack::glass` is your row here; the upgrade
/// recipes are rows in `crafting::CRAFTS` (`Make::Glass`).
pub const GLASSES: [GlassDef; 4] = [
    GlassDef { name: "Brass spyglass", reach: 2.5 },
    GlassDef { name: "Long glass", reach: 3.0 },
    GlassDef { name: "Bronze-bound glass", reach: 3.6 },
    GlassDef { name: "Admiral's glass", reach: 4.5 },
];

/// How much further the free glass sees.
pub const GLASS_REACH: f32 = GLASSES[0].reach;
/// How strongly the glass magnifies: the least, the most, and where it starts.
pub const ZOOM_MIN: f32 = 2.0;
pub const ZOOM_MAX: f32 = 8.0;
pub const ZOOM_START: f32 = 4.0;

impl World {
    /// The spyglass you carry (every captain has at least the free one).
    pub fn glass(&self) -> &'static GlassDef {
        &GLASSES[(self.captain.pack.glass as usize).min(GLASSES.len() - 1)]
    }

    /// How much further you see with your glass to your eye.
    pub fn glass_reach(&self) -> f32 {
        self.glass().reach
    }

    /// Put the glass to your eye. Fails under water.
    pub fn raise_glass(&mut self) -> Result<(), String> {
        if self.diver.under {
            return Err("Not under water".into());
        }
        self.glass_up = true;
        Ok(())
    }

    /// Take the glass from your eye.
    pub fn lower_glass(&mut self) {
        self.glass_up = false;
    }

    /// Whether you're looking through the glass right now.
    pub fn glass_raised(&self) -> bool {
        self.glass_up && !self.diver.under
    }
}

/// What's in the middle of the glass: the nearest thing to where it points.
#[derive(Clone, Debug, PartialEq)]
pub struct Sighting {
    pub what: String,
    /// How far off it is (world units; a hundred to the km).
    pub dist: f32,
    pub at: Vec2,
    /// A ship, a monster, or land: the HUD colours it by this.
    pub kind: SightKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SightKind {
    Ship(Faction),
    Monster,
    Land,
}

/// How far out land is made out through the glass (the far haze).
const LAND_SIGHT: f32 = 150.0;

impl World {
    /// The thing nearest the line the glass looks along from `eye` toward `yaw` (0 north,
    /// clockwise), within `half_cone` radians of it: a ship or monster you can see from here,
    /// or an island. A ship or monster wins over the land behind it.
    pub fn glass_sighting(&self, eye: Vec2, yaw: f32, half_cone: f32) -> Option<Sighting> {
        let off = |p: Vec2, r: f32| -> Option<(f32, f32)> {
            let d = p - eye;
            let dist = d.len();
            if dist < 0.3 {
                return None;
            }
            let a = d.x.atan2(-d.y);
            let mut da = (a - yaw).rem_euclid(TAU);
            if da > PI {
                da = TAU - da;
            }
            // something wide (an island) fills more of the glass
            let da = (da - (r / dist).atan()).max(0.0);
            (da <= half_cone).then_some((da, dist))
        };
        let reach = self.vision();
        let mut best: Option<(f32, Sighting)> = None;
        let mut offer = |score: f32, s: Sighting| {
            if best.as_ref().map(|(b, _)| score < *b).unwrap_or(true) {
                best = Some((score, s));
            }
        };
        for s in &self.ships {
            if !s.alive || s.id == self.player || !self.visible(s) {
                continue;
            }
            if let Some((da, dist)) = off(s.center(), 0.3) {
                let what = match self.band(s.band) {
                    Some(b) if s.faction == Faction::Pirate => format!("{}: {} {}", b.name, s.spec().name, s.name),
                    _ => format!("{} {}", s.spec().name, s.name),
                };
                offer(da, Sighting { what, dist, at: s.center(), kind: SightKind::Ship(s.faction) });
            }
        }
        let beasts: Vec<(&str, Vec2)> = self.monsters_up().map(|(d, p)| (d.sighting, p)).collect();
        for (name, p) in beasts {
            if eye.dist(p) > reach {
                continue;
            }
            if let Some((da, dist)) = off(p, 0.4) {
                offer(da, Sighting { what: name.to_string(), dist, at: p, kind: SightKind::Monster });
            }
        }
        for isl in &self.terrain.islands {
            if eye.dist(isl.center) > LAND_SIGHT + isl.radius {
                continue;
            }
            if let Some((da, dist)) = off(isl.center, isl.radius) {
                // land is a backdrop: a ship anywhere near the middle wins
                offer(da + half_cone * 0.5, Sighting { what: isl.name.clone(), dist: (dist - isl.radius).max(0.0), at: isl.center, kind: SightKind::Land });
            }
        }
        best.map(|(_, s)| s)
    }
}
