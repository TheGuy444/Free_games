//! One turn of the war.
//!
//! 1. Orders (simultaneous: everyone decided from the start-of-turn snapshot)
//! 2. Movement: armies march along their routes; travel time depends on what
//!    they're made of; entering enemy ground ends the move. Armies sent to a
//!    region fan out over its sub-regions when they get there.
//! 3. Battles in every sub-region with armies of both alliances (parallel, seeded)
//! 4. Captures, retreats, encirclements, arsenal seizure, war damage
//! 5. Region ownership (only when one alliance holds every sub-region), capitals
//! 6. Economy: income, production, mobilization (into garrisons), food
//! 7. Attrition: cut-off and starving armies; tidy up armies

use std::collections::BTreeMap;
use std::time::Instant;

use crate::alloc::{allocate, apportion};
use crate::army::{find_path, march, Arrival};
use crate::battle::{resolve_all, BattleInput, BattleParams};
use crate::economy;
use crate::ids::{Alliance, CountryId, SubId, ALLIANCES};
use crate::ledger::{BattleSummary, Cause, TurnReport};
use crate::orders::{Dest, Order, OrderSet};
use crate::rng::mix_all;
use crate::supply::{components, Snapshot};
use crate::units::{Troops, TYPES};
use crate::world::{Force, World};

pub fn step(w: &mut World, orders: &[OrderSet]) -> TurnReport {
    let t0 = Instant::now();
    let mut report = TurnReport {
        turn: w.turn,
        ..Default::default()
    };
    let snap = Snapshot::take(w);
    for s in &mut w.subs {
        s.fought = false;
    }

    apply_orders(w, orders);
    move_armies(w, &snap);
    fight(w, &mut report);

    report.regions_captured = update_regions(w);
    w.ledger.regions_captured += report.regions_captured as u64;
    w.ledger.subs_captured += report.subs_captured as u64;
    update_capitals(w);

    let comp = components(w);
    let starve = economy::run(w, &comp, &mut report);
    economy::attrition(w, &comp, &starve, &mut report);
    w.tidy_armies();
    let repair = w.rules.repair_pct;
    for s in &mut w.subs {
        if !s.fought {
            s.damage = s.damage.saturating_sub(repair);
        }
    }

    w.turn += 1;
    report.turn_micros = t0.elapsed().as_micros() as u64;
    report
}

fn valid_dest(w: &World, d: Dest) -> bool {
    match d {
        Dest::Sub(s) => s.idx() < w.subs.len(),
        Dest::Region(r) => r.idx() < w.map.regions.len(),
    }
}

/// Splits `troops` off army `i` into a new field army marching to `to`.
fn detach(
    w: &mut World,
    i: usize,
    troops: &Troops,
    to: Dest,
    on_arrival: Arrival,
) -> Option<usize> {
    let got = w.armies[i].troops.take(troops);
    if got.is_empty() {
        return None;
    }
    let (c, s) = (w.armies[i].country, w.armies[i].sub);
    let j = w.new_army(c, s, got, false);
    w.armies[j].goal = Some(to);
    w.armies[j].on_arrival = on_arrival;
    Some(j)
}

fn apply_orders(w: &mut World, orders: &[OrderSet]) {
    let mut sets: Vec<&OrderSet> = orders.iter().collect();
    sets.sort_by_key(|o| o.country);
    for os in sets {
        let c = os.country;
        if c.idx() >= w.countries.len() || !w.countries[c.idx()].alive {
            continue;
        }
        for o in &os.orders {
            match o {
                Order::SetRegionOrder { region, order } => {
                    if region.idx() < w.map.regions.len() {
                        w.countries[c.idx()]
                            .region_orders
                            .insert(*region, order.clone());
                    }
                }
                Order::ClearRegionOrder { region } => {
                    w.countries[c.idx()].region_orders.remove(region);
                }
                Order::SetProductionMix(m) => {
                    if m.iter().any(|&x| x > 0) {
                        w.countries[c.idx()].mix = *m;
                    }
                }
                Order::Move {
                    army,
                    to,
                    on_arrival,
                } => {
                    let Some(i) = w.army_index(*army) else {
                        continue;
                    };
                    if w.armies[i].country != c || !valid_dest(w, *to) {
                        continue;
                    }
                    if w.armies[i].garrison {
                        let t = w.armies[i].troops;
                        detach(w, i, &t, *to, *on_arrival);
                    } else {
                        let a = &mut w.armies[i];
                        a.goal = Some(*to);
                        a.path.clear();
                        a.progress = 0;
                        a.on_arrival = *on_arrival;
                    }
                }
                Order::Detach {
                    army,
                    troops,
                    to,
                    on_arrival,
                } => {
                    let Some(i) = w.army_index(*army) else {
                        continue;
                    };
                    if w.armies[i].country == c && valid_dest(w, *to) {
                        detach(w, i, troops, *to, *on_arrival);
                    }
                }
                Order::Halt { army } => {
                    let Some(i) = w.army_index(*army) else {
                        continue;
                    };
                    if w.armies[i].country == c {
                        let a = &mut w.armies[i];
                        a.goal = None;
                        a.path.clear();
                        a.progress = 0;
                    }
                }
            }
        }
    }
}

