//! A simple deterministic opponent. It uses the same orders a player does:
//!
//! * **Offensive (micro):** pick one enemy region worth taking, march reserves to
//!   its border, and detach attacks into it at parity.
//! * **Defense (macro):** everything else marches to the front regions, where the
//!   `Hold` region order spreads it over the sub-regions under most threat.
//! * Garrisons do the deciding; field armies already on the road are left alone.
//! * **Production:** lean toward whatever beats the enemy's army.

use std::collections::BTreeMap;

use crate::army::Arrival;
use crate::ids::{Alliance, CountryId, RegionId, SubId};
use crate::orders::{Dest, Order, OrderSet, Policy, RegionOrder};
use crate::supply::Snapshot;
use crate::turn::defense_pct;
use crate::units::{Troops, MATCHUP, TYPES};
use crate::world::World;

/// Attack in the offensive sector when power ≥ this % of the defense-adjusted enemy.
const OFFENSIVE_RATIO_PCT: u64 = 100;
/// Elsewhere, only attack with a clear edge.
const OPPORTUNITY_RATIO_PCT: u64 = 150;
/// Share of a front stack committed to an attack, permille.
const COMMIT_PERMILLE: u32 = 750;
/// Smallest detachment worth sending from the interior.
const MIN_DETACH: u64 = 5000;
/// Share of interior reserves sent to the offensive, permille.
const OFFENSIVE_SHARE_PERMILLE: u32 = 600;

pub fn plan_all(w: &World) -> Vec<OrderSet> {
    let snap = Snapshot::take(w);
    (0..w.countries.len())
        .filter(|&c| w.countries[c].alive)
        .map(|c| plan(w, &snap, CountryId(c as u16)))
        .collect()
}

fn is_front(w: &World, snap: &Snapshot, a: Alliance, s: SubId) -> bool {
    w.map.neighbors(s).iter().any(|&n| !snap.friendly(n, a))
}

/// Enemy power in `n`, scaled up by its defensive bonus.
fn defended_power(w: &World, snap: &Snapshot, a: Alliance, n: SubId) -> u64 {
    snap.enemy_troops(n, a).power() * (100 + defense_pct(w, n) as u64) / 100
}

