//! Walking ashore.
//!
//! On foot you move on the same **person-sized tiles** ships sail on: 1.5 m squares, at one
//! tile per 0.6 s tick (two when running). The tiles are the rules (what you can stand on, how
//! high a step is, diagonals only where both sides are clear: OSRS's), but you don't hop from
//! tile to tile: WASD walks you freely, in any direction, every frame (`Walker::glide`). You
//! get up to pace in a few hundredths of a second, stop as quickly, turn smoothly to face where
//! you're going, and slide along a wall rather than sticking to it. `tile` is always the tile
//! under your feet, and each tick counts the steps you took for everything that cares
//! (`Walker::tick_free`). Click-to-walk routes are walked the same way, tile center to tile
//! center.
//!
//! You can stand on land (not inside buildings and not up cliffs), on a hub's pier, on the
//! gangplank, and on the deck of your own ship while she's moored at the berth. Ashore on an
//! island you can also walk down the beach into the sea and swim (see `diving.rs`): one step a
//! tick in the water, never two.

use crate::render::models::{self, Frame};
use crate::render::ShipPose;
use crate::sea::SeaFrame;
use crate::terrain::{PropKind, PIER_Z};
use crate::world::{World, TICK_SECS};
use sg_engine::math::{lerp_angle, v2, Dir8, Vec2, Vec3};

/// One person-sized tile, in world units (a world unit is ~10 m): 1.5 m.
pub const STEP: f32 = crate::ship::TILE;
/// The tallest step a person takes between neighboring tiles.
const MAX_CLIMB: f32 = 0.11;

/// Walking pace, world units a second: a tile a tick, as before. Running doubles it; swimming
/// never does.
pub const WALK_SPEED: f32 = STEP / TICK_SECS;
/// How quickly you get up to pace and come to a stop (time constants, s): quick, so the keys
/// feel direct, but not a snap.
pub const START_TAU: f32 = 0.07;
pub const STOP_TAU: f32 = 0.05;
/// How quickly you turn to face where you're going (s).
pub const TURN_TAU: f32 = 0.07;

/// How high a jump lifts your feet (world units: ~0.6 m), and how hard you come back down
/// (world units / s²: brisker than real gravity, so a hop feels snappy rather than floaty).
pub const JUMP_HEIGHT: f32 = 0.06;
pub const JUMP_GRAVITY: f32 = 2.2;

/// A jump: how far your feet are off whatever is under them, and how fast that's changing.
/// It rides on top of the ground (or the deck as she rolls), so it never leaves you behind.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hop {
    /// Height above the surface (world units), 0 when you're standing on it.
    pub h: f32,
    /// Upward speed (world units / s).
    pub vz: f32,
}

impl Hop {
    /// Whether your feet are off the ground.
    pub fn airborne(&self) -> bool {
        self.h > 0.0 || self.vz > 0.0
    }

    /// Spring up, if you're standing on something. True if you jumped.
    pub fn start(&mut self) -> bool {
        if self.airborne() {
            return false;
        }
        self.vz = (2.0 * JUMP_GRAVITY * JUMP_HEIGHT).sqrt();
        true
    }

    /// One frame of flight: up, slowing, and back down onto your feet.
    pub fn step(&mut self, dt: f32) {
        if !self.airborne() {
            return;
        }
        self.h += self.vz * dt - 0.5 * JUMP_GRAVITY * dt * dt;
        self.vz -= JUMP_GRAVITY * dt;
        if self.h <= 0.0 {
            *self = Hop::default();
        }
    }

    /// The tallest step you can take right now: a hop clears a little more than a stride.
    pub fn climb(&self, base: f32) -> f32 {
        base + self.h.max(0.0)
    }
}

/// Exponential smoothing factor for a time constant `tau` over `dt`.
#[inline]
pub fn ease(dt: f32, tau: f32) -> f32 {
    1.0 - (-dt / tau).exp()
}

