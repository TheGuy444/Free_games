//! Your holdings in the Deep: the cove you claimed, the fields you farm there, the refits your
//! own shipwrights do, the defences you put up, and the little fleet you sail with.
//!
//! Everything here is paid for. Unlike the pirate bands (who build hulls over time from nothing
//! and run fleets of up to five), you bring every plank, bolt and seed yourself, you feed every
//! hand, and your fleet tops out at three: your ship and two consorts.
//!
//! - **Fields.** A claimed island has crop fields (2 on an Islet, 3 on an Isle, 4 on a
//!   Stronghold). Sow grain, hemp, cotton or sugar cane with seed from the warehouse; it grows
//!   for a while and you bring in the harvest to the warehouse. How well a crop does depends on
//!   the island's biome (cane loves the tropics, grain the temperate isles) and the ground the
//!   fields lie on (`World::field_fertility`, from the landscape's `Terrain::fertility_at`). Leave a ripe field too long and half of it rots. Your hands,
//!   told to work the fields (**O**) while you're docked at the cove, make things grow half as
//!   fast again and bring in and re-sow ripe fields themselves.
//! - **Refits.** Docked at your cove, your shipwrights refit the ship you're sailing: extra
//!   planking (more hull), an enlarged hold (more haul), a better rig (faster) and wider gunports
//!   (faster reloads), two levels each. The materials come out of the warehouse and your hold.
//! - **Raids.** Pirate bands patrolling near your cove come to raid it. They sail in, land,
//!   and after a while row back out with half your warehouse, your ripe crops (trampling what's
//!   growing) and any ship of yours lying moored there. Drive them off before they're done (be
//!   there, have a consort there, or knock their hull about) or chase them down afterwards: the
//!   loot is in their hold. A stockade makes them take less and take longer; a shore battery
//!   fires on them while they're ashore, if there's powder in the warehouse.
//! - **Fleet.** Up to two consorts sail with you. Any ship of yours lying derelict alongside (a
//!   prize you've taken, your old hull at the cove) can join (**J**). They keep station off your
//!   quarter and fight what fights you, or guard your cove (**V**). Their crews eat from their own
//!   holds; starve them and the hands desert. **T** alongside a consort shifts your flag to her.

use crate::ai::{Ai, Leash, Plan, Role};
use crate::atlas::Biome;
use crate::items::{Inv, Item};
use crate::ship::{Ammo, Faction, Ship};
use crate::skills::Skill;
use crate::terrain::IslandKind;
use crate::world::{DockSite, Event, MsgKind, PlayerState, World};
use sg_engine::math::{v2, Vec2};

/// Each refit goes to this level at most.
pub const MAX_REFIT: u8 = 2;

/// Your whole fleet, your own ship included. Pirate bands run up to `PirateConfig::max_fleet` (5).
pub const FLEET_MAX: usize = 3;
pub const CONSORTS_MAX: usize = FLEET_MAX - 1;
/// Ticks between a consort's crew eating from her hold (~2 minutes).
pub const UPKEEP_EVERY: u64 = 200;
/// Hands to a mouthful: a consort eats one unit of food per this many crew, per `UPKEEP_EVERY`.
pub const HANDS_PER_RATION: f32 = 8.0;

/// A consort lets go of a ship as soon as it can't fight back, isn't hostile, or is out of reach.
const CONSORT_LEASH: Leash = Leash { range: 18.0, patience: 0, strict: true, forget_route: true };

/// Ticks from sowing to harvest for an average crop on average ground (~9 minutes).
pub const GROW_TICKS: u64 = 900;
/// Seed a field takes, of the crop's own good.
pub const SEED: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crop {
    Grain,
    Hemp,
    Cotton,
    Cane,
}

pub const CROP_COUNT: usize = 4;

/// Every crop, in [`Crop`] order (the columns of each biome's `crops` in `landscape::BIOMES`).
pub const ALL_CROPS: [Crop; CROP_COUNT] = [Crop::Grain, Crop::Hemp, Crop::Cotton, Crop::Cane];

/// Everything the game knows about one crop, but where it grows best (each biome's `crops` in
/// `landscape::BIOMES`). One row per [`Crop`] in [`CROPS`].
#[derive(Clone, Copy, Debug)]
pub struct CropDef {
    pub crop: Crop,
    pub name: &'static str,
    /// What it yields (and what it's sown from).
    pub item: Item,
    /// A field's harvest on average ground in a biome that suits it.
    pub base_yield: f32,
}

/// Every crop, in [`Crop`] order (a test checks).
pub const CROPS: [CropDef; CROP_COUNT] = [
    CropDef { crop: Crop::Grain, name: "Grain", item: Item::Grain, base_yield: 12.0 },
    CropDef { crop: Crop::Hemp, name: "Hemp", item: Item::Hemp, base_yield: 10.0 },
    CropDef { crop: Crop::Cotton, name: "Cotton", item: Item::Cotton, base_yield: 8.0 },
    CropDef { crop: Crop::Cane, name: "Sugar cane", item: Item::Sugar, base_yield: 10.0 },
];

impl Crop {
    /// Its row in [`CROPS`].
    #[inline]
    pub fn def(self) -> &'static CropDef {
        &CROPS[self as usize]
    }
    pub fn name(self) -> &'static str {
        self.def().name
    }
    /// What it yields (and what it's sown from).
    pub fn item(self) -> Item {
        self.def().item
    }
    /// A field's harvest on average ground in a biome that suits it.
    pub fn base_yield(self) -> f32 {
        self.def().base_yield
    }
    /// How well it does in a biome (1 = as well as it does anywhere): the biome's `crops` in
    /// `landscape::BIOMES`.
    pub fn suit(self, b: Biome) -> f32 {
        b.def().crops[self as usize]
    }
    /// The crop that does best in a biome.
    pub fn best_for(b: Biome) -> Crop {
        let mut best = Crop::Grain;
        for c in ALL_CROPS {
            if c.suit(b) > best.suit(b) {
                best = c;
            }
        }
        best
    }
    pub fn color(self) -> u32 {
        self.item().color()
    }
}

