//! Cannon fire in three dimensions.
//!
//! A broadside is a set of real projectiles. Each gun is laid for where its gun captain
//! thinks the target will be when the ball arrives, and then the sea gets a vote:
//!
//! - **The roll.** The whole broadside fires with the ship's current heel. Starboard down
//!   means starboard guns point low (short, into the water or the enemy's hull) and port
//!   guns point high (long, into the rigging). Gunners allow for some of it; Gunnery skill
//!   allows for more. Swell is regular, so a captain who times the roll lands broadsides.
//! - **Heel.** Wind on the sails leans the ship to leeward. It's steady and easy to allow
//!   for, but in a blow the lee guns still point at the water: the wind gauge matters.
//! - **Yaw, laying and range errors.** Chop knocks the bow about; crews misjudge range.
//! - **Wind drift and range.** Light shot (chain, grape) drifts downwind in flight.
//! - **Motion.** Gunners lead a moving target; a fast hull that changes course dodges.
//! - **Crests.** A ball that meets a wave crest on its way in splashes there; a hull down in
//!   a trough can be hard to hit at all.
//!
//! Balls are integrated in fixed sub-steps inside the 0.6 s server tick and resolved on the
//! tick, OSRS-style: all damage lands on tick boundaries, nothing depends on frame rate.
//! Collision is a swept segment against the target's hull, deck and rig boxes, posed exactly
//! as the renderer draws them.

use crate::ship::{Ammo, Faction, HullSpec, SAIL_LEVELS};
use sg_engine::math::{v3, Vec3};

