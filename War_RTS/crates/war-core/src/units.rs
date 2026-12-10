//! Unit types, the rock-paper-scissors matchup table, and troop counts.
//!
//! One "unit" is one soldier (with their equipment). Casualty totals count units.

/// Ground unit types. The core triangle:
/// Armor beats Infantry, Anti-tank beats Armor, Infantry beats Anti-tank.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum UnitType {
    Infantry = 0,
    Armor = 1,
    AntiTank = 2,
}

pub const TYPES: usize = 3;

impl UnitType {
    pub const ALL: [UnitType; TYPES] = [UnitType::Infantry, UnitType::Armor, UnitType::AntiTank];

    #[inline]
    pub fn idx(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            UnitType::Infantry => "infantry",
            UnitType::Armor => "armor",
            UnitType::AntiTank => "anti-tank",
        }
    }
}

/// Damage multiplier in percent: `MATCHUP[attacker][defender]`.
/// 150 = strong against, 100 = even, 67 = weak against.
/// This is data: extend `UnitType` and this table to add artillery, air, etc.
pub const MATCHUP: [[u32; TYPES]; TYPES] = [
    //  Inf  Arm   AT
    [100, 67, 150], // Infantry
    [150, 100, 67], // Armor
    [67, 150, 100], // Anti-tank
];

#[derive(Clone, Copy, Debug)]
pub struct UnitStats {
    pub hp: u16,
    pub atk: u16,
    pub def: u16,
    pub hit_pct: u32,
    /// Rough strength score used by the AI and allocation policies.
    pub power: u64,
}

pub const STATS: [UnitStats; TYPES] = [
    UnitStats {
        hp: 100,
        atk: 12,
        def: 2,
        hit_pct: 30,
        power: 10,
    },
    UnitStats {
        hp: 160,
        atk: 22,
        def: 8,
        hit_pct: 30,
        power: 25,
    },
    UnitStats {
        hp: 90,
        atk: 24,
        def: 3,
        hit_pct: 30,
        power: 18,
    },
];

/// What one unit of each type costs to equip. Paid from national stockpiles
/// by the factories in sub-regions. Manpower is paid separately at mobilization.
pub const COST_FACTORY: [u64; TYPES] = [1, 5, 2];
pub const COST_STEEL: [u64; TYPES] = [1, 5, 3];
pub const COST_OIL: [u64; TYPES] = [0, 3, 0];

/// A count of units per type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Troops(pub [u32; TYPES]);

impl Troops {
    pub const ZERO: Troops = Troops([0; TYPES]);

    pub fn new(inf: u32, arm: u32, at: u32) -> Troops {
        Troops([inf, arm, at])
    }

    #[inline]
    pub fn total(&self) -> u64 {
        self.0.iter().map(|&x| x as u64).sum()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|&x| x == 0)
    }

    #[inline]
    pub fn get(&self, t: UnitType) -> u32 {
        self.0[t.idx()]
    }

    pub fn add(&mut self, o: &Troops) {
        for i in 0..TYPES {
            self.0[i] = self.0[i].saturating_add(o.0[i]);
        }
    }

    /// Removes up to `o` and returns what was actually removed.
    pub fn take(&mut self, o: &Troops) -> Troops {
        let mut out = Troops::ZERO;
        for i in 0..TYPES {
            let n = self.0[i].min(o.0[i]);
            self.0[i] -= n;
            out.0[i] = n;
        }
        out
    }

    pub fn power(&self) -> u64 {
        (0..TYPES).map(|i| self.0[i] as u64 * STATS[i].power).sum()
    }

    /// `ceil(x * permille / 1000)` per type (so small stacks still shrink).
    pub fn scale_permille_ceil(&self, pm: u32) -> Troops {
        let mut out = Troops::ZERO;
        for i in 0..TYPES {
            out.0[i] = ((self.0[i] as u64 * pm as u64).div_ceil(1000)) as u32;
        }
        out
    }

    /// `floor(x * permille / 1000)` per type.
    pub fn scale_permille(&self, pm: u32) -> Troops {
        let mut out = Troops::ZERO;
        for i in 0..TYPES {
            out.0[i] = (self.0[i] as u64 * pm as u64 / 1000) as u32;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triangle_is_a_triangle() {
        // each type is strong against exactly one other and weak against exactly one other
        for a in 0..TYPES {
            let strong = (0..TYPES).filter(|&d| MATCHUP[a][d] > 100).count();
            let weak = (0..TYPES).filter(|&d| MATCHUP[a][d] < 100).count();
            assert_eq!((strong, weak), (1, 1));
            assert_eq!(MATCHUP[a][a], 100);
        }
        // armor > infantry, AT > armor, infantry > AT
        assert!(MATCHUP[1][0] > 100 && MATCHUP[2][1] > 100 && MATCHUP[0][2] > 100);
    }

    #[test]
    fn take_clamps() {
        let mut t = Troops::new(10, 5, 0);
        let got = t.take(&Troops::new(20, 2, 3));
        assert_eq!(got, Troops::new(10, 2, 0));
        assert_eq!(t, Troops::new(0, 3, 0));
    }
}