/// Whether a step from tile `a` to a neighbor `b` is allowed by `ok`, diagonals only where both
/// sides are clear too. Staying on a tile is always fine.
fn passes(ok: &impl Fn((i32, i32), (i32, i32)) -> bool, a: (i32, i32), b: (i32, i32)) -> bool {
    if a == b {
        return true;
    }
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    if dx.abs() > 1 || dy.abs() > 1 {
        return false;
    }
    ok(a, b) && (dx == 0 || dy == 0 || (ok(a, (a.0 + dx, a.1)) && ok(a, (a.0, a.1 + dy))))
}

#[inline]
fn cell(p: Vec2) -> (i32, i32) {
    (p.x.floor() as i32, p.y.floor() as i32)
}

/// Move a point `p` through `d` on a grid of unit tiles (tile `(i, j)` covers `[i, i+1) x [j,
/// j+1)`), never into a tile `ok(from, to)` refuses. Blocked one way, it slides along the other
/// (along a wall, round a corner). Returns where it ends up and whether it was stopped across
/// x and across y.
pub fn glide_grid(p: Vec2, d: Vec2, ok: impl Fn((i32, i32), (i32, i32)) -> bool) -> (Vec2, bool, bool) {
    // never further than an edge from where you are standing, however quick the frame
    const EDGE: f32 = 0.03;
    let n = (d.x.abs().max(d.y.abs()) / 0.3).ceil().max(1.0) as usize;
    let sd = d * (1.0 / n as f32);
    let (mut p, mut bx, mut by) = (p, false, false);
    for _ in 0..n {
        let t0 = cell(p);
        let np = p + sd;
        if passes(&ok, t0, cell(np)) {
            p = np;
            continue;
        }
        // across x alone, then y alone
        let nx = v2(p.x + sd.x, p.y);
        if passes(&ok, t0, cell(nx)) {
            p = nx;
        } else {
            bx = true;
            p.x = if sd.x > 0.0 { t0.0 as f32 + 1.0 - EDGE } else { t0.0 as f32 + EDGE };
        }
        let t1 = cell(p);
        let ny = v2(p.x, p.y + sd.y);
        if passes(&ok, t1, cell(ny)) {
            p = ny;
        } else {
            by = true;
            p.y = if sd.y > 0.0 { t1.1 as f32 + 1.0 - EDGE } else { t1.1 as f32 + EDGE };
        }
    }
    (p, bx, by)
}

/// Heading (0 = north, clockwise) of a direction.
#[inline]
pub fn heading_of(v: Vec2) -> f32 {
    v.x.atan2(-v.y)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Land,
    Pier,
    Plank,
    Deck,
    /// In the sea, swimming (ashore on an island only).
    Water,
}

/// How far down a swimmer at the surface sits (their head and shoulders out).
pub const SWIM_SINK: f32 = 0.13;

#[derive(Clone, Debug)]
pub struct Walker {
    /// The Crown hub you're ashore at (meaningful only when `at_hub`).
    pub hub: usize,
    pub at_hub: bool,
    /// The island you're on (terrain index).
    pub island: usize,
    /// Where your boat is drawn up on the beach (ashore on an island).
    pub landing: Option<Vec2>,
    pub tile: (i32, i32),
    pub prev: (i32, i32),
    /// Heading in radians (0 = north, clockwise), and last tick's.
    pub facing: f32,
    pub prev_facing: f32,
    /// Steps taken this tick (0 standing, 1 walking, 2 running).
    pub steps: u8,
    /// Buildings' footprints (min, max) in this hub, which you walk round.
    blocks: Vec<(Vec2, Vec2)>,
    /// Round obstacles (the slipway and its cradle, the shipwright): center, radius.
    rounds: Vec<(Vec2, f32)>,
    /// Over the side of your ship at sea: swimming in open water (see `voyage.rs`), never
    /// out onto dry land.
    pub open_sea: bool,
    /// Where you really are, between tile centers (world units). `tile` is always the tile
    /// under it.
    pub pos: Vec2,
    /// How fast you're going (world units / s).
    pub vel: Vec2,
    /// Which way you're drawn facing: it turns smoothly round to `facing`.
    pub face: f32,
    /// Ground covered since the last tick, for that tick's `steps`.
    walked: f32,
    /// A jump under way (Space), if any.
    pub hop: Hop,
}

