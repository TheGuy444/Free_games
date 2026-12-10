//! Armies on the map.
//!
//! Every soldier outside a battle belongs to an army standing in a sub-region.
//! * A **garrison** holds a sub-region. It doesn't move; new recruits join it.
//!   There is at most one per country per sub-region.
//! * A **field army** is split off (detached) from a garrison or another army and
//!   marches toward a goal: a sub-region, or a region (where it fans out across
//!   the sub-regions following that region's standing order).
//!
//! Travel time depends on what the army is made of: **the slowest unit sets
//! the pace**, and each unit type copes with terrain differently (tanks are fast
//! on plains and crawl through mountains and jungle; towed anti-tank guns are
//! slow everywhere). Movement inside friendly territory is faster (roads, rail).
//! Entering enemy ground ends the army's move for the turn.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::ids::{Alliance, CountryId, SubId};
use crate::map::{Map, Terrain};
use crate::orders::Dest;
use crate::supply::Snapshot;
use crate::units::{Troops, TYPES};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ArmyId(pub u32);

/// What a field army does when it reaches its goal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Arrival {
    /// Stay a field army, waiting for orders.
    #[default]
    Hold,
    /// Join (or become) the garrison of the sub-region it ends up in.
    Garrison,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Army {
    pub id: ArmyId,
    pub country: CountryId,
    pub sub: SubId,
    pub troops: Troops,
    pub garrison: bool,
    pub goal: Option<Dest>,
    /// Remaining route; the next step is the LAST element.
    pub path: Vec<SubId>,
    /// Time already spent on the next step, permille of a turn.
    pub progress: u32,
    pub on_arrival: Arrival,
}

impl Army {
    pub fn moving(&self) -> bool {
        self.goal.is_some()
    }
}

/// Base march speed per turn on plains, in milli-pixels. A sub-region is about
/// 10 pixels across, so infantry crosses one in ~2 turns in enemy ground.
pub const SPEED_MILLIPX: [u64; TYPES] = [6_000, 12_000, 5_000];

/// How fast each unit type moves through each terrain, percent of its base speed.
pub fn terrain_speed_pct(t: usize, terrain: Terrain) -> u64 {
    //                Inf  Arm   AT
    let row: [u64; TYPES] = match terrain {
        Terrain::Plains => [100, 100, 100],
        Terrain::Desert => [90, 90, 80],
        Terrain::Urban => [90, 70, 80],
        Terrain::Forest => [70, 50, 60],
        Terrain::Hills => [70, 60, 60],
        Terrain::Jungle => [50, 20, 40],
        Terrain::Mountains => [40, 15, 30],
    };
    row[t]
}

/// Speed of an army entering `terrain`, milli-pixels per turn: the slowest unit type present.
pub fn army_speed(troops: &Troops, terrain: Terrain, friendly: bool, friendly_pct: u64) -> u64 {
    let mut speed = u64::MAX;
    for t in 0..TYPES {
        if troops.0[t] > 0 {
            speed = speed.min(SPEED_MILLIPX[t] * terrain_speed_pct(t, terrain) / 100);
        }
    }
    if speed == u64::MAX {
        speed = SPEED_MILLIPX[0];
    }
    if friendly {
        speed = speed * friendly_pct / 100;
    }
    speed.max(1)
}

/// Time to march from `from` into its neighbour `to`, permille of a turn.
pub fn step_time(
    map: &Map,
    troops: &Troops,
    from: SubId,
    to: SubId,
    friendly: bool,
    friendly_pct: u64,
) -> u64 {
    step_time_d(
        map,
        troops,
        map.step_distance(from, to),
        to,
        friendly,
        friendly_pct,
    )
}

fn step_time_d(
    map: &Map,
    troops: &Troops,
    dist: u64,
    to: SubId,
    friendly: bool,
    friendly_pct: u64,
) -> u64 {
    let speed = army_speed(troops, map.subs[to.idx()].terrain, friendly, friendly_pct);
    (dist * 1000 / speed).max(1)
}

