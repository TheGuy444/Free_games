//! The living world: who controls what, troops, arsenals, damage, stockpiles.

use std::collections::BTreeMap;

use crate::army::{Army, ArmyId, Arrival};
use crate::ids::{Alliance, CountryId, RegionId, SubId, ALLIANCES};
use crate::ledger::Ledger;
use crate::map::{Map, RES};
use crate::orders::RegionOrder;
use crate::units::{Troops, TYPES};

/// Tunables. All integer: percent (`_pct`) or per-thousand (`_permille`).
#[derive(Clone, Debug)]
pub struct Rules {
    /// Battle: rounds fought per turn in one sub-region before it carries over.
    pub max_rounds: u16,
    /// Battle: a side breaks when it falls below this % of its starting strength.
    pub break_pct: u32,
    /// Battle: damage multiplier, percent. The main casualty-rate knob.
    pub lethality_pct: u32,
    /// Battle: frontage multiplier, percent of `Terrain::frontage()`.
    pub frontage_pct: u32,
    /// Battle: a broken side still holds the sub-region if its reserves are at
    /// least this % of frontage — the battle continues next turn.
    pub hold_reserve_pct: u32,
    /// An alliance surrenders when it holds less than this % of the
    /// sub-regions it held at the start of the war.
    pub capitulation_pct: u32,
    /// War exhaustion: dead, as permille of the alliance's pre-war population,
    /// at which it gives up even without losing ground. Ground lost counts
    /// toward the same limit (see `World::war_pressure`).
    pub exhaustion_permille: u32,
    /// Battle: cap on defender damage reduction.
    pub max_defense_pct: u32,
    /// Defense bonus per fort level.
    pub fort_pct_per_level: u32,
    /// Defense bonus to a region's sub-regions while its fortress is held.
    pub fortress_region_pct: u32,

    /// Output of a captured (non-core) sub-region, percent.
    pub occupied_eff_pct: u32,
    /// Output multiplier for every sub-region of a region split between alliances.
    pub contested_eff_pct: u32,
    /// Manpower per 1000 population per turn, in thousandths.
    pub manpower_per_kpop_milli: u32,
    /// Food eaten per 1000 troops per turn.
    pub food_per_ktroops: u64,
    /// Max troop loss per turn from starvation, permille.
    pub starvation_max_permille: u32,
    /// Troop loss per turn when cut off from the capital, permille.
    pub isolation_permille: u32,
    /// Share of a sub-region's arsenal the captor gets, percent. The rest is destroyed.
    pub capture_arsenal_pct: u32,
    /// Battle casualties per 1% of damage to the sub-region.
    pub casualties_per_damage_pct: u64,
    /// Max damage added by one battle, percent points.
    pub max_battle_damage_pct: u32,
    /// Damage repaired per quiet turn, percent points.
    pub repair_pct: u8,

    /// Starting troops per 1000 population, in thousandths.
    pub initial_troops_per_kpop_milli: u32,
    /// Marching speed inside your alliance's territory (roads, rail), percent.
    pub friendly_move_pct: u64,
    /// Worker threads for battle resolution (0 = all cores). Never changes results.
    pub threads: usize,
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            max_rounds: 20,
            break_pct: 55,
            lethality_pct: 150,
            frontage_pct: 100,
            hold_reserve_pct: 25,
            capitulation_pct: 15,
            exhaustion_permille: 15,
            max_defense_pct: 75,
            fort_pct_per_level: 6,
            fortress_region_pct: 10,
            occupied_eff_pct: 35,
            contested_eff_pct: 75,
            manpower_per_kpop_milli: 150,
            food_per_ktroops: 8,
            starvation_max_permille: 40,
            isolation_permille: 30,
            capture_arsenal_pct: 40,
            casualties_per_damage_pct: 400,
            max_battle_damage_pct: 25,
            repair_pct: 2,
            initial_troops_per_kpop_milli: 13_000,
            friendly_move_pct: 400,
            threads: 0,
        }
    }
}