/// Every army with a goal marches. Routes are planned against the snapshot.
fn move_armies(w: &mut World, snap: &Snapshot) {
    let fp = w.rules.friendly_move_pct;
    let n = w.armies.len();
    for i in 0..n {
        let Some(goal) = w.armies[i].goal else {
            continue;
        };
        let a = w.alliance(w.armies[i].country);
        if w.armies[i].path.is_empty() {
            let (t, from) = (w.armies[i].troops, w.armies[i].sub);
            match find_path(&w.map, snap, a, &t, from, goal, fp) {
                Some(p) => {
                    w.armies[i].path = p;
                    w.armies[i].progress = 0;
                }
                None => {
                    w.armies[i].goal = None;
                    continue;
                }
            }
        }
        march(&w.map, snap, a, &mut w.armies[i], fp);
        if w.armies[i].path.is_empty() {
            arrive(w, snap, i, goal);
        }
    }
}

/// An army reached its goal. Sent to a region: fan out over its sub-regions
/// following the country's standing order for that region.
fn arrive(w: &mut World, snap: &Snapshot, i: usize, goal: Dest) {
    w.armies[i].goal = None;
    w.armies[i].progress = 0;
    let Dest::Region(r) = goal else { return };
    let c = w.armies[i].country;
    let a = w.alliance(c);
    let order = w.countries[c.idx()]
        .region_orders
        .get(&r)
        .cloned()
        .unwrap_or_default();
    let legal = w.map.regions[r.idx()].subs.clone();
    let pool = w.armies[i].troops;
    let placed = allocate(&w.map, snap, a, &legal, pool, &order);
    if placed.is_empty() {
        return;
    }
    let here = w.armies[i].sub;
    let on_arrival = w.armies[i].on_arrival;
    w.armies[i].troops = Troops::ZERO;
    let mut left = pool;
    for (s, t) in placed {
        left.take(&t);
        if s == here {
            w.armies[i].troops.add(&t);
        } else {
            let j = w.new_army(c, here, t, false);
            w.armies[j].goal = Some(Dest::Sub(s));
            w.armies[j].on_arrival = on_arrival;
        }
    }
    w.armies[i].troops.add(&left);
}

