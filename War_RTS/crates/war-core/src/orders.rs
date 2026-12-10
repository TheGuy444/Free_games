//! Orders. Armies are what you move; the macro → micro lever is where you send them:
//!
//! * `Dest::Region(r)`: the army marches to region `r`, then fans out over its
//!   sub-regions as the country's standing `RegionOrder` for `r` says.
//! * `Dest::Sub(s)`: the micro option, straight to one sub-region.
//! * `RegionOrder::pins` are hand-placed amounts that the policy works around.

use crate::army::{ArmyId, Arrival};
use crate::ids::{CountryId, RegionId, SubId};
use crate::units::{Troops, TYPES};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dest {
    Sub(SubId),
    Region(RegionId),
}

/// How a region order spreads troops over the region's sub-regions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Policy {
    /// Spread evenly over every reachable sub-region.
    #[default]
    Even,
    /// Everything into one place: the weakest enemy-held sub-region (break in),
    /// or if none, the most threatened friendly one.
    Concentrate,
    /// Send each unit type where it beats what the enemy has (rock-paper-scissors).
    Counter,
    /// Weight by what the sub-region is worth: factories, resources, cities, forts.
    Objectives,
    /// Weight by how much enemy strength sits next door.
    Hold,
}

impl Policy {
    pub const ALL: [Policy; 5] = [
        Policy::Even,
        Policy::Concentrate,
        Policy::Counter,
        Policy::Objectives,
        Policy::Hold,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Policy::Even => "even",
            Policy::Concentrate => "concentrate",
            Policy::Counter => "counter",
            Policy::Objectives => "objectives",
            Policy::Hold => "hold",
        }
    }
}

/// A standing order for one region, kept until changed or cleared.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegionOrder {
    pub policy: Policy,
    /// Hand placements: (sub-region, troops). Filled first; the policy places the rest.
    pub pins: Vec<(SubId, Troops)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Order {
    /// March a field army to `to`. (Ordering a garrison to move detaches all of it.)
    Move {
        army: ArmyId,
        to: Dest,
        on_arrival: Arrival,
    },
    /// Split `troops` off any army into a new field army marching to `to`.
    Detach {
        army: ArmyId,
        troops: Troops,
        to: Dest,
        on_arrival: Arrival,
    },
    /// Stop where you are.
    Halt {
        army: ArmyId,
    },
    SetRegionOrder {
        region: RegionId,
        order: RegionOrder,
    },
    ClearRegionOrder {
        region: RegionId,
    },
    /// Production weights per unit type (any scale; normalized).
    SetProductionMix([u32; TYPES]),
}

#[derive(Clone, Debug, Default)]
pub struct OrderSet {
    pub country: CountryId,
    pub orders: Vec<Order>,
}
