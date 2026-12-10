//! The war machine. Sub-regions are what the war is fought over:
//!
//! * **Population** → manpower, only from your own (core) cities.
//! * **Resources** (steel, oil, food) → national stockpiles.
//! * **Industry** → turns steel and oil into equipment, stored in that city's arsenal.
//! * **Arsenals** + manpower → new troops, raised where the equipment is.
//! * **Food** feeds the army; run short and troops starve.
//!
//! A sub-region only feeds you if it's connected to your capital. Occupied
//! cities produce at a fraction, contested regions at a penalty, and war damage
//! cuts output further. Lose your production cities and the army stops growing.

use crate::alloc::apportion;
use crate::ids::{CountryId, RegionId, SubId};
use crate::ledger::{Cause, TurnReport};
use crate::map::{Resource, RES};
use crate::supply::{connected, in_supply};
use crate::units::{Troops, COST_FACTORY, COST_OIL, COST_STEEL, TYPES};
use crate::world::{EconReport, World};

/// Output efficiency of a sub-region for its controller, percent.
pub fn efficiency(w: &World, s: SubId, contested: bool) -> u32 {
    let st = &w.subs[s.idx()];
    let core = w.map.subs[s.idx()].core == st.controller;
    let mut eff = if core { 100 } else { w.rules.occupied_eff_pct };
    if contested {
        eff = eff * w.rules.contested_eff_pct / 100;
    }
    eff * (100 - st.damage.min(100) as u32) / 100
}

