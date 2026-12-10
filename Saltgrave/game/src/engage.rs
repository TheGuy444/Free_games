//! Who gets drawn into a fight with a monster, and who keeps clear of one.
//!
//! Ships at sea go about their own business (a privateer on a supply run, a pirate band on
//! patrol, a merchant on her way to port) and the monsters are out there too. When the two
//! come near each other, this table decides what happens, so a fight can start between a
//! monster and whoever happens to be passing, with no player anywhere near:
//!
//! - **prey**: whether the monster can pick her out and come for her (the kraken rising under
//!   her in a storm, the serpent on a calm night, the Megalodon when she passes close).
//! - **rally**: she comes about to fight it when it has hold of one of her own (her band, her
//!   company, your fleet) and she's this close.
//! - **aggro**: she comes about to fight it, whoever it's after, when she's this close. Who
//!   she'll save is `helps`: only her own, anyone she isn't at war with, or anyone at all. A
//!   privateer won't fight the kraken to save a pirate her company is hunting: she lets it
//!   have her.
//! - **shy**: not in the fight, she bears away from it under full sail if it's this close.
//!
//! Every row is one crew against one monster. A missing row means she pays it no mind. How
//! she fights it once she's in (her berth round the kraken, her station off the serpent's
//! prey, broadside on to the Megalodon) is the monster's own `_fight`; which monster takes
//! her helm when more than one has a claim is its `AiAnswer::priority`, and a ship keeping
//! clear ranks under every fight.
//!
//! Adding a crew or a monster is rows here. `tests/engage.rs` checks the table is whole.

use crate::monsters::MonsterKind;
use crate::ship::{Faction, Ship};
use crate::world::World;
use sg_engine::math::Vec2;

/// Who a ship sails for, as far as the monsters go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crew {
    /// A pirate band's ship, or a free pirate.
    Pirate,
    /// A Crown privateer: a company's ship, or a hunter hired at an outpost.
    Privateer,
    /// One of your consorts.
    Consort,
    /// Merchants, haulers, Crown escorts: anyone who'd rather not.
    Trader,
}

impl Crew {
    pub const ALL: [Crew; 4] = [Crew::Pirate, Crew::Privateer, Crew::Consort, Crew::Trader];
}

/// Who a ship will come about to save from a monster, when it isn't one of her own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Helps {
    /// Only her own (band, company, fleet).
    Own,
    /// Anyone she isn't at war with (`World::hostile`).
    Friends,
    /// Anyone at all: it's a monster, and there's salvage in it.
    Anyone,
}

/// How one crew answers one monster.
#[derive(Clone, Copy, Debug)]
pub struct Engagement {
    pub crew: Crew,
    pub monster: MonsterKind,
    /// It can pick her out and come for her.
    pub prey: bool,
    /// She fights it for one of her own this close (world units; 0 = never).
    pub rally_r: f32,
    /// She fights it for whoever it's after (as `helps` allows) this close (0 = never).
    pub aggro_r: f32,
    pub helps: Helps,
    /// Not in the fight, she bears away from it this close (0 = never).
    pub shy_r: f32,
}

/// Why a ship is in a fight with a monster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stake {
    /// It's after her.
    Prey,
    /// It's after one of her own.
    Own,
    /// She was passing and came about.
    Bystander,
}

const fn row(crew: Crew, monster: MonsterKind, prey: bool, rally_r: f32, aggro_r: f32, helps: Helps, shy_r: f32) -> Engagement {
    Engagement { crew, monster, prey, rally_r, aggro_r, helps, shy_r }
}

use Crew::*;
use Helps::*;
use MonsterKind::{Kraken, Megalodon, Serpent};

/// Every crew against every monster AI captains answer. Distances are world units (~10 m).
///
/// The pirate and consort rows are how those ships have always fought (the odds in
/// `examples/fleetlab.rs` and `tests/megalodon.rs` are tuned on them); privateers and traders
/// are new to it. Tune here, not in the monsters' modules.
pub const ENGAGEMENTS: [Engagement; 12] = [
    //   crew       monster    prey   rally  aggro  helps    shy
    // the kraken holds one ship and can't chase: worth fighting from close by, never worth
    // running from
    row(Pirate, Kraken, true, 40.0, 16.0, Anyone, 0.0),
    row(Privateer, Kraken, true, 40.0, 16.0, Friends, 0.0),
    row(Consort, Kraken, false, 40.0, 0.0, Own, 0.0),
    row(Trader, Kraken, false, 0.0, 0.0, Own, 0.0),
    // the serpent strikes again and again: a band boxes its own in; a privateer passing close
    // stands by a friend; a merchant gives it a wide berth
    row(Pirate, Serpent, true, 40.0, 0.0, Own, 0.0),
    row(Privateer, Serpent, true, 40.0, 14.0, Friends, 0.0),
    row(Consort, Serpent, false, 40.0, 0.0, Own, 0.0),
    row(Trader, Serpent, false, 0.0, 0.0, Own, 24.0),
    // the Megalodon can take a whole band: only ever fought for your own, and privateers and
    // merchants who see the fin crack on away from it (pirates hold their course)
    row(Pirate, Megalodon, true, 40.0, 0.0, Own, 0.0),
    row(Privateer, Megalodon, true, 40.0, 0.0, Own, 30.0),
    row(Consort, Megalodon, true, 40.0, 0.0, Own, 0.0),
    row(Trader, Megalodon, true, 0.0, 0.0, Own, 30.0),
];

