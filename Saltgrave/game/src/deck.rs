//! Walking your own deck at sea.
//!
//! The deck moves under you (she sails, turns and rides the swell), so a walker aboard keeps
//! to **the ship's own grid** of person-sized tiles rather than the world's: tile `(i, j)` sits
//! `i` tiles to starboard of the keel and `j` tiles aft of amidships. Every frame the tile is
//! carried out into the world through the hull's frame (`models::Frame`), so you ride every
//! swell with her. The rules for stepping are walking's (diagonals only where both sides are
//! clear, a short ladder up to a quarterdeck), and so is the feel: WASD walks you freely over
//! her planking every frame at a walk or a run (`DeckWalker::glide`), and `tile` is the plank
//! under your feet.
//!
//! The spots that matter aboard (`Spot`): the wheel, the chart table beside it, the anchor's
//! capstan at the bow, and the rails, where you can go over the side.

use crate::render::models::{self, Frame};
use crate::render::ShipPose;
use crate::sea::SeaFrame;
use crate::ship::{HullKind, Ship};
use crate::walk::{ease, glide_grid, heading_of, Hop, START_TAU, STEP, STOP_TAU, TURN_TAU, WALK_SPEED};
use sg_engine::math::{angle_vec, lerp_angle, v2, Vec2, Vec3};

/// The tallest step between deck tiles (the ladder up to a quarterdeck).
const MAX_CLIMB: f32 = 0.24;
/// How close you have to stand to a spot to use it.
const REACH: f32 = 0.2;

/// Somewhere on deck that E does something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    Helm,
    Chart,
    Capstan,
    /// At the rail, port (-1) or starboard (+1).
    Rail(f32),
}

/// The middle of a deck tile, in the hull's frame: (u forward, v to starboard).
pub fn local(t: (i32, i32)) -> (f32, f32) {
    (-(t.1 as f32 + 0.5) * STEP, (t.0 as f32 + 0.5) * STEP)
}

/// The deck tile under (u, v).
pub fn tile_at(u: f32, v: f32) -> (i32, i32) {
    ((v / STEP - 0.5).round() as i32, (-u / STEP - 0.5).round() as i32)
}

/// Deck height at a tile, if it's on deck.
pub fn deck_z(kind: HullKind, t: (i32, i32)) -> Option<f32> {
    let (u, v) = local(t);
    models::deck_at(kind, u, v)
}

/// Where the captain stands at the wheel (u, v).
pub fn helm_uv(kind: HullKind) -> (f32, f32) {
    (models::helm_spot(kind).0 - models::HELM_STAND, 0.0)
}

/// The chart table: a step forward of the wheel, to starboard.
pub fn chart_uv(kind: HullKind) -> (f32, f32) {
    let (hu, _) = models::helm_spot(kind);
    let u = hu + 0.16;
    (u, (half_beam(kind, u) * 0.5).min(0.2))
}

/// The capstan the anchor cable comes in on, up at the bow.
pub fn capstan_uv(kind: HullKind) -> (f32, f32) {
    let m = kind.spec();
    (m.length * 0.5 * 0.58, 0.0)
}

/// Half the deck's width at `u`.
pub fn half_beam(kind: HullKind, u: f32) -> f32 {
    let sp = kind.spec();
    models::half_beam(sp.length * 0.5, sp.beam * 0.5, u)
}

/// A deck tile near (u, v), nearest first.
pub fn tile_near(kind: HullKind, u: f32, v: f32) -> Option<(i32, i32)> {
    let c = tile_at(u, v);
    let mut best: Option<((i32, i32), f32)> = None;
    for dj in -4..=4 {
        for di in -4..=4 {
            let t = (c.0 + di, c.1 + dj);
            if deck_z(kind, t).is_some() {
                let (tu, tv) = local(t);
                let d = (tu - u).powi(2) + (tv - v).powi(2);
                if best.map(|b| d < b.1).unwrap_or(true) {
                    best = Some((t, d));
                }
            }
        }
    }
    best.map(|b| b.0)
}

fn frame(s: &Ship, sea: &SeaFrame, alpha: f32) -> Frame {
    let (pos, angle) = s.pose(alpha);
    Frame::of(s, ShipPose { pos, angle }, sea)
}

#[derive(Clone, Debug)]
pub struct DeckWalker {
    pub ship: u32,
    pub tile: (i32, i32),
    pub prev: (i32, i32),
    /// Heading relative to the bow (radians, clockwise), and last tick's.
    pub facing: f32,
    pub prev_facing: f32,
    /// Steps taken this tick.
    pub steps: u8,
    /// Where you really are on her grid: tile `(i, j)` covers `[i, i+1) x [j, j+1)` (so its
    /// middle is `local`'s). `tile` is always the tile under it.
    pub g: Vec2,
    /// How fast you're going over her deck (grid tiles / s).
    pub vel: Vec2,
    /// Which way you're drawn facing, relative to the bow: turns smoothly round to `facing`.
    pub face: f32,
    walked: f32,
    /// A jump under way (Space), riding on her deck as she rolls.
    pub hop: Hop,
}

#[inline]
fn grid_of(t: (i32, i32)) -> Vec2 {
    v2(t.0 as f32 + 0.5, t.1 as f32 + 0.5)
}

impl DeckWalker {
    /// On deck at (u, v) (or the nearest deck tile to it).
    pub fn at(s: &Ship, u: f32, v: f32, facing: f32) -> DeckWalker {
        let t = tile_near(s.kind, u, v).unwrap_or((0, 0));
        DeckWalker::on_tile(s.id, t, facing)
    }