/// The island whose beach a swimmer off your ship can wade out onto at `p`, if any: not a
/// Crown hub (ships dock there) and not a bare rock.
pub fn wade_out_island(w: &World, p: Vec2) -> Option<usize> {
    let isl = w.terrain.island_near(p, 1.5)?;
    (w.terrain.islands[isl].kind != crate::terrain::IslandKind::Hub).then_some(isl)
}

#[inline]
pub fn tile_center(t: (i32, i32)) -> Vec2 {
    v2((t.0 as f32 + 0.5) * STEP, (t.1 as f32 + 0.5) * STEP)
}

#[inline]
pub fn tile_of(p: Vec2) -> (i32, i32) {
    ((p.x / STEP).floor() as i32, (p.y / STEP).floor() as i32)
}

fn seg_t(p: Vec2, a: Vec2, b: Vec2) -> (f32, f32) {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.len_sq().max(1e-9)).clamp(0.0, 1.0);
    ((a + ab * t).dist(p), t)
}

/// Your ship, if she's tied up at this hub's berth.
pub fn moored(w: &World, hub: usize) -> Option<&crate::ship::Ship> {
    w.moored(hub)
}

fn frame(s: &crate::ship::Ship, sea: &SeaFrame) -> Frame {
    let (pos, angle) = s.pose(1.0);
    Frame::of(s, ShipPose { pos, angle }, sea)
}

/// The gangplank from your moored ship's rail to the pier: (deck end, pier end).
pub fn gangplank(w: &World, hub: usize, sea: &SeaFrame) -> Option<(Vec3, Vec3)> {
    let s = moored(w, hub)?;
    let f = frame(s, sea);
    let h = &w.terrain.harbors[hub];
    let hd = s.spec().freeboard;
    let (u, v) = models::gangway(s.kind);
    let deck = f.p(u, v, hd);
    let along = h.pier.1 - h.pier.0;
    let side = (deck.xy() - h.pier.0) - along.norm() * (deck.xy() - h.pier.0).dot(along.norm());
    // the plank lands a little way onto the pier deck, not on its edge
    let on_pier = (deck.xy() - side) + side.norm() * (h.pier_hw * 0.25);
    Some((deck, Vec3::from2(on_pier, PIER_Z)))
}

/// Where you'd stand at the wheel of your moored ship.
pub fn helm_spot(w: &World, hub: usize, sea: &SeaFrame) -> Option<Vec3> {
    let s = moored(w, hub)?;
    let f = frame(s, sea);
    let (hu, hz) = models::helm_spot(s.kind);
    Some(f.p(hu - models::HELM_STAND, 0.0, hz))
}

impl Walker {
    pub fn new(w: &World, hub: usize, at: Vec2) -> Walker {
        let isl = w.terrain.hubs[hub];
        let blocks = w
            .terrain
            .props
            .iter()
            .enumerate()
            .filter(|&(i, p)| p.island == Some(isl) && !w.terrain.razed(i))
            .filter_map(|(_, p)| {
                let (hw, hd) = match p.kind {
                    PropKind::House { w, d, .. } | PropKind::Store { w, d, .. } => (w * 0.5, d * 0.5),
                    PropKind::Lighthouse => (0.45, 0.45),
                    _ => return None,
                };
                Some((p.pos - v2(hw + 0.03, hd + 0.03), p.pos + v2(hw + 0.03, hd + 0.03)))
            })
            .collect();
        let mut blocks: Vec<(Vec2, Vec2)> = blocks;
        let h = &w.terrain.harbors[hub];
        let sv = h.slip_facing.vec();
        let mut rounds: Vec<(Vec2, f32)> = (-3..=3).map(|k| (h.slip + sv * (k as f32 * 0.42), 0.5)).collect();
        rounds.push((h.wright, 0.1));
        // the town and yard round the waterfront (see `cove.rs`)
        if let Some(town) = w.terrain.towns.get(hub) {
            rounds.extend(town.rounds());
            blocks.extend(town.blocks());
        }
        let t = tile_of(at);
        let facing = h.facing.angle() + std::f32::consts::PI;
        Walker {
            hub,
            at_hub: true,
            island: isl,
            landing: None,
            tile: t,
            prev: t,
            facing,
            prev_facing: facing,
            steps: 0,
            blocks,
            rounds,
            open_sea: false,
            pos: tile_center(t),
            vel: Vec2::ZERO,
            face: facing,
            walked: 0.0,
            hop: Hop::default(),
        }
    }

