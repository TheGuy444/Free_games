//! What the simulation tells the client each tick: impacts, splashes, floating numbers and
//! messages. The world pushes these onto `World::events`; the game drains them to show effects
//! and the message log. A new system that wants to show something adds a variant here.

use crate::gunnery::ImpactKind;
use crate::ship::Ammo;
use crate::skills::Skill;
use sg_engine::math::{Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MsgKind {
    Info,
    Good,
    Bad,
    Warn,
}

#[derive(Clone, Debug)]
pub enum Event {
    /// A cannonball struck something. `delay` is how far into the tick it happened (seconds),
    /// so the client can show it the moment the ball gets there.
    Impact {
        pos: Vec3,
        ammo: Ammo,
        kind: ImpactKind,
        delay: f32,
    },
    Muzzle {
        pos: Vec2,
        dir: Vec2,
    },
    Sunk {
        pos: Vec2,
    },
    Float {
        pos: Vec2,
        text: String,
        color: u32,
    },
    /// A floating number that should appear `delay` seconds into the tick (when the ball lands).
    FloatLater {
        pos: Vec2,
        text: String,
        color: u32,
        delay: f32,
    },
    Msg(String, MsgKind),
    LevelUp(Skill, u32),
    Flare {
        pos: Vec2,
    },
    Clash {
        pos: Vec2,
    },
    Splash {
        pos: Vec2,
    },
    /// Timber flying from a hull struck by something other than shot (a monster, a ram, a
    /// wave). `size` scales the burst (about 1 for a hard knock).
    Wreckage {
        pos: Vec3,
        size: f32,
    },
    /// Something heavy came down on the ground (a thrown rock or tree, a giant's foot): gravel
    /// and dust, or splinters and torn earth if `wood`. `size` about 1 for a great boulder.
    Smash {
        pos: Vec3,
        size: f32,
        wood: bool,
    },
    /// A ghost ship's horn, far off at `pos` (`audio` plays it).
    Horn {
        pos: Vec2,
    },
    /// You were knocked senseless ashore: the client puts you back by your boat.
    KnockedOut,
    /// An arrow loosed, a spear or a bolas thrown, from `from` to where it came down at `to`.
    /// `hit`: it struck what it was aimed at (else it fell short or flew wide).
    Missile {
        from: Vec3,
        to: Vec3,
        kind: Missile,
        hit: bool,
    },
}

/// What's flying, for [`Event::Missile`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missile {
    Arrow,
    Spear,
    Bolas,
}
