//! Casualty and war accounting. Totals only — never one record per dead soldier
//! (50M records would be ~800 MB). Per-battle summaries are kept per turn.

use crate::ids::{CountryId, SubId};
use crate::units::TYPES;

pub const CAUSES: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Cause {
    /// Killed in battle.
    Battle = 0,
    /// Lost after a battle with nowhere to retreat (surrounded).
    Encircled = 1,
    /// Cut off from the capital: no supply.
    Isolation = 2,
    /// Not enough food.
    Starvation = 3,
}

impl Cause {
    pub const ALL: [Cause; CAUSES] = [
        Cause::Battle,
        Cause::Encircled,
        Cause::Isolation,
        Cause::Starvation,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Cause::Battle => "battle",
            Cause::Encircled => "encircled",
            Cause::Isolation => "isolation",
            Cause::Starvation => "starvation",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Ledger {
    /// `dead[country][cause][unit type]`
    pub dead: Vec<[[u64; TYPES]; CAUSES]>,
    pub recruited: Vec<u64>,
    pub battles: u64,
    pub battle_participants: u64,
    pub largest_battle: u64,
    pub subs_captured: u64,
    pub regions_captured: u64,
}

impl Ledger {
    pub fn new(countries: usize) -> Ledger {
        Ledger {
            dead: vec![[[0; TYPES]; CAUSES]; countries],
            recruited: vec![0; countries],
            ..Default::default()
        }
    }

    pub fn add_dead(&mut self, c: CountryId, cause: Cause, t: &crate::units::Troops) {
        for i in 0..TYPES {
            self.dead[c.idx()][cause as usize][i] += t.0[i] as u64;
        }
    }

    pub fn dead_of(&self, c: CountryId) -> u64 {
        self.dead[c.idx()].iter().flatten().sum()
    }

    pub fn dead_by_cause(&self, cause: Cause) -> u64 {
        self.dead
            .iter()
            .map(|d| d[cause as usize].iter().sum::<u64>())
            .sum()
    }

    pub fn total_dead(&self) -> u64 {
        self.dead.iter().flatten().flatten().sum()
    }
}

#[derive(Clone, Debug, Default)]
pub struct BattleSummary {
    pub sub: SubId,
    pub participants: u64,
    pub dead: u64,
    pub rounds: u16,
    /// 0/1 = alliance that won, None = still going next turn.
    pub winner: Option<u8>,
    pub captured: bool,
}

#[derive(Clone, Debug, Default)]
pub struct TurnReport {
    pub turn: u32,
    pub battles: u32,
    pub participants: u64,
    pub dead: u64,
    pub recruited: u64,
    pub subs_captured: u32,
    pub regions_captured: u32,
    pub battle_micros: u64,
    pub turn_micros: u64,
    /// The largest battles of the turn (up to 5).
    pub biggest: Vec<BattleSummary>,
}
