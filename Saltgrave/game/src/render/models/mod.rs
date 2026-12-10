//! Procedural low-poly models, built as real 3D geometry: hulls with bulwarks, guns and a
//! helm, rigging with shrouds and ratlines, crew on deck, and the islands' props.
//!
//! Everything is drawn through [`R3`], so it's clipped, lit and depth-buffered and holds up
//! whether it's a sail on the horizon or the deck under your own captain's boots.

use super::r3::R3;
use super::ShipPose;
use crate::sea::SeaFrame;
use crate::ship::{Faction, HullKind, Ship};
use crate::terrain::{Prop, PropKind};
use crate::world::{Crate, World, Wreck, SINK_TICKS};

mod people;
mod props;
mod scars;
mod sealife;
mod shapes;
mod ship;
mod town;

pub use people::*;
pub use props::*;
pub use sealife::*;
use sg_engine::gfx::{mix, shade, Color};
use sg_engine::math::{angle_vec, hash01, v2, v3, Vec2, Vec3};
pub(crate) use shapes::*;
pub use ship::*;
pub use town::*;

#[derive(Clone, Copy)]
pub(crate) enum Rig {
    Gaff,
    Square(u8),
}

pub(crate) struct Model {
    pub(crate) l: f32,
    pub(crate) b: f32,
    pub(crate) hd: f32,
    pub(crate) masts: Vec<(f32, f32, Rig)>,
    pub(crate) jib: bool,
    pub(crate) castle: bool,
}

/// Rigs are drawn a little taller than the hull spec so silhouettes read at a glance.
pub(crate) const MODEL_SCALE: f32 = 1.25;

/// A person, in world units (a tile is ~10 m).
pub const PERSON_H: f32 = 0.18;

/// Rigging per hull. The body (length, beam, freeboard) lives in the sim's `HullSpec`.
pub(crate) struct ModelDef {
    masts: &'static [(f32, f32, Rig)],
    jib: bool,
    castle: bool,
}

pub(crate) fn model(k: HullKind) -> Model {
    let d = model_def(k);
    // the masts stand where they do along her length, scaled with the hull
    let hs = if k == HullKind::Longboat { 1.0 } else { crate::ship::HULL_SCALE };
    let s = MODEL_SCALE * hs;
    // The body comes from the simulation's hull spec, so what you see is what a ball hits.
    let sp = k.spec();
    Model { l: sp.length, b: sp.beam, hd: sp.freeboard, masts: d.masts.iter().map(|&(u, h, r)| (u * hs, h * s, r)).collect(), jib: d.jib, castle: d.castle }
}

pub(crate) fn model_def(k: HullKind) -> ModelDef {
    use ModelDef as Model;
    match k {
        HullKind::Longboat => Model { masts: &[], jib: false, castle: false },
        HullKind::Cutter => Model { masts: &[(0.18, 1.45, Rig::Gaff)], jib: true, castle: false },
        HullKind::Lugger => Model { masts: &[(0.5, 1.35, Rig::Gaff), (-0.3, 1.5, Rig::Gaff)], jib: false, castle: false },
        HullKind::Sloop => Model { masts: &[(0.24, 1.7, Rig::Gaff)], jib: true, castle: false },
        HullKind::Schooner => Model { masts: &[(0.55, 1.85, Rig::Gaff), (-0.35, 2.0, Rig::Gaff)], jib: true, castle: false },
        HullKind::Brigantine => Model { masts: &[(0.78, 1.95, Rig::Square(2)), (-0.4, 2.05, Rig::Gaff)], jib: true, castle: false },
        HullKind::Frigate => {
            Model { masts: &[(1.0, 2.1, Rig::Square(2)), (0.0, 2.35, Rig::Square(3)), (-1.05, 1.9, Rig::Square(2))], jib: true, castle: false }
        }
        HullKind::Galleon => {
            Model { masts: &[(1.15, 2.2, Rig::Square(2)), (0.1, 2.55, Rig::Square(3)), (-1.1, 1.75, Rig::Square(2))], jib: true, castle: true }
        }
    }
}