/// Battles in every sub-region where both alliances have armies.
fn fight(w: &mut World, report: &mut TurnReport) {
    let by_sub = w.armies_by_sub();
    let mut inputs: Vec<BattleInput> = Vec::new();
    let mut holders: Vec<[Vec<usize>; ALLIANCES]> = Vec::new();
    let mut reserves: Vec<[Vec<Troops>; ALLIANCES]> = Vec::new();
    let mut walkovers: Vec<SubId> = Vec::new();
    for (s, ids) in by_sub.iter().enumerate() {
        if ids.is_empty() {
            continue;
        }
        let sid = SubId(s as u32);
        let mut present = [false; ALLIANCES];
        for &i in ids {
            present[w.alliance(w.armies[i].country).0 as usize] = true;
        }
        let def = w.sub_alliance(sid).0 as usize;
        if present[0] && present[1] {
            let mut idx: [Vec<usize>; ALLIANCES] = [Vec::new(), Vec::new()];
            let mut all: [Vec<Force>; ALLIANCES] = [Vec::new(), Vec::new()];
            for &i in ids {
                let al = w.alliance(w.armies[i].country).0 as usize;
                idx[al].push(i);
                all[al].push(Force {
                    country: w.armies[i].country,
                    troops: w.armies[i].troops,
                });
            }
            let front = w.frontage(sid);
            let (e0, r0) = split_frontage(&all[0], front);
            let (e1, r1) = split_frontage(&all[1], front);
            inputs.push(BattleInput {
                sub: sid,
                seed: mix_all(&[w.seed, w.turn as u64, s as u64, 0xBA77]),
                defender: def,
                terrain: w.map.subs[s].terrain,
                defense_pct: defense_pct(w, sid),
                sides: [e0, e1],
            });
            holders.push(idx);
            reserves.push([r0, r1]);
        } else if present[1 - def] {
            walkovers.push(sid);
        }
    }

    let tb = Instant::now();
    let params = BattleParams {
        max_rounds: w.rules.max_rounds,
        break_pct: w.rules.break_pct,
        lethality_pct: w.rules.lethality_pct,
    };
    let outcomes = resolve_all(&inputs, params, w.rules.threads);
    report.battle_micros = tb.elapsed().as_micros() as u64;

    let mut retreats: Vec<(SubId, Alliance, Vec<usize>)> = Vec::new();
    let mut summaries: Vec<BattleSummary> = Vec::with_capacity(outcomes.len());
    for k in 0..outcomes.len() {
        let (inp, out) = (&inputs[k], &outcomes[k]);
        let s = out.sub;
        w.subs[s.idx()].fought = true;
        for side in 0..ALLIANCES {
            for (j, &i) in holders[k][side].iter().enumerate() {
                let mut t = out.survivors[side][j];
                t.add(&reserves[k][side][j]);
                w.armies[i].troops = t;
                let c = w.armies[i].country;
                w.ledger.add_dead(c, Cause::Battle, &out.losses[side][j]);
            }
        }
        let dead = out.dead();
        report.dead += dead;
        report.battles += 1;
        report.participants += out.participants();
        w.ledger.battles += 1;
        w.ledger.battle_participants += out.participants();
        w.ledger.largest_battle = w.ledger.largest_battle.max(out.participants());
        let dmg = (dead / w.rules.casualties_per_damage_pct.max(1))
            .min(w.rules.max_battle_damage_pct as u64) as u8;
        let st = &mut w.subs[s.idx()];
        st.damage = st.damage.saturating_add(dmg).min(100);

        // A broken front line with enough reserves behind it holds: the fight goes on next turn.
        let hold = w.frontage(s) as u64 * w.rules.hold_reserve_pct as u64 / 100;
        let reserve_total = |side: usize| reserves[k][side].iter().map(|t| t.total()).sum::<u64>();
        let winner = out.winner.filter(|&win| reserve_total(1 - win) < hold);
        let mut captured = false;
        if let Some(win) = winner {
            let lose = 1 - win;
            if win != inp.defender {
                let victors: Vec<Force> = holders[k][win]
                    .iter()
                    .map(|&i| Force {
                        country: w.armies[i].country,
                        troops: w.armies[i].troops,
                    })
                    .collect();
                capture(w, s, &victors);
                captured = true;
                report.subs_captured += 1;
            }
            retreats.push((s, Alliance(lose as u8), holders[k][lose].clone()));
        }
        summaries.push(BattleSummary {
            sub: s,
            participants: out.participants(),
            dead,
            rounds: out.rounds,
            winner: winner.map(|x| x as u8),
            captured,
        });
    }
    for s in walkovers {
        let victors: Vec<Force> = by_sub[s.idx()]
            .iter()
            .map(|&i| Force {
                country: w.armies[i].country,
                troops: w.armies[i].troops,
            })
            .collect();
        capture(w, s, &victors);
        report.subs_captured += 1;
    }
    // Retreat after all captures so armies only fall back into ground still held.
    for (s, a, idxs) in retreats {
        for i in idxs {
            if w.armies[i].troops.is_empty() {
                continue;
            }
            let c = w.armies[i].country;
            let dest = w
                .map
                .neighbors(s)
                .iter()
                .copied()
                .filter(|&n| w.sub_alliance(n) == a)
                .max_by_key(|&n| {
                    let own: u64 = by_sub[n.idx()]
                        .iter()
                        .filter(|&&j| w.armies[j].country == c)
                        .map(|&j| w.armies[j].troops.total())
                        .sum();
                    (own, std::cmp::Reverse(n.0))
                });
            let army = &mut w.armies[i];
            army.goal = None;
            army.path.clear();
            army.progress = 0;
            match dest {
                Some(d) => army.sub = d,
                None => {
                    let t = std::mem::take(&mut army.troops);
                    w.ledger.add_dead(c, Cause::Encircled, &t);
                    report.dead += t.total();
                }
            }
        }
    }
    summaries.sort_by_key(|b| std::cmp::Reverse((b.participants, std::cmp::Reverse(b.sub.0))));
    summaries.truncate(5);
    report.biggest = summaries;
}