/// Runs production, mobilization and upkeep for every country.
/// Returns per-country starvation permille for the attrition step.
pub fn run(w: &mut World, comp: &[u32], report: &mut TurnReport) -> Vec<u32> {
    let nc = w.countries.len();
    let contested: Vec<bool> = (0..w.map.regions.len())
        .map(|r| w.region_contested(RegionId(r as u32)))
        .collect();
    let mut econ: Vec<EconReport> = vec![EconReport::default(); nc];
    let mut producers: Vec<Vec<(SubId, u64)>> = vec![Vec::new(); nc];

    // 1. Income from every connected sub-region.
    for s in 0..w.subs.len() {
        let sid = SubId(s as u32);
        let c = w.subs[s].controller;
        if !w.countries[c.idx()].alive {
            continue;
        }
        if !connected(w, comp, c, sid) {
            econ[c.idx()].cut_off_subs += 1;
            continue;
        }
        econ[c.idx()].connected_subs += 1;
        let sr = &w.map.subs[s];
        let eff = efficiency(w, sid, contested[sr.region.idx()]) as u64;
        let e = &mut econ[c.idx()];
        for r in 0..RES {
            e.income[r] += sr.resources[r] as u64 * eff / 100;
        }
        let f = sr.industry as u64 * eff / 100;
        if f > 0 {
            e.factory += f;
            producers[c.idx()].push((sid, f));
        }
        if sr.core == c {
            e.manpower_in +=
                sr.population_k as u64 * w.rules.manpower_per_kpop_milli as u64 * eff / 100_000;
        }
    }

    let troops = w.troops_by_country();
    let mut by_sub = w.armies_by_sub();
    let mut starve = vec![0u32; nc];

    for c in 0..nc {
        if !w.countries[c].alive {
            continue;
        }
        let cid = CountryId(c as u16);
        let e = &mut econ[c];
        let cs = &mut w.countries[c];
        for r in 0..RES {
            cs.stock[r] += e.income[r];
        }
        cs.manpower += e.manpower_in;

        // 2. Factories build equipment in the mix the country asked for.
        let mix_sum: u64 = cs.mix.iter().map(|&x| x as u64).sum::<u64>().max(1);
        let mut built = [0u64; TYPES];
        let mut fp_left = e.factory;
        let steel = Resource::Steel as usize;
        let oil = Resource::Oil as usize;
        let mut build = |t: usize, budget: u64, stock: &mut [u64; RES], fp_left: &mut u64| {
            let mut n = budget / COST_FACTORY[t];
            n = n.min(stock[steel] / COST_STEEL[t]);
            if let Some(m) = stock[oil].checked_div(COST_OIL[t]) {
                n = n.min(m);
            }
            stock[steel] -= n * COST_STEEL[t];
            stock[oil] -= n * COST_OIL[t];
            *fp_left -= n * COST_FACTORY[t];
            built[t] += n;
        };
        for t in 0..TYPES {
            let budget = e.factory * cs.mix[t] as u64 / mix_sum;
            build(t, budget.min(fp_left), &mut cs.stock, &mut fp_left);
        }
        // Spare factory time (e.g. no oil for tanks) goes to infantry kit.
        let spare = fp_left;
        build(0, spare, &mut cs.stock, &mut fp_left);
        e.built = built;

        // Equipment lands in the arsenals of the cities that built it.
        let weights: Vec<u64> = producers[c].iter().map(|&(_, f)| f).collect();
        for t in 0..TYPES {
            let share = apportion(built[t].min(u32::MAX as u64) as u32, &weights);
            for (i, &(s, _)) in producers[c].iter().enumerate() {
                w.subs[s.idx()].arsenal.0[t] += share[i];
            }
        }

        // 3. Mobilize: manpower + equipment from connected arsenals → troops at those cities.
        let cs = &w.countries[c];
        let mut depots: Vec<SubId> = Vec::new();
        let mut eq = [0u64; TYPES];
        for s in 0..w.subs.len() {
            let sid = SubId(s as u32);
            if w.subs[s].controller == cid
                && !w.subs[s].arsenal.is_empty()
                && connected(w, comp, cid, sid)
            {
                depots.push(sid);
                for (t, x) in eq.iter_mut().enumerate() {
                    *x += w.subs[s].arsenal.0[t] as u64;
                }
            }
        }
        let total_eq: u64 = eq.iter().sum();
        // Don't raise more men than the farms can feed (income + a stockpile spread over 26 turns).
        let food = Resource::Food as usize;
        let feedable =
            (econ[c].income[food] + cs.stock[food] / 26) * 1000 / w.rules.food_per_ktroops.max(1);
        let room = feedable.saturating_sub(troops[c].total());
        let recruits = cs.manpower.min(total_eq).min(room).min(u32::MAX as u64) as u32;
        if recruits > 0 {
            let per_type = apportion(recruits, &eq);
            for t in 0..TYPES {
                let stock: Vec<u64> = depots
                    .iter()
                    .map(|s| w.subs[s.idx()].arsenal.0[t] as u64)
                    .collect();
                let at = apportion(per_type[t], &stock);
                for (i, &s) in depots.iter().enumerate() {
                    if at[i] == 0 {
                        continue;
                    }
                    let mut tr = Troops::ZERO;
                    tr.0[t] = at[i];
                    w.subs[s.idx()].arsenal.0[t] -= at[i];
                    w.reinforce_garrison(&mut by_sub, cid, s, &tr);
                }
            }
            w.countries[c].manpower -= recruits as u64;
            w.ledger.recruited[c] += recruits as u64;
            report.recruited += recruits as u64;
            econ[c].recruited = recruits as u64;
        }

        // 4. Feed the army.
        let food = Resource::Food as usize;
        let need = troops[c].total() * w.rules.food_per_ktroops / 1000;
        let cs = &mut w.countries[c];
        if cs.stock[food] >= need {
            cs.stock[food] -= need;
        } else {
            let deficit = need - cs.stock[food];
            cs.stock[food] = 0;
            starve[c] = (deficit * w.rules.starvation_max_permille as u64 / need.max(1)) as u32;
            econ[c].food_short = true;
        }
    }

    for (c, e) in econ.into_iter().enumerate() {
        w.countries[c].econ = e;
    }
    starve
}

/// Attrition: armies cut off from their capital, and armies going hungry.
pub fn attrition(w: &mut World, comp: &[u32], starve: &[u32], report: &mut TurnReport) {
    for i in 0..w.armies.len() {
        let (c, s) = (w.armies[i].country, w.armies[i].sub);
        let iso = if in_supply(w, comp, c, s) {
            0
        } else {
            w.rules.isolation_permille
        };
        for (pm, cause) in [
            (iso, Cause::Isolation),
            (starve[c.idx()], Cause::Starvation),
        ] {
            if pm == 0 {
                continue;
            }
            let loss = w.armies[i].troops.scale_permille_ceil(pm);
            let got = w.armies[i].troops.take(&loss);
            w.ledger.add_dead(c, cause, &got);
            report.dead += got.total();
        }
    }
}
