//! Ship upgrades: the metal her guns are cast in and the plate over her hull, in three tiers
//! each above what a hull comes out of the yard with: **bronze**, **iron**, **steel**.
//!
//! - **Guns** ([`GUNS`]): a better-cast piece takes a bigger charge, so its shot leaves the
//!   muzzle faster (a flatter arc, less time for the wind and the target to move), reaches
//!   further, and strikes harder; it's truer bored, so it scatters less; and it's quicker to
//!   sponge and run out again. Every gun on the ship is refitted together, so the cost is per
//!   gun ([`HullSpec::guns`](crate::ship::HullSpec)).
//! - **Plate** ([`PLATES`]): metal sheathing over the topsides and the waterline takes the
//!   bite out of round shot, and some of the crush out of a ram, a monster's arms or teeth and
//!   a heavy sea. It covers the hull only: chain still tears the rig and grape still sweeps the
//!   deck, which is why a captain facing a plated ship strips her rig and boards her
//!   (`ai::tactics`). It's heavy, so she's a little slower. The cost scales with hull size.
//!
//! Each tier is one row in its table. The tiers go in order (you fit bronze before iron before
//! steel), at a Crown hub's shipwright (paid from hub storage, then the hold) or your own
//! cove's (the warehouse, then the hold). They stay with the ship: laid up, in your fleet, or
//! taken as a prize, which is the reward for beating a steel-gunned pirate.
//!
//! NPC ships come out of their yards with a fit rolled from their outfitter's row in
//! [`OUTFITS`] (a hash of the ship, so it rolls no one's dice). How a captain fights with
//! what she's got, and against what she's facing, is `World::doctrine` and `ai::tactics`.
//!
//! To add a tier: a row at the **end** of [`GUNS`] and [`PLATES`] (a ship's tier is saved by
//! its place in the table), its column in every [`OUTFITS`] row, and its materials.

use crate::damage::DamageSource;
use crate::items::{Inv, Item};
use crate::ship::Ship;
use crate::skills::Skill;
use crate::world::{DockSite, PlayerState, World};
use sg_engine::math::hash01;

/// Tiers per table: stock, then bronze, iron, steel.
pub const TIERS: usize = 4;

/// One casting of guns. One row per tier in [`GUNS`].
#[derive(Clone, Copy, Debug)]
pub struct GunDef {
    pub name: &'static str,
    /// Short label for tight panels.
    pub short: &'static str,
    /// Times each shot's reach.
    pub range: f32,
    /// Times each shot's muzzle velocity.
    pub muzzle: f32,
    /// Times the damage a ball does when it strikes.
    pub punch: f32,
    /// Times the reload.
    pub reload: f32,
    /// Times the laying scatter, gun to gun.
    pub scatter: f32,
    /// Materials per gun on the ship to fit this tier.
    pub per_gun: &'static [(Item, u32)],
    /// The captain's Founding level it takes to prove the pieces.
    pub founding: u32,
}

/// Every casting of guns, stock first, best last. A ship's `guns` is her row here.
pub const GUNS: [GunDef; TIERS] = [
    GunDef { name: "Stock guns", short: "Stock", range: 1.0, muzzle: 1.0, punch: 1.0, reload: 1.0, scatter: 1.0, per_gun: &[], founding: 1 },
    GunDef {
        name: "Bronze guns",
        short: "Bronze",
        range: 1.08,
        muzzle: 1.05,
        punch: 1.1,
        reload: 0.92,
        scatter: 0.9,
        per_gun: &[(Item::Bronze, 3), (Item::Hardwood, 1)],
        founding: 5,
    },
    GunDef {
        name: "Iron guns",
        short: "Iron",
        range: 1.16,
        muzzle: 1.1,
        punch: 1.25,
        reload: 0.95,
        scatter: 0.85,
        per_gun: &[(Item::Iron, 5), (Item::Charcoal, 1), (Item::Hardwood, 1)],
        founding: 10,
    },
    GunDef {
        name: "Steel guns",
        short: "Steel",
        range: 1.26,
        muzzle: 1.18,
        punch: 1.4,
        reload: 0.85,
        scatter: 0.75,
        per_gun: &[(Item::Steel, 3), (Item::Iron, 1), (Item::Hardwood, 1)],
        founding: 18,
    },
];