    /// Step ashore on an island from a boat drawn up at `landing`.
    pub fn ashore(w: &World, island: usize, landing: Vec2) -> Walker {
        let blocks = w
            .terrain
            .props
            .iter()
            .filter(|p| p.island == Some(island))
            .filter_map(|p| match p.kind {
                PropKind::House { w, d, .. } => Some((p.pos - v2(w * 0.5 + 0.03, d * 0.5 + 0.03), p.pos + v2(w * 0.5 + 0.03, d * 0.5 + 0.03))),
                _ => None,
            })
            .collect();
        // a step up the beach from the boat
        let c = w.terrain.islands[island].center;
        let mut at = landing;
        for k in 0..20 {
            let p = landing + (c - landing).norm() * (0.05 * k as f32 + 0.15);
            if w.terrain.height_at(p) > 0.06 {
                at = p;
                break;
            }
        }
        let t = tile_of(at);
        let d = c - landing;
        let facing = d.x.atan2(-d.y);
        Walker {
            hub: 0,
            at_hub: false,
            island,
            landing: Some(landing),
            tile: t,
            prev: t,
            facing,
            prev_facing: facing,
            steps: 0,
            blocks,
            rounds: Vec::new(),
            open_sea: false,
            pos: tile_center(t),
            vel: Vec2::ZERO,
            face: facing,
            walked: 0.0,
            hop: Hop::default(),
        }
    }

    /// In the sea at `at`, over the side of your ship (facing `facing`).
    pub fn overboard(w: &World, at: Vec2, facing: f32) -> Walker {
        let t = tile_of(at);
        let island =
            w.terrain.islands.iter().enumerate().min_by(|a, b| a.1.center.dist(at).partial_cmp(&b.1.center.dist(at)).unwrap()).map(|(k, _)| k).unwrap_or(0);
        Walker {
            hub: 0,
            at_hub: false,
            island,
            landing: None,
            tile: t,
            prev: t,
            facing,
            prev_facing: facing,
            steps: 0,
            blocks: Vec::new(),
            rounds: Vec::new(),
            open_sea: true,
            pos: tile_center(t),
            vel: Vec2::ZERO,
            face: facing,
            walked: 0.0,
            hop: Hop::default(),
        }
    }

    /// The surface under a point and its height, if a person can stand there.
    pub fn surface(&self, w: &World, sea: &SeaFrame, p: Vec2) -> Option<(f32, Ground)> {
        if self.open_sea {
            if !w.sea_swimmable(p) {
                // the beach of an island you can wade out onto (never a Crown hub's: dock there)
                let ht = w.terrain.height_at(p);
                if ht > 0.03 && wade_out_island(w, p).is_some() {
                    return Some((ht * crate::render::LAND_Z, Ground::Land));
                }
                return None;
            }
            let z = if w.diver.under { (w.seabed_z(p) + crate::diving::SWIM_OVER_BED).min(-0.05) } else { -SWIM_SINK };
            return Some((z, Ground::Water));
        }
        if !self.at_hub {
            let ht = w.terrain.mesh_height_at(p);
            // the wet sand where your boat's drawn up counts too
            let beach = self.landing.map(|l| l.dist(p) < 0.2).unwrap_or(false);
            if (ht > 0.03 || beach) && !self.in_building(p) {
                return Some((ht.max(0.0) * crate::render::LAND_Z, Ground::Land));
            }
            // the shallows, and the deeper water out to your ship at anchor off the beach
            let to_ship = || w.ship_swim_reach().is_some_and(|(c, r)| c.dist(p) < r && w.sea_swimmable(p));
            if w.swimmable(p) || to_ship() {
                let z = if w.diver.under { (w.seabed_z(p) + crate::diving::SWIM_OVER_BED).min(-0.05) } else { -SWIM_SINK };
                return Some((z, Ground::Water));
            }
            return None;
        }
        let h = &w.terrain.harbors[self.hub];
        // your own deck, while she's at the berth
        if let Some(s) = moored(w, self.hub) {
            let f = frame(s, sea);
            let d = p - f.base;
            let (u, v) = (d.dot(f.fwd), d.dot(f.right));
            if let Some(z) = models::deck_at(s.kind, u, v) {
                return Some((f.p(u, v, z).z, Ground::Deck));
            }
            if let Some((a, b)) = gangplank(w, self.hub, sea) {
                let (dist, t) = seg_t(p, a.xy(), b.xy());
                if dist < 0.09 {
                    return Some((a.z + (b.z - a.z) * t, Ground::Plank));
                }
            }
        }
        if seg_t(p, h.pier.0, h.pier.1).0 < h.pier_hw - 0.02 {
            // where the pier runs up onto the quay, it meets the ground
            let ground = w.terrain.mesh_height_at(p) * crate::render::LAND_Z;
            return Some((PIER_Z.max(ground), Ground::Pier));
        }
        let ht = w.terrain.mesh_height_at(p);
        if ht > 0.03 && !self.in_building(p) {
            return Some((ht * crate::render::LAND_Z, Ground::Land));
        }
        None
    }