/// A crop field on your cove.
#[derive(Clone, Debug)]
pub struct Field {
    pub pos: Vec2,
    /// What it's set to grow (change it while it lies fallow).
    pub crop: Crop,
    /// When it was sown and when it's ripe (ticks); `None` lies fallow.
    pub sown: Option<(u64, u64)>,
}

impl Field {
    /// 0..1 as the crop grows; 1 is ripe. `None` fallow.
    pub fn growth(&self, now: u64) -> Option<f32> {
        self.sown.map(|(a, b)| (now.saturating_sub(a) as f32 / (b - a).max(1) as f32).min(1.0))
    }
    pub fn ripe(&self, now: u64) -> bool {
        self.growth(now) == Some(1.0)
    }
    /// Left standing as long again as it took to grow: half of it has rotted in the field.
    pub fn rotting(&self, now: u64) -> bool {
        self.sown.map(|(a, b)| now > b + (b - a)).unwrap_or(false)
    }
}

/// What you've put up to keep raiders off: a stockade (levels 0..=2) and a shore battery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Defence {
    Stockade,
    Battery,
}

/// Your works on a claimed island, alongside its `Cove` warehouse.
#[derive(Clone, Debug)]
pub struct Holding {
    pub island: usize,
    pub fields: Vec<Field>,
    pub stockade: u8,
    pub battery: bool,
    /// When it was claimed (no raids for a grace period after) and how often it's been raided.
    pub claimed: u64,
    pub raided: u32,
}

/// A pirate band ship come to raid your cove.
#[derive(Clone, Debug)]
pub struct Raid {
    pub band: u32,
    pub ship: u32,
    pub island: usize,
    pub started: u64,
    /// When they landed, and the raider's hull then (knock enough off it and they give up).
    pub landed: Option<(u64, f32)>,
}

/// Raid tuning. Times are in ticks (0.6 s).
#[derive(Clone, Debug)]
pub struct EstateConfig {
    /// Ticks between raid checks (one cove raided at most per check).
    pub raid_every: u32,
    /// Chance a check sends a raid, if a band is in range.
    pub raid_chance: f32,
    /// How far from your cove a band ship has to be patrolling to come raiding.
    pub raid_range: f32,
    /// Ticks after claiming before the first raid.
    pub grace: u64,
    /// How long they're ashore before they row off with the loot.
    pub landing_ticks: u64,
    /// Share of the warehouse they carry off with no stockade.
    pub loot_share: f32,
    /// Give up on a raid that's taken this long to get there.
    pub give_up: u64,
    /// Your ship or a consort this close to the dock stops a landing.
    pub defend_r: f32,
}

impl Default for EstateConfig {
    fn default() -> Self {
        EstateConfig { raid_every: 600, raid_chance: 0.6, raid_range: 140.0, grace: 900, landing_ticks: 50, loot_share: 0.5, give_up: 1500, defend_r: 7.0 }
    }
}

/// What your consorts are told to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FleetOrder {
    /// Keep station off your quarter and fight what fights you.
    #[default]
    Follow,
    /// Lie off your cove (the nearest one when the order was given) and fight raiders.
    Guard(usize),
}

/// All of the above, on the world.
#[derive(Clone, Debug, Default)]
pub struct Estate {
    pub cfg: EstateConfig,
    pub holdings: Vec<Holding>,
    pub raids: Vec<Raid>,
    pub raid_cd: u32,
    /// Your consorts (ship ids), at most `CONSORTS_MAX`.
    pub fleet: Vec<u32>,
    pub order: FleetOrder,
}

/// A refit your cove's shipwrights can do to the ship you sail in. One row each in [`REFITS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refit {
    Planking,
    Hold,
    Rig,
    Gunports,
    /// Copper sheets nailed over the bottom: weed and worm can't take hold.
    Sheathing,
}

pub const REFIT_COUNT: usize = 5;

/// Everything one refit does a level, and what each level takes (before scaling by hull size).
pub struct RefitDef {
    pub refit: Refit,
    pub name: &'static str,
    pub what: &'static str,
    /// Shares added a level to hull, haul and speed, and taken off the reload.
    pub hull: f32,
    pub haul: f32,
    pub speed: f32,
    pub reload: f32,
    /// Materials for level 1, level 2, ...: the second level takes the metals off the Forge.
    pub levels: [&'static [(Item, u32)]; MAX_REFIT as usize],
}

/// Every refit, in [`Refit`] order. To add one: a variant, a row, and bump [`REFIT_COUNT`].
pub const REFITS: [RefitDef; REFIT_COUNT] = [
    RefitDef {
        refit: Refit::Planking,
        name: "Double planking",
        what: "+20% hull a level",
        hull: 0.2,
        haul: 0.0,
        speed: 0.0,
        reload: 0.0,
        levels: [&[(Item::Hardwood, 6), (Item::Tar, 2), (Item::Iron, 1)], &[(Item::Ironwood, 3), (Item::Tar, 3), (Item::Steel, 2)]],
    },
    RefitDef {
        refit: Refit::Hold,
        name: "Enlarged hold",
        what: "+25% haul a level",
        hull: 0.0,
        haul: 0.25,
        speed: 0.0,
        reload: 0.0,
        levels: [&[(Item::Pine, 8), (Item::Hardwood, 2), (Item::Rope, 2)], &[(Item::Hardwood, 6), (Item::Iron, 2), (Item::Rope, 3)]],
    },
    RefitDef {
        refit: Refit::Rig,
        name: "Racing rig",
        what: "+6% speed a level",
        hull: 0.0,
        haul: 0.0,
        speed: 0.06,
        reload: 0.0,
        levels: [&[(Item::Canvas, 4), (Item::Rope, 4), (Item::Tar, 1)], &[(Item::Silk, 2), (Item::Rope, 6), (Item::Copper, 2)]],
    },
    RefitDef {
        refit: Refit::Gunports,
        name: "Wide gunports",
        what: "-10% reload a level",
        hull: 0.0,
        haul: 0.0,
        speed: 0.0,
        reload: 0.1,
        levels: [&[(Item::Hardwood, 3), (Item::Iron, 2)], &[(Item::Hardwood, 4), (Item::Bronze, 3), (Item::Powder, 6)]],
    },
    RefitDef {
        refit: Refit::Sheathing,
        name: "Copper sheathing",
        what: "+4% speed, +10% hull a level",
        hull: 0.1,
        haul: 0.0,
        speed: 0.04,
        reload: 0.0,
        levels: [&[(Item::Copper, 6), (Item::Tar, 2)], &[(Item::Bronze, 4), (Item::Copper, 4), (Item::Tar, 2)]],
    },
];

pub const ALL_REFITS: [Refit; REFIT_COUNT] = [Refit::Planking, Refit::Hold, Refit::Rig, Refit::Gunports, Refit::Sheathing];

/// What a ship's refits add up to on one stat (`|d| d.hull` and so on): the share to add.
pub fn refit_bonus(levels: &[u8; REFIT_COUNT], stat: impl Fn(&RefitDef) -> f32) -> f32 {
    REFITS.iter().zip(levels).map(|(d, &l)| stat(d) * l as f32).sum()
}

impl Refit {
    pub fn idx(self) -> usize {
        self as usize
    }
    pub fn def(self) -> &'static RefitDef {
        &REFITS[self as usize]
    }
    pub fn name(self) -> &'static str {
        self.def().name
    }
    pub fn what(self) -> &'static str {
        self.def().what
    }
    /// Materials for one level, before scaling by hull size.
    fn base(self, level: u8) -> Vec<(Item, u32)> {
        self.def().levels[(level.max(1) - 1) as usize].to_vec()
    }
}

