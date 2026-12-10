//! Getting about: wind-aware steering, following a route, and the A* that plans one.

use super::Ai;
use crate::ship::HullKind;
use crate::terrain::{idx, in_bounds, MAP};
use crate::world::World;
use sg_engine::math::{v2, Dir8, Vec2};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

impl World {
    /// Wind-aware steering: pick the heading with the best progress toward `to`
    /// (so they tack upwind), avoiding shoals, and turn one step toward it.
    pub(crate) fn steer_turn(&self, si: usize, to: Vec2) -> i8 {
        match self.steer_dir(si, to) {
            Some(d) => self.ships[si].facing.signed_to(d).signum() as i8,
            None => 0,
        }
    }

    /// The heading to steer for `to` on a free helm (your ship under the mate): straight at
    /// it when that's the best of the eight to sail, otherwise the best of the eight (beating
    /// up to windward, standing off a shoal).
    pub(crate) fn steer_heading(&self, si: usize, to: Vec2) -> Option<f32> {
        let d = self.steer_dir(si, to)?;
        let want = to - self.ships[si].center();
        Some(if Dir8::from_vec(want) == d { want.x.atan2(-want.y) } else { d.angle() })
    }

    /// The best of the eight to sail for `to`, by the wind and the shoals ahead.
    fn steer_dir(&self, si: usize, to: Vec2) -> Option<Dir8> {
        let s = &self.ships[si];
        let c = s.center();
        let want = (to - c).norm();
        if want.len_sq() < 0.01 {
            return None;
        }
        let lb = s.is_longboat();
        let mut best = (s.facing, f32::MIN);
        for f in 0..8u8 {
            let f = Dir8(f);
            let wf = if lb { 1.0 } else { self.wind_factor(f) };
            let mut score = wf * f.vec().dot(want);
            score -= 0.04 * Dir8::steps_between(f, s.facing) as f32;
            // shoal probe
            let (dx, dy) = f.delta();
            // look a few ship-lengths ahead (in person tiles: ~10 m a probe)
            for k in 1..=4 {
                let p = (s.pos.0 + dx * k * 7, s.pos.1 + dy * k * 7);
                if !self.fits(s.kind, p, f) {
                    score -= 1.6 / k as f32;
                    break;
                }
            }
            if score > best.1 {
                best = (f, score);
            }
        }
        Some(best.0)
    }

    pub(crate) fn follow_path(&mut self, si: usize, ai: &mut Ai, goal: (i32, i32)) -> Option<Vec2> {
        let s = &self.ships[si];
        let c = s.center();
        let gv = v2(goal.0 as f32 + 0.5, goal.1 as f32 + 0.5);
        if ai.goal != Some(goal) || ai.path.is_empty() {
            ai.goal = Some(goal);
            // routes are planned on the 10 m navigation grid
            ai.path = self.find_path((c.x as i32, c.y as i32), goal, s.kind);
            ai.path_i = 0;
            if ai.path.is_empty() {
                ai.goal = None;
                return None;
            }
        }
        // she may have cut a corner and come out further along than the next point: pick up the
        // route from the furthest of the next few points she's reached, or she'd circle the
        // look-ahead point forever trying to get back to one behind her
        let end = (ai.path_i + 8).min(ai.path.len());
        if let Some(j) = (ai.path_i..end).rev().find(|&j| v2(ai.path[j].0 as f32 + 0.5, ai.path[j].1 as f32 + 0.5).dist(c) < 2.5) {
            ai.path_i = j + 1;
        }
        while ai.path_i < ai.path.len() {
            let p = ai.path[ai.path_i];
            if v2(p.0 as f32 + 0.5, p.1 as f32 + 0.5).dist(c) < 2.5 {
                ai.path_i += 1;
            } else {
                break;
            }
        }
        if ai.path_i >= ai.path.len() {
            return Some(gv);
        }
        let look = (ai.path_i + 3).min(ai.path.len() - 1);
        let p = ai.path[look];
        Some(v2(p.0 as f32 + 0.5, p.1 as f32 + 0.5))
    }

    pub(crate) fn arrived(&self, si: usize, goal: (i32, i32), r: f32) -> bool {
        self.ships[si].center().dist(v2(goal.0 as f32 + 0.5, goal.1 as f32 + 0.5)) < r
    }

    pub(crate) fn random_deep_goal(&mut self, near: Vec2, radius: f32, kind: HullKind) -> Option<(i32, i32)> {
        for _ in 0..60 {
            let p = near + v2(self.rng.range_f(-radius, radius), self.rng.range_f(-radius, radius));
            let t = (p.x as i32, p.y as i32);
            if !in_bounds(t.0, t.1) || self.terrain.sd_at(p) < 8.0 {
                continue;
            }
            let at = v2(t.0 as f32 + 0.5, t.1 as f32 + 0.5);
            if self.fits_at(kind, at, Dir8::N) && self.fits_at(kind, at, Dir8::E) {
                return Some(t);
            }
        }
        None
    }

    // ------------------------------------------------------------------ pathfinding