pub fn plan(w: &World, snap: &Snapshot, c: CountryId) -> OrderSet {
    let a = w.alliance(c);
    let mut orders = vec![Order::SetProductionMix(production_mix(w, a))];

    // ---- Pick the offensive: the enemy region bordering our ground with the best value / resistance. ----
    let mut candidates: BTreeMap<RegionId, (u64, u64)> = BTreeMap::new(); // region -> (value, defended power)
    for s in 0..w.subs.len() {
        let sid = SubId(s as u32);
        if w.subs[s].controller != c || !is_front(w, snap, a, sid) {
            continue;
        }
        for &n in w.map.neighbors(sid) {
            if !snap.friendly(n, a) {
                candidates.entry(w.map.region_of(n)).or_default();
            }
        }
    }
    for (r, (value, def)) in candidates.iter_mut() {
        for &s in &w.map.regions[r.idx()].subs {
            if !snap.friendly(s, a) {
                *value += w.map.subs[s.idx()].value();
                *def += defended_power(w, snap, a, s);
            }
        }
    }
    let target = candidates
        .iter()
        .max_by_key(|(r, (v, d))| (v * 1000 / (d + 1000), std::cmp::Reverse(r.0)))
        .map(|(r, _)| *r);

    // Staging ground: our sub-region bordering the weakest enemy sub-region of the target.
    let mut staging: Option<(SubId, SubId)> = None; // (friendly staging, enemy objective)
    if let Some(tr) = target {
        let mut best: Option<(u64, SubId, SubId)> = None;
        for &e in &w.map.regions[tr.idx()].subs {
            if snap.friendly(e, a) {
                continue;
            }
            let def = defended_power(w, snap, a, e);
            for &f in w.map.neighbors(e) {
                if snap.friendly(f, a) && w.subs[f.idx()].controller == c {
                    let key = (def, f, e);
                    if best.is_none_or(|b| key < b) {
                        best = Some(key);
                    }
                }
            }
        }
        staging = best.map(|(_, f, e)| (f, e));
    }

    // ---- Front pressure per region (for defensive reinforcement). ----
    let mut fronts: Vec<(RegionId, u32, u64, u64)> = Vec::new(); // (region, comp, enemy near, own)
    {
        let mut by_region: BTreeMap<(RegionId, u32), (u64, u64)> = BTreeMap::new();
        for s in 0..w.subs.len() {
            let sid = SubId(s as u32);
            if !snap.friendly(sid, a) || !is_front(w, snap, a, sid) {
                continue;
            }
            let near: u64 = w
                .map
                .neighbors(sid)
                .iter()
                .map(|&n| snap.enemy_troops(n, a).power())
                .sum();
            let e = by_region
                .entry((w.map.region_of(sid), snap.comp[s]))
                .or_default();
            e.0 += near;
            e.1 += snap.troops[s][a.0 as usize].power();
        }
        for ((r, comp), (en, own)) in by_region {
            fronts.push((r, comp, en, own));
        }
    }
    for &(r, _, _, _) in &fronts {
        if w.map.regions[r.idx()]
            .subs
            .iter()
            .any(|&s| w.subs[s.idx()].controller == c)
            && !w.countries[c.idx()].region_orders.contains_key(&r)
        {
            orders.push(Order::SetRegionOrder {
                region: r,
                order: RegionOrder {
                    policy: Policy::Hold,
                    ..Default::default()
                },
            });
        }
    }

    let capital_region = w.map.region_of(w.countries[c.idx()].capital);
    let mut planned: BTreeMap<SubId, u64> = BTreeMap::new();

    // Only garrisons act: field armies are already on their way somewhere.
    for g in w.armies.iter().filter(|g| g.country == c && g.garrison) {
        let sid = g.sub;
        let mine = g.troops;
        if mine.is_empty() || !snap.friendly(sid, a) {
            continue;
        }
        if is_front(w, snap, a, sid) {
            // Attack a neighbour: the offensive objective at parity, anything else with a clear edge.
            let my = mine.power() * COMMIT_PERMILLE as u64 / 1000;
            let best = w
                .map
                .neighbors(sid)
                .iter()
                .copied()
                .filter(|&n| !snap.friendly(n, a))
                .filter_map(|n| {
                    let def = defended_power(w, snap, a, n);
                    let offensive = target == Some(w.map.region_of(n));
                    let ratio = if offensive {
                        OFFENSIVE_RATIO_PCT
                    } else {
                        OPPORTUNITY_RATIO_PCT
                    };
                    let have = my + planned.get(&n).copied().unwrap_or(0);
                    (have * 100 >= def * ratio).then_some((n, def, offensive))
                })
                .max_by_key(|&(n, def, off)| {
                    (
                        off,
                        w.map.subs[n.idx()].value() * 1000 / (def + 1000),
                        std::cmp::Reverse(n.0),
                    )
                });
            if let Some((n, _, _)) = best {
                let send = mine.scale_permille(COMMIT_PERMILLE);
                if send.total() >= MIN_DETACH / 3 {
                    *planned.entry(n).or_default() += send.power();
                    orders.push(Order::Detach {
                        army: g.id,
                        troops: send,
                        to: Dest::Sub(n),
                        on_arrival: Arrival::Garrison,
                    });
                }
            }
        } else {
            // Interior: keep a capital guard, send the rest forward once there's enough to matter.
            let keep = if w.map.region_of(sid) == capital_region {
                mine.scale_permille(150)
            } else {
                Troops::ZERO
            };
            let mut rest = mine;
            rest.take(&keep);
            if rest.total() < MIN_DETACH {
                continue;
            }
            let comp = snap.comp[sid.idx()];
            // Part to the offensive staging ground (micro)...
            if let Some((f, _)) = staging.filter(|(f, _)| snap.comp[f.idx()] == comp) {
                let off = rest.scale_permille(OFFENSIVE_SHARE_PERMILLE);
                if !off.is_empty() {
                    rest.take(&off);
                    orders.push(Order::Detach {
                        army: g.id,
                        troops: off,
                        to: Dest::Sub(f),
                        on_arrival: Arrival::Garrison,
                    });
                }
            }
            // ...the rest to the most pressed front region (macro, fanned out by the Hold order).
            if rest.is_empty() {
                continue;
            }
            let pick = fronts
                .iter_mut()
                .filter(|f| f.1 == comp)
                .max_by_key(|f| ((f.2 + 1) * 1000 / (f.3 + 1), std::cmp::Reverse(f.0 .0)));
            if let Some(f) = pick {
                f.3 += rest.power();
                orders.push(Order::Detach {
                    army: g.id,
                    troops: rest,
                    to: Dest::Region(f.0),
                    on_arrival: Arrival::Garrison,
                });
            }
        }
    }

    OrderSet { country: c, orders }
}

/// Production weights: the base mix tilted toward what beats the enemy's army.
fn production_mix(w: &World, a: Alliance) -> [u32; TYPES] {
    let enemy = w.alliance_troops()[a.enemy().0 as usize];
    let et = enemy.total().max(1);
    let base = [60u64, 15, 25];
    let mut mix = [0u32; TYPES];
    for t in 0..TYPES {
        let edge: u64 = (0..TYPES)
            .map(|e| enemy.0[e] as u64 * MATCHUP[t][e] as u64)
            .sum::<u64>()
            / et;
        mix[t] = (base[t] * edge / 100).max(1) as u32;
    }
    mix
}