/// What the next level of a refit costs on this ship (None: she's had all of it).
pub fn refit_cost(s: &Ship, r: Refit) -> Option<Vec<(Item, u32)>> {
    let lvl = s.refits[r.idx()];
    if lvl >= MAX_REFIT || s.is_longboat() {
        return None;
    }
    // bigger hulls take more: a cutter pays the base, a galleon nearly six times as much
    let k = (s.spec().hull / 60.0).max(1.0);
    Some(r.base(lvl + 1).into_iter().map(|(i, n)| (i, (n as f32 * k).ceil() as u32)).collect())
}

/// What a defence costs: the stockade's next level, or the battery.
pub fn defence_cost(d: Defence, have: &Holding) -> Option<Vec<(Item, u32)>> {
    match d {
        Defence::Stockade => match have.stockade {
            0 => Some(vec![(Item::Pine, 30), (Item::Rope, 6)]),
            1 => Some(vec![(Item::Hardwood, 20), (Item::Iron, 4)]),
            _ => None,
        },
        Defence::Battery if !have.battery => Some(vec![(Item::Cannon, 2), (Item::Iron, 6), (Item::Powder, 20)]),
        Defence::Battery => None,
    }
}

/// Share of the warehouse raiders get away with, by stockade level.
pub fn loot_factor(stockade: u8) -> f32 {
    [1.0, 0.6, 0.35][stockade.min(2) as usize]
}

/// Fields on an island of this kind.
pub fn field_count(k: IslandKind) -> usize {
    match k {
        IslandKind::Stronghold => 4,
        IslandKind::Isle => 3,
        _ => 2,
    }
}

/// Ticks between battery shots, and what a hit does.
const BATTERY_EVERY: u64 = 5;
const BATTERY_DMG: f32 = 6.0;

impl World {
    // ---------------------------------------------------------------- holdings and fields

    pub fn holding(&self, island: usize) -> Option<&Holding> {
        self.estate.holdings.iter().find(|h| h.island == island)
    }

    pub fn holding_mut(&mut self, island: usize) -> Option<&mut Holding> {
        self.ensure_holdings();
        self.estate.holdings.iter_mut().find(|h| h.island == island)
    }

    /// Every cove of yours gets its holding: fields laid out round the island's heart.
    pub fn ensure_holdings(&mut self) {
        let missing: Vec<usize> = self.coves.iter().map(|c| c.island).filter(|&i| self.holding(i).is_none()).collect();
        for i in missing {
            let h = self.lay_out_holding(i);
            self.estate.holdings.push(h);
        }
        // a cove that's gone takes its holding with it
        let coves: Vec<usize> = self.coves.iter().map(|c| c.island).collect();
        self.estate.holdings.retain(|h| coves.contains(&h.island));
    }

    fn lay_out_holding(&self, island: usize) -> Holding {
        let isl = &self.terrain.islands[island];
        let n = field_count(isl.kind);
        let dock = v2(isl.dock.0 as f32 + 0.5, isl.dock.1 as f32 + 0.5);
        let a0 = (dock.y - isl.center.y).atan2(dock.x - isl.center.x);
        let crop = Crop::best_for(isl.biome);
        let mut fields = Vec::new();
        for k in 0..n {
            // fan out either side of the way down to the dock, on open ground
            let a = a0 + (k as f32 - (n as f32 - 1.0) * 0.5) * 0.9;
            let dir = v2(a.cos(), a.sin());
            let mut pos = isl.center + dir * (isl.radius * 0.3);
            for step in 0..12 {
                let p = isl.center + dir * (isl.radius * (0.55 - step as f32 * 0.04));
                let h = self.terrain.height_at(p);
                if h > 0.08 && h < 0.7 && self.terrain.farmable_at(p) {
                    pos = p;
                    break;
                }
            }
            fields.push(Field { pos, crop, sown: None });
        }
        Holding { island, fields, stockade: 0, battery: false, claimed: self.tick, raided: 0 }
    }

