//! war-rts simulation core.
//!
//! Hierarchy: **Country → Region → Sub-region**.
//! Think USA → California → Los Angeles. Countries are made of regions,
//! regions are made of sub-regions, and sub-regions are where everything
//! real lives: population, industry, resources, arsenals, fortifications,
//! and the troops that fight over them. Battles happen in sub-regions;
//! a region changes hands only when one side holds every sub-region in it.
//!
//! Rules of the house (see CLAUDE.md):
//! * std only, no external crates;
//! * no floating point in simulation code — integers / percent / permille;
//! * no HashMap/HashSet iteration in simulation code (random order);
//! * every random roll comes from a seed derived from (war seed, turn, place).

pub mod ai;
pub mod alloc;
pub mod army;
pub mod battle;
pub mod economy;
pub mod ids;
pub mod ledger;
pub mod map;
pub mod names;
pub mod orders;
pub mod render;
pub mod rng;
pub mod supply;
pub mod turn;
pub mod units;
pub mod world;
pub mod worldgen;

pub use army::{Army, ArmyId, Arrival};
pub use ids::{Alliance, CountryId, RegionId, SubId, ALLIANCES};
pub use map::{Map, Region, Resource, SubRegion, Terrain, RES};
pub use orders::{Dest, Order, OrderSet, Policy, RegionOrder};
pub use units::{Troops, UnitType, MATCHUP, TYPES};
pub use world::{Rules, World};
