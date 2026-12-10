//! The Crown stores and the privateer companies that keep them supplied.
//!
//! - **The stores.** Every Crown hub keeps real stock of the goods its general store, yard and
//!   garrison use (`SupplyConfig::stock`): timber, cordage, sailcloth, tar, iron, guns, powder,
//!   shot and food. The hub uses some every day, the general store draws on it for what it
//!   sells you, and the privateer companies buy hull materials out of it. What you pay the store
//!   goes into it. Nothing is conjured: when a good runs out, the store is out.
//! - **Crown orders.** When a good falls under `low` of its usual level, the Crown posts an order
//!   for it at that hub (dock tab 8), paying `bump` over the odds because it's short. You can fill
//!   it from your storage or your moored hold, and the hub's privateer company is tasked with it
//!   too: one of its ships sails to where the good is got (an island with a deposit of it, or
//!   another Crown hub), lies off to load, and brings it home. Whoever delivers first is paid.
//! - **Privateer companies.** Each hub has one company sailing under a Crown letter of marque. It
//!   has a few ships laid up in the hub (`fleet`); they put to sea for a job and lay up again when
//!   they're back. Lose one and the company lays a new keel at the hub, buying the materials out of
//!   the store (which runs the store low, and so posts more orders). Its ships are real ships: a
//!   supply run carries its cargo in the hold, and they can be sunk or taken.
//! - **Wars.** A company can declare war on a pirate band (one with a real ship that holds an island
//!   near its hub, one with a Crown bounty on it, or one that sank a company ship), and a band can declare war on
//!   a company whose ships pass its waters. War takes in the band's allies. Company ships and
//!   bands fight only when at war; a company at war sends warships to hunt the band, and the band's
//!   fleet takes company ships wherever it meets them. Wars lapse after `war_ticks` unless renewed.
//!   You can declare war on a company yourself at any hub (tab 8), and buy peace back with a tribute.
//!
//! The stores and companies roll their own dice (`CrownSupply::rng`), so they never shift the rest
//! of the world's. The stock and the hulls on the companies' slips are plain data, read through
//! `World::store_stock` and `World::privateer_hulls`, for whatever draws the hubs.

use crate::ai::{Ai, Leash, Plan, Role};
use crate::clock::DAY_TICKS;
use crate::items::{cost_str, Inv, Item};
use crate::ship::{Faction, HullKind, Ship};
use crate::terrain::IslandKind;
use crate::world::{build_cost, DockSite, MsgKind, PlayerState, World};
use sg_engine::math::{Dir8, Vec2};
use sg_engine::rng::Rng;

/// Tuning for the stores and the companies. Times are in sim ticks (0.6 s each).
#[derive(Clone, Debug)]
pub struct SupplyConfig {
    /// Every good a Crown store keeps: (good, its usual level, the share of that the hub uses a day).
    pub stock: Vec<(Item, u32, f32)>,
    /// The Crown posts an order for a good when its stock falls under this share of its usual level.
    pub low: f32,
    /// How far over the odds a Crown order pays, for a good that's run short.
    pub bump: f32,
    /// Ticks between the stores' and companies' rounds (drawing stock, posting, tasking ships).
    pub think_every: u64,
    /// Ticks a supply ship lies off its source loading.
    pub load_ticks: u32,
    /// Ticks between lots of hull materials a company buys from the store, and the most in a lot.
    pub buy_every: u64,
    pub buy_lot: u32,
    /// The ships a company keeps, in the order it builds them.
    pub fleet: Vec<HullKind>,
    /// What it has at the start of the game (laid up in its hub).
    pub start_fleet: Vec<HullKind>,
    /// A company with more credit than `expand_credit` builds on past `fleet`: these, in order,
    /// up to `max_fleet` ships in all.
    pub expand: Vec<HullKind>,
    pub expand_credit: f32,
    pub max_fleet: usize,
    /// The Crown's retainer: credit paid to each company a day.
    pub retainer: f32,
    /// How far into debt with the store a company may buy.
    pub credit_floor: f32,
    /// Ticks between rolls for war, and the chances: a company on a band near its hub (doubled
    /// for a band with a Crown bounty on it), and a band on the nearest company.
    pub war_every: u64,
    pub declare_chance: f32,
    pub raid_chance: f32,
    /// Bands whose island is closer to a hub than this are that hub's company's business.
    pub war_radius: f32,
    /// A war lapses this long after it was declared (or last renewed by a ship lost).
    pub war_ticks: u64,
    /// How far a company warship sees an enemy.
    pub hunt_sight: f32,
    /// How long a sortie against you lasts, and the wait before the next one.
    pub sortie_ticks: u64,
    /// What a company takes to make peace with you.
    pub peace_tribute: Vec<(Item, u32)>,
    /// How far from its hub a supply ship will go for a good dug or cut on an island.
    pub source_range: f32,
}

impl Default for SupplyConfig {
    fn default() -> Self {
        SupplyConfig {
            stock: vec![
                (Item::Pine, 120, 0.15),
                (Item::Hardwood, 60, 0.10),
                (Item::Hemp, 60, 0.15),
                (Item::Rope, 40, 0.12),
                (Item::Canvas, 30, 0.12),
                (Item::Tar, 20, 0.10),
                (Item::Iron, 50, 0.10),
                (Item::Cannon, 12, 0.05),
                (Item::Powder, 80, 0.15),
                (Item::RoundShot, 60, 0.12),
                (Item::Salt, 30, 0.12),
                (Item::Rations, 60, 0.18),
                (Item::Rum, 40, 0.15),
                (Item::Fish, 50, 0.20),
                (Item::Grain, 40, 0.15),
            ],
            low: 0.4,
            bump: 0.15,
            think_every: 10,
            load_ticks: 25,
            buy_every: 20,
            buy_lot: 6,
            fleet: vec![HullKind::Lugger, HullKind::Sloop, HullKind::Schooner],
            start_fleet: vec![HullKind::Lugger, HullKind::Sloop],
            expand: vec![HullKind::Lugger, HullKind::Brigantine],
            expand_credit: 1000.0,
            max_fleet: 5,
            retainer: 200.0,
            credit_floor: 400.0,
            war_every: DAY_TICKS / 4,
            declare_chance: 0.3,
            raid_chance: 0.1,
            war_radius: 120.0,
            war_ticks: DAY_TICKS * 2,
            hunt_sight: 16.0,
            sortie_ticks: DAY_TICKS / 3,
            peace_tribute: vec![(Item::Powder, 20), (Item::Rum, 10), (Item::Iron, 10)],
            source_range: 200.0,
        }
    }
}

impl SupplyConfig {
    /// A good's usual level in a store (0 if the stores don't keep it).
    pub fn par(&self, item: Item) -> u32 {
        self.stock.iter().find(|s| s.0 == item).map(|s| s.1).unwrap_or(0)
    }

    /// Ticks a hull spends on a company's slip once its materials are all in.
    pub fn slip_ticks(&self, kind: HullKind) -> u64 {
        // (her `slip_quarter_days` in `ship::HULLS`)
        DAY_TICKS * kind.spec().slip_quarter_days / 4
    }
}