    /// How rich the soil of your cove is (1 = average). The hook for the island's landscape:
    /// growth time divides by it and the harvest multiplies by it.
    pub fn field_fertility(&self, island: usize) -> f32 {
        // the ground the fields lie on (see `landscape.rs`), or the island's farmland before
        // they're laid out
        let f = match self.holding(island) {
            Some(h) if !h.fields.is_empty() => h.fields.iter().map(|f| self.terrain.fertility_at(f.pos)).sum::<f32>() / h.fields.len() as f32,
            _ => self.terrain.island_fertility(island),
        };
        f.max(0.3)
    }

    /// Growth time and harvest of a crop on this island.
    pub fn crop_terms(&self, island: usize, crop: Crop) -> (u64, u32) {
        let suit = crop.suit(self.terrain.islands[island].biome).max(0.1);
        let fert = self.field_fertility(island).max(0.1);
        let ticks = (GROW_TICKS as f32 / (0.6 + 0.4 * suit) / fert) as u64;
        let n = (crop.base_yield() * suit * fert).round().max(1.0) as u32;
        (ticks, n)
    }

    /// Set what a fallow field grows next.
    pub fn set_crop(&mut self, island: usize, field: usize, crop: Crop) -> Result<String, String> {
        let h = self.holding_mut(island).ok_or("Not your cove")?;
        let f = h.fields.get_mut(field).ok_or("No such field")?;
        if f.sown.is_some() {
            return Err("It's sown already: change crops when it lies fallow".into());
        }
        f.crop = crop;
        Ok(format!("Field {} will grow {}", field + 1, crop.name().to_lowercase()))
    }

    /// Sow a fallow field with seed from the warehouse (or the hold of your ship, docked here).
    pub fn sow(&mut self, island: usize, field: usize) -> Result<String, String> {
        let now = self.tick;
        let crop = {
            let h = self.holding_mut(island).ok_or("Not your cove")?;
            let f = h.fields.get(field).ok_or("No such field")?;
            if f.sown.is_some() {
                return Err("That field is already sown".into());
            }
            f.crop
        };
        if !self.take_from_cove(island, &[(crop.item(), SEED)]) {
            return Err(format!("Sowing {} takes {} {} as seed", crop.name().to_lowercase(), SEED, crop.item().name().to_lowercase()));
        }
        let (ticks, n) = self.crop_terms(island, crop);
        self.holding_mut(island).unwrap().fields[field].sown = Some((now, now + ticks));
        self.xp(Skill::Farming, 4);
        Ok(format!("You sow {}: ripe in about {} min, about {} at harvest", crop.name().to_lowercase(), (ticks as f32 * 0.6 / 60.0).round() as u32, n))
    }

    /// Bring in a ripe field to the warehouse.
    pub fn harvest(&mut self, island: usize, field: usize) -> Result<String, String> {
        let now = self.tick;
        let (crop, rot) = {
            let h = self.holding_mut(island).ok_or("Not your cove")?;
            let f = h.fields.get(field).ok_or("No such field")?;
            if !f.ripe(now) {
                return Err("Not ripe yet".into());
            }
            (f.crop, f.rotting(now))
        };
        let (_, mut n) = self.crop_terms(island, crop);
        n += self.captain.skills.level(Skill::Farming) / 25;
        if rot {
            n /= 2;
        }
        self.holding_mut(island).unwrap().fields[field].sown = None;
        if let Some(c) = self.cove_mut(island) {
            c.warehouse.add(crop.item(), n);
        }
        self.xp(Skill::Farming, 6 + n);
        Ok(if rot {
            format!("Half of it rotted in the field: {} {} into the warehouse", n, crop.item().name().to_lowercase())
        } else {
            format!("You bring in {} {} to the warehouse", n, crop.item().name().to_lowercase())
        })
    }

    /// The one key on a field: harvest it if it's ripe, sow it if it's fallow.
    pub fn work_field(&mut self, island: usize, field: usize) -> Result<String, String> {
        let now = self.tick;
        let state = self.holding_mut(island).and_then(|h| h.fields.get(field)).map(|f| (f.sown.is_some(), f.ripe(now)));
        match state {
            None => Err("No such field".into()),
            Some((_, true)) => self.harvest(island, field),
            Some((false, _)) => self.sow(island, field),
            Some((true, false)) => Err("It's still growing".into()),
        }
    }

    /// Pay from the cove's warehouse, then the hold of your ship if she's docked there.
    fn take_from_cove(&mut self, island: usize, cost: &[(Item, u32)]) -> bool {
        let docked_here = self.pstate == PlayerState::Docked(DockSite::Cove(island));
        let pid = self.player;
        let hold = if docked_here { self.ship(pid).map(|s| s.hold.clone()).unwrap_or_default() } else { Inv::new() };
        let Some(c) = self.coves.iter().find(|c| c.island == island) else { return false };
        if !cost.iter().all(|&(i, n)| c.warehouse.get(i) + hold.get(i) >= n) {
            return false;
        }
        for &(i, n) in cost {
            let got = self.cove_mut(island).map(|c| c.warehouse.take(i, n)).unwrap_or(0);
            if got < n {
                if let Some(s) = self.ship_mut(pid) {
                    s.hold.take(i, n - got);
                }
            }
        }
        true
    }

    /// What the cove's warehouse and your docked hold have between them.
    pub fn cove_has(&self, island: usize, cost: &[(Item, u32)]) -> bool {
        let docked_here = self.pstate == PlayerState::Docked(DockSite::Cove(island));
        let hold = if docked_here { self.player_ship().map(|s| s.hold.clone()).unwrap_or_default() } else { Inv::new() };
        let Some(c) = self.coves.iter().find(|c| c.island == island) else { return false };
        cost.iter().all(|&(i, n)| c.warehouse.get(i) + hold.get(i) >= n)
    }