/// One hull plating. One row per tier in [`PLATES`].
#[derive(Clone, Copy, Debug)]
pub struct PlateDef {
    pub name: &'static str,
    pub short: &'static str,
    /// Times the hull damage from shot striking the topsides and the waterline.
    pub shot: f32,
    /// Times the hull damage from a ram, a monster, a storm or a heavy sea.
    pub crush: f32,
    /// Times her speed (it's heavy).
    pub speed: f32,
    /// Times the share of her hull she'll take before a captain breaks off and runs: a plated
    /// ship stays in the fight longer.
    pub nerve: f32,
    /// Materials for a cutter-sized hull (bigger hulls take more, as refits do).
    pub cost: &'static [(Item, u32)],
    pub founding: u32,
}

/// Every plating, none first, best last. A ship's `plate` is her row here.
pub const PLATES: [PlateDef; TIERS] = [
    PlateDef { name: "Bare planking", short: "None", shot: 1.0, crush: 1.0, speed: 1.0, nerve: 1.0, cost: &[], founding: 1 },
    PlateDef {
        name: "Bronze plate",
        short: "Bronze",
        shot: 0.88,
        crush: 0.93,
        speed: 0.98,
        nerve: 0.9,
        cost: &[(Item::Bronze, 6), (Item::Tar, 2)],
        founding: 5,
    },
    PlateDef {
        name: "Iron plate",
        short: "Iron",
        shot: 0.76,
        crush: 0.86,
        speed: 0.95,
        nerve: 0.8,
        cost: &[(Item::Iron, 10), (Item::Tar, 2), (Item::Hardwood, 2)],
        founding: 10,
    },
    PlateDef {
        name: "Steel plate",
        short: "Steel",
        shot: 0.64,
        crush: 0.8,
        speed: 0.96,
        nerve: 0.7,
        cost: &[(Item::Steel, 6), (Item::Iron, 2), (Item::Tar, 2)],
        founding: 18,
    },
];

/// What can be upgraded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Upgrade {
    Guns,
    Plate,
}

pub const ALL_UPGRADES: [Upgrade; 2] = [Upgrade::Guns, Upgrade::Plate];

impl Upgrade {
    pub fn name(self) -> &'static str {
        match self {
            Upgrade::Guns => "Guns",
            Upgrade::Plate => "Armor",
        }
    }
    /// The tier she has now.
    pub fn tier(self, s: &Ship) -> usize {
        match self {
            Upgrade::Guns => s.guns as usize,
            Upgrade::Plate => s.plate as usize,
        }
        .min(TIERS - 1)
    }
    /// The name of a tier.
    pub fn tier_name(self, tier: usize) -> &'static str {
        match self {
            Upgrade::Guns => GUNS[tier.min(TIERS - 1)].name,
            Upgrade::Plate => PLATES[tier.min(TIERS - 1)].name,
        }
    }
    /// What a tier does, in a few words, against stock.
    pub fn what(self, tier: usize) -> String {
        match self {
            Upgrade::Guns => {
                let g = &GUNS[tier.min(TIERS - 1)];
                format!("reach +{:.0}%, hits +{:.0}%, reload -{:.0}%", (g.range - 1.0) * 100.0, (g.punch - 1.0) * 100.0, (1.0 - g.reload) * 100.0)
            }
            Upgrade::Plate => {
                let p = &PLATES[tier.min(TIERS - 1)];
                format!("shot -{:.0}%, rams -{:.0}%, speed -{:.0}%", (1.0 - p.shot) * 100.0, (1.0 - p.crush) * 100.0, (1.0 - p.speed) * 100.0)
            }
        }
    }
    fn founding(self, tier: usize) -> u32 {
        match self {
            Upgrade::Guns => GUNS[tier].founding,
            Upgrade::Plate => PLATES[tier].founding,
        }
    }
}

/// What the next tier costs on this ship, and which tier it is (None: she has the best, or
/// she's a longboat or carries no guns).
pub fn upgrade_cost(s: &Ship, u: Upgrade) -> Option<(usize, Vec<(Item, u32)>)> {
    let next = u.tier(s) + 1;
    if next >= TIERS || s.is_longboat() {
        return None;
    }
    let cost: Vec<(Item, u32)> = match u {
        Upgrade::Guns => {
            let guns = s.spec().guns;
            if guns == 0 {
                return None;
            }
            // both broadsides: `guns` is a side
            GUNS[next].per_gun.iter().map(|&(i, n)| (i, n * guns * 2)).collect()
        }
        Upgrade::Plate => {
            // bigger hulls take more: a cutter pays the base, a galleon nearly six times as much
            let k = (s.spec().hull / 60.0).max(1.0);
            PLATES[next].cost.iter().map(|&(i, n)| (i, (n as f32 * k).ceil() as u32)).collect()
        }
    };
    Some((next, cost))
}