/// A Crown order for a good a store has run short of.
#[derive(Clone, Debug)]
pub struct Order {
    pub id: u32,
    pub hub: usize,
    pub item: Item,
    /// How many the Crown wants, and how many have come in.
    pub qty: u32,
    pub filled: u32,
    pub posted: u64,
    /// The company ship sent for it (0: none yet).
    pub runner: u32,
}

impl Order {
    pub fn left(&self) -> u32 {
        self.qty.saturating_sub(self.filled)
    }
}

/// The leg of a supply run a ship is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Leg {
    Outbound,
    /// Lying off the source, loading (ticks left).
    Loading(u32),
    Homebound,
}

/// What a company ship is doing.
#[derive(Clone, Debug, PartialEq)]
pub enum Task {
    /// Laid up in the hub, or sailing home to lay up.
    Idle,
    /// Fetching a good for a Crown order: `source` is the island it's got at, `carried` what's in
    /// her hold for the Crown once she's loaded.
    Supply { order: u32, item: Item, source: usize, carried: u32, leg: Leg },
    /// Hunting a band the company is at war with.
    Hunt { band: u32, until: u64 },
    /// Hunting you (the company is at war with you).
    HuntYou { until: u64 },
}

/// One of a company's ships. `ship` is her id at sea, 0 while she's laid up in the hub.
#[derive(Clone, Debug)]
pub struct CompanyShip {
    pub kind: HullKind,
    pub name: String,
    pub captain: String,
    pub ship: u32,
    pub task: Task,
}

/// A hull on a company's slip: materials bought from the store first, then time on the slip.
#[derive(Clone, Debug)]
pub struct Keel {
    pub kind: HullKind,
    pub name: String,
    /// (good, needed, bought so far), in `build_cost` order.
    pub bill: Vec<(Item, u32, u32)>,
    /// Ticks left on the slip once the materials are in.
    pub slip_left: u64,
}

impl Keel {
    pub fn materials_in(&self) -> bool {
        self.bill.iter().all(|b| b.2 >= b.1)
    }
    /// How far along she is, 0..1: the materials take her to 0.5, the slip time the rest.
    pub fn progress(&self, slip_total: u64) -> f32 {
        let need: u32 = self.bill.iter().map(|b| b.1).sum();
        let got: u32 = self.bill.iter().map(|b| b.2.min(b.1)).sum();
        let m = if need == 0 { 1.0 } else { got as f32 / need as f32 };
        if m < 1.0 {
            return 0.5 * m;
        }
        let s = 1.0 - self.slip_left as f32 / slip_total.max(1) as f32;
        0.5 + 0.5 * s.clamp(0.0, 1.0)
    }
}

/// A war between a company and a band.
#[derive(Clone, Debug)]
pub struct War {
    pub band: u32,
    pub since: u64,
    /// Who declared it: the band (raiding the company's ships) or the company.
    pub by_band: bool,
}

/// A privateer company of the Crown.
#[derive(Clone, Debug)]
pub struct Company {
    pub id: u32,
    pub name: String,
    pub color: u32,
    /// The hub it sails from and supplies.
    pub hub: usize,
    /// What the Crown owes it (or it owes the Crown, below zero), in the traders' reckoning of
    /// value. Never shown as a price.
    pub credit: f32,
    pub fleet: Vec<CompanyShip>,
    pub build: Option<Keel>,
    pub wars: Vec<War>,
    /// At war with you (you declared it), and when its next sortie against you may sail.
    pub at_war_with_you: bool,
    pub next_sortie: u64,
}

impl Company {
    pub fn at_war(&self, band: u32) -> bool {
        band != 0 && self.wars.iter().any(|w| w.band == band)
    }
    /// Ships at sea.
    pub fn afloat(&self) -> usize {
        self.fleet.iter().filter(|s| s.ship != 0).count()
    }
}

/// What the stores and companies have done this game (for tuning and the logs).
#[derive(Clone, Debug, Default)]
pub struct SupplyLog {
    pub orders: u32,
    pub filled_by_you: u32,
    pub runs: u32,
    pub delivered: u32,
    pub launched: u32,
    pub lost: u32,
    pub wars_declared: u32,
    pub wars_by_bands: u32,
    pub lapsed: u32,
}

#[derive(Clone, Debug)]
pub struct CrownSupply {
    pub cfg: SupplyConfig,
    /// Each hub's store, by hub.
    pub stores: Vec<Inv>,
    pub orders: Vec<Order>,
    pub companies: Vec<Company>,
    pub next_id: u32,
    pub rng: Rng,
    pub log: SupplyLog,
}

const COMPANIES: [(&str, u32); 4] =
    [("the Grey Pennant Company", 0x7fa8c8), ("the Merchant Adventurers of {}", 0xe3b341), ("the Sun Lions of {}", 0xc85a3a), ("the Ember Fleet", 0x8a4a8a)];
const PRIVATEER_NAMES: [&str; 16] = [
    "Letter of Marque",
    "Crown's Purveyor",
    "Steady Supply",
    "Quartermaster",
    "Good Provider",
    "Bonded Cargo",
    "King's Larder",
    "Salt and Steel",
    "Honest Measure",
    "Warrant",
    "Dutiful",
    "Commissary",
    "Tally Stick",
    "Fair Wind",
    "Ballast and Bread",
    "Crown Victualler",
];
const PRIVATEER_CAPTAINS: [&str; 10] = [
    "Capt. Elias Brook",
    "Capt. Ottilie Marsh",
    "Capt. Ben Corrie",
    "Capt. Ada Penhale",
    "Capt. Silas Wren",
    "Capt. Martha Lyle",
    "Capt. Jonah Tree",
    "Capt. Kezia Hollow",
    "Capt. Amos Reed",
    "Capt. Flora Dunn",
];

impl CrownSupply {
    /// The stores full (near enough) and a company at every hub, its first ships laid up.
    pub fn new(seed: u64, hub_names: &[String]) -> CrownSupply {
        let cfg = SupplyConfig::default();
        let mut rng = Rng::new(seed ^ 0xc0_5e11);
        let stores = hub_names
            .iter()
            .map(|_| {
                let mut inv = Inv::new();
                for &(item, par, _) in &cfg.stock {
                    inv.add(item, (par as f32 * rng.range_f(0.75, 1.0)).round() as u32);
                }
                inv
            })
            .collect();
        let mut companies = Vec::new();
        for (h, hub) in hub_names.iter().enumerate() {
            let (name, color) = COMPANIES[h % COMPANIES.len()];
            let fleet = cfg
                .start_fleet
                .iter()
                .map(|&kind| CompanyShip {
                    kind,
                    name: rng.pick(&PRIVATEER_NAMES).to_string(),
                    captain: rng.pick(&PRIVATEER_CAPTAINS).to_string(),
                    ship: 0,
                    task: Task::Idle,
                })
                .collect();
            companies.push(Company {
                id: h as u32 + 1,
                name: name.replace("{}", hub),
                color,
                hub: h,
                credit: 300.0,
                fleet,
                build: None,
                wars: Vec::new(),
                at_war_with_you: false,
                next_sortie: 0,
            });
        }
        CrownSupply { cfg, stores, orders: Vec::new(), next_id: 1, companies, rng, log: SupplyLog::default() }
    }