    /// Your hands at work on the fields while you're docked at the cove: crops grow half as fast
    /// again, and they bring in and re-sow ripe fields themselves.
    fn hands_farm_tick(&mut self) {
        let PlayerState::Docked(DockSite::Cove(c)) = self.pstate else { return };
        if self.crew.order != crate::crew::Order::Farm || self.crew.aboard() == 0 {
            return;
        }
        let now = self.tick;
        let quick = now.is_multiple_of(2);
        let mut ripe = Vec::new();
        if let Some(h) = self.holding_mut(c) {
            for (k, f) in h.fields.iter_mut().enumerate() {
                if let Some((a, b)) = f.sown {
                    if f.ripe(now) {
                        ripe.push(k);
                    } else if quick {
                        f.sown = Some((a.saturating_sub(1), b.saturating_sub(1)));
                    }
                }
            }
        }
        if !now.is_multiple_of(10) {
            return;
        }
        for k in ripe {
            if let Ok(m) = self.harvest(c, k) {
                let resown = self.sow(c, k).is_ok();
                self.msg(
                    format!("Your hands: {}{}", m.to_lowercase(), if resown { ", and sow it again" } else { " (no seed left to sow again)" }),
                    MsgKind::Good,
                );
            }
        }
    }

    /// Put up the next stockade level or the shore battery, from the warehouse and your hold.
    pub fn build_defence(&mut self, island: usize, d: Defence) -> Result<String, String> {
        let cost = {
            let h = self.holding_mut(island).ok_or("Not your cove")?;
            defence_cost(d, h).ok_or("Already built")?
        };
        if !self.take_from_cove(island, &cost) {
            return Err(format!("Need: {}", crate::items::cost_str(&cost)));
        }
        let h = self.holding_mut(island).unwrap();
        let m = match d {
            Defence::Stockade => {
                h.stockade += 1;
                if h.stockade == 1 {
                    "A pine stockade goes up round the warehouse: raiders will take less, and take longer about it"
                } else {
                    "The stockade is rebuilt in hardwood and iron: raiders will get away with little"
                }
            }
            Defence::Battery => {
                h.battery = true;
                "Two guns are dug in above the dock: they'll fire on raiders ashore while there's powder in the warehouse"
            }
        };
        self.xp(Skill::Shipwrighting, 30);
        Ok(m.into())
    }

    // ---------------------------------------------------------------- refits

    /// Have your cove's shipwrights do the next level of a refit to the ship you sail in.
    pub fn refit(&mut self, island: usize, r: Refit) -> Result<String, String> {
        if self.pstate != PlayerState::Docked(DockSite::Cove(island)) {
            return Err("Bring her in to your cove for a refit".into());
        }
        let s = self.player_ship().ok_or("No ship")?;
        let cost = refit_cost(s, r).ok_or(format!("She's had all the {} she can take", r.name().to_lowercase()))?;
        if !self.take_from_cove(island, &cost) {
            return Err(format!("Need: {}", crate::items::cost_str(&cost)));
        }
        let pid = self.player;
        let s = self.ship_mut(pid).unwrap();
        let before = s.max_hull();
        s.refits[r.idx()] += 1;
        let lvl = s.refits[r.idx()];
        // new planking is sound planking
        s.hull_hp += s.max_hull() - before;
        let name = s.name.clone();
        self.xp(Skill::Shipwrighting, 40 * lvl as u32);
        Ok(format!("Your shipwrights give the {} {} (level {}): {}", name, r.name().to_lowercase(), lvl, r.what()))
    }

    // ---------------------------------------------------------------- raids

    pub(crate) fn estate_tick(&mut self) {
        self.ensure_holdings();
        self.hands_farm_tick();
        self.raids_tick();
        self.fleet_tick();
    }

    fn raids_tick(&mut self) {
        let now = self.tick;
        // raids whose ship is gone, or that have taken too long, are off
        let give_up = self.estate.cfg.give_up;
        let raids = std::mem::take(&mut self.estate.raids);
        for r in raids {
            let ok = self.ship(r.ship).map(|s| s.alive && s.sinking.is_none() && s.band == r.band && s.faction == Faction::Pirate).unwrap_or(false)
                && self.holding(r.island).is_some();
            if !ok {
                continue;
            }
            if r.landed.is_none() && now > r.started + give_up {
                continue;
            }
            self.estate.raids.push(r);
        }
        // new raids
        if self.estate.raid_cd > 0 {
            self.estate.raid_cd -= 1;
        } else {
            self.estate.raid_cd = self.estate.cfg.raid_every;
            self.plan_raid();
        }
        // raiders ashore
        for k in (0..self.estate.raids.len()).rev() {
            let r = self.estate.raids[k].clone();
            let Some((at, hull0)) = r.landed else { continue };
            let isl = self.terrain.islands[r.island].clone();
            let dock = v2(isl.dock.0 as f32 + 0.5, isl.dock.1 as f32 + 0.5);
            let (stockade, battery) = self.holding(r.island).map(|h| (h.stockade, h.battery)).unwrap_or((0, false));
            // the battery fires on them while there's powder
            if battery && now.is_multiple_of(BATTERY_EVERY) {
                let has_powder = self.cove_mut(r.island).map(|c| c.warehouse.take(Item::Powder, 1) == 1).unwrap_or(false);
                if has_powder {
                    if let Some(si) = self.ship_idx(r.ship) {
                        let pid = self.player;
                        let s = &mut self.ships[si];
                        s.hull_hp -= BATTERY_DMG;
                        s.last_hit_tick = now;
                        if pid != 0 {
                            s.last_hit_by = Some(pid);
                        }
                        let c = s.center();
                        self.events.push(Event::Splash { pos: c });
                        self.events.push(Event::Float { pos: c, text: "battery!".into(), color: 0xffc070 });
                        if self.ships[si].hull_hp <= 0.0 {
                            self.begin_sinking(si);
                        }
                    }
                }
            }
            let Some(raider) = self.ship(r.ship).cloned() else { continue };
            // driven off: their ship knocked about, or yours (or a consort) at the dock
            let mut fleet = self.estate.fleet.clone();
            fleet.push(self.player);
            let defended = fleet
                .iter()
                .filter_map(|&id| self.ship(id))
                .any(|s| !s.is_longboat() && !s.derelict && s.alive && s.sinking.is_none() && s.center().dist(dock) < self.estate.cfg.defend_r);
            if raider.hull_hp < hull0 * 0.8 || defended {
                self.estate.raids.remove(k);
                let band = self.band(r.band).map(|b| b.name.clone()).unwrap_or("The raiders".into());
                self.msg(format!("{} are driven off from {}: they row back to the {} empty-handed", band, isl.name, raider.name), MsgKind::Good);
                self.events.push(Event::Float { pos: dock, text: "driven off!".into(), color: 0x9ae07a });
                continue;
            }
            let ticks = self.estate.cfg.landing_ticks + self.estate.cfg.landing_ticks * stockade as u64 / 2;
            if now >= at + ticks {
                self.estate.raids.remove(k);
                self.loot_cove(&r);
            }
        }
    }

