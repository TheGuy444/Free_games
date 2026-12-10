//! Supply connectivity and the start-of-turn snapshot.
//!
//! A sub-region feeds its country (manpower, resources, factory output) only if
//! it is connected to that country's capital through territory held by the
//! same alliance. Cut a production region off and it stops feeding the war.

use crate::ids::{Alliance, CountryId, SubId, ALLIANCES};
use crate::units::Troops;
use crate::world::World;

/// Connected component id per sub-region; neighbours join a component only if
/// held by the same alliance.
pub fn components(w: &World) -> Vec<u32> {
    let n = w.subs.len();
    let mut comp = vec![u32::MAX; n];
    let mut next = 0u32;
    let mut stack = Vec::new();
    for start in 0..n {
        if comp[start] != u32::MAX {
            continue;
        }
        let a = w.sub_alliance(SubId(start as u32));
        comp[start] = next;
        stack.push(SubId(start as u32));
        while let Some(s) = stack.pop() {
            for &nb in w.map.neighbors(s) {
                if comp[nb.idx()] == u32::MAX && w.sub_alliance(nb) == a {
                    comp[nb.idx()] = next;
                    stack.push(nb);
                }
            }
        }
        next += 1;
    }
    comp
}

/// Is sub-region `s` connected to country `c`'s capital? (Feeds the economy.)
#[inline]
pub fn connected(w: &World, comp: &[u32], c: CountryId, s: SubId) -> bool {
    let cs = &w.countries[c.idx()];
    cs.alive && comp[s.idx()] == comp[cs.capital.idx()]
}

/// Can country `c`'s troops in `s` be supplied? Yes if `s` is connected, or if
/// they're fighting inside enemy ground right next to connected territory.
pub fn in_supply(w: &World, comp: &[u32], c: CountryId, s: SubId) -> bool {
    if connected(w, comp, c, s) {
        return true;
    }
    let a = w.alliance(c);
    w.sub_alliance(s) != a && w.map.neighbors(s).iter().any(|&n| connected(w, comp, c, n))
}

/// Everyone decides from the same picture of the world: the state at the start
/// of the turn. Orders are simultaneous; nobody sees the others' moves.
pub struct Snapshot {
    pub alliance: Vec<Alliance>,
    pub comp: Vec<u32>,
    /// Troops per sub-region per alliance.
    pub troops: Vec<[Troops; ALLIANCES]>,
}

impl Snapshot {
    pub fn take(w: &World) -> Snapshot {
        let n = w.subs.len();
        let mut troops = vec![[Troops::ZERO; ALLIANCES]; n];
        for a in &w.armies {
            troops[a.sub.idx()][w.alliance(a.country).0 as usize].add(&a.troops);
        }
        Snapshot {
            alliance: (0..n).map(|s| w.sub_alliance(SubId(s as u32))).collect(),
            comp: components(w),
            troops,
        }
    }

    #[inline]
    pub fn enemy_troops(&self, s: SubId, a: Alliance) -> Troops {
        self.troops[s.idx()][a.enemy().0 as usize]
    }

    #[inline]
    pub fn friendly(&self, s: SubId, a: Alliance) -> bool {
        self.alliance[s.idx()] == a
    }
}
