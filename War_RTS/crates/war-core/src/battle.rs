//! Battles inside one sub-region. Every soldier is simulated individually for
//! the length of the battle, then folded back into troop counts.
//!
//! Each round every unit rolls to hit. It aims at the enemy type it beats
//! (weighted by the matchup table), damage is scaled by the matchup, terrain
//! and the defender's fortifications. A side breaks below `break_pct` of its
//! starting strength. If nobody breaks within `max_rounds`, the battle carries
//! over to next turn.

use crate::ids::{CountryId, SubId, ALLIANCES};
use crate::map::Terrain;
use crate::rng::Rng;
use crate::units::{Troops, MATCHUP, STATS, TYPES};
use crate::world::Force;

#[derive(Clone, Debug)]
pub struct BattleInput {
    pub sub: SubId,
    pub seed: u64,
    /// Alliance index (0/1) that held the sub-region at the start of the turn.
    pub defender: usize,
    pub terrain: Terrain,
    /// Total damage reduction for the defender, percent (terrain + forts + fortress).
    pub defense_pct: u32,
    /// Forces per alliance.
    pub sides: [Vec<Force>; ALLIANCES],
}

#[derive(Clone, Copy, Debug)]
pub struct BattleParams {
    pub max_rounds: u16,
    pub break_pct: u32,
    /// Global damage multiplier, percent. The main casualty-rate knob.
    pub lethality_pct: u32,
}

#[derive(Clone, Debug)]
pub struct BattleOutcome {
    pub sub: SubId,
    /// Per side, aligned with `BattleInput::sides`: what each force has left / lost.
    pub survivors: [Vec<Troops>; ALLIANCES],
    pub losses: [Vec<Troops>; ALLIANCES],
    pub rounds: u16,
    pub start: [u64; ALLIANCES],
    /// Alliance index that won, or None if the battle carries over.
    pub winner: Option<usize>,
}

impl BattleOutcome {
    pub fn dead(&self) -> u64 {
        self.losses.iter().flatten().map(|t| t.total()).sum()
    }
    pub fn participants(&self) -> u64 {
        self.start.iter().sum()
    }
}

/// One unit type on one side: structure-of-arrays, 10 bytes per soldier.
#[derive(Default)]
struct Group {
    hp: Vec<u16>,
    owner: Vec<u16>, // index into Side::countries
    dmg: Vec<u32>,
}

struct Side {
    countries: Vec<CountryId>,
    groups: [Group; TYPES],
    start: u64,
    losses: Vec<Troops>,
}

impl Side {
    fn new(forces: &[Force]) -> Side {
        let mut s = Side {
            countries: forces.iter().map(|f| f.country).collect(),
            groups: Default::default(),
            start: 0,
            losses: vec![Troops::ZERO; forces.len()],
        };
        for (oi, f) in forces.iter().enumerate() {
            for t in 0..TYPES {
                let n = f.troops.0[t] as usize;
                let g = &mut s.groups[t];
                g.hp.extend(std::iter::repeat_n(STATS[t].hp, n));
                g.owner.extend(std::iter::repeat_n(oi as u16, n));
                g.dmg.extend(std::iter::repeat_n(0, n));
                s.start += n as u64;
            }
        }
        s
    }

    fn alive(&self) -> u64 {
        self.groups.iter().map(|g| g.hp.len() as u64).sum()
    }

    fn counts(&self) -> [u32; TYPES] {
        [
            self.groups[0].hp.len() as u32,
            self.groups[1].hp.len() as u32,
            self.groups[2].hp.len() as u32,
        ]
    }

    fn apply_damage(&mut self) {
        for t in 0..TYPES {
            let g = &mut self.groups[t];
            let mut i = 0;
            while i < g.hp.len() {
                let d = g.dmg[i];
                if d >= g.hp[i] as u32 {
                    self.losses[g.owner[i] as usize].0[t] += 1;
                    g.hp.swap_remove(i);
                    g.owner.swap_remove(i);
                    g.dmg.swap_remove(i);
                } else {
                    g.hp[i] -= d as u16;
                    g.dmg[i] = 0;
                    i += 1;
                }
            }
        }
    }