    fn nav_ok(&self, x: i32, y: i32, kind: HullKind) -> bool {
        match kind {
            k if k.spec().rowed => self.terrain.passable_longboat(x, y),
            // deep hulls keep a cell's margin, so their whole hull clears the channel edges
            k if k.spec().deep => {
                self.terrain.passable(x, y, true) && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|(dx, dy)| self.terrain.passable(x + dx, y + dy, true))
            }
            _ => self.terrain.passable(x, y, false) && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|(dx, dy)| self.terrain.passable(x + dx, y + dy, false)),
        }
    }

    /// A* over the tile grid. Returns tiles from start (exclusive) to goal.
    pub fn find_path(&self, from: (i32, i32), to: (i32, i32), kind: HullKind) -> Vec<(i32, i32)> {
        SCRATCH.with(|sc| self.find_path_in(&mut sc.borrow_mut(), from, to, kind))
    }

    fn find_path_in(&self, sc: &mut Scratch, from: (i32, i32), to: (i32, i32), kind: HullKind) -> Vec<(i32, i32)> {
        let n = (MAP * MAP) as usize;
        // the map is big: reuse the search arrays, stamping which entries are this search's
        if sc.stamp.len() != n {
            *sc = Scratch { g: vec![0.0; n], came: vec![0; n], stamp: vec![0; n], gen: 0 };
        }
        sc.gen = sc.gen.wrapping_add(1);
        if sc.gen == 0 {
            sc.stamp.iter_mut().for_each(|s| *s = 0);
            sc.gen = 1;
        }
        let gen = sc.gen;
        let Scratch { g: gv, came: cv, stamp, .. } = sc;
        let mut g = Stamped { v: gv, stamp, gen, none: f32::MAX };
        let mut came = Stamped2 { v: cv, gen };
        let mut open = BinaryHeap::new();
        let h = |x: i32, y: i32| {
            let dx = (x - to.0).abs() as f32;
            let dy = (y - to.1).abs() as f32;
            dx.max(dy) + 0.414 * dx.min(dy)
        };
        if !in_bounds(from.0, from.1) {
            return Vec::new();
        }
        let si = idx(from.0, from.1);
        g.set(si, 0.0);
        open.push(Reverse(((h(from.0, from.1) * 16.0) as u32, si as u32)));
        let mut best = (si, f32::MAX);
        let mut expanded = 0;
        while let Some(Reverse((_, cur))) = open.pop() {
            let cur = cur as usize;
            let (cx, cy) = ((cur as i32) % MAP, (cur as i32) / MAP);
            let hc = h(cx, cy);
            if hc < best.1 {
                best = (cur, hc);
            }
            if hc < 1.5 {
                break;
            }
            expanded += 1;
            if expanded > 160_000 {
                break;
            }
            for d in 0..8u8 {
                let (dx, dy) = Dir8(d).delta();
                let (nx, ny) = (cx + dx, cy + dy);
                if !in_bounds(nx, ny) || !self.nav_ok(nx, ny, kind) {
                    continue;
                }
                if dx != 0 && dy != 0 && (!self.nav_ok(cx + dx, cy, kind) || !self.nav_ok(cx, cy + dy, kind)) {
                    continue;
                }
                let ni = idx(nx, ny);
                let mut step = if dx != 0 && dy != 0 { 1.414 } else { 1.0 };
                if self.terrain.current[ni] != 0 {
                    step *= 0.8;
                }
                let ng = g.get(cur) + step;
                if ng < g.get(ni) {
                    g.set(ni, ng);
                    came.set(g.stamp, ni, cur as u32);
                    open.push(Reverse((((ng + h(nx, ny)) * 16.0) as u32, ni as u32)));
                }
            }
        }
        if best.1 > 6.0 {
            return Vec::new();
        }
        let mut path = Vec::new();
        let mut cur = best.0;
        while cur != si && g.stamp[cur] == gen {
            path.push(((cur as i32) % MAP, (cur as i32) / MAP));
            cur = came.v[cur] as usize;
        }
        path.reverse();
        path
    }
}

/// A* working arrays, kept between searches (the map is a million tiles).
#[derive(Default)]
struct Scratch {
    g: Vec<f32>,
    came: Vec<u32>,
    stamp: Vec<u32>,
    gen: u32,
}

thread_local! {
    static SCRATCH: std::cell::RefCell<Scratch> = std::cell::RefCell::new(Scratch::default());
}

/// Cost-so-far, valid only where stamped with this search's generation.
struct Stamped<'a> {
    v: &'a mut [f32],
    stamp: &'a mut [u32],
    gen: u32,
    none: f32,
}
impl Stamped<'_> {
    #[inline]
    fn get(&self, i: usize) -> f32 {
        if self.stamp[i] == self.gen {
            self.v[i]
        } else {
            self.none
        }
    }
    #[inline]
    fn set(&mut self, i: usize, x: f32) {
        self.stamp[i] = self.gen;
        self.v[i] = x;
    }
}
/// Back-pointers; an entry counts once its cost is stamped.
struct Stamped2<'a> {
    v: &'a mut [u32],
    gen: u32,
}
impl Stamped2<'_> {
    #[inline]
    fn set(&mut self, stamp: &[u32], i: usize, x: u32) {
        debug_assert_eq!(stamp[i], self.gen);
        self.v[i] = x;
    }
}