pub(crate) fn hull_colors(s: &Ship) -> (Color, Color, Color, Color) {
    // (hull, stripe, deck, sail)
    if s.id == crate::monsters::ghost_ship::GHOST_ID {
        // the ghost ship: bleached grey-green timber and rotten grey canvas
        return (0x8a9a92, 0x5a7a6a, 0xa8b4a8, 0xc8d4cc);
    }
    let (h, st, sail) = match s.faction {
        Faction::Player => (0x6b4a2e, 0x2f6fd0, 0xf1ead6),
        Faction::Pirate => (0x2a2a2d, 0x8a1c1c, 0x45413e),
        Faction::Merchant => (0x9a6e40, 0xd8c27a, 0xf6f2e6),
        Faction::Crown => (0x5a3a24, 0xe3b341, 0xfff4d6),
        Faction::Hunter => (0x24324a, 0xe3b341, 0xf4f0e2),
    };
    let deck = 0xb48d5c;
    if s.derelict {
        (shade(h, 0.75), shade(st, 0.6), shade(deck, 0.8), mix(sail, 0x8a8170, 0.4))
    } else {
        (h, st, deck, sail)
    }
}

pub fn flag_color(s: &Ship) -> (Color, Color) {
    if s.id == crate::monsters::ghost_ship::GHOST_ID {
        return (0x1a2a24, 0x9af0c8);
    }
    if s.derelict {
        return (0xf4f4f0, 0xf4f4f0);
    }
    if s.band != 0 && s.faction == Faction::Pirate {
        return (crate::pirates::band_color(s.band), 0xf0f0f0);
    }
    match s.faction {
        Faction::Player => (0x2f7cf0, 0xffffff),
        Faction::Pirate => (0x111111, 0xf0f0f0),
        Faction::Merchant => (0x2f8f4a, 0xffffff),
        Faction::Crown => (0xe3b341, 0x8a1c1c),
        Faction::Hunter => (0x24446e, 0xe3b341),
    }
}

/// Coat colors by faction: (captain's coat, sailors' sashes).
pub(crate) fn coats(f: Faction) -> (Color, Color) {
    match f {
        Faction::Player => (0x1f3c70, 0x2f6fd0),
        Faction::Pirate => (0x5a1c1c, 0x8a1c1c),
        Faction::Merchant => (0x5e4a2c, 0x2f8f4a),
        Faction::Crown => (0xa82424, 0xe3b341),
        Faction::Hunter => (0x24446e, 0xe3b341),
    }
}

/// The hull's local frame on the water: position, heading, heave, and the roll and pitch
/// every vertex is rotated by (the same motion the simulation uses for gunnery).
#[derive(Clone, Copy)]
pub struct Frame {
    pub base: Vec2,
    pub fwd: Vec2,
    pub right: Vec2,
    pub z: f32,
    /// (sin, cos) of roll (+ = starboard down) and pitch (+ = bow up).
    roll: (f32, f32),
    pitch: (f32, f32),
}

impl Frame {
    /// Where a ship's hull is right now, riding the swell (and settling if she's sinking).
    pub fn of(s: &Ship, pose: ShipPose, sea: &SeaFrame) -> Frame {
        let yaw = sea.sway(s.id).map(|sw| sw.yaw).unwrap_or(0.0);
        let angle = pose.angle + yaw;
        let fwd = angle_vec(angle);
        // a holed hull settles and lists toward the side she's taking water on
        let wounds = s.wounds();
        // the renderer's buoyancy springs (her weight riding the waves), or the waves as they come
        let sw = sea.sway(s.id).unwrap_or_else(|| {
            let mo = sea.motion(s.kind, pose.pos, fwd, s.sail);
            crate::sea::HullSway { heave: mo.heave * super::WAVE_VIS, pitch: mo.pitch * super::WAVE_VIS, roll: mo.roll * super::WAVE_VIS, yaw: 0.0 }
        });
        let mut f = Frame {
            base: pose.pos,
            fwd,
            right: angle_vec(angle + std::f32::consts::FRAC_PI_2),
            z: sw.heave - wounds.settle + s.lift,
            // a big sea's roll, softened on screen as the heave is (and never past ~25 degrees),
            // plus whatever is heaving her over from under the water
            roll: (0.44 * (sw.roll / 0.44).tanh() + wounds.list + s.heel).sin_cos(),
            pitch: sw.pitch.sin_cos(),
        };
        if let Some(t) = s.sinking {
            let prog = 1.0 - t as f32 / SINK_TICKS as f32;
            f.z -= prog * (s.spec().freeboard + 0.8);
        }
        f
    }
    /// A level frame on solid ground (for people ashore).
    pub fn flat(base: Vec3, angle: f32) -> Frame {
        Frame { base: base.xy(), fwd: angle_vec(angle), right: angle_vec(angle + std::f32::consts::FRAC_PI_2), z: base.z, roll: (0.0, 1.0), pitch: (0.0, 1.0) }
    }
    #[inline]
    fn w(&self, u: f32, v: f32) -> Vec2 {
        self.base + self.fwd * u + self.right * v
    }
    /// How far she's rolled (radians, + = starboard down) and pitched (+ = bow up) as drawn.
    pub fn tilt(&self) -> (f32, f32) {
        (self.roll.0.atan2(self.roll.1), self.pitch.0.atan2(self.pitch.1))
    }
    /// Local (u forward, v to starboard, z up) -> world point, after roll and pitch.
    #[inline]
    pub fn p(&self, u: f32, v: f32, z: f32) -> Vec3 {
        let (sr, cr) = self.roll;
        let (sp, cp) = self.pitch;
        let v1 = v * cr + z * sr;
        let z1 = z * cr - v * sr;
        let u2 = u * cp - z1 * sp;
        let z2 = z1 * cp + u * sp;
        Vec3::from2(self.w(u2, v1), z2 + self.z)
    }
    /// A world ground point riding on the hull at height `z` (rigging set by the wind).
    #[inline]
    fn sw(&self, wp: Vec2, z: f32) -> Vec3 {
        let d = wp - self.base;
        self.p(d.dot(self.fwd), d.dot(self.right), z)
    }
}