    /// Maybe send a band to raid one of your coves: one whose ship is patrolling within range.
    fn plan_raid(&mut self) {
        let now = self.tick;
        let cfg = self.estate.cfg.clone();
        let mut order: Vec<usize> = self.estate.holdings.iter().filter(|h| now >= h.claimed + cfg.grace).map(|h| h.island).collect();
        if order.is_empty() || !self.raid_rng.chance(cfg.raid_chance) {
            return;
        }
        let start = self.raid_rng.range_i(0, order.len() as i32 - 1) as usize;
        order.rotate_left(start);
        for island in order {
            if self.estate.raids.iter().any(|r| r.island == island) || self.afterlife.contested(island) {
                continue;
            }
            let c = self.terrain.islands[island].center;
            let pick = self
                .bands
                .iter()
                .filter(|b| b.settled && b.stage() == crate::pirates::Stage::Patrol && !self.estate.raids.iter().any(|r| r.band == b.id))
                .filter_map(|b| self.ship(b.flagship()).map(|s| (b.id, s.id, s.center().dist(c))))
                .filter(|x| x.2 < cfg.raid_range)
                .min_by(|a, b| a.2.partial_cmp(&b.2).unwrap());
            if let Some((band, ship, _)) = pick {
                self.estate.raids.push(Raid { band, ship, island, started: now, landed: None });
                let bn = self.band(band).map(|b| b.name.clone()).unwrap_or_default();
                let sn = self.ship(ship).map(|s| s.name.clone()).unwrap_or_default();
                self.msg(format!("Word from {}: {}'s {} is standing in to raid your cove!", self.terrain.islands[island].name, bn, sn), MsgKind::Bad);
                return;
            }
        }
    }

    /// A band ship on a raid: sail in to the cove's dock and lie there while they're ashore.
    /// None if she isn't raiding.
    pub(crate) fn raider_plan(&mut self, si: usize, ai: &mut Ai) -> Option<Plan> {
        let id = self.ships[si].id;
        let k = self.estate.raids.iter().position(|r| r.ship == id)?;
        let island = self.estate.raids[k].island;
        let dock = self.terrain.islands[island].dock;
        let mut plan = Plan { steer: None, sail: 0, ammo: Ammo::Round, fire_at: None, board: None };
        if self.estate.raids[k].landed.is_some() {
            return Some(plan);
        }
        if self.arrived(si, dock, 5.0) {
            let hull = self.ships[si].hull_hp;
            self.estate.raids[k].landed = Some((self.tick, hull));
            ai.goal = None;
            ai.path.clear();
            let name = self.terrain.islands[island].name.clone();
            let sn = self.ships[si].name.clone();
            self.msg(format!("The {} has come in to {}: her boats are landing raiders at your cove!", sn, name), MsgKind::Bad);
            let c = self.ships[si].center();
            self.events.push(Event::Float { pos: c, text: "raiders ashore!".into(), color: 0xff7060 });
            return Some(plan);
        }
        plan.steer = self.follow_path(si, ai, dock).or(Some(v2(dock.0 as f32 + 0.5, dock.1 as f32 + 0.5)));
        plan.sail = 2;
        Some(plan)
    }

    /// The raiders row off: half the warehouse (less behind a stockade), the ripe crops (the rest
    /// trampled) and any ship of yours lying moored at the cove.
    fn loot_cove(&mut self, r: &Raid) {
        let Some(ri) = self.ship_idx(r.ship) else { return };
        let island = r.island;
        let name = self.terrain.islands[island].name.clone();
        let dock = {
            let d = self.terrain.islands[island].dock;
            v2(d.0 as f32 + 0.5, d.1 as f32 + 0.5)
        };
        let stockade = self.holding(island).map(|h| h.stockade).unwrap_or(0);
        let share = self.estate.cfg.loot_share * loot_factor(stockade);
        let mut took: Vec<(Item, u32)> = Vec::new();
        // the warehouse, best goods first, as much as the hold takes
        let mut goods: Vec<(Item, u32)> = self.coves.iter().find(|c| c.island == island).map(|c| c.warehouse.iter().collect()).unwrap_or_default();
        goods.sort_by(|a, b| b.0.npc_value().partial_cmp(&a.0.npc_value()).unwrap());
        for (item, q) in goods {
            let want = (q as f32 * share).ceil() as u32;
            let got = self.ships[ri].stow(item, want);
            if got > 0 {
                self.cove_mut(island).unwrap().warehouse.take(item, got);
                took.push((item, got));
            }
        }
        // the fields
        let now = self.tick;
        let mut crops = 0;
        let mut trampled = 0;
        let fields: Vec<(usize, Crop, bool)> = self
            .holding(island)
            .map(|h| h.fields.iter().enumerate().filter(|(_, f)| f.sown.is_some()).map(|(k, f)| (k, f.crop, f.ripe(now))).collect())
            .unwrap_or_default();
        for (k, crop, ripe) in fields {
            if ripe {
                let (_, n) = self.crop_terms(island, crop);
                crops += self.ships[ri].stow(crop.item(), n);
                self.holding_mut(island).unwrap().fields[k].sown = None;
            } else if self.raid_rng.chance(0.5) {
                self.holding_mut(island).unwrap().fields[k].sown = None;
                trampled += 1;
            }
        }
        // ships of yours lying at the cove, not crewed or sailing with you
        let prizes: Vec<u32> = self
            .ships
            .iter()
            .filter(|s| s.faction == Faction::Player && s.derelict && s.alive && s.sinking.is_none() && !s.is_longboat() && s.center().dist(dock) < 10.0)
            .map(|s| s.id)
            .collect();
        let mut lost = Vec::new();
        for p in prizes {
            if let Some(n) = self.ship(p).map(|s| s.name.clone()) {
                lost.push(n);
            }
            if let Some(pi) = self.ship_idx(p) {
                self.ships[pi].faction = Faction::Pirate;
                self.ships[pi].crew = self.ships[pi].crew.max(1.0);
            }
            self.band_takes_prize(r.ship, p, 0.0);
        }
        if let Some(h) = self.holding_mut(island) {
            h.raided += 1;
        }
        let rn = self.ships[ri].name.clone();
        let mut parts = Vec::new();
        if !took.is_empty() {
            parts.push(took.iter().map(|(i, n)| format!("{} {}", n, i.name().to_lowercase())).collect::<Vec<_>>().join(", "));
        }
        if crops > 0 {
            parts.push(format!("{} from the fields", crops));
        }
        if trampled > 0 {
            parts.push(format!("{} field{} trampled", trampled, if trampled == 1 { "" } else { "s" }));
        }
        for n in &lost {
            parts.push(format!("the {}", n));
        }
        let what = if parts.is_empty() { "nothing worth having".to_string() } else { parts.join("; ") };
        self.msg(format!("Raiders from the {} sacked your cove at {}: {}. The loot's in her hold.", rn, name, what), MsgKind::Bad);
        self.events.push(Event::Float { pos: dock, text: "sacked!".into(), color: 0xff6050 });
    }