/// One holder's troops in a battle or a list (country + counts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Force {
    pub country: CountryId,
    pub troops: Troops,
}

/// Live state of a sub-region. (Troops are in `World::armies`.)
#[derive(Clone, Debug, Default)]
pub struct SubState {
    pub controller: CountryId,
    /// War damage 0..=100. Cuts all output by that percent; repairs when quiet.
    pub damage: u8,
    /// Equipment stored here, ready to arm recruits. Partly captured with the city.
    pub arsenal: Troops,
    /// A battle happened here this turn.
    pub fought: bool,
}

/// Per-turn economy numbers for one country (for UI and reports).
#[derive(Clone, Debug, Default)]
pub struct EconReport {
    pub income: [u64; RES],
    pub factory: u64,
    pub manpower_in: u64,
    pub built: [u64; TYPES],
    pub recruited: u64,
    pub food_short: bool,
    pub connected_subs: u32,
    pub cut_off_subs: u32,
}

#[derive(Clone, Debug, Default)]
pub struct CountryState {
    /// Current capital. Moves to the largest remaining city if lost.
    pub capital: SubId,
    pub alive: bool,
    pub manpower: u64,
    pub stock: [u64; RES],
    /// Production weights per unit type.
    pub mix: [u32; TYPES],
    pub region_orders: BTreeMap<RegionId, RegionOrder>,
    pub econ: EconReport,
}

#[derive(Clone, Debug)]
pub struct World {
    pub seed: u64,
    pub turn: u32,
    pub rules: Rules,
    pub map: Map,
    pub subs: Vec<SubState>,
    pub countries: Vec<CountryState>,
    /// Current owner of each region. Changes only when one alliance holds every sub-region.
    pub region_owner: Vec<CountryId>,
    /// Every army, sorted by id.
    pub armies: Vec<Army>,
    pub next_army: u32,
    /// Sub-regions each alliance held when the war began (for capitulation).
    pub start_subs: [u32; ALLIANCES],
    pub ledger: Ledger,
}

impl World {
    #[inline]
    pub fn alliance(&self, c: CountryId) -> Alliance {
        self.map.countries[c.idx()].alliance
    }

    /// Alliance controlling a sub-region.
    #[inline]
    pub fn sub_alliance(&self, s: SubId) -> Alliance {
        self.alliance(self.subs[s.idx()].controller)
    }

    pub fn country_troops(&self, c: CountryId) -> Troops {
        let mut t = Troops::ZERO;
        for a in self.armies.iter().filter(|a| a.country == c) {
            t.add(&a.troops);
        }
        t
    }

    /// Troops of every country, indexed by country.
    pub fn troops_by_country(&self) -> Vec<Troops> {
        let mut v = vec![Troops::ZERO; self.countries.len()];
        for a in &self.armies {
            v[a.country.idx()].add(&a.troops);
        }
        v
    }

    pub fn alliance_troops(&self) -> [Troops; ALLIANCES] {
        let mut out = [Troops::ZERO; ALLIANCES];
        for a in &self.armies {
            out[self.alliance(a.country).0 as usize].add(&a.troops);
        }
        out
    }

    /// Indices into `armies` of the armies standing in each sub-region (ascending id).
    pub fn armies_by_sub(&self) -> Vec<Vec<usize>> {
        let mut v = vec![Vec::new(); self.subs.len()];
        for (i, a) in self.armies.iter().enumerate() {
            v[a.sub.idx()].push(i);
        }
        v
    }

    /// Country `c`'s troops in sub-region `s` (all its armies there).
    pub fn troops_at(&self, c: CountryId, s: SubId) -> Troops {
        let mut t = Troops::ZERO;
        for a in self.armies.iter().filter(|a| a.sub == s && a.country == c) {
            t.add(&a.troops);
        }
        t
    }

    pub fn army(&self, id: ArmyId) -> Option<&Army> {
        self.armies
            .binary_search_by_key(&id, |a| a.id)
            .ok()
            .map(|i| &self.armies[i])
    }