    fn can_step(&self, w: &World, sea: &SeaFrame, from: (i32, i32), to: (i32, i32)) -> bool {
        let Some((z0, g0)) = self.surface(w, sea, tile_center(from)) else { return true };
        let Some((z1, g1)) = self.surface(w, sea, tile_center(to)) else { return false };
        // through the water any way you like; in and out only where the beach runs down to it
        let wet = |g: Ground, z: f32| if g == Ground::Water { 0.0 } else { z };
        if g0 == Ground::Water || g1 == Ground::Water {
            return (wet(g1, z1) - wet(g0, z0)).abs() < MAX_CLIMB;
        }
        // off a deck or pier only by the plank or the pier root, never by jumping the gap
        let joined =
            !matches!((g0, g1), (Ground::Deck, Ground::Pier) | (Ground::Pier, Ground::Deck) | (Ground::Deck, Ground::Land) | (Ground::Land, Ground::Deck));
        joined && (z1 - z0).abs() < self.hop.climb(MAX_CLIMB) * if g0 == Ground::Plank || g1 == Ground::Plank { 1.6 } else { 1.0 }
    }

    /// One tick: take up to `steps` steps toward `dir`. Diagonals need both sides clear.
    pub fn tick(&mut self, w: &World, sea: &SeaFrame, dir: Option<Dir8>, steps: u8) {
        self.prev = self.tile;
        self.prev_facing = self.facing;
        self.steps = 0;
        let Some(d) = dir else { return };
        self.facing = d.angle();
        let steps = if self.ground(w, sea) == Some(Ground::Water) { 1 } else { steps };
        for _ in 0..steps {
            if !self.can_move(w, sea, self.tile, d) {
                break;
            }
            let (dx, dy) = d.delta();
            self.tile = (self.tile.0 + dx, self.tile.1 + dy);
            self.steps += 1;
        }
    }

    fn can_move(&self, w: &World, sea: &SeaFrame, from: (i32, i32), d: Dir8) -> bool {
        let (dx, dy) = d.delta();
        let to = (from.0 + dx, from.1 + dy);
        self.can_step(w, sea, from, to)
            && (dx == 0 || dy == 0 || (self.can_step(w, sea, from, (from.0 + dx, from.1)) && self.can_step(w, sea, from, (from.0, from.1 + dy))))
    }