    pub fn company(&self, id: u32) -> Option<&Company> {
        self.companies.iter().find(|c| c.id == id)
    }

    /// The company of a hub.
    pub fn company_at(&self, hub: usize) -> Option<&Company> {
        self.companies.iter().find(|c| c.hub == hub)
    }

    /// Whether a company and a band are at war.
    pub fn at_war(&self, company: u32, band: u32) -> bool {
        self.company(company).map(|c| c.at_war(band)).unwrap_or(false)
    }

    pub fn at_war_with_you(&self, company: u32) -> bool {
        self.company(company).map(|c| c.at_war_with_you).unwrap_or(false)
    }

    /// The companies a band is at war with.
    pub fn enemies_of_band(&self, band: u32) -> Vec<u32> {
        self.companies.iter().filter(|c| c.at_war(band)).map(|c| c.id).collect()
    }

    /// The (company index, fleet slot) of a ship at sea.
    pub fn slot_of(&self, ship: u32) -> Option<(usize, usize)> {
        if ship == 0 {
            return None;
        }
        self.companies.iter().enumerate().find_map(|(ci, c)| c.fleet.iter().position(|s| s.ship == ship).map(|k| (ci, k)))
    }

    pub fn order(&self, id: u32) -> Option<&Order> {
        self.orders.iter().find(|o| o.id == id)
    }

    /// The open order for a good at a hub.
    pub fn order_for(&self, hub: usize, item: Item) -> Option<&Order> {
        self.orders.iter().find(|o| o.hub == hub && o.item == item)
    }

    /// Start (or renew) a war between a company and a band. Returns whether it's new.
    fn war(&mut self, company: u32, band: u32, now: u64, by_band: bool) -> bool {
        let Some(c) = self.companies.iter_mut().find(|c| c.id == company) else { return false };
        if let Some(w) = c.wars.iter_mut().find(|w| w.band == band) {
            w.since = now;
            return false;
        }
        c.wars.push(War { band, since: now, by_band });
        true
    }
}

/// The goods the general store draws from its stock to make each of its wares (`gear::WARES`).
/// The store's stock pays for what it sells you; your goods go into its stock.
pub fn ware_draw(make: crate::crafting::Make) -> Vec<(Item, u32)> {
    use crate::crafting::Make;
    use crate::forage::Thing;
    let n = match make {
        Make::Thing(_, n) => n as u32,
        _ => 1,
    };
    match make {
        Make::Thing(Thing::Goods(i), _) => vec![(i, n)],
        Make::Arrows(_) => vec![(Item::Pine, 1)],
        Make::Thing(Thing::Bow, _) => vec![(Item::Pine, 2 * n)],
        Make::Thing(Thing::Spear, _) => vec![(Item::Pine, n), (Item::Iron, n)],
        Make::Thing(Thing::IronAxe, _) => vec![(Item::Iron, 2 * n)],
        Make::Thing(Thing::Sword, _) => vec![(Item::Iron, 3 * n)],
        Make::Thing(Thing::Wheelbarrow, _) => vec![(Item::Pine, 3 * n)],
        Make::Thing(Thing::SaltedMeat, _) => vec![(Item::Fish, (n / 2).max(1)), (Item::Salt, (n / 4).max(1))],
        _ => Vec::new(),
    }
}

/// One line of the Crown orders board, for the dock tab.
#[derive(Clone, Debug)]
pub struct OrderRow {
    pub id: u32,
    pub item: Item,
    pub left: u32,
    /// What the Crown pays for the lot that's left, and for one unit.
    pub pay: Vec<(Item, u32)>,
    /// Who's been sent for it, if anyone: the ship's name and the company's.
    pub runner: Option<(String, String)>,
}

impl World {
    /// A store's stock, for drawing: (good, how many it holds, its usual level).
    pub fn store_stock(&self, hub: usize) -> Vec<(Item, u32, u32)> {
        let Some(inv) = self.crown.stores.get(hub) else { return Vec::new() };
        self.crown.cfg.stock.iter().map(|&(i, par, _)| (i, inv.get(i), par)).collect()
    }

    /// The hulls on the privateer companies' slips at a hub, for drawing: (hull, how far along, 0..1).
    pub fn privateer_hulls(&self, hub: usize) -> Vec<(HullKind, f32)> {
        self.crown
            .companies
            .iter()
            .filter(|c| c.hub == hub)
            .filter_map(|c| c.build.as_ref())
            .map(|k| (k.kind, k.progress(self.crown.cfg.slip_ticks(k.kind))))
            .collect()
    }

    /// The company a ship sails for (0: none). Only a privateer under Crown colours counts.
    pub fn company_of(&self, s: &Ship) -> u32 {
        if s.faction == Faction::Hunter {
            s.company
        } else {
            0
        }
    }

    /// Whether a company ship and another ship fight: company ships fight pirate bands they're at
    /// war with (and free pirates), and you if you're at war with them. Never each other, the
    /// Crown, merchants or bounty privateers.
    pub(crate) fn company_hostile(&self, a: &Ship, b: &Ship) -> bool {
        let (ca, cb) = (self.company_of(a), self.company_of(b));
        if ca != 0 && cb != 0 {
            return false;
        }
        let (c, o) = if ca != 0 { (ca, b) } else { (cb, a) };
        match o.faction {
            Faction::Pirate => o.band == 0 || self.crown.at_war(c, o.band),
            Faction::Player => self.crown.at_war_with_you(c),
            _ => false,
        }
    }

    /// What the Crown pays for `qty` of a good at a hub: its fair value there and `bump` over,
    /// in pearls and the rest in a common good (the hub's own, or pine).
    pub fn order_pay(&self, hub: usize, item: Item, qty: u32) -> Vec<(Item, u32)> {
        if qty == 0 {
            return Vec::new();
        }
        let b = &self.boards[hub];
        let total = b.value(item) * qty as f32 * (1.0 + self.crown.cfg.bump);
        let pv = b.value(Item::Pearl);
        let pearls = (total / pv).floor() as u32;
        let rest = total - pearls as f32 * pv;
        let common = b.local.iter().copied().chain([Item::Pine, Item::Iron]).find(|&i| i != item).unwrap_or(Item::Pine);
        let n = (rest / b.value(common)).ceil() as u32;
        let mut pay = Vec::new();
        if pearls > 0 {
            pay.push((Item::Pearl, pearls));
        }
        if n > 0 {
            pay.push((common, n));
        }
        pay
    }