    pub fn army_index(&self, id: ArmyId) -> Option<usize> {
        self.armies.binary_search_by_key(&id, |a| a.id).ok()
    }

    /// Creates an army (ids only grow, so `armies` stays sorted). Returns its index.
    pub fn new_army(
        &mut self,
        country: CountryId,
        sub: SubId,
        troops: Troops,
        garrison: bool,
    ) -> usize {
        let id = ArmyId(self.next_army);
        self.next_army += 1;
        self.armies.push(Army {
            id,
            country,
            sub,
            troops,
            garrison,
            goal: None,
            path: Vec::new(),
            progress: 0,
            on_arrival: Arrival::Hold,
        });
        self.armies.len() - 1
    }

    /// Adds troops to country `c`'s garrison in `s`, creating it if needed.
    /// `by_sub` is kept up to date.
    pub fn reinforce_garrison(
        &mut self,
        by_sub: &mut [Vec<usize>],
        c: CountryId,
        s: SubId,
        t: &Troops,
    ) {
        if t.is_empty() {
            return;
        }
        if let Some(&i) = by_sub[s.idx()]
            .iter()
            .find(|&&i| self.armies[i].country == c && self.armies[i].garrison)
        {
            self.armies[i].troops.add(t);
            return;
        }
        let i = self.new_army(c, s, *t, true);
        by_sub[s.idx()].push(i);
    }

    /// End-of-turn housekeeping: drop empty armies; field armies that reached
    /// their goal with `Arrival::Garrison` join the garrison; one garrison per
    /// country per sub-region; garrisons only stand on their own alliance's ground.
    pub fn tidy_armies(&mut self) {
        // Arrived field armies become garrison material.
        for i in 0..self.armies.len() {
            let a = &self.armies[i];
            if !a.garrison
                && a.goal.is_none()
                && a.on_arrival == Arrival::Garrison
                && self.sub_alliance(a.sub) == self.alliance(a.country)
            {
                self.armies[i].garrison = true;
            }
        }
        // A garrison on ground its alliance no longer holds is just an army.
        for i in 0..self.armies.len() {
            let a = &self.armies[i];
            if a.garrison && self.sub_alliance(a.sub) != self.alliance(a.country) {
                self.armies[i].garrison = false;
            }
        }
        // Merge garrisons of the same country in the same place into the oldest.
        let mut first: std::collections::BTreeMap<(SubId, CountryId), usize> = BTreeMap::new();
        for i in 0..self.armies.len() {
            let a = &self.armies[i];
            if !a.garrison || a.troops.is_empty() {
                continue;
            }
            match first.get(&(a.sub, a.country)) {
                Some(&j) => {
                    let t = self.armies[i].troops;
                    self.armies[j].troops.add(&t);
                    self.armies[i].troops = Troops::ZERO;
                }
                None => {
                    first.insert((a.sub, a.country), i);
                }
            }
        }
        // Field armies of one country in one place, heading to the same goal, march together.
        let mut column: BTreeMap<(SubId, CountryId, u8, u32, bool), usize> = BTreeMap::new();
        for i in 0..self.armies.len() {
            let a = &self.armies[i];
            let Some(goal) = a.goal else { continue };
            if a.garrison || a.troops.is_empty() {
                continue;
            }
            let (kind, target) = match goal {
                crate::orders::Dest::Sub(s) => (0u8, s.0),
                crate::orders::Dest::Region(r) => (1u8, r.0),
            };
            let key = (
                a.sub,
                a.country,
                kind,
                target,
                a.on_arrival == Arrival::Garrison,
            );
            match column.get(&key) {
                Some(&j) => {
                    let (t, p) = (self.armies[i].troops, self.armies[i].progress);
                    self.armies[j].troops.add(&t);
                    self.armies[j].progress = self.armies[j].progress.min(p);
                    self.armies[i].troops = Troops::ZERO;
                }
                None => {
                    column.insert(key, i);
                }
            }
        }
        self.armies.retain(|a| !a.troops.is_empty());
    }
    /// True if the region's sub-regions are split between alliances.
    pub fn region_contested(&self, r: RegionId) -> bool {
        let subs = &self.map.regions[r.idx()].subs;
        let a = self.sub_alliance(subs[0]);
        subs.iter().any(|&s| self.sub_alliance(s) != a)
    }