    /// OSRS-style click-to-walk: the shortest route of steps to `goal` (breadth-first over
    /// person tiles, same rules as walking). Empty if there's no way within `limit` tiles.
    pub fn path_to(&self, w: &World, sea: &SeaFrame, goal: (i32, i32), limit: usize) -> Vec<(i32, i32)> {
        use std::collections::{HashMap, VecDeque};
        let mut came: HashMap<(i32, i32), (i32, i32)> = HashMap::new();
        let mut q = VecDeque::new();
        q.push_back(self.tile);
        came.insert(self.tile, self.tile);
        let mut best = (self.tile, i32::MAX);
        while let Some(t) = q.pop_front() {
            let dist = (t.0 - goal.0).abs().max((t.1 - goal.1).abs());
            if dist < best.1 {
                best = (t, dist);
            }
            if t == goal || came.len() > limit {
                break;
            }
            for k in 0..8u8 {
                let d = Dir8(k);
                let (dx, dy) = d.delta();
                let n = (t.0 + dx, t.1 + dy);
                if !came.contains_key(&n) && self.can_move(w, sea, t, d) {
                    came.insert(n, t);
                    q.push_back(n);
                }
            }
        }
        let mut path = Vec::new();
        let mut cur = best.0;
        while cur != self.tile {
            path.push(cur);
            cur = came[&cur];
        }
        path.reverse();
        path
    }

    /// One tick along a planned route (two steps when running); stops if the way is blocked.
    pub fn tick_path(&mut self, w: &World, sea: &SeaFrame, path: &mut Vec<(i32, i32)>, steps: u8) {
        self.prev = self.tile;
        self.prev_facing = self.facing;
        self.steps = 0;
        let steps = if self.ground(w, sea) == Some(Ground::Water) { 1 } else { steps };
        for _ in 0..steps {
            let Some(&n) = path.first() else { break };
            let d = Dir8::from_vec(v2((n.0 - self.tile.0) as f32, (n.1 - self.tile.1) as f32));
            if (n.0 - self.tile.0).abs() > 1 || (n.1 - self.tile.1).abs() > 1 || !self.can_move(w, sea, self.tile, d) {
                path.clear();
                break;
            }
            self.facing = d.angle();
            self.tile = n;
            self.steps += 1;
            path.remove(0);
        }
    }

    /// Whether a point is inside a building (keeps the camera out of walls).
    pub fn in_building(&self, p: Vec2) -> bool {
        self.blocks.iter().any(|&(lo, hi)| p.x > lo.x && p.y > lo.y && p.x < hi.x && p.y < hi.y) || self.rounds.iter().any(|&(c, r)| c.dist(p) < r)
    }

    /// Where you stand (on whatever is underfoot) and which way you face, as last moved by
    /// `glide`. (`alpha` is kept for callers; you move every frame now, not every tick.)
    pub fn pose(&self, w: &World, sea: &SeaFrame, _alpha: f32) -> (Vec3, f32) {
        let p = self.pos;
        let z = self.surface(w, sea, p).or_else(|| self.surface(w, sea, tile_center(self.tile))).map(|s| s.0).unwrap_or(PIER_Z);
        (Vec3::from2(p, z + self.hop.h), self.face)
    }

    /// One frame of walking. With `want` (a direction in the world; length 1 or more is full
    /// pace) you walk that way, freely, at a walk or (`run`) a run; with none you come to a stop where you are. If
    /// your tile was moved under you (a tick's step, the sea carrying a swimmer, being put
    /// somewhere), you walk over to it instead, or are put there if it's far.
    pub fn glide(&mut self, w: &World, sea: &SeaFrame, want: Option<Vec2>, run: bool, dt: f32) {
        let dt = dt.min(0.1);
        if dt <= 0.0 {
            return;
        }
        self.hop.step(dt);
        let swim = self.ground(w, sea) == Some(Ground::Water);
        if swim {
            self.hop = Hop::default();
        }
        let pace = WALK_SPEED * if run && !swim { 2.0 } else { 1.0 };
        let want = want.filter(|v| v.len_sq() > 1e-4);
        if want.is_none() && tile_of(self.pos) != self.tile {
            let to = tile_center(self.tile) - self.pos;
            if to.len() > STEP * 3.0 {
                self.pos = tile_center(self.tile);
                self.vel = Vec2::ZERO;
                return;
            }
            // over to the tile you've been put on, briskly (you're already past the rules)
            let goal = to.norm() * (pace * 1.15).min(to.len() / dt);
            self.vel += (goal - self.vel) * ease(dt, START_TAU);
            let step = self.vel * dt;
            self.pos += if step.len() > to.len() { to } else { step };
            self.walked += step.len().min(to.len());
            self.turn_face(dt, false);
            return;
        }
        // (a `want` shorter than 1 asks for less than full pace: easing up to a stop on a route)
        let goal = want.map(|v| v.norm() * pace * v.len().min(1.0)).unwrap_or(Vec2::ZERO);
        let tau = if want.is_some() { START_TAU } else { STOP_TAU };
        self.vel += (goal - self.vel) * ease(dt, tau);
        if want.is_none() && self.vel.len() < 0.01 * WALK_SPEED {
            self.vel = Vec2::ZERO;
        }
        if self.vel.len_sq() > 0.0 {
            let from = self.pos;
            let (np, bx, by) = glide_grid(from * (1.0 / STEP), self.vel * (dt / STEP), |a, b| self.can_step(w, sea, a, b));
            if bx {
                self.vel.x = 0.0;
            }
            if by {
                self.vel.y = 0.0;
            }
            self.pos = np * STEP;
            self.walked += self.pos.dist(from);
            self.tile = tile_of(self.pos);
        }
        if let Some(v) = want {
            // face the way you mean to go (even pressed against a wall)
            self.facing = heading_of(v);
        }
        self.turn_face(dt, want.is_some());
    }