/// Where the helm is on a hull: (u along the keel, deck height there).
pub fn helm_spot(k: HullKind) -> (f32, f32) {
    let m = model(k);
    let a = m.l * 0.5;
    if k == HullKind::Longboat {
        return (-a * 0.7, m.hd * 0.4);
    }
    if m.castle {
        (-a * 0.72, m.hd + CASTLE_H)
    } else {
        (-a * 0.8, m.hd)
    }
}

pub(crate) const CASTLE_H: f32 = 0.2;

/// How far aft of `helm_spot` the captain stands at the wheel: close enough that his hands are
/// on the spokes.
pub const HELM_STAND: f32 = 0.035;
/// The wheel: its hub height above the deck and the radius of its rim. Sized to the captain, so
/// he looks over it rather than standing inside it.
pub(crate) const WHEEL_HUB: f32 = 0.1;
pub(crate) const WHEEL_RIM: f32 = 0.066;
/// A gaff sail's boom: its height above the deck and its thickness. It clears the crew's heads
/// (`PERSON_H`) but stays under the eye of the deck camera at every distance setting, so from
/// the helm it reads as a spar over the deck rather than a line across the horizon.
pub const BOOM_Z: f32 = 0.225;
pub const BOOM_R: f32 = 0.03;

/// The deck height under (u, v) in a hull's frame, if that's on deck (inside the bulwarks).
pub fn deck_at(k: HullKind, u: f32, v: f32) -> Option<f32> {
    let m = model(k);
    let (a, c) = (m.l * 0.5, m.b * 0.5);
    if u > a * 0.9 || u < -a * 0.95 || v.abs() > half_beam(a, c, u) - 0.06 {
        return None;
    }
    if m.castle && u < -a * 0.42 {
        return Some(m.hd + CASTLE_H);
    }
    Some(m.hd)
}

/// Where the gangway is on a hull: (u, v) on deck by the starboard rail, amidships.
pub fn gangway(k: HullKind) -> (f32, f32) {
    let m = model(k);
    let (a, c) = (m.l * 0.5, m.b * 0.5);
    let u = -a * 0.15;
    (u, half_beam(a, c, u) - 0.07)
}

pub(crate) fn outline(a: f32, c: f32) -> [(f32, f32); 9] {
    [
        (a, 0.0),
        (a * 0.55, c * 0.92),
        (a * 0.05, c),
        (-a * 0.6, c * 0.92),
        (-a, c * 0.62),
        (-a, -c * 0.62),
        (-a * 0.6, -c * 0.92),
        (a * 0.05, -c),
        (a * 0.55, -c * 0.92),
    ]
}

/// Half the deck's width at `u` along the keel.
pub(crate) fn half_beam(a: f32, c: f32, u: f32) -> f32 {
    let o = outline(a, c);
    for i in 0..4 {
        let (u0, v0) = o[i];
        let (u1, v1) = o[i + 1];
        if u <= u0 && u >= u1 {
            let t = (u0 - u) / (u0 - u1).max(1e-5);
            return v0 + (v1 - v0) * t;
        }
    }
    c * 0.62
}

/// How much to draw: 2 = everything (crew, guns, ratlines), 1 = hull and rig, 0 = silhouette.
pub(crate) fn lod(r: &R3, p: Vec3) -> u8 {
    let d = r.cam.depth(p);
    if d < 16.0 {
        2
    } else if d < 55.0 {
        1
    } else {
        0
    }
}

// ---------------------------------------------------------------------- props