    /// The Crown orders open at a hub, oldest first.
    pub fn order_board(&self, hub: usize) -> Vec<OrderRow> {
        self.crown
            .orders
            .iter()
            .filter(|o| o.hub == hub)
            .map(|o| {
                let runner = self.crown.slot_of(o.runner).map(|(ci, k)| {
                    let c = &self.crown.companies[ci];
                    (c.fleet[k].name.clone(), c.name.clone())
                });
                OrderRow { id: o.id, item: o.item, left: o.left(), pay: self.order_pay(hub, o.item, o.left()), runner }
            })
            .collect()
    }

    /// How many of a good you could hand over at a hub: hub storage and your moored hold.
    fn supply_have(&self, hub: usize, item: Item) -> u32 {
        let hold = self.moored(hub).map(|s| s.hold.get(item)).unwrap_or(0);
        self.captain.storage[hub].get(item) + hold
    }

    /// Fill a Crown order (as far as you can) from this hub's storage and then your moored hold.
    /// The Crown pays into this hub's storage.
    pub fn deliver_order(&mut self, id: u32) -> Result<String, String> {
        let PlayerState::Docked(DockSite::Hub(hub)) = self.pstate else {
            return Err("Crown orders are filled at a hub: dock there first".into());
        };
        let Some(o) = self.crown.order(id).cloned() else { return Err("That order's been filled".into()) };
        if o.hub != hub {
            return Err(format!("That order is for {}", self.terrain.hub_name(o.hub)));
        }
        let qty = o.left().min(self.supply_have(hub, o.item));
        if qty == 0 {
            return Err(format!("You've no {} in storage or your hold", o.item.name().to_lowercase()));
        }
        let got = self.captain.storage[hub].take(o.item, qty);
        if got < qty {
            let moored = self.moored(hub).map(|s| s.id);
            if let Some(s) = moored.and_then(|m| self.ship_mut(m)) {
                s.hold.take(o.item, qty - got);
            }
        }
        let pay = self.order_pay(hub, o.item, qty);
        for &(i, n) in &pay {
            self.captain.storage[hub].add(i, n);
        }
        self.crown.log.filled_by_you += 1;
        self.order_filled(id, qty);
        let text = format!(
            "You fill the Crown's order with {} {}. Paid into {} storage: {}",
            qty,
            o.item.name().to_lowercase(),
            self.terrain.hub_name(hub),
            cost_str(&pay).to_lowercase()
        );
        self.msg(text.clone(), MsgKind::Good);
        Ok(text)
    }

    /// Goods come in against an order: into the store, and the order closes once it's met.
    fn order_filled(&mut self, id: u32, qty: u32) {
        let Some(k) = self.crown.orders.iter().position(|o| o.id == id) else { return };
        let (hub, item) = (self.crown.orders[k].hub, self.crown.orders[k].item);
        self.crown.stores[hub].add(item, qty);
        self.crown.orders[k].filled += qty;
        if self.crown.orders[k].left() == 0 {
            self.crown.orders.remove(k);
        }
    }

    /// Declare war on a privateer company (at any hub). Its warships will hunt you at sea, and
    /// you can fight and board its ships.
    pub fn declare_war_on_company(&mut self, company: u32) -> Result<String, String> {
        if !matches!(self.pstate, PlayerState::Docked(DockSite::Hub(_))) {
            return Err("War on a company is declared at a Crown hub".into());
        }
        let Some(c) = self.crown.companies.iter_mut().find(|c| c.id == company) else { return Err("No such company".into()) };
        if c.at_war_with_you {
            return Err(format!("You're already at war with {}", c.name));
        }
        c.at_war_with_you = true;
        c.next_sortie = 0;
        let text = format!("You declare war on {}: their ships are fair game, and they'll come for you", c.name);
        self.msg(text.clone(), MsgKind::Warn);
        Ok(text)
    }

    /// Buy peace with a company you're at war with: its tribute, from this hub's storage.
    pub fn make_peace_with_company(&mut self, company: u32) -> Result<String, String> {
        let PlayerState::Docked(DockSite::Hub(hub)) = self.pstate else {
            return Err("Peace is made at a Crown hub".into());
        };
        let Some(ci) = self.crown.companies.iter().position(|c| c.id == company) else { return Err("No such company".into()) };
        if !self.crown.companies[ci].at_war_with_you {
            return Err(format!("You're not at war with {}", self.crown.companies[ci].name));
        }
        let tribute = self.crown.cfg.peace_tribute.clone();
        if !self.captain.storage[hub].pay(&tribute) {
            return Err(format!("{} want {} for peace, from this hub's storage", self.crown.companies[ci].name, cost_str(&tribute).to_lowercase()));
        }
        self.crown.companies[ci].at_war_with_you = false;
        let text = format!("You pay {} and make peace with {}", cost_str(&tribute).to_lowercase(), self.crown.companies[ci].name);
        self.msg(text.clone(), MsgKind::Good);
        Ok(text)
    }

    /// A company declares war on a band (and its allies). Used by the war rolls and tests.
    pub fn company_declares_war(&mut self, company: u32, band: u32) {
        self.start_war(company, band, false);
    }

    /// A band declares war on a company (and takes its allies in with it).
    pub fn band_declares_war(&mut self, band: u32, company: u32) {
        self.start_war(company, band, true);
    }

    fn start_war(&mut self, company: u32, band: u32, by_band: bool) {
        if self.band(band).is_none() || self.crown.company(company).is_none() {
            return;
        }
        let now = self.tick;
        let side = self.factions.side(band);
        let mut fresh = false;
        for b in side {
            if self.band(b).is_some() {
                fresh |= self.crown.war(company, b, now, by_band);
            }
        }
        if !fresh {
            return;
        }
        if by_band {
            self.crown.log.wars_by_bands += 1;
        } else {
            self.crown.log.wars_declared += 1;
        }
        let cname = self.crown.company(company).map(|c| c.name.clone()).unwrap_or_default();
        let bname = self.band(band).map(|b| b.name.clone()).unwrap_or_default();
        let hub = self.crown.company(company).map(|c| c.hub).unwrap_or(0);
        if self.hears_of(hub, self.band(band).map(|b| self.terrain.islands[b.home].center)) {
            let text = if by_band {
                format!("{} declare war on {}: they'll take the company's ships wherever they meet them", bname, cname)
            } else {
                format!("{} declare war on {} and send their warships out", cname, bname)
            };
            self.msg(text, MsgKind::Warn);
        }
    }

    /// Whether word of something at a hub (or out at `near`) reaches you: you're at that hub or
    /// sailing within a long way of either.
    fn hears_of(&self, hub: usize, near: Option<Vec2>) -> bool {
        if self.pstate == PlayerState::Docked(DockSite::Hub(hub)) {
            return true;
        }
        let at = self.terrain.islands[self.terrain.hubs[hub]].center;
        self.player_ship().map(|s| s.center().dist(at) < 90.0 || near.map(|n| s.center().dist(n) < 90.0).unwrap_or(false)).unwrap_or(false)
    }