    fn turn_face(&mut self, dt: f32, steering: bool) {
        let to = if !steering && self.vel.len() > 0.3 * WALK_SPEED { heading_of(self.vel) } else { self.facing };
        self.face = lerp_angle(self.face, to, ease(dt, TURN_TAU));
    }

    /// Speed over the ground as a share of a walk (0 standing, 1 walking, 2 running).
    pub fn pace(&self) -> f32 {
        self.vel.len() / WALK_SPEED
    }

    /// End of a tick when you've been walking freely: count the steps you took (for whatever
    /// a step interrupts) and start counting again.
    pub fn tick_free(&mut self) {
        self.prev = self.tile;
        self.prev_facing = self.facing;
        let n = self.walked / STEP;
        self.steps = if n < 0.2 { 0 } else { n.round().clamp(1.0, 3.0) as u8 };
        self.walked = 0.0;
    }

    /// Tiles round you a person can stand on, for the tile markers.
    pub fn nearby_tiles(&self, w: &World, sea: &SeaFrame, r: i32) -> Vec<crate::render::TileMark> {
        use crate::render::{TileMark, MARK_SEGS};
        let mut v = Vec::new();
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy > r * r {
                    continue;
                }
                let t = (self.tile.0 + dx, self.tile.1 + dy);
                if let Some((z, g)) = self.surface(w, sea, tile_center(t)) {
                    // no markers on the open water unless you're in it
                    if g != Ground::Water || w.diver.swimming {
                        // the outline, following the surface under each point
                        let (x0, y0) = (t.0 as f32 * STEP, t.1 as f32 * STEP);
                        let corners = [v2(x0, y0), v2(x0 + STEP, y0), v2(x0 + STEP, y0 + STEP), v2(x0, y0 + STEP)];
                        let ring = std::array::from_fn(|i| {
                            let (side, k) = (i / MARK_SEGS, i % MARK_SEGS);
                            let p = corners[side].lerp(corners[(side + 1) % 4], k as f32 / MARK_SEGS as f32);
                            // just inside the tile, so a point on an edge reads this tile's surface
                            let q = p.lerp(tile_center(t), 0.02);
                            let pz = match self.surface(w, sea, q) {
                                Some((pz, pg)) if pg == g && (pz - z).abs() < MAX_CLIMB => pz,
                                _ => z,
                            };
                            Vec3::from2(p, pz)
                        });
                        v.push(TileMark { tile: t, ring });
                    }
                }
            }
        }
        v
    }

    /// Jump (Space), if you're on your feet: not in the water, not already in the air.
    pub fn jump(&mut self, w: &World, sea: &SeaFrame) -> bool {
        if w.diver.swimming || self.ground(w, sea).is_none_or(|g| g == Ground::Water) {
            return false;
        }
        self.hop.start()
    }

    pub fn ground(&self, w: &World, sea: &SeaFrame) -> Option<Ground> {
        self.surface(w, sea, tile_center(self.tile)).map(|s| s.1)
    }
}