impl Ship {
    /// Her guns' row in [`GUNS`].
    pub fn gun_def(&self) -> &'static GunDef {
        &GUNS[(self.guns as usize).min(TIERS - 1)]
    }
    /// Her plate's row in [`PLATES`].
    pub fn plate_def(&self) -> &'static PlateDef {
        &PLATES[(self.plate as usize).min(TIERS - 1)]
    }
    /// How far the shot she has loaded carries from her guns.
    pub fn gun_range(&self) -> f32 {
        self.range_of(self.ammo)
    }
    /// How far a kind of shot carries from her guns.
    pub fn range_of(&self, ammo: crate::ship::Ammo) -> f32 {
        ammo.range() * self.gun_def().range
    }
}

/// How much of a hit's hull damage her plate lets through, by what did it.
pub fn plate_factor(s: &Ship, source: DamageSource) -> f32 {
    use crate::gunnery::HitPart;
    let p = s.plate_def();
    match source {
        DamageSource::Cannon(_, HitPart::Hull | HitPart::Waterline) => p.shot,
        // the deck and the rig aren't plated
        DamageSource::Cannon(..) => 1.0,
        DamageSource::Serpent | DamageSource::Kraken | DamageSource::Megalodon | DamageSource::Collision { .. } => p.crush,
        DamageSource::Storm | DamageSource::Wave | DamageSource::Whirlpool => p.crush,
        DamageSource::Other => 1.0,
    }
}

/// Who fits out an NPC ship. One row each in [`OUTFITS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outfitter {
    /// A lone pirate, on whatever she took.
    FreePirate,
    /// A pirate band's own yard.
    Band,
    /// A merchant house: guns enough to put off a rover, no more.
    Merchant,
    /// The treasure fleet and its escort.
    Treasure,
    /// The Crown's bounty hunters.
    Hunter,
    /// A privateer company's yard: warships built to fight.
    Company,
}

/// How often one outfitter's ships come out with each tier of guns and plate (percent,
/// stock first; each list adds to 100: a test checks).
#[derive(Clone, Copy, Debug)]
pub struct OutfitDef {
    pub who: Outfitter,
    pub guns: [u8; TIERS],
    pub plate: [u8; TIERS],
}

/// Every outfitter, in [`Outfitter`] order (a test checks).
pub const OUTFITS: [OutfitDef; 6] = [
    OutfitDef { who: Outfitter::FreePirate, guns: [60, 25, 12, 3], plate: [75, 18, 6, 1] },
    OutfitDef { who: Outfitter::Band, guns: [35, 35, 22, 8], plate: [50, 30, 15, 5] },
    OutfitDef { who: Outfitter::Merchant, guns: [80, 15, 5, 0], plate: [70, 20, 10, 0] },
    OutfitDef { who: Outfitter::Treasure, guns: [10, 30, 40, 20], plate: [10, 30, 40, 20] },
    OutfitDef { who: Outfitter::Hunter, guns: [20, 40, 30, 10], plate: [30, 40, 25, 5] },
    OutfitDef { who: Outfitter::Company, guns: [25, 35, 28, 12], plate: [35, 35, 22, 8] },
];

impl Outfitter {
    pub fn def(self) -> &'static OutfitDef {
        &OUTFITS[self as usize]
    }
}

/// The tier a 0..1 draw lands on in a list of percentages.
fn pick_tier(odds: &[u8; TIERS], r: f32) -> u8 {
    let mut acc = 0.0;
    for (t, &p) in odds.iter().enumerate() {
        acc += p as f32 / 100.0;
        if r < acc {
            return t as u8;
        }
    }
    (TIERS - 1) as u8
}

/// Salt for the outfit hash, so it shares no stream with anything else.
const OUTFIT_SALT: u32 = 0x0f17_7ed5;