    fn survivors(&self) -> Vec<Troops> {
        let mut out = vec![Troops::ZERO; self.countries.len()];
        for t in 0..TYPES {
            for &o in &self.groups[t].owner {
                out[o as usize].0[t] += 1;
            }
        }
        out
    }
}

/// Attacker side `a` fires on target side `b` for one round.
fn fire(
    a: &Side,
    b: &mut Side,
    target_is_defender: bool,
    input: &BattleInput,
    lethality: u32,
    rng: &mut Rng,
) {
    let counts = b.counts();
    if counts.iter().all(|&c| c == 0) {
        return;
    }
    let reduce = if target_is_defender {
        input.defense_pct
    } else {
        0
    };
    for t in 0..TYPES {
        let shooters = a.groups[t].hp.len();
        if shooters == 0 {
            continue;
        }
        // Who to aim at: enemy types weighted by count × how well we do against them.
        let mut cum = [0u64; TYPES];
        let mut acc = 0u64;
        let mut dmg = [0u32; TYPES];
        for e in 0..TYPES {
            acc += counts[e] as u64 * MATCHUP[t][e] as u64;
            cum[e] = acc;
            let mut atk = STATS[t].atk as u32 * MATCHUP[t][e] / 100;
            if t == 1 {
                atk = atk * input.terrain.armor_atk_pct() / 100;
            }
            let d = atk.saturating_sub(STATS[e].def as u32).max(1);
            dmg[e] = (d * lethality / 100 * (100 - reduce) / 100).max(1);
        }
        let hit = STATS[t].hit_pct;
        for _ in 0..shooters {
            if rng.below(100) >= hit {
                continue;
            }
            let roll = rng.next_u64() % acc;
            let e = if roll < cum[0] {
                0
            } else if roll < cum[1] {
                1
            } else {
                2
            };
            let idx = rng.below(counts[e]) as usize;
            b.groups[e].dmg[idx] += dmg[e];
        }
    }
}

pub fn resolve(input: &BattleInput, p: BattleParams) -> BattleOutcome {
    let mut rng = Rng::new(input.seed);
    let mut sides = [Side::new(&input.sides[0]), Side::new(&input.sides[1])];
    let start = [sides[0].start, sides[1].start];
    let broken = |s: &Side| s.alive() * 100 < s.start * p.break_pct as u64 || s.alive() == 0;
    let mut rounds = 0u16;
    while rounds < p.max_rounds && !broken(&sides[0]) && !broken(&sides[1]) {
        // Both sides fire at the start-of-round state, then damage lands together.
        let (s0, s1) = sides.split_at_mut(1);
        fire(
            &s0[0],
            &mut s1[0],
            input.defender == 1,
            input,
            p.lethality_pct,
            &mut rng,
        );
        fire(
            &s1[0],
            &mut s0[0],
            input.defender == 0,
            input,
            p.lethality_pct,
            &mut rng,
        );
        sides[0].apply_damage();
        sides[1].apply_damage();
        rounds += 1;
    }
    let b = [broken(&sides[0]), broken(&sides[1])];
    let winner = match b {
        [false, false] => None,
        [true, false] => Some(1),
        [false, true] => Some(0),
        [true, true] => {
            // Both broke: whoever kept the larger share holds the field; ties to the defender.
            let r0 = sides[0].alive() as u128 * start[1].max(1) as u128;
            let r1 = sides[1].alive() as u128 * start[0].max(1) as u128;
            Some(match r0.cmp(&r1) {
                std::cmp::Ordering::Greater => 0,
                std::cmp::Ordering::Less => 1,
                std::cmp::Ordering::Equal => input.defender,
            })
        }
    };
    BattleOutcome {
        sub: input.sub,
        survivors: [sides[0].survivors(), sides[1].survivors()],
        losses: [sides[0].losses.clone(), sides[1].losses.clone()],
        rounds,
        start,
        winner,
    }
}