/// The row for a crew against a monster, if she answers it at all.
pub fn engagement(crew: Crew, monster: MonsterKind) -> Option<&'static Engagement> {
    ENGAGEMENTS.iter().find(|e| e.crew == crew && e.monster == monster)
}

impl World {
    /// Who a ship sails for. `None` for your own ship (you decide for yourself).
    pub fn crew_of(&self, s: &Ship) -> Option<Crew> {
        if s.id == self.player {
            return None;
        }
        if self.estate.fleet.contains(&s.id) {
            return Some(Consort);
        }
        Some(match s.faction {
            Faction::Pirate => Pirate,
            Faction::Hunter => Privateer,
            Faction::Merchant | Faction::Crown | Faction::Player => Trader,
        })
    }

    /// Whether `b` is one of `a`'s own: her band, her company, or (for a consort) your fleet.
    pub fn own_side(&self, a: &Ship, b: &Ship) -> bool {
        if a.id == b.id {
            return true;
        }
        match self.crew_of(a) {
            Some(Pirate) => a.band != 0 && b.faction == Faction::Pirate && a.band == b.band,
            Some(Privateer) => a.company != 0 && b.faction == Faction::Hunter && a.company == b.company,
            Some(Consort) | None => self.in_fleet(a.id) && self.in_fleet(b.id),
            Some(Trader) => false,
        }
    }

    /// Whether this monster can pick this ship out and come for her (you always can be).
    pub fn monster_prey(&self, kind: MonsterKind, s: &Ship) -> bool {
        match self.crew_of(s) {
            None => true,
            Some(c) => engagement(c, kind).is_some_and(|e| e.prey),
        }
    }

    /// Why ship `s` is in a fight with this monster, which is after `prey`; `d` is how far she
    /// is from it, measured as that monster measures (its body, or the ship it's after).
    /// `None`: she stays out of it.
    pub fn monster_stake(&self, s: &Ship, kind: MonsterKind, prey: u32, d: f32) -> Option<Stake> {
        if !s.alive || s.sinking.is_some() || s.is_longboat() {
            return None;
        }
        if s.id == prey {
            return Some(Stake::Prey);
        }
        let e = engagement(self.crew_of(s)?, kind)?;
        let p = self.ship(prey)?;
        if self.own_side(s, p) {
            return (d < e.rally_r).then_some(Stake::Own);
        }
        let will = match e.helps {
            Own => false,
            Friends => !self.hostile(s, p),
            Anyone => true,
        };
        (will && d < e.aggro_r).then_some(Stake::Bystander)
    }

    /// The ships (not counting its prey) in a fight with this monster, by id, sorted: who
    /// takes which berth round it. `dist` measures each as `monster_stake` wants.
    pub(crate) fn monster_crowd(&self, kind: MonsterKind, prey: u32, dist: impl Fn(&Ship) -> f32) -> Vec<u32> {
        let mut ids: Vec<u32> = self.ships.iter().filter(|s| s.id != prey && self.monster_stake(s, kind, prey, dist(s)).is_some()).map(|s| s.id).collect();
        ids.sort();
        ids
    }

    /// A ship (by index) in none of the fights, keeping clear of the monsters her row says to
    /// shy from: where to steer and how much sail, if one is too close.
    pub(crate) fn monster_shy(&self, si: usize) -> Option<(Vec2, u8)> {
        let s = &self.ships[si];
        let crew = self.crew_of(s)?;
        if s.is_longboat() {
            return None;
        }
        let c = s.center();
        let mut away = Vec2::default();
        let mut any = false;
        for (d, at) in self.monsters_up() {
            let Some(e) = engagement(crew, d.kind).filter(|e| e.shy_r > 0.0) else { continue };
            let dist = at.dist(c);
            if dist < e.shy_r && (d.menace)(self, c) {
                let push = (c - at).norm() * (1.0 - dist / e.shy_r + 0.1);
                away = away + push;
                any = true;
            }
        }
        if !any {
            return None;
        }
        let away = if away.len() < 1e-3 { s.facing.vec() } else { away.norm() };
        Some((c + away * 10.0, 2))
    }
}