/// Sub-steps per tick for ball flight (0.05 s each).
pub const SUBSTEPS: usize = 12;
/// Gravity for shot, tiles/s^2. Game-scaled (not 9.8 m/s^2 over 10 m tiles) so arcs read on
/// screen and flights last about a second.
pub const GRAVITY: f32 = 3.9;
/// Balls that ricochet must strike the water flatter than this (radians).
pub const SKIP_ANGLE: f32 = 0.21;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitPart {
    /// Above the waterline band.
    Hull,
    /// "Between wind and water": low on the hull, where holes let the sea in.
    Waterline,
    /// Bulwarks and deck, where the crew works.
    Deck,
    /// Masts, yards and canvas.
    Rig,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImpactKind {
    /// Plunged into the sea.
    Water,
    /// Ricocheted off the surface and flew on.
    Skip,
    /// Struck land.
    Land,
    /// Struck a ship it can harm.
    Hit(HitPart),
    /// Struck a ship it can't harm here (Crown rules, a friend): no damage.
    Glance,
    /// A ghost round came to the end of its flight (against a hull, the sea or the land) and
    /// burst into cold mist: no damage.
    Ghost,
}

#[derive(Clone, Debug)]
pub struct Ball {
    pub id: u32,
    pub volley: u32,
    /// Ship id that fired, or 0 for a shore battery.
    pub shooter: u32,
    /// Who fired it (None: a shore battery). Decides who it may harm.
    pub faction: Option<Faction>,
    pub target: Option<u32>,
    pub ammo: Ammo,
    /// The casting of the gun that threw it (`upgrades::GUNS`; 0 for stock, a battery or a
    /// ghost): how fast it left the muzzle and how hard it strikes.
    pub guns: u8,
    pub pos: Vec3,
    pub vel: Vec3,
    /// Share of a full shot's damage (grape pellets are a fraction each).
    pub weight: f32,
    pub bounces: u8,
    /// Ship whose rig this ball has already passed through.
    pub through: Option<u32>,
    /// Already counted as a hit for its volley.
    pub scored: bool,
    /// A ghost round (`monsters::ghost_ship`): it flies like shot and harms nothing.
    pub ghost: bool,
    pub age: f32,
    /// Positions at each sub-step of the current tick, for drawing the arc between ticks.
    pub path: Vec<Vec3>,
    /// When the ball stopped during this tick (fraction 0..1). Dropped next tick.
    pub dead: Option<f32>,
}

impl Ball {
    /// Where to draw the ball `alpha` (0..1) through the current tick.
    pub fn at(&self, alpha: f32) -> Option<Vec3> {
        if let Some(d) = self.dead {
            if alpha > d {
                return None;
            }
        }
        if self.path.len() < 2 {
            return Some(self.pos);
        }
        let x = alpha * SUBSTEPS as f32;
        let i = (x as usize).min(self.path.len() - 2);
        Some(self.path[i].lerp(self.path[i + 1], (x - i as f32).clamp(0.0, 1.0)))
    }
}

/// Low-angle elevation (radians) that carries a ball `d` tiles out and `dz` up.
/// Returns 45 degrees (max range) if the point is out of reach.
pub fn solve_elevation(v: f32, d: f32, dz: f32) -> f32 {
    let g = GRAVITY;
    let vv = v * v;
    let disc = vv * vv - g * (g * d * d + 2.0 * dz * vv);
    if disc < 0.0 {
        return std::f32::consts::FRAC_PI_4;
    }
    ((vv - disc.sqrt()) / (g * d.max(0.01))).atan()
}

/// Flat-sea range for an elevation (from deck height, landing at the waterline).
pub fn range_for(v: f32, elev: f32, h0: f32) -> f32 {
    let vz = v * elev.sin();
    let vh = v * elev.cos();
    let t = (vz + (vz * vz + 2.0 * GRAVITY * h0.max(0.0)).sqrt()) / GRAVITY;
    vh * t
}

/// Segment `a`→`b` against an axis-aligned box. Returns the entry fraction (0 if `a` starts inside).
pub fn seg_box(a: Vec3, b: Vec3, lo: Vec3, hi: Vec3) -> Option<f32> {
    let d = b - a;
    let mut t0 = 0.0f32;
    let mut t1 = 1.0f32;
    for (o, dd, l, h) in [(a.x, d.x, lo.x, hi.x), (a.y, d.y, lo.y, hi.y), (a.z, d.z, lo.z, hi.z)] {
        if dd.abs() < 1e-9 {
            if o < l || o > h {
                return None;
            }
        } else {
            let inv = 1.0 / dd;
            let (mut ta, mut tb) = ((l - o) * inv, (h - o) * inv);
            if ta > tb {
                std::mem::swap(&mut ta, &mut tb);
            }
            t0 = t0.max(ta);
            t1 = t1.min(tb);
            if t0 > t1 {
                return None;
            }
        }
    }
    Some(t0)
}

/// A ship's target volumes in its own frame: `x` toward the bow, `y` to starboard, `z` up
/// from the waterline.
pub struct Volumes {
    pub hull: (Vec3, Vec3),
    pub deck: (Vec3, Vec3),
    pub rig: Option<(Vec3, Vec3)>,
    /// Chance a ball crossing the rig box actually meets spars or canvas.
    pub rig_density: f32,
}

pub fn volumes(sp: &HullSpec, sail: u8) -> Volumes {
    let (l, b, hd) = (sp.length * 0.44, sp.beam * 0.5, sp.freeboard);
    let canvas = SAIL_LEVELS[sail.min(2) as usize];
    let rig = if sp.rig_h > 0.0 {
        let top = hd + sp.rig_h * (0.4 + 0.55 * canvas.max(0.2));
        Some((v3(-l * 0.78, -b * 1.55, hd + 0.16), v3(l * 0.78, b * 1.55, top)))
    } else {
        None
    };
    Volumes { hull: (v3(-l, -b, -0.12), v3(l, b, hd)), deck: (v3(-l, -b * 0.9, hd), v3(l, b * 0.9, hd + 0.16)), rig, rig_density: 0.45 + 0.55 * canvas }
}

/// Height above the waterline a gun captain aims at for each kind of shot.
pub fn aim_height(sp: &HullSpec, ammo: Ammo, sail: u8) -> f32 {
    match ammo {
        Ammo::Round => sp.freeboard * 0.5,
        Ammo::Chain => match volumes(sp, sail).rig {
            Some((lo, hi)) => (lo.z + hi.z) * 0.5,
            None => sp.freeboard + 0.1,
        },
        Ammo::Grape => sp.freeboard + 0.1,
    }
}

/// How much of the roll and heel a gun crew allows for, by Gunnery level (1..99).
pub fn compensation(gunnery: f32) -> (f32, f32) {
    ((0.1 + 0.007 * gunnery).min(0.8), (0.65 + 0.003 * gunnery).min(0.95))
}

/// Damage a ball does: (hull, sails, crew) before weight and impact speed.
pub fn damage(ammo: Ammo, part: HitPart, roll: f32) -> (f32, f32, f32) {
    // `roll` is a 0..1 random draw for variety.
    let r = |a: f32, b: f32| a + (b - a) * roll;
    match (ammo, part) {
        (Ammo::Round, HitPart::Hull) => (r(5.0, 8.5), 0.3, 0.12),
        (Ammo::Round, HitPart::Waterline) => (r(5.0, 8.5) * 1.4, 0.0, 0.1),
        (Ammo::Round, HitPart::Deck) => (r(2.5, 4.0), 1.0, 0.5),
        (Ammo::Round, HitPart::Rig) => (0.0, r(2.0, 3.5), 0.05),
        (Ammo::Chain, HitPart::Hull | HitPart::Waterline) => (1.0, 0.3, 0.05),
        (Ammo::Chain, HitPart::Deck) => (0.6, r(2.0, 3.0), 0.35),
        (Ammo::Chain, HitPart::Rig) => (0.2, r(6.0, 9.5), 0.05),
        (Ammo::Grape, HitPart::Hull | HitPart::Waterline) => (0.4, 0.0, 0.25),
        (Ammo::Grape, HitPart::Deck) => (0.3, 0.8, r(0.8, 1.2)),
        (Ammo::Grape, HitPart::Rig) => (0.0, 1.5, 0.05),
    }
}

/// Does this ball carry on after striking this part?
pub fn passes_through(ammo: Ammo, part: HitPart) -> bool {
    ammo == Ammo::Round && part == HitPart::Rig
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elevation_round_trips() {
        for d in [2.0f32, 4.0, 6.0, 7.5] {
            let a = solve_elevation(7.2, d, -0.2);
            let r = range_for(7.2, a, 0.2);
            assert!((r - d).abs() < 0.05, "d {} r {}", d, r);
        }
    }

    #[test]
    fn seg_box_entry() {
        let lo = v3(-1.0, -1.0, -1.0);
        let hi = v3(1.0, 1.0, 1.0);
        let t = seg_box(v3(-3.0, 0.0, 0.0), v3(3.0, 0.0, 0.0), lo, hi).unwrap();
        assert!((t - 1.0 / 3.0).abs() < 1e-5);
        assert!(seg_box(v3(-3.0, 2.0, 0.0), v3(3.0, 2.0, 0.0), lo, hi).is_none());
        assert_eq!(seg_box(v3(0.0, 0.0, 0.0), v3(3.0, 0.0, 0.0), lo, hi), Some(0.0));
    }
}