/// Resolves independent battles across threads. Results come back in input
/// order and are identical for any thread count.
pub fn resolve_all(inputs: &[BattleInput], p: BattleParams, threads: usize) -> Vec<BattleOutcome> {
    let threads = if threads == 0 {
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
    } else {
        threads
    };
    if threads <= 1 || inputs.len() < 2 {
        return inputs.iter().map(|i| resolve(i, p)).collect();
    }
    // Hand out battles biggest-first through a shared counter for load balance;
    // each result is written to its own slot, so order never depends on timing.
    let mut order: Vec<usize> = (0..inputs.len()).collect();
    let size =
        |i: &BattleInput| -> u64 { i.sides.iter().flatten().map(|f| f.troops.total()).sum() };
    order.sort_by_key(|&i| (std::cmp::Reverse(size(&inputs[i])), i));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let slots: Vec<std::sync::Mutex<Option<BattleOutcome>>> = (0..inputs.len())
        .map(|_| std::sync::Mutex::new(None))
        .collect();
    std::thread::scope(|sc| {
        for _ in 0..threads.min(inputs.len()) {
            sc.spawn(|| loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if k >= order.len() {
                    break;
                }
                let i = order[k];
                let out = resolve(&inputs[i], p);
                *slots[i].lock().unwrap() = Some(out);
            });
        }
    });
    slots
        .into_iter()
        .map(|m| m.into_inner().unwrap().unwrap())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(a: Troops, b: Troops, seed: u64) -> BattleInput {
        BattleInput {
            sub: SubId(0),
            seed,
            defender: 1,
            terrain: Terrain::Plains,
            defense_pct: 0,
            sides: [
                vec![Force {
                    country: CountryId(0),
                    troops: a,
                }],
                vec![Force {
                    country: CountryId(1),
                    troops: b,
                }],
            ],
        }
    }

    const P: BattleParams = BattleParams {
        max_rounds: 200,
        break_pct: 30,
        lethality_pct: 100,
    };

    fn losses(o: &BattleOutcome, side: usize) -> u64 {
        o.losses[side].iter().map(|t| t.total()).sum()
    }

    #[test]
    fn deterministic() {
        let i = input(Troops::new(3000, 500, 800), Troops::new(2500, 900, 600), 77);
        let a = resolve(&i, P);
        let b = resolve(&i, P);
        assert_eq!(a.losses, b.losses);
        assert_eq!(a.rounds, b.rounds);
    }

    #[test]
    fn conservation() {
        let i = input(Troops::new(3000, 500, 800), Troops::new(2500, 900, 600), 5);
        let o = resolve(&i, P);
        for side in 0..2 {
            let surv: u64 = o.survivors[side].iter().map(|t| t.total()).sum();
            assert_eq!(surv + losses(&o, side), o.start[side]);
        }
    }

    #[test]
    fn rock_paper_scissors_holds() {
        // Equal numbers, open plains, no defense bonus: the counter wins each pairing.
        let n = 2000;
        let cases = [
            (Troops::new(0, n, 0), Troops::new(n, 0, 0)), // armor vs infantry
            (Troops::new(0, 0, n), Troops::new(0, n, 0)), // anti-tank vs armor
            (Troops::new(n, 0, 0), Troops::new(0, 0, n)), // infantry vs anti-tank
        ];
        for (k, (strong, weak)) in cases.iter().enumerate() {
            let o = resolve(&input(*strong, *weak, 11 + k as u64), P);
            assert_eq!(o.winner, Some(0), "case {k}: the counter should win");
            assert!(
                losses(&o, 0) < losses(&o, 1),
                "case {k}: the counter should lose less"
            );
        }
    }

    #[test]
    fn parallel_matches_serial() {
        let inputs: Vec<BattleInput> = (0..24)
            .map(|k| {
                input(
                    Troops::new(500 + k * 37, 100 + k * 11, 200),
                    Troops::new(600, 150 + k * 5, 180 + k * 3),
                    k as u64,
                )
            })
            .collect();
        let a = resolve_all(&inputs, P, 1);
        let b = resolve_all(&inputs, P, 4);
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(x.losses, y.losses);
            assert_eq!(x.winner, y.winner);
        }
    }
}