fn is_goal(map: &Map, s: SubId, goal: Dest) -> bool {
    match goal {
        Dest::Sub(g) => s == g,
        Dest::Region(r) => map.region_of(s) == r,
    }
}

/// Fastest route for an army from `from` to `goal`, given what it's made of.
/// Returns the route with the next step LAST, or None if unreachable.
pub fn find_path(
    map: &Map,
    snap: &Snapshot,
    a: Alliance,
    troops: &Troops,
    from: SubId,
    goal: Dest,
    friendly_pct: u64,
) -> Option<Vec<SubId>> {
    if is_goal(map, from, goal) {
        return Some(Vec::new());
    }
    let n = map.sub_count();
    let mut dist = vec![u64::MAX; n];
    let mut prev = vec![u32::MAX; n];
    let mut heap = BinaryHeap::new();
    dist[from.idx()] = 0;
    heap.push(Reverse((0u64, from.0)));
    let mut found = None;
    while let Some(Reverse((d, s))) = heap.pop() {
        let s = SubId(s);
        if d > dist[s.idx()] {
            continue;
        }
        if is_goal(map, s, goal) {
            found = Some(s);
            break;
        }
        for (nb, px) in map.neighbors_dist(s) {
            let friendly = snap.friendly(nb, a);
            // Each step into enemy ground costs at least the rest of a turn.
            let mut cost = step_time_d(map, troops, px, nb, friendly, friendly_pct);
            if !friendly {
                cost = cost.max(1000);
            }
            let nd = d + cost;
            if nd < dist[nb.idx()] {
                dist[nb.idx()] = nd;
                prev[nb.idx()] = s.0;
                heap.push(Reverse((nd, nb.0)));
            }
        }
    }
    let end = found?;
    let mut path = Vec::new();
    let mut cur = end;
    while cur != from {
        path.push(cur);
        cur = SubId(prev[cur.idx()]);
    }
    Some(path) // already reversed: next step is last
}

/// Advances an army along its path for one turn. Returns the sub-regions it
/// entered, in order. Stops after entering enemy ground.
pub fn march(
    map: &Map,
    snap: &Snapshot,
    a: Alliance,
    army: &mut Army,
    friendly_pct: u64,
) -> Vec<SubId> {
    let mut budget = 1000u64;
    let mut entered = Vec::new();
    while let Some(&next) = army.path.last() {
        let friendly = snap.friendly(next, a);
        let need = step_time(map, &army.troops, army.sub, next, friendly, friendly_pct)
            .saturating_sub(army.progress as u64);
        if budget < need {
            army.progress += budget as u32;
            break;
        }
        budget -= need;
        army.progress = 0;
        army.sub = next;
        army.path.pop();
        entered.push(next);
        if !friendly {
            break;
        }
    }
    entered
}

/// Turns until an army reaches the end of `path` (at least 1 if there's any path).
pub fn eta_turns(map: &Map, snap: &Snapshot, a: Alliance, army: &Army, friendly_pct: u64) -> u32 {
    let mut sim = army.clone();
    let mut turns = 0;
    while !sim.path.is_empty() && turns < 1000 {
        march(map, snap, a, &mut sim, friendly_pct);
        turns += 1;
    }
    turns
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slowest_unit_sets_the_pace() {
        let tanks = Troops::new(0, 1000, 0);
        let mixed = Troops::new(500, 1000, 0);
        let guns = Troops::new(0, 1000, 200);
        let p = Terrain::Plains;
        assert!(army_speed(&tanks, p, false, 100) > army_speed(&mixed, p, false, 100));
        assert!(army_speed(&mixed, p, false, 100) > army_speed(&guns, p, false, 100));
        // tanks are fast on plains but worse than infantry in mountains
        let inf = Troops::new(1000, 0, 0);
        assert!(army_speed(&tanks, p, false, 100) > army_speed(&inf, p, false, 100));
        let m = Terrain::Mountains;
        assert!(army_speed(&tanks, m, false, 100) < army_speed(&inf, m, false, 100));
        // friendly ground is faster
        assert!(army_speed(&inf, p, true, 400) > army_speed(&inf, p, false, 400));
    }
}