    /// Where a hub's supply ship goes for a good: the nearest charted island with a deposit of it
    /// that no band holds (within `source_range`), else the nearest other Crown hub.
    fn supply_source(&self, hub: usize, item: Item) -> usize {
        let at = self.terrain.islands[self.terrain.hubs[hub]].center;
        let held: Vec<usize> = self.bands.iter().filter(|b| b.settled).map(|b| b.home).collect();
        let range = self.crown.cfg.source_range;
        let dug = (0..self.terrain.islands.len())
            .filter(|&k| {
                let isl = &self.terrain.islands[k];
                isl.kind != IslandKind::Hub
                    && self.charted(k)
                    && !held.contains(&k)
                    && isl.deposits.iter().any(|d| d.item == item)
                    && isl.center.dist(at) < range
            })
            .min_by(|&a, &b| self.terrain.islands[a].center.dist(at).partial_cmp(&self.terrain.islands[b].center.dist(at)).unwrap());
        if let Some(k) = dug {
            return k;
        }
        (0..self.terrain.hubs.len())
            .filter(|&h| h != hub)
            .map(|h| self.terrain.hubs[h])
            .min_by(|&a, &b| self.terrain.islands[a].center.dist(at).partial_cmp(&self.terrain.islands[b].center.dist(at)).unwrap())
            .unwrap_or(self.terrain.hubs[hub])
    }

    /// Put a laid-up company ship to sea from its hub. Returns her id.
    fn launch_privateer(&mut self, ci: usize, k: usize, task: Task) -> Option<u32> {
        let hub = self.crown.companies[ci].hub;
        let (kind, name, captain) = {
            let s = &self.crown.companies[ci].fleet[k];
            (s.kind, s.name.clone(), s.captain.clone())
        };
        // she puts out from a visitor's berth, clear of yours
        let h = &self.terrain.harbors[hub];
        let (near, facing) = (h.pier.1, h.facing);
        let dock = self.dock_tile(self.terrain.hub_dock(hub));
        let (pos, facing) = match self.visitor_berth(hub, 0, kind, near) {
            Some(t) => (t, facing),
            None => (self.find_spot(dock, kind, Dir8::S)?, Dir8::S),
        };
        let cid = self.crown.companies[ci].id;
        let id = self.spawn_ship(kind, Faction::Hunter, &name, &captain, pos, facing);
        self.outfit(id, crate::upgrades::Outfitter::Company);
        let s = self.ship_mut(id).unwrap();
        s.company = cid;
        s.hold = crate::pirates::magazine(kind);
        s.hold.add(Item::Rations, 6);
        s.sail = 1;
        let mut ai = Ai::new(id, Role::Privateer);
        ai.hub = hub;
        self.ais.push(ai);
        let slot = &mut self.crown.companies[ci].fleet[k];
        slot.ship = id;
        slot.task = task;
        Some(id)
    }

    /// The stores, the orders and the companies: run every tick, acting every `think_every`.
    pub(crate) fn crown_supply_tick(&mut self) {
        self.crown_fixup();
        self.fleet_losses();
        let every = self.crown.cfg.think_every.max(1);
        if self.tick % every == 0 {
            self.stores_draw(every);
            self.post_orders();
            self.task_ships();
        }
        let buy = self.crown.cfg.buy_every.max(1);
        if self.tick % buy == 0 {
            self.yards_tick(buy);
        }
        if self.tick % DAY_TICKS == 0 {
            let r = self.crown.cfg.retainer;
            for c in &mut self.crown.companies {
                c.credit += r;
            }
        }
        let wars = self.crown.cfg.war_every.max(1);
        if self.tick > 0 && self.tick % wars == 0 {
            self.war_roll();
        }
    }

    /// A save from before the stores (or a world whose hubs changed) gets stores and companies
    /// made fresh, and no store is missing a hub.
    fn crown_fixup(&mut self) {
        let n = self.terrain.hubs.len();
        if self.crown.stores.len() != n || self.crown.companies.is_empty() {
            let names: Vec<String> = (0..n).map(|h| self.terrain.hub_name(h).to_string()).collect();
            let fresh = CrownSupply::new(self.terrain.atlas.seed, &names);
            if self.crown.stores.len() != n {
                self.crown.stores = fresh.stores;
                self.crown.orders.clear();
            }
            if self.crown.companies.is_empty() {
                self.crown.companies = fresh.companies;
            }
        }
    }

    /// Company ships that have been sunk or taken: out of the fleet, the order they were on open
    /// again, and the company at war with whoever did it.
    fn fleet_losses(&mut self) {
        let mut lost = Vec::new();
        for (ci, c) in self.crown.companies.iter().enumerate() {
            for (k, s) in c.fleet.iter().enumerate() {
                if s.ship == 0 {
                    continue;
                }
                let gone = match self.ship(s.ship) {
                    Some(sh) => !sh.alive || sh.sinking.is_some() || sh.faction != Faction::Hunter || sh.company != c.id,
                    None => true,
                };
                if gone {
                    lost.push((ci, k));
                }
            }
        }
        for &(ci, k) in lost.iter().rev() {
            let slot = self.crown.companies[ci].fleet.remove(k);
            let cid = self.crown.companies[ci].id;
            self.crown.log.lost += 1;
            for o in &mut self.crown.orders {
                if o.runner == slot.ship {
                    o.runner = 0;
                }
            }
            let (by, at, taken) = match self.ship(slot.ship) {
                Some(sh) => (sh.last_hit_by, sh.center(), sh.faction != Faction::Hunter),
                None => (None, Vec2::default(), false),
            };
            if let Some(sh) = self.ship_mut(slot.ship) {
                if sh.faction != Faction::Hunter {
                    sh.company = 0;
                }
            }
            let band = by.and_then(|b| self.ship(b)).map(|b| b.band).unwrap_or(0);
            if band != 0 {
                self.start_war(cid, band, false);
            }
            let near = self.player_ship().map(|p| p.center().dist(at) < 60.0).unwrap_or(false);
            if near {
                let cname = self.crown.companies[ci].name.clone();
                let how = if taken { "is taken" } else { "goes down" };
                self.msg(format!("The {} of {} {}", slot.name, cname, how), MsgKind::Info);
            }
        }
    }

    /// The hubs use their stock: each good by its share of its usual level a day.
    fn stores_draw(&mut self, ticks: u64) {
        let day = ticks as f32 / DAY_TICKS as f32;
        let stock = self.crown.cfg.stock.clone();
        for h in 0..self.crown.stores.len() {
            for &(item, par, use_share) in &stock {
                let n = self.crown.rng.round_stochastic(par as f32 * use_share * day);
                self.crown.stores[h].take(item, n);
            }
        }
    }