impl World {
    /// Fit out a ship fresh from an NPC yard by her outfitter's row in [`OUTFITS`]. Hashes her
    /// id and the seed, so it rolls no one's dice and the same ship always comes out the same.
    pub(crate) fn outfit(&mut self, id: u32, who: Outfitter) {
        let seed = self.terrain.atlas.seed as u32;
        let d = who.def();
        let Some(s) = self.ship_mut(id) else { return };
        let g = pick_tier(&d.guns, hash01(id as i32, 1, seed ^ OUTFIT_SALT));
        let p = pick_tier(&d.plate, hash01(id as i32, 2, seed ^ OUTFIT_SALT));
        s.guns = g;
        s.plate = p;
    }

    /// Where an upgrade is paid from while docked: the hub's storage or the cove's warehouse,
    /// then the hold. None: not docked anywhere that can do it.
    fn upgrade_store(&mut self) -> Option<&mut Inv> {
        match self.pstate {
            PlayerState::Docked(DockSite::Hub(h)) => self.captain.storage.get_mut(h),
            PlayerState::Docked(DockSite::Cove(i)) => self.coves.iter_mut().find(|c| c.island == i).map(|c| &mut c.warehouse),
            _ => None,
        }
    }

    /// Whether you have the materials for `cost` where you're docked (store and hold).
    pub fn upgrade_affordable(&self, cost: &[(Item, u32)]) -> bool {
        let store = match self.pstate {
            PlayerState::Docked(DockSite::Hub(h)) => self.captain.storage.get(h),
            PlayerState::Docked(DockSite::Cove(i)) => self.coves.iter().find(|c| c.island == i).map(|c| &c.warehouse),
            _ => None,
        };
        let Some(store) = store else { return false };
        let hold = self.player_ship().map(|s| s.hold.clone()).unwrap_or_default();
        cost.iter().all(|&(i, n)| store.get(i) + hold.get(i) >= n)
    }

    /// Have the shipwright where you're docked fit the next tier of guns or plate to the ship
    /// you sail in. Paid from the hub's storage or the cove's warehouse first, then the hold.
    pub fn fit_upgrade(&mut self, u: Upgrade) -> Result<String, String> {
        if !matches!(self.pstate, PlayerState::Docked(_)) {
            return Err("Bring her alongside a shipwright".into());
        }
        let s = self.player_ship().ok_or("No ship")?;
        if s.is_longboat() {
            return Err("A longboat carries no guns or plate".into());
        }
        let (next, cost) = upgrade_cost(s, u).ok_or_else(|| format!("She already has the best {} there is", u.name().to_lowercase()))?;
        let need = u.founding(next);
        if self.captain.skills.level(Skill::Founding) < need {
            return Err(format!("{} takes Founding {} to prove", u.tier_name(next), need));
        }
        if !self.upgrade_affordable(&cost) {
            return Err(format!("Need: {}", crate::items::cost_str(&cost)));
        }
        let pid = self.player;
        let mut short = Vec::new();
        {
            let store = self.upgrade_store().ok_or("No shipwright here")?;
            for &(i, n) in &cost {
                let got = store.take(i, n);
                if got < n {
                    short.push((i, n - got));
                }
            }
        }
        let s = self.ship_mut(pid).ok_or("No ship")?;
        for (i, n) in short {
            s.hold.take(i, n);
        }
        match u {
            Upgrade::Guns => s.guns = next as u8,
            Upgrade::Plate => s.plate = next as u8,
        }
        let name = s.name.clone();
        self.xp(Skill::Founding, 30 * next as u32);
        self.xp(Skill::Shipwrighting, 20 * next as u32);
        Ok(format!("The {} is fitted with {}: {}", name, u.tier_name(next).to_lowercase(), u.what(next)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiers_only_get_better() {
        for w in GUNS.windows(2) {
            assert!(w[1].range > w[0].range && w[1].muzzle > w[0].muzzle && w[1].punch > w[0].punch && w[1].scatter < w[0].scatter);
        }
        for w in PLATES.windows(2) {
            assert!(w[1].shot < w[0].shot && w[1].crush < w[0].crush && w[1].nerve < w[0].nerve);
        }
    }

    #[test]
    fn outfits_add_to_a_hundred_in_order() {
        for (k, d) in OUTFITS.iter().enumerate() {
            assert_eq!(d.who as usize, k);
            assert_eq!(d.guns.iter().map(|&x| x as u32).sum::<u32>(), 100, "{:?} guns", d.who);
            assert_eq!(d.plate.iter().map(|&x| x as u32).sum::<u32>(), 100, "{:?} plate", d.who);
        }
    }
}