    pub fn subs_controlled_by(&self, a: Alliance) -> usize {
        (0..self.subs.len())
            .filter(|&s| self.sub_alliance(SubId(s as u32)) == a)
            .count()
    }

    /// How close each alliance is to giving up, percent (100 = surrenders).
    /// Ground lost and blood spent both count:
    /// `ground_lost / (100 - capitulation_pct) + dead / exhaustion_limit`.
    pub fn war_pressure(&self) -> [u64; ALLIANCES] {
        let mut pop = [0u64; ALLIANCES];
        for s in &self.map.subs {
            pop[self.alliance(s.core).0 as usize] += s.population_k as u64 * 1000;
        }
        let mut dead = [0u64; ALLIANCES];
        for c in 0..self.countries.len() {
            dead[self.alliance(CountryId(c as u16)).0 as usize] +=
                self.ledger.dead_of(CountryId(c as u16));
        }
        let mut out = [0u64; ALLIANCES];
        for a in 0..ALLIANCES {
            let start = self.start_subs[a].max(1) as u64;
            let held = self.subs_controlled_by(Alliance(a as u8)) as u64;
            let lost_pct = start.saturating_sub(held) * 100 / start;
            let ground = lost_pct * 100 / (100 - self.rules.capitulation_pct.min(99)) as u64;
            let limit = pop[a] * self.rules.exhaustion_permille as u64 / 1000;
            let blood = dead[a] * 100 / limit.max(1);
            out[a] = ground + blood;
        }
        out
    }

    /// The war is over when one alliance's war pressure reaches 100
    /// or it has no troops left. If both break the same turn, the one under more pressure gives up.
    pub fn winner(&self) -> Option<Alliance> {
        let troops = self.alliance_troops();
        let p = self.war_pressure();
        let loser = (0..ALLIANCES)
            .filter(|&a| p[a] >= 100 || troops[a].is_empty())
            .max_by_key(|&a| (troops[a].is_empty(), p[a], std::cmp::Reverse(a)))?;
        Some(Alliance(loser as u8).enemy())
    }

    /// Frontage in sub-region `s`, after the rules multiplier.
    pub fn frontage(&self, s: SubId) -> u32 {
        self.map.subs[s.idx()].terrain.frontage() * self.rules.frontage_pct / 100
    }

    /// Order-sensitive hash of the full dynamic state. Two runs with the same
    /// seed and orders must produce the same checksum every turn.
    pub fn checksum(&self) -> u64 {
        use crate::rng::mix;
        let mut h = mix(self.turn as u64);
        for (i, s) in self.subs.iter().enumerate() {
            h = mix(h ^ ((i as u64) << 32) ^ s.controller.0 as u64 ^ ((s.damage as u64) << 16));
            for t in s.arsenal.0 {
                h = mix(h ^ t as u64);
            }
        }
        for a in &self.armies {
            h = mix(h ^ a.id.0 as u64 ^ ((a.sub.0 as u64) << 20) ^ ((a.country.0 as u64) << 52));
            h = mix(h
                ^ a.progress as u64
                ^ ((a.garrison as u64) << 40)
                ^ ((a.path.len() as u64) << 44));
            for t in a.troops.0 {
                h = mix(h ^ t as u64);
            }
        }
        for c in &self.countries {
            h = mix(h ^ c.manpower ^ c.capital.0 as u64);
            for x in c.stock {
                h = mix(h ^ x);
            }
        }
        for o in &self.region_owner {
            h = mix(h ^ o.0 as u64);
        }
        h
    }
}