    /// Post an order for any good under `low` of its usual level, and close orders the stock has
    /// recovered past (by other means).
    fn post_orders(&mut self) {
        let stock = self.crown.cfg.stock.clone();
        let low = self.crown.cfg.low;
        let now = self.tick;
        // goods that are back up to their usual level don't need an order
        let stores = &self.crown.stores;
        let par = |i: Item| stock.iter().find(|s| s.0 == i).map(|s| s.1).unwrap_or(0);
        self.crown.orders.retain(|o| stores[o.hub].get(o.item) < par(o.item));
        for h in 0..self.crown.stores.len() {
            for &(item, par, _) in &stock {
                let have = self.crown.stores[h].get(item);
                if (have as f32) >= par as f32 * low || self.crown.order_for(h, item).is_some() {
                    continue;
                }
                let id = self.crown.next_id;
                self.crown.next_id += 1;
                let qty = par - have;
                self.crown.orders.push(Order { id, hub: h, item, qty, filled: 0, posted: now, runner: 0 });
                self.crown.log.orders += 1;
                if self.hears_of(h, None) {
                    let pay = self.order_pay(h, item, qty);
                    self.msg(
                        format!(
                            "{} is short of {}: the Crown posts for {} at over the odds ({}). Its privateers are tasked to fetch it.",
                            self.terrain.hub_name(h),
                            item.name().to_lowercase(),
                            qty,
                            cost_str(&pay).to_lowercase()
                        ),
                        MsgKind::Info,
                    );
                }
            }
        }
    }

    /// Send laid-up company ships out: for the hub's open orders, against bands the company is at
    /// war with, and after you if you're at war with it.
    fn task_ships(&mut self) {
        let now = self.tick;
        for ci in 0..self.crown.companies.len() {
            let hub = self.crown.companies[ci].hub;
            // supply runs: the best carrier laid up for each open order with nobody on it
            // (one run fetches every open order that's got at the same place)
            let c = &self.crown.companies[ci];
            let at_war = !c.wars.is_empty() || c.at_war_with_you;
            let open: Vec<(u32, Item)> = self.crown.orders.iter().filter(|o| o.hub == hub && o.left() > 0).map(|o| (o.id, o.item)).collect();
            for (id, item) in open {
                if self.crown.order(id).map(|o| o.runner != 0).unwrap_or(true) {
                    continue;
                }
                // a company at war keeps its best warship back for the fighting (if it has another)
                let idle = self.crown.companies[ci].fleet.iter().filter(|s| s.ship == 0).count();
                let keep = if at_war && idle > 1 { self.idle_ship(ci, true) } else { None };
                let Some(k) = self.idle_ship_but(ci, false, keep) else { break };
                let source = self.supply_source(hub, item);
                let task = Task::Supply { order: id, item, source, carried: 0, leg: Leg::Outbound };
                if let Some(ship) = self.launch_privateer(ci, k, task) {
                    let same: Vec<u32> = self
                        .crown
                        .orders
                        .iter()
                        .filter(|o| o.hub == hub && o.runner == 0 && o.left() > 0)
                        .filter(|o| o.id == id || self.supply_source(hub, o.item) == source)
                        .map(|o| o.id)
                        .collect();
                    for o in self.crown.orders.iter_mut().filter(|o| same.contains(&o.id)) {
                        o.runner = ship;
                    }
                    self.crown.log.runs += 1;
                }
            }
            // wars: one warship after each enemy band nobody's hunting
            let wars: Vec<u32> = self.crown.companies[ci].wars.iter().map(|w| w.band).collect();
            for band in wars {
                if self.band(band).map(|b| !b.settled).unwrap_or(true) {
                    continue;
                }
                let hunted = self.crown.companies[ci].fleet.iter().any(|s| matches!(s.task, Task::Hunt { band: b, .. } if b == band));
                if hunted {
                    continue;
                }
                let Some(k) = self.idle_ship(ci, true) else { break };
                let until = now + self.crown.cfg.war_ticks;
                self.launch_privateer(ci, k, Task::Hunt { band, until });
            }
            // you: a sortie when you're at sea and it's time
            let c = &self.crown.companies[ci];
            if c.at_war_with_you && now >= c.next_sortie && self.player_ship().map(|s| !s.is_longboat()).unwrap_or(false) && self.pstate == PlayerState::Sailing
            {
                let hunting = c.fleet.iter().any(|s| matches!(s.task, Task::HuntYou { .. }));
                if !hunting {
                    if let Some(k) = self.idle_ship(ci, true) {
                        let until = now + self.crown.cfg.sortie_ticks;
                        if self.launch_privateer(ci, k, Task::HuntYou { until }).is_some() {
                            self.crown.companies[ci].next_sortie = until + self.crown.cfg.sortie_ticks;
                        }
                    }
                }
            }
        }
    }

    /// A laid-up ship for a job: a carrier (luggers first, then the biggest hold) or a warship
    /// (the most guns; never a lugger).
    fn idle_ship(&self, ci: usize, warship: bool) -> Option<usize> {
        self.idle_ship_but(ci, warship, None)
    }

    /// `idle_ship`, leaving one ship out.
    fn idle_ship_but(&self, ci: usize, warship: bool, keep: Option<usize>) -> Option<usize> {
        let fleet = &self.crown.companies[ci].fleet;
        let idle = (0..fleet.len()).filter(|&k| fleet[k].ship == 0 && Some(k) != keep);
        if warship {
            idle.filter(|&k| fleet[k].kind.spec().warship).max_by_key(|&k| (fleet[k].kind.spec().guns, std::cmp::Reverse(k)))
        } else {
            idle.max_by_key(|&k| (!fleet[k].kind.spec().warship, fleet[k].kind.spec().hold, std::cmp::Reverse(k)))
        }
    }

    /// The companies' slips: lay a keel for a ship the fleet's short of, buy its materials out
    /// of the store a lot at a time, then let it grow on the slip and launch it.
    fn yards_tick(&mut self, ticks: u64) {
        let cfg = self.crown.cfg.clone();
        for ci in 0..self.crown.companies.len() {
            let hub = self.crown.companies[ci].hub;
            if self.crown.companies[ci].build.is_none() {
                let want = self.missing_hull(ci);
                if let Some(kind) = want {
                    let name = self.crown.rng.pick(&PRIVATEER_NAMES).to_string();
                    let bill = build_cost(kind).into_iter().map(|(i, n)| (i, n, 0)).collect();
                    self.crown.companies[ci].build = Some(Keel { kind, name, bill, slip_left: cfg.slip_ticks(kind) });
                }
                continue;
            }
            let keel = self.crown.companies[ci].build.clone().unwrap();
            if !keel.materials_in() {
                let Some(j) = keel.bill.iter().position(|b| b.2 < b.1) else { continue };
                let (item, need, got) = keel.bill[j];
                let n = cfg.buy_lot.min(need - got).min(self.crown.stores[hub].get(item));
                if n == 0 {
                    continue;
                }
                let cost = self.boards[hub].value(item) * n as f32;
                if self.crown.companies[ci].credit - cost < -cfg.credit_floor {
                    continue;
                }
                self.crown.stores[hub].take(item, n);
                let c = &mut self.crown.companies[ci];
                c.credit -= cost;
                c.build.as_mut().unwrap().bill[j].2 += n;
                continue;
            }
            let k = self.crown.companies[ci].build.as_mut().unwrap();
            k.slip_left = k.slip_left.saturating_sub(ticks);
            if k.slip_left > 0 {
                continue;
            }
            let k = self.crown.companies[ci].build.take().unwrap();
            let captain = self.crown.rng.pick(&PRIVATEER_CAPTAINS).to_string();
            let cname = self.crown.companies[ci].name.clone();
            self.crown.companies[ci].fleet.push(CompanyShip { kind: k.kind, name: k.name.clone(), captain, ship: 0, task: Task::Idle });
            self.crown.log.launched += 1;
            if self.hears_of(hub, None) {
                self.msg(format!("{} launch the {}, a {}, off their slip at {}", cname, k.name, k.kind.spec().name, self.terrain.hub_name(hub)), MsgKind::Info);
            }
        }
    }