    /// Standing in the middle of deck tile `t`.
    pub fn on_tile(ship: u32, t: (i32, i32), facing: f32) -> DeckWalker {
        DeckWalker {
            ship,
            tile: t,
            prev: t,
            facing,
            prev_facing: facing,
            steps: 0,
            g: grid_of(t),
            vel: Vec2::ZERO,
            face: facing,
            walked: 0.0,
            hop: Hop::default(),
        }
    }

    /// One frame of walking her deck: `world_dir` (a direction in the world) is turned into
    /// her frame by her heading as drawn (`angle`), and you walk that way freely, or come to a
    /// stop with none. If your tile was put somewhere else, you're put there too.
    pub fn glide(&mut self, s: &Ship, angle: f32, world_dir: Option<Vec2>, run: bool, dt: f32) {
        let dt = dt.min(0.1);
        if dt <= 0.0 {
            return;
        }
        self.hop.step(dt);
        let here = (self.g.x.floor() as i32, self.g.y.floor() as i32);
        if here != self.tile {
            self.g = grid_of(self.tile);
            self.vel = Vec2::ZERO;
        }
        let (fwd, right) = (angle_vec(angle), angle_vec(angle + std::f32::consts::FRAC_PI_2));
        // in the ship's grid "north" is the bow and "east" is starboard
        let want = world_dir.map(|wv| v2(wv.dot(right), -wv.dot(fwd))).filter(|v| v.len_sq() > 1e-4);
        let pace = WALK_SPEED / STEP * if run { 2.0 } else { 1.0 };
        let goal = want.map(|v| v.norm() * pace).unwrap_or(Vec2::ZERO);
        self.vel += (goal - self.vel) * ease(dt, if want.is_some() { START_TAU } else { STOP_TAU });
        if want.is_none() && self.vel.len() < 0.01 * pace {
            self.vel = Vec2::ZERO;
        }
        if self.vel.len_sq() > 0.0 {
            let kind = s.kind;
            let from = self.g;
            let (ng, bx, by) = glide_grid(from, self.vel * dt, |a, b| self.can_step(kind, a, b));
            if bx {
                self.vel.x = 0.0;
            }
            if by {
                self.vel.y = 0.0;
            }
            self.g = ng;
            self.walked += ng.dist(from);
            self.tile = (ng.x.floor() as i32, ng.y.floor() as i32);
        }
        if let Some(v) = want {
            self.facing = heading_of(v);
        }
        let to = if want.is_none() && self.vel.len() > 0.3 * WALK_SPEED / STEP { heading_of(self.vel) } else { self.facing };
        self.face = lerp_angle(self.face, to, ease(dt, TURN_TAU));
    }

    /// End of a tick: count the steps taken and start again.
    pub fn tick_free(&mut self) {
        self.prev = self.tile;
        self.prev_facing = self.facing;
        self.steps = if self.walked < 0.2 { 0 } else { self.walked.round().clamp(1.0, 3.0) as u8 };
        self.walked = 0.0;
    }

    /// Speed over her deck as a share of a walk (0 standing, 1 walking, 2 running).
    pub fn pace(&self) -> f32 {
        self.vel.len() * STEP / WALK_SPEED
    }

    fn can_step(&self, kind: HullKind, from: (i32, i32), to: (i32, i32)) -> bool {
        let Some(z1) = deck_z(kind, to) else { return false };
        let Some(z0) = deck_z(kind, from) else { return true };
        (z1 - z0).abs() < self.hop.climb(MAX_CLIMB)
    }

    /// Jump (Space) where you stand on her deck. False if you're already in the air.
    pub fn jump(&mut self) -> bool {
        self.hop.start()
    }

    /// Where you are in the hull's frame. (`alpha` is kept for callers: you move every frame.)
    pub fn uv(&self, _alpha: f32) -> (f32, f32) {
        (-self.g.y * STEP, self.g.x * STEP)
    }

    /// Where you stand in the world (riding the deck), and which way you face.
    pub fn pose(&self, s: &Ship, sea: &SeaFrame, alpha: f32) -> (Vec3, f32) {
        let f = frame(s, sea, alpha);
        let (u, v) = self.uv(alpha);
        let z = models::deck_at(s.kind, u, v).or_else(|| deck_z(s.kind, self.tile)).unwrap_or(s.spec().freeboard);
        (f.p(u, v, z + self.hop.h), heading_of(f.fwd) + self.face)
    }

    /// What's in reach where you stand.
    pub fn spot(&self, kind: HullKind) -> Option<Spot> {
        let (u, v) = local(self.tile);
        let near = |p: (f32, f32), r: f32| (p.0 - u).powi(2) + (p.1 - v).powi(2) < r * r;
        if near(helm_uv(kind), REACH) {
            return Some(Spot::Helm);
        }
        if near(chart_uv(kind), REACH) {
            return Some(Spot::Chart);
        }
        if near(capstan_uv(kind), REACH + 0.04) {
            return Some(Spot::Capstan);
        }
        if half_beam(kind, u) - v.abs() < 0.2 {
            return Some(Spot::Rail(if v < 0.0 { -1.0 } else { 1.0 }));
        }
        None
    }

    /// The point in the sea just over the rail on `side`, where you'd land going over it.
    pub fn over_the_side(&self, s: &Ship, sea: &SeaFrame, side: f32) -> Vec2 {
        let f = frame(s, sea, 1.0);
        let (u, _) = local(self.tile);
        let v = side * (half_beam(s.kind, u) + 0.22);
        f.p(u, v, 0.0).xy()
    }
}

/// Where a swimmer comes up her side: the gangway, on deck.
pub fn boarding_uv(kind: HullKind) -> (f32, f32) {
    models::gangway(kind)
}