    // ---------------------------------------------------------------- fleet

    /// Your consorts that are still afloat and yours.
    pub fn consorts(&self) -> Vec<&Ship> {
        self.estate.fleet.iter().filter_map(|&id| self.ship(id)).collect()
    }

    /// Whether this ship sails in your fleet: your own, or one of your consorts.
    pub(crate) fn in_fleet(&self, id: u32) -> bool {
        id == self.player || self.estate.fleet.contains(&id)
    }

    /// Bring a ship of yours lying derelict alongside into your fleet as a consort.
    pub fn join_fleet(&mut self) -> Result<String, String> {
        let ti = self.adjacent_own_prize().ok_or("No ship of yours alongside to join your fleet")?;
        if self.estate.fleet.len() >= CONSORTS_MAX {
            return Err(format!("Your fleet is full: {} ships at most, yours and {} consorts", FLEET_MAX, CONSORTS_MAX));
        }
        let mate = self.random_captain();
        let s = &mut self.ships[ti];
        s.derelict = false;
        s.crew = s.crew.max(1.0);
        s.sail = 0;
        s.captain = mate.clone();
        let (id, name, kind) = (s.id, s.name.clone(), s.spec().name);
        self.ais.retain(|a| a.ship != id);
        self.ais.push(Ai::new(id, Role::Consort));
        self.estate.fleet.push(id);
        self.xp(Skill::Command, 20);
        Ok(format!("The {} {} joins your fleet under {}. Keep food in her hold: her hands eat as yours do.", kind, name, mate))
    }

    /// Switch the consorts between following you and guarding your nearest cove.
    pub fn fleet_order_toggle(&mut self) -> String {
        if self.estate.fleet.is_empty() {
            return "You've no consorts to give orders to".into();
        }
        let here = self.player_ship().map(|s| s.center());
        self.estate.order = match self.estate.order {
            FleetOrder::Follow => {
                let near = here.and_then(|p| {
                    self.coves
                        .iter()
                        .map(|c| c.island)
                        .min_by(|&a, &b| self.terrain.islands[a].center.dist(p).partial_cmp(&self.terrain.islands[b].center.dist(p)).unwrap())
                });
                match near {
                    Some(i) => FleetOrder::Guard(i),
                    None => {
                        let m = "You've no cove for them to guard";
                        self.msg(m, MsgKind::Warn);
                        return m.into();
                    }
                }
            }
            FleetOrder::Guard(_) => FleetOrder::Follow,
        };
        let m = match self.estate.order {
            FleetOrder::Follow => "Your consorts form up on you".to_string(),
            FleetOrder::Guard(i) => format!("Your consorts make for {} to guard your cove", self.terrain.islands[i].name),
        };
        for a in self.ais.iter_mut().filter(|a| a.role == Role::Consort) {
            a.goal = None;
            a.path.clear();
        }
        self.msg(m.clone(), MsgKind::Info);
        m
    }

    /// Shift your flag to a consort alongside: she becomes your ship, and yours (unless it's the
    /// longboat) takes her place in the fleet. True if there was one.
    pub(crate) fn shift_flag(&mut self) -> bool {
        let Some(p) = self.player_ship().cloned() else { return false };
        let Some(ci) = self.ships.iter().position(|t| self.estate.fleet.contains(&t.id) && World::adjacent(&p, t) && t.alive && t.sinking.is_none()) else {
            return false;
        };
        let cid = self.ships[ci].id;
        self.estate.fleet.retain(|&x| x != cid);
        self.ais.retain(|a| a.ship != cid);
        let mate = self.ships[ci].captain.clone();
        self.ships[ci].captain = self.captain.name.clone();
        self.player = cid;
        let name = self.ships[ci].name.clone();
        let kind = self.ships[ci].spec().name;
        if let Some(pi) = self.ship_idx(p.id) {
            if p.is_longboat() {
                self.ships[pi].alive = false;
            } else {
                self.ships[pi].captain = mate;
                self.ships[pi].sail = 0;
                self.ais.push(Ai::new(p.id, Role::Consort));
                self.estate.fleet.push(p.id);
            }
        }
        self.msg(format!("You shift your flag to the {} ({})", name, kind), MsgKind::Good);
        true
    }