    /// The first hull in the company's wanted fleet it hasn't got (with more once it's rich).
    fn missing_hull(&self, ci: usize) -> Option<HullKind> {
        let fleet = &self.crown.companies[ci].fleet;
        let mut have: Vec<HullKind> = fleet.iter().map(|s| s.kind).collect();
        let cfg = &self.crown.cfg;
        let rich = self.crown.companies[ci].credit > cfg.expand_credit;
        let wanted = cfg.fleet.iter().chain(cfg.expand.iter().filter(|_| rich)).take(cfg.max_fleet);
        for &want in wanted {
            if let Some(p) = have.iter().position(|&h| h == want) {
                have.remove(p);
            } else {
                return Some(want);
            }
        }
        None
    }

    /// Wars come and go: old wars lapse, wars on finished bands end, and the companies and bands
    /// roll to declare new ones.
    fn war_roll(&mut self) {
        let now = self.tick;
        let lapse = self.crown.cfg.war_ticks;
        let live: Vec<u32> = self.bands.iter().map(|b| b.id).collect();
        for c in &mut self.crown.companies {
            let before = c.wars.len();
            c.wars.retain(|w| live.contains(&w.band) && now < w.since + lapse);
            self.crown.log.lapsed += (before - c.wars.len()) as u32;
        }
        let cfg = self.crown.cfg.clone();
        // companies on bands near their hub, or with a bounty on them
        for ci in 0..self.crown.companies.len() {
            let roll = self.crown.rng.f32();
            let (cid, hub) = (self.crown.companies[ci].id, self.crown.companies[ci].hub);
            if self.crown.companies[ci].wars.len() >= 2 || !self.crown.companies[ci].fleet.iter().any(|s| s.kind.spec().warship) {
                continue;
            }
            let at = self.terrain.islands[self.terrain.hubs[hub]].center;
            let target = self
                .bands
                .iter()
                // (a band still in its little rig is no threat to the Crown's trade yet)
                .filter(|b| b.settled && !self.crown.companies[ci].at_war(b.id))
                .filter(|b| self.outpost.bounty_on(b.id).is_some() || b.members.iter().any(|m| self.ship_tier(m.ship) >= 1))
                .map(|b| (b.id, self.terrain.islands[b.home].center.dist(at), self.outpost.bounty_on(b.id).is_some()))
                .filter(|&(_, d, bounty)| d < cfg.war_radius || bounty)
                .min_by(|a, b| (!a.2, a.1).partial_cmp(&(!b.2, b.1)).unwrap());
            if let Some((band, _, bounty)) = target {
                let p = if bounty { cfg.declare_chance * 2.0 } else { cfg.declare_chance };
                if roll < p {
                    self.start_war(cid, band, false);
                }
            }
        }
        // bands with a real ship on the company nearest their island
        let bands: Vec<(u32, usize)> =
            self.bands.iter().filter(|b| b.settled && b.members.iter().any(|m| self.ship_tier(m.ship) >= 1)).map(|b| (b.id, b.home)).collect();
        for (band, home) in bands {
            let roll = self.crown.rng.f32();
            if !self.crown.enemies_of_band(band).is_empty() {
                continue;
            }
            let at = self.terrain.islands[home].center;
            let near = self
                .crown
                .companies
                .iter()
                .map(|c| (c.id, self.terrain.islands[self.terrain.hubs[c.hub]].center.dist(at)))
                .filter(|&(_, d)| d < cfg.war_radius)
                .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
            if let Some((cid, _)) = near {
                if roll < cfg.raid_chance {
                    self.start_war(cid, band, true);
                }
            }
        }
    }

    /// A company ship's captain: fight what's hostile (warships go looking; luggers only answer
    /// fire), then get on with the job: a supply run, a hunt, or home to lay up.
    pub(crate) fn think_privateer(&mut self, si: usize, ai: &mut Ai) -> Plan {
        let mut plan = Plan::under(2);
        let me = self.ships[si].clone();
        let c = me.center();
        let Some((ci, k)) = self.crown.slot_of(me.id) else {
            // no company owns her any more: stand down
            self.ships[si].alive = false;
            plan.sail = 0;
            return plan;
        };
        let hub = self.crown.companies[ci].hub;
        let task = self.crown.companies[ci].fleet[k].task.clone();
        let warship = me.kind.spec().warship;
        let sight = self.crown.cfg.hunt_sight;
        // keep a target while it's afloat, hostile and in reach
        let leash = Leash { range: sight * 1.5, patience: 0, strict: true, forget_route: true };
        self.keep_target(si, ai, leash, true);
        if ai.target.is_none() {
            // warships go looking; anyone answers fire
            ai.target = self.pick_target(si, 30.0, |t, d, shot_us| !t.is_longboat() && (shot_us || (warship && d < sight)));
        }
        // a lugger on a run doesn't stand and fight: she cracks on and only fires as she goes
        if let Some(t) = ai.target.filter(|_| warship) {
            let doc = self.doctrine(si, ai.role);
            return self.engage(si, t, doc);
        }
        let home = self.terrain.hub_dock(hub);
        let task = match task {
            Task::Supply { order, item, source, carried, leg } => {
                let dock = self.terrain.islands[source].dock;
                match leg {
                    Leg::Outbound => {
                        if self.arrived(si, dock, 6.0) {
                            plan.sail = 0;
                            Task::Supply { order, item, source, carried, leg: Leg::Loading(self.crown.cfg.load_ticks) }
                        } else {
                            plan.steer = self.follow_path(si, ai, dock);
                            plan.sail = 2;
                            Task::Supply { order, item, source, carried, leg }
                        }
                    }
                    Leg::Loading(n) if n > 1 => {
                        plan.sail = 0;
                        Task::Supply { order, item, source, carried, leg: Leg::Loading(n - 1) }
                    }
                    Leg::Loading(_) => {
                        // loaded: as much of every order she's running as her hold will take
                        let lots: Vec<(Item, u32)> = self.crown.orders.iter().filter(|o| o.runner == me.id).map(|o| (o.item, o.left())).collect();
                        let mut n = 0;
                        for (good, want) in lots {
                            let room = self.ships[si].hold_free() / good.weight().max(1);
                            let take = want.min(room);
                            self.ships[si].hold.add(good, take);
                            n += take;
                        }
                        plan.sail = 1;
                        Task::Supply { order, item, source, carried: n, leg: Leg::Homebound }
                    }
                    Leg::Homebound => {
                        if self.arrived(si, home, 5.0) || self.harbor_at(c) == Some(hub) {
                            self.supply_delivered(si, ci);
                            self.lay_up(si, ci, k);
                            plan.sail = 0;
                            return plan;
                        }
                        plan.steer = self.follow_path(si, ai, home);
                        plan.sail = 2;
                        Task::Supply { order, item, source, carried, leg }
                    }
                }
            }
            Task::Hunt { band, until } => {
                let on = self.tick < until && self.crown.companies[ci].at_war(band) && self.band(band).map(|b| b.settled).unwrap_or(false);
                if on {
                    let island = self.band(band).unwrap().home;
                    (plan.steer, plan.sail) = self.sweep_island(si, ai, band, island, |w| w.crown.rng.f32());
                    Task::Hunt { band, until }
                } else {
                    self.home_or_lay_up(si, ai, ci, k, hub, &mut plan);
                    return plan;
                }
            }
            Task::HuntYou { until } => {
                let on = self.tick < until && self.crown.companies[ci].at_war_with_you;
                match self.player_ship().map(|p| p.center()).filter(|p| on && p.dist(c) < 150.0) {
                    Some(p) => {
                        plan.steer = self.follow_path(si, ai, (p.x as i32, p.y as i32));
                        Task::HuntYou { until }
                    }
                    None => {
                        self.home_or_lay_up(si, ai, ci, k, hub, &mut plan);
                        return plan;
                    }
                }
            }
            Task::Idle => {
                self.home_or_lay_up(si, ai, ci, k, hub, &mut plan);
                return plan;
            }
        };
        self.crown.companies[ci].fleet[k].task = task;
        plan
    }

