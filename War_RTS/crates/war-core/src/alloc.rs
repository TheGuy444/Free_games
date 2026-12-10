//! Region orders → sub-region placements.
//!
//! When an army sent to a region arrives, it fans out over the region's
//! sub-regions following the country's standing order for that region.
//! A pure function of (snapshot, region, troops, order): the same inputs always
//! give the same placement, so the UI can preview it.

use crate::ids::{Alliance, SubId};
use crate::map::Map;
use crate::orders::{Policy, RegionOrder};
use crate::supply::Snapshot;
use crate::units::{Troops, MATCHUP, TYPES};

/// Splits `total` in proportion to `weights` (largest remainder; ties go to the
/// lower index). All-zero weights split evenly. Never gives anyone more than
/// their proportional share rounded up.
pub fn apportion(total: u32, weights: &[u64]) -> Vec<u32> {
    let n = weights.len();
    let mut out = vec![0u32; n];
    if n == 0 || total == 0 {
        return out;
    }
    let sum: u128 = weights.iter().map(|&w| w as u128).sum();
    if sum == 0 {
        let base = total / n as u32;
        let rem = (total % n as u32) as usize;
        for (i, o) in out.iter_mut().enumerate() {
            *o = base + u32::from(i < rem);
        }
        return out;
    }
    let mut given = 0u64;
    let mut rems: Vec<(u128, usize)> = Vec::with_capacity(n);
    for i in 0..n {
        let num = total as u128 * weights[i] as u128;
        out[i] = (num / sum) as u32;
        given += out[i] as u64;
        rems.push((num % sum, i));
    }
    rems.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for &(_, i) in rems.iter().take((total as u64 - given) as usize) {
        out[i] += 1;
    }
    out
}

/// Enemy strength in or next to `s`.
fn threat(map: &Map, snap: &Snapshot, a: Alliance, s: SubId) -> u64 {
    let here = snap.enemy_troops(s, a).power();
    let near: u64 = map
        .neighbors(s)
        .iter()
        .map(|&n| snap.enemy_troops(n, a).power())
        .sum();
    here * 2 + near
}

/// Per-type weights for each legal target.
fn weights(
    map: &Map,
    snap: &Snapshot,
    a: Alliance,
    legal: &[SubId],
    policy: Policy,
) -> Vec<[u64; TYPES]> {
    match policy {
        Policy::Even => vec![[1; TYPES]; legal.len()],
        Policy::Concentrate => {
            // Weakest enemy-held target, else the most threatened friendly one.
            let enemy_held = legal
                .iter()
                .enumerate()
                .filter(|(_, &s)| !snap.friendly(s, a))
                .min_by_key(|(_, &s)| (snap.enemy_troops(s, a).power(), s.0));
            let pick = match enemy_held {
                Some((i, _)) => i,
                None => legal
                    .iter()
                    .enumerate()
                    .max_by_key(|(_, &s)| (threat(map, snap, a, s), std::cmp::Reverse(s.0)))
                    .map(|(i, _)| i)
                    .unwrap_or(0),
            };
            let mut w = vec![[0; TYPES]; legal.len()];
            w[pick] = [1; TYPES];
            w
        }
        Policy::Counter => legal
            .iter()
            .map(|&s| {
                // What the enemy has here (or next door, for friendly ground).
                let mut e = snap.enemy_troops(s, a);
                if snap.friendly(s, a) {
                    for &n in map.neighbors(s) {
                        e.add(&snap.enemy_troops(n, a));
                    }
                }
                let mut w = [0u64; TYPES];
                for (t, wt) in w.iter_mut().enumerate() {
                    // How much better than even this type does against what's there.
                    let edge: u64 = (0..TYPES)
                        .map(|d| e.0[d] as u64 * MATCHUP[t][d] as u64)
                        .sum();
                    *wt = 1 + edge / 100;
                }
                w
            })
            .collect(),
        Policy::Objectives => legal
            .iter()
            .map(|&s| [1 + map.subs[s.idx()].value(); TYPES])
            .collect(),
        Policy::Hold => legal
            .iter()
            .map(|&s| [1 + threat(map, snap, a, s); TYPES])
            .collect(),
    }
}

/// Places `pool` over `legal` following `order`: pins first, then the policy.
pub fn allocate(
    map: &Map,
    snap: &Snapshot,
    a: Alliance,
    legal: &[SubId],
    mut pool: Troops,
    order: &RegionOrder,
) -> Vec<(SubId, Troops)> {
    let mut out: Vec<(SubId, Troops)> = Vec::new();
    if legal.is_empty() {
        return out;
    }
    for (s, want) in &order.pins {
        if legal.contains(s) {
            let got = pool.take(want);
            if !got.is_empty() {
                out.push((*s, got));
            }
        }
    }
    if pool.is_empty() {
        return out;
    }
    let w = weights(map, snap, a, legal, order.policy);
    let mut placed = vec![Troops::ZERO; legal.len()];
    for t in 0..TYPES {
        let wt: Vec<u64> = w.iter().map(|x| x[t]).collect();
        for (i, n) in apportion(pool.0[t], &wt).into_iter().enumerate() {
            placed[i].0[t] = n;
        }
    }
    for (i, tr) in placed.into_iter().enumerate() {
        if !tr.is_empty() {
            out.push((legal[i], tr));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apportion_sums_and_is_proportional() {
        let v = apportion(100, &[1, 1, 2]);
        assert_eq!(v, vec![25, 25, 50]);
        let v = apportion(10, &[1, 1, 1]);
        assert_eq!(v.iter().sum::<u32>(), 10);
        assert_eq!(v, vec![4, 3, 3]);
        let v = apportion(7, &[0, 0]);
        assert_eq!(v, vec![4, 3]);
        let v = apportion(5, &[0, 3]);
        assert_eq!(v, vec![0, 5]);
        let v = apportion(u32::MAX, &[u64::MAX, u64::MAX]);
        assert_eq!(v.iter().map(|&x| x as u64).sum::<u64>(), u32::MAX as u64);
    }

    #[test]
    fn apportion_never_exceeds_weight_when_total_fits() {
        // used for mobilization: recruits per arsenal must not exceed its stock
        let w = [3u64, 0, 7, 1];
        for total in 0..=11 {
            let v = apportion(total, &w);
            for i in 0..w.len() {
                assert!(v[i] as u64 <= w[i]);
            }
        }
    }
}