/// Splits one side's forces into (engaged, reserve), aligned with `forces`:
/// at most `frontage` units fight, taken proportionally from every army and unit type.
fn split_frontage(forces: &[Force], frontage: u32) -> (Vec<Force>, Vec<Troops>) {
    let total: u64 = forces.iter().map(|f| f.troops.total()).sum();
    if total <= frontage as u64 {
        return (forces.to_vec(), vec![Troops::ZERO; forces.len()]);
    }
    let mut type_tot = [0u64; TYPES];
    for f in forces {
        for (t, x) in type_tot.iter_mut().enumerate() {
            *x += f.troops.0[t] as u64;
        }
    }
    let per_type = apportion(frontage, &type_tot);
    let mut engaged: Vec<Force> = forces
        .iter()
        .map(|f| Force {
            country: f.country,
            troops: Troops::ZERO,
        })
        .collect();
    for t in 0..TYPES {
        let w: Vec<u64> = forces.iter().map(|f| f.troops.0[t] as u64).collect();
        for (i, n) in apportion(per_type[t], &w).into_iter().enumerate() {
            engaged[i].troops.0[t] = n;
        }
    }
    let reserve = forces
        .iter()
        .zip(&engaged)
        .map(|(f, e)| {
            let mut r = f.troops;
            r.take(&e.troops);
            r
        })
        .collect();
    (engaged, reserve)
}

/// Defender damage reduction in `s`: terrain + forts + a held regional fortress.
pub fn defense_pct(w: &World, s: SubId) -> u32 {
    let sr = &w.map.subs[s.idx()];
    let a = w.sub_alliance(s);
    let mut d = sr.terrain.defense_pct() + sr.fort as u32 * w.rules.fort_pct_per_level;
    let fortress_held = w.map.regions[sr.region.idx()]
        .subs
        .iter()
        .any(|&o| o != s && w.map.subs[o.idx()].fortress && w.sub_alliance(o) == a);
    if fortress_held {
        d += w.rules.fortress_region_pct;
    }
    d.min(w.rules.max_defense_pct)
}

/// Hands `s` to the strongest country among `winners`; most of the arsenal is lost.
fn capture(w: &mut World, s: SubId, winners: &[Force]) {
    let mut by_country: BTreeMap<CountryId, u64> = BTreeMap::new();
    for f in winners {
        *by_country.entry(f.country).or_default() += f.troops.total();
    }
    let Some((&best, _)) = by_country
        .iter()
        .filter(|(_, &n)| n > 0)
        .max_by_key(|(c, &n)| (n, std::cmp::Reverse(c.0)))
    else {
        return;
    };
    let keep = w.rules.capture_arsenal_pct;
    let st = &mut w.subs[s.idx()];
    st.controller = best;
    for t in 0..TYPES {
        st.arsenal.0[t] = (st.arsenal.0[t] as u64 * keep as u64 / 100) as u32;
    }
}

/// A region changes hands only when one alliance holds every one of its sub-regions.
/// Returns how many regions changed hands.
fn update_regions(w: &mut World) -> u32 {
    let mut changed = 0;
    for r in 0..w.map.regions.len() {
        let subs = &w.map.regions[r].subs;
        let a = w.sub_alliance(subs[0]);
        if subs.iter().any(|&s| w.sub_alliance(s) != a) {
            continue; // contested
        }
        let owner = w.region_owner[r];
        if w.alliance(owner) == a {
            continue;
        }
        // New owner: the country holding the most of it.
        let mut counts: BTreeMap<CountryId, u32> = BTreeMap::new();
        for &s in subs {
            *counts.entry(w.subs[s.idx()].controller).or_default() += 1;
        }
        let best = counts
            .iter()
            .max_by_key(|(c, n)| (**n, std::cmp::Reverse(c.0)))
            .map(|(c, _)| *c)
            .unwrap();
        w.region_owner[r] = best;
        changed += 1;
    }
    changed
}