    fn fleet_tick(&mut self) {
        // lost: sunk, sinking, taken, or the crew gone
        let fleet = std::mem::take(&mut self.estate.fleet);
        for id in fleet {
            let ok = id != self.player && self.ship(id).map(|s| s.alive && s.sinking.is_none() && s.faction == Faction::Player && !s.derelict).unwrap_or(false);
            if ok {
                self.estate.fleet.push(id);
            } else {
                self.ais.retain(|a| !(a.ship == id && a.role == Role::Consort));
                if let Some(s) = self.ship(id) {
                    if s.alive && s.sinking.is_none() && s.faction != Faction::Player {
                        let n = s.name.clone();
                        self.msg(format!("Your consort the {} is taken!", n), MsgKind::Bad);
                    }
                }
            }
        }
        if let FleetOrder::Guard(i) = self.estate.order {
            if self.holding(i).is_none() {
                self.estate.order = FleetOrder::Follow;
            }
        }
        // in port, hands sign on freely for consorts lying close by (feeding them is what costs)
        if let PlayerState::Docked(_) = self.pstate {
            if let Some(pc) = self.player_ship().map(|s| s.center()) {
                for id in self.estate.fleet.clone() {
                    if let Some(s) = self.ship_mut(id) {
                        if s.center().dist(pc) < 25.0 {
                            s.crew = s.spec().crew;
                        }
                    }
                }
            }
        }
        // upkeep: each consort's hands eat from her own hold; starving hands desert
        if !self.tick.is_multiple_of(UPKEEP_EVERY) {
            return;
        }
        for id in self.estate.fleet.clone() {
            let Some(si) = self.ship_idx(id) else { continue };
            let need = (self.ships[si].crew / HANDS_PER_RATION).ceil() as u32;
            let mut got = 0;
            for &(item, _) in &crate::crew::FOODS {
                got += self.ships[si].hold.take(item, need - got);
                if got >= need {
                    break;
                }
            }
            let s = &mut self.ships[si];
            if got >= need {
                s.fed = true;
                continue;
            }
            let was_fed = s.fed;
            s.fed = false;
            let desert = ((need - got) as f32).max(1.0).min(s.crew);
            s.crew -= desert;
            let name = s.name.clone();
            if s.crew < 0.5 {
                s.crew = 0.0;
                s.derelict = true;
                s.sail = 0;
                self.msg(format!("The last starving hands of your consort the {} take to the boats. She lies derelict.", name), MsgKind::Bad);
            } else if was_fed {
                self.msg(format!("Your consort the {} is out of food: her hands are going hungry, and some desert", name), MsgKind::Warn);
            }
        }
    }

    /// A consort's brain: fight what fights the fleet, then keep station on you or lie off the cove.
    pub(crate) fn think_consort(&mut self, si: usize, ai: &mut Ai) -> Plan {
        let mut plan = Plan::under(0);
        let me = self.ships[si].clone();
        let c = me.center();
        let slot = self.estate.fleet.iter().position(|&x| x == me.id).unwrap_or(0) + 1;
        let guard = match self.estate.order {
            FleetOrder::Guard(i) => Some(i),
            FleetOrder::Follow => None,
        };
        let mut ours = self.estate.fleet.clone();
        ours.push(self.player);
        // keep or drop the target
        self.keep_target(si, ai, CONSORT_LEASH, true);
        if ai.target.is_none() && self.attackable(&me) {
            // the nearest of whoever's after the fleet, shot by it, raiding a cove of yours, or
            // a pirate off the cove she's guarding
            let guard_c = guard.map(|i| self.terrain.islands[i].center);
            let now = self.tick;
            let threat = self.pick_target(si, 0.0, |t, d, _| {
                let at_us = self.ais.iter().any(|a| a.ship == t.id && a.target.map(|x| ours.contains(&x)).unwrap_or(false));
                let hit_by_us = t.last_hit_by.map(|x| ours.contains(&x)).unwrap_or(false) && now.saturating_sub(t.last_hit_tick) < 80;
                let raiding = self.estate.raids.iter().any(|r| r.ship == t.id);
                let near_cove = guard_c.map(|g| t.faction == Faction::Pirate && t.center().dist(g) < 25.0).unwrap_or(false);
                !t.is_longboat() && (at_us || hit_by_us || raiding || near_cove) && (d < 16.0 || guard.is_some() && d < 30.0)
            });
            if let Some(t) = threat {
                ai.target = Some(t);
                ai.goal = None;
                ai.path.clear();
            }
        }
        if let Some(t) = ai.target {
            let doc = self.doctrine(si, ai.role);
            return self.engage(si, t, doc);
        }
        if let Some(i) = guard {
            // lie off the cove's dock
            let dock = self.terrain.islands[i].dock;
            if !self.arrived(si, dock, 4.0 + slot as f32 * 2.0) {
                plan.steer = self.follow_path(si, ai, dock).or(Some(v2(dock.0 as f32 + 0.5, dock.1 as f32 + 0.5)));
                plan.sail = 2;
            }
            return plan;
        }
        // keep station off your quarter, like a band's escorts on their flagship
        let Some(l) = self.player_ship().cloned() else { return plan };
        let d_lead = l.center().dist(c);
        if d_lead > 90.0 {
            // too far to follow (the courier took you): wait here for you to come back
            return plan;
        }
        let station = World::station_off(&l, slot);
        let d = station.dist(c);
        let stopped = l.sail == 0 || l.is_longboat() || !matches!(self.pstate, PlayerState::Sailing);
        if d > 14.0 {
            let goal = (station.x as i32, station.y as i32);
            plan.steer = self.follow_path(si, ai, goal).or(Some(station));
            plan.sail = 2;
        } else if d > 2.0 && !(stopped && d < 5.0) {
            plan.steer = Some(station);
            plan.sail = if d > 5.0 { 2 } else { 1 };
        } else {
            plan.steer = Some(c + l.facing.vec() * 4.0);
            plan.sail = if stopped { 0 } else { l.sail.min(1) };
        }
        plan
    }
}