    /// Sail home, and lay up once in the harbor.
    fn home_or_lay_up(&mut self, si: usize, ai: &mut Ai, ci: usize, k: usize, hub: usize, plan: &mut Plan) {
        let home = self.terrain.hub_dock(hub);
        self.crown.companies[ci].fleet[k].task = Task::Idle;
        if self.arrived(si, home, 5.0) || self.harbor_at(self.ships[si].center()) == Some(hub) {
            self.lay_up(si, ci, k);
            plan.sail = 0;
            return;
        }
        ai.target = None;
        plan.steer = self.follow_path(si, ai, home);
        plan.sail = 1;
    }

    /// She's home: off the sea and laid up in the hub (patched and stored while she lies there).
    fn lay_up(&mut self, si: usize, ci: usize, k: usize) {
        self.ships[si].alive = false;
        let slot = &mut self.crown.companies[ci].fleet[k];
        slot.ship = 0;
        slot.task = Task::Idle;
    }

    /// A supply ship is home: everything in her hold the store keeps, past her own magazine and
    /// victuals, goes into the store. What answers an open order is paid over the odds; the rest
    /// (an order filled while she was out, powder she didn't burn) at its plain worth.
    fn supply_delivered(&mut self, si: usize, ci: usize) {
        let hub = self.crown.companies[ci].hub;
        let me = self.ships[si].id;
        let mut own = crate::pirates::magazine(self.ships[si].kind);
        own.add(Item::Rations, 6);
        let stock: Vec<Item> = self.crown.cfg.stock.iter().map(|s| s.0).collect();
        let bump = self.crown.cfg.bump;
        let (mut pay, mut total) = (0.0, 0);
        let mut brought = Vec::new();
        for item in stock {
            let n = self.ships[si].hold.get(item).saturating_sub(own.get(item));
            if n == 0 {
                continue;
            }
            self.ships[si].hold.take(item, n);
            let worth = self.boards[hub].value(item);
            // against this hub's open order for it (hers, or nobody's)
            let order = self.crown.orders.iter().find(|o| o.hub == hub && o.item == item && (o.runner == me || o.runner == 0)).map(|o| (o.id, o.left()));
            let against = order.map(|o| o.1.min(n)).unwrap_or(0);
            if let Some((id, _)) = order {
                self.order_filled(id, against);
            }
            self.crown.stores[hub].add(item, n - against);
            pay += worth * n as f32 + worth * against as f32 * bump;
            total += n;
            brought.push((item, n));
        }
        for o in &mut self.crown.orders {
            if o.runner == me {
                o.runner = 0;
            }
        }
        self.crown.companies[ci].credit += pay;
        self.crown.log.delivered += total;
        if total > 0 && self.pstate == PlayerState::Docked(DockSite::Hub(hub)) {
            let cname = self.crown.companies[ci].name.clone();
            self.msg(format!("{} bring in {} for the Crown store", cname, cost_str(&brought).to_lowercase()), MsgKind::Info);
        }
    }

    /// The general store sells you something: does its stock run to it?
    pub(crate) fn store_can_make(&self, hub: usize, draw: &[(Item, u32)]) -> Result<(), String> {
        let Some(inv) = self.crown.stores.get(hub) else { return Ok(()) };
        let short: Vec<String> = draw.iter().filter(|&&(i, n)| inv.get(i) < n).map(|&(i, _)| i.name().to_lowercase()).collect();
        if short.is_empty() {
            Ok(())
        } else {
            Err(format!("\"We're out of {}. The Crown's posted for more: check the orders board (tab 8)\"", short.join(" and ")))
        }
    }

    /// The general store makes a sale: its stock pays out, and what you paid goes into it.
    pub(crate) fn store_sale(&mut self, hub: usize, draw: &[(Item, u32)], paid: &[(Item, u32)]) {
        let Some(inv) = self.crown.stores.get_mut(hub) else { return };
        for &(i, n) in draw {
            inv.take(i, n);
        }
        for &(i, n) in paid {
            inv.add(i, n);
        }
    }

    /// Whether a ship is a company ship at war with you (you may board her).
    pub fn company_foe(&self, s: &Ship) -> bool {
        let c = self.company_of(s);
        c != 0 && self.crown.at_war_with_you(c)
    }

    /// Where a hub is, for messages and tests.
    pub fn hub_center(&self, hub: usize) -> Vec2 {
        self.terrain.islands[self.terrain.hubs[hub]].center
    }
}

impl World {
    /// Debug and tools: put a company's first laid-up ship to sea near `at` (its first warship if
    /// `warship`), hunting you if the company is at war with you, else heading home. Returns her id.
    pub fn debug_privateer_near(&mut self, company: u32, at: Vec2, warship: bool) -> Option<u32> {
        let ci = self.crown.companies.iter().position(|c| c.id == company)?;
        let k = self.idle_ship(ci, warship).or_else(|| self.idle_ship(ci, false))?;
        let task = if self.crown.companies[ci].at_war_with_you { Task::HuntYou { until: self.tick + self.crown.cfg.sortie_ticks } } else { Task::Idle };
        let id = self.launch_privateer(ci, k, task)?;
        let kind = self.ship(id)?.kind;
        let tile = self.find_spot_ignoring(crate::ship::tile_of(at), kind, Dir8::S, id)?;
        let s = self.ship_mut(id)?;
        s.pos = tile;
        s.prev_pos = tile;
        Some(id)
    }
}