/// A country that loses its capital moves it to its largest remaining city.
/// A country with no cities left is out of the war.
fn update_capitals(w: &mut World) {
    for c in 0..w.countries.len() {
        let cid = CountryId(c as u16);
        if !w.countries[c].alive || w.subs[w.countries[c].capital.idx()].controller == cid {
            continue;
        }
        let best = (0..w.subs.len())
            .filter(|&s| w.subs[s].controller == cid)
            .max_by_key(|&s| {
                (
                    w.map.subs[s].core == cid,
                    w.map.subs[s].population_k,
                    std::cmp::Reverse(s),
                )
            });
        match best {
            Some(s) => w.countries[c].capital = SubId(s as u32),
            None => w.countries[c].alive = false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::army::ArmyId;
    use crate::ids::RegionId;
    use crate::world::Rules;
    use crate::worldgen::{generate, GenParams};

    fn small() -> GenParams {
        GenParams {
            width: 640,
            height: 320,
            countries: 6,
            min_landmass_px: 1200,
            ..Default::default()
        }
    }

    fn run(seed: u64, turns: u32, threads: usize) -> Vec<u64> {
        let rules = Rules {
            threads,
            ..Rules::default()
        };
        let mut w = generate(seed, &small(), rules);
        let mut sums = Vec::new();
        for _ in 0..turns {
            let orders = crate::ai::plan_all(&w);
            step(&mut w, &orders);
            sums.push(w.checksum());
        }
        sums
    }

    #[test]
    fn same_war_on_any_thread_count() {
        assert_eq!(run(21, 15, 1), run(21, 15, 4));
    }

    #[test]
    fn troops_are_conserved() {
        let mut w = generate(4, &small(), Rules::default());
        for _ in 0..12 {
            let before = w.alliance_troops().iter().map(|t| t.total()).sum::<u64>();
            let orders = crate::ai::plan_all(&w);
            let r = step(&mut w, &orders);
            let after = w.alliance_troops().iter().map(|t| t.total()).sum::<u64>();
            assert_eq!(before + r.recruited, after + r.dead, "turn {}", r.turn);
        }
    }

    #[test]
    fn region_changes_hands_only_when_fully_taken() {
        let mut w = generate(8, &small(), Rules::default());
        let r = (0..w.map.regions.len())
            .find(|&r| w.map.regions[r].subs.len() >= 3)
            .unwrap();
        let owner = w.region_owner[r];
        let enemy = (0..w.countries.len())
            .map(|c| CountryId(c as u16))
            .find(|&c| w.alliance(c) != w.alliance(owner))
            .unwrap();
        let subs = w.map.regions[r].subs.clone();
        for &s in &subs[1..] {
            w.subs[s.idx()].controller = enemy;
        }
        assert_eq!(update_regions(&mut w), 0);
        assert_eq!(w.region_owner[r], owner);
        assert!(w.region_contested(RegionId(r as u32)));
        w.subs[subs[0].idx()].controller = enemy;
        assert_eq!(update_regions(&mut w), 1);
        assert_eq!(w.region_owner[r], enemy);
    }

    /// A friendly region well behind the lines, with at least 3 sub-regions.
    fn interior_region(w: &World, c: CountryId) -> RegionId {
        let a = w.alliance(c);
        w.map.countries[c.idx()]
            .regions
            .iter()
            .copied()
            .find(|r| {
                let subs = &w.map.regions[r.idx()].subs;
                subs.len() >= 3
                    && subs.iter().all(|&s| {
                        w.map.neighbors(s).iter().all(|&n| {
                            w.sub_alliance(n) == a
                                && w.map.neighbors(n).iter().all(|&m| w.sub_alliance(m) == a)
                        })
                    })
            })
            .expect("an interior region")
    }

    fn quiet(w: &mut World) {
        // No AI, no armies but the ones a test adds.
        w.armies.clear();
    }

    #[test]
    fn region_order_fans_out_over_subregions() {
        use crate::orders::{Policy, RegionOrder};
        let mut w = generate(12, &small(), Rules::default());
        quiet(&mut w);
        let c = CountryId(0);
        let r = interior_region(&w, c);
        let start = w.map.regions[r.idx()].capital;
        let i = w.new_army(c, start, Troops::new(9000, 0, 0), false);
        let id = w.armies[i].id;
        let orders = vec![OrderSet {
            country: c,
            orders: vec![
                Order::SetRegionOrder {
                    region: r,
                    order: RegionOrder {
                        policy: Policy::Even,
                        ..Default::default()
                    },
                },
                Order::Move {
                    army: id,
                    to: Dest::Region(r),
                    on_arrival: Arrival::Hold,
                },
            ],
        }];
        step(&mut w, &orders);
        for _ in 0..6 {
            step(&mut w, &[]);
        }
        let subs = w.map.regions[r.idx()].subs.clone();
        let occupied = subs
            .iter()
            .filter(|&&s| w.troops_at(c, s).total() > 0)
            .count();
        assert_eq!(
            occupied,
            subs.len(),
            "an army in every sub-region of the region"
        );
    }

    #[test]
    fn tanks_outrun_infantry_and_guns() {
        let mut w = generate(12, &small(), Rules::default());
        quiet(&mut w);
        let c = CountryId(0);
        let from = w.countries[0].capital;
        // A friendly target a good way off.
        let snap = Snapshot::take(&w);
        let a = w.alliance(c);
        let target = (0..w.subs.len() as u32)
            .map(SubId)
            .filter(|&s| snap.friendly(s, a) && snap.comp[s.idx()] == snap.comp[from.idx()])
            .max_by_key(|&s| {
                (
                    w.map.distance_milli(from, s).min(60_000),
                    std::cmp::Reverse(s.0),
                )
            })
            .unwrap();
        let mk = |w: &mut World, t: Troops| {
            let i = w.new_army(c, from, t, false);
            w.armies[i].id
        };
        let tanks = mk(&mut w, Troops::new(0, 1000, 0));
        let inf = mk(&mut w, Troops::new(1000, 0, 0));
        let mixed = mk(&mut w, Troops::new(1000, 1000, 1000));
        let ids = [tanks, inf, mixed];
        let orders = vec![OrderSet {
            country: c,
            orders: ids
                .iter()
                .map(|&army| Order::Move {
                    army,
                    to: Dest::Sub(target),
                    on_arrival: Arrival::Hold,
                })
                .collect(),
        }];
        let mut arrived: [Option<u32>; 3] = [None; 3];
        for turn in 0..60u32 {
            step(&mut w, if turn == 0 { &orders } else { &[] });
            for k in 0..3 {
                if arrived[k].is_none() && w.army(ids[k]).is_some_and(|a| a.sub == target) {
                    arrived[k] = Some(turn + 1);
                }
            }
        }
        let [t, i, m] = arrived.map(|x| x.expect("arrived"));
        assert!(t < i, "tanks {t} vs infantry {i}");
        assert!(i <= m, "infantry {i} vs mixed with guns {m}");
        assert!(t < m, "tanks {t} vs mixed {m}");
    }

    #[test]
    fn entering_enemy_ground_ends_the_move() {
        let mut w = generate(2, &small(), Rules::default());
        quiet(&mut w);
        // A friendly sub-region on the border, and an enemy goal two steps deep.
        let (from, first, deep) = (0..w.subs.len() as u32)
            .map(SubId)
            .find_map(|s| {
                let a = w.sub_alliance(s);
                w.map
                    .neighbors(s)
                    .iter()
                    .copied()
                    .find(|&n| w.sub_alliance(n) != a)
                    .and_then(|n| {
                        w.map
                            .neighbors(n)
                            .iter()
                            .copied()
                            .find(|&m| {
                                w.sub_alliance(m) != a && !w.map.neighbors(m).contains(&s) && m != s
                            })
                            .map(|m| (s, n, m))
                    })
            })
            .unwrap();
        let c = w.subs[from.idx()].controller;
        let i = w.new_army(c, from, Troops::new(0, 5000, 0), false);
        let id = w.armies[i].id;
        let orders = vec![OrderSet {
            country: c,
            orders: vec![Order::Move {
                army: id,
                to: Dest::Sub(deep),
                on_arrival: Arrival::Hold,
            }],
        }];
        let mut positions = Vec::new();
        for turn in 0..6 {
            step(&mut w, if turn == 0 { &orders } else { &[] });
            match w.army(id) {
                Some(a) => positions.push(a.sub),
                None => break,
            }
        }
        // Never two enemy sub-regions in one turn: it must stop somewhere short of `deep` first.
        assert!(positions.iter().any(|&p| p != deep), "{positions:?}");
        let _ = first;
    }

    #[test]
    fn frontage_caps_battle_size() {
        let mut w = generate(2, &small(), Rules::default());
        quiet(&mut w);
        let s = (0..w.subs.len())
            .map(|s| SubId(s as u32))
            .find(|&s| {
                w.map
                    .neighbors(s)
                    .iter()
                    .any(|&n| w.sub_alliance(n) != w.sub_alliance(s))
            })
            .unwrap();
        let def = w.subs[s.idx()].controller;
        let att = (0..w.countries.len())
            .map(|c| CountryId(c as u16))
            .find(|&c| w.alliance(c) != w.alliance(def))
            .unwrap();
        w.new_army(def, s, Troops::new(40_000, 5_000, 5_000), true);
        w.new_army(att, s, Troops::new(40_000, 5_000, 5_000), false);
        let r = step(&mut w, &[]);
        let f = w.frontage(s) as u64;
        let b = r
            .biggest
            .iter()
            .find(|b| b.sub == s)
            .expect("battle happened");
        assert!(b.participants <= 2 * f, "{} > 2 x {}", b.participants, f);
        assert_eq!(w.subs[s.idx()].controller, def, "reserves hold the line");
    }

    #[test]
    fn losing_a_factory_city_hurts_production() {
        let base = generate(6, &small(), Rules::default());
        let c = CountryId(0);
        let a = base.alliance(c);
        let enemy = (0..base.countries.len())
            .map(|x| CountryId(x as u16))
            .find(|&x| base.alliance(x) != a)
            .unwrap();
        let s = (0..base.subs.len())
            .map(|s| SubId(s as u32))
            .filter(|&s| base.subs[s.idx()].controller == c && s != base.countries[0].capital)
            .max_by_key(|&s| base.map.subs[s.idx()].industry)
            .unwrap();
        assert!(base.map.subs[s.idx()].industry > 0);
        let mut w1 = base.clone();
        step(&mut w1, &[]);
        let mut w2 = base.clone();
        w2.armies.retain(|x| x.sub != s);
        w2.subs[s.idx()].controller = enemy;
        step(&mut w2, &[]);
        assert!(w2.countries[0].econ.factory < w1.countries[0].econ.factory);
    }

    #[test]
    fn wars_end() {
        for seed in [1u64, 2, 3] {
            let mut w = generate(seed, &small(), Rules::default());
            let mut over = false;
            for _ in 0..600 {
                let orders = crate::ai::plan_all(&w);
                step(&mut w, &orders);
                if w.winner().is_some() {
                    over = true;
                    break;
                }
            }
            assert!(over, "seed {seed}: war still going after 600 turns");
        }
    }

    #[test]
    fn halt_stops_an_army() {
        let mut w = generate(12, &small(), Rules::default());
        quiet(&mut w);
        let c = CountryId(0);
        let from = w.countries[0].capital;
        let far = *w.map.countries[0]
            .regions
            .iter()
            .map(|r| &w.map.regions[r.idx()].capital)
            .next_back()
            .unwrap();
        let i = w.new_army(c, from, Troops::new(1000, 0, 0), false);
        let id: ArmyId = w.armies[i].id;
        step(
            &mut w,
            &[OrderSet {
                country: c,
                orders: vec![Order::Move {
                    army: id,
                    to: Dest::Sub(far),
                    on_arrival: Arrival::Hold,
                }],
            }],
        );
        step(
            &mut w,
            &[OrderSet {
                country: c,
                orders: vec![Order::Halt { army: id }],
            }],
        );
        let at = w.army(id).unwrap().sub;
        step(&mut w, &[]);
        assert_eq!(w.army(id).unwrap().sub, at);
        assert!(w.army(id).unwrap().goal.is_none());
    }
}
