//! The Crown bounty outpost, and the captain's log of where they've been.
//!
//! - **The log.** Sail within sight of an island (`OutpostConfig::sight` past its shore) once
//!   its fog has lifted and its coordinates go into your log. The Crown hubs are known from the
//!   start. The chart shows only what you've logged: names, goods, owners and pirate holds;
//!   everything else is unexplored.
//! - **Posting a bounty.** Every Crown hub has a bounty outpost (dock tab 7). It lists the
//!   pirate-held islands you've logged. Pick one and put up the stake (provisions and powder,
//!   paid from that hub's storage), and the outpost hires a squadron of **Crown privateers**
//!   (`Faction::Hunter`) who muster in the harbor, sail out to the island and fight the band
//!   that holds it. You can only post on an island you've been to: the outpost needs your
//!   coordinates.
//! - **The purse.** When the band is finished, by anyone, the Crown pays out into the storage of
//!   the hub where you posted: the whole purse if your own guns finished them, the informant's
//!   share otherwise. The purse is set when you post, by the band's fleet (bigger hulls pay
//!   more). There is no money in Saltgrave, so it's paid in goods.
//! - **Lost hunters.** If every privateer is sunk the bounty stands: finish the band yourself
//!   for the full purse, or post again on the same island to hire another squadron for another
//!   stake.
//!
//! The outpost rolls its own dice (`Outpost::rng`), so it never shifts the rest of the world's.

use crate::ai::{Ai, Leash, Plan, Role};
use crate::items::Item;
use crate::ship::{Faction, HullKind};
use crate::terrain::IslandKind;
use crate::world::{DockSite, MsgKind, PlayerState, World};
use sg_engine::math::{Dir8, Vec2};
use sg_engine::rng::Rng;

/// Tuning for the outpost and the log. Times are in sim ticks (0.6 s each).
#[derive(Clone, Debug)]
pub struct OutpostConfig {
    /// An island is logged once you're within this far of its shore (world units, ~10 m).
    pub sight: f32,
    /// The stake for each privateer hired: their provisions, powder and wages.
    pub stake_per_hunter: Vec<(Item, u32)>,
    /// Most privateers in one squadron (the squadron is one more than the band's fleet).
    pub max_hunters: usize,
    /// Most bounties open at once.
    pub max_open: usize,
    /// The purse for each share of the band's strength (small rig 1, medium 3, large 8 shares).
    pub purse_per_share: Vec<(Item, u32)>,
    /// Shares a band ship counts for, by tier.
    pub shares: [u32; 3],
    /// The fewest shares a purse is ever worth, however small the band (so a bounty on a lone
    /// cutter still pays more than the privateers' stake).
    pub min_shares: u32,
    /// Share of the purse you get when someone else finishes the band (the informant's share).
    pub informant_share: f32,
    /// How far a privateer can see a ship of the band it's hunting.
    pub hunt_sight: f32,
}

impl Default for OutpostConfig {
    fn default() -> Self {
        OutpostConfig {
            sight: 12.0,
            stake_per_hunter: vec![(Item::Rations, 4), (Item::Rum, 4), (Item::Powder, 10)],
            max_hunters: 4,
            max_open: 3,
            purse_per_share: vec![(Item::Pearl, 1), (Item::Iron, 4), (Item::Hardwood, 4)],
            shares: [1, 3, 8],
            min_shares: 3,
            informant_share: 0.5,
            hunt_sight: 16.0,
        }
    }
}

/// A bounty posted on a band's island.
#[derive(Clone, Debug)]
pub struct Bounty {
    pub id: u32,
    /// The band it's on, and the island they hold.
    pub band: u32,
    pub band_name: String,
    pub island: usize,
    /// The hub it was posted at (the purse is paid into that hub's storage).
    pub hub: usize,
    pub posted: u64,
    /// What the Crown pays when the band is finished (all of it if you finish them).
    pub purse: Vec<(Item, u32)>,
    /// The privateers hired for it (ship ids, sunk or not).
    pub hunters: Vec<u32>,
}

/// A bounty that's been paid out (or lapsed), for the outpost's board.
#[derive(Clone, Debug)]
pub struct Settled {
    pub band_name: String,
    pub island: usize,
    pub by_you: bool,
    pub paid: Vec<(Item, u32)>,
    pub tick: u64,
}

/// One line of the outpost's board: a pirate hold you've logged.
#[derive(Clone, Debug)]
pub struct HoldRow {
    pub island: usize,
    pub band: u32,
    pub band_name: String,
    pub coords: String,
    /// Ships in the band's fleet, and its flagship's hull.
    pub ships: usize,
    pub flagship: HullKind,
    /// The open bounty on it, if any, and how many of its privateers are still afloat.
    pub bounty: Option<u32>,
    pub hunters_afloat: usize,
    /// What posting (or re-hiring) would cost, and what the purse would be.
    pub stake: Vec<(Item, u32)>,
    pub purse: Vec<(Item, u32)>,
}

#[derive(Clone, Debug)]
pub struct Outpost {
    pub cfg: OutpostConfig,
    /// Islands whose coordinates are in your log (by island index).
    pub logged: Vec<bool>,
    pub bounties: Vec<Bounty>,
    pub settled: Vec<Settled>,
    /// Bands finished this tick, and whether you finished them (filled by `member_lost`).
    pub(crate) finished: Vec<(u32, bool)>,
    pub(crate) next_id: u32,
    pub rng: Rng,
}

impl Outpost {
    pub fn new(seed: u64, islands: usize) -> Outpost {
        Outpost {
            cfg: OutpostConfig::default(),
            logged: vec![false; islands],
            bounties: Vec::new(),
            settled: Vec::new(),
            finished: Vec::new(),
            next_id: 1,
            rng: Rng::new(seed ^ 0xb0_0e7e),
        }
    }

    pub fn bounty_on(&self, band: u32) -> Option<&Bounty> {
        self.bounties.iter().find(|b| b.band == band)
    }

    /// The bounty a privateer was hired for.
    pub fn hired_for(&self, ship: u32) -> Option<&Bounty> {
        self.bounties.iter().find(|b| b.hunters.contains(&ship))
    }
}

const HUNTER_NAMES: [&str; 12] = [
    "Crown's Reckoning",
    "Writ of Marque",
    "Lawful Prize",
    "King's Hound",
    "Assize",
    "Long Arm",
    "Hangman's Warrant",
    "Due Process",
    "Gallows Bird",
    "Magistrate",
    "Red Seal",
    "Sheriff of the Shoals",
];
const HUNTER_CAPTAINS: [&str; 8] = [
    "Capt. Aldous Gray",
    "Capt. Joan Marlow",
    "Capt. Hal Fenner",
    "Capt. Isobel Crake",
    "Capt. Ned Ashby",
    "Capt. Rosa Venn",
    "Capt. Tobias Hart",
    "Capt. Maud Kell",
];

/// Multiply a bill of goods.
fn times(bill: &[(Item, u32)], n: u32) -> Vec<(Item, u32)> {
    bill.iter().map(|&(i, q)| (i, q * n)).filter(|&(_, q)| q > 0).collect()
}

impl World {
    /// Map coordinates for a point on the chart, as a navigator would log them (north up; one
    /// minute of arc is one world unit, ~10 m). Every captain's chart agrees on them.
    pub fn coords(&self, p: Vec2) -> String {
        let c = self.terrain.center();
        // the Crown's heart sits at 14°N 62°W; north is up the chart, east to the right
        let lat = 14.0 * 60.0 - (p.y - c.y);
        let lon = 62.0 * 60.0 - (p.x - c.x);
        let f = |m: f32, pos: char, neg: char| {
            let h = if m >= 0.0 { pos } else { neg };
            let m = m.abs().round() as i32;
            format!("{}°{:02}'{}", m / 60, m % 60, h)
        };
        format!("{} {}", f(lat, 'N', 'S'), f(lon, 'W', 'E'))
    }

    /// Whether this island's coordinates are in your log.
    pub fn logged(&self, island: usize) -> bool {
        self.outpost.logged.get(island).copied().unwrap_or(false)
    }

    /// The islands worth logging: hubs, the starter isles and anything claimable.
    fn loggable(&self, island: usize) -> bool {
        let k = self.terrain.islands[island].kind;
        k == IslandKind::Hub || k == IslandKind::Starter || k.claimable()
    }

    /// Log every island you're within sight of (and the hubs, which every chart has).
    fn log_tick(&mut self) {
        if self.outpost.logged.len() != self.terrain.islands.len() {
            self.outpost.logged.resize(self.terrain.islands.len(), false);
        }
        for &h in &self.terrain.hubs {
            self.outpost.logged[h] = true;
        }
        let here = match self.pstate {
            PlayerState::Docked(DockSite::Cove(i)) => Some(self.terrain.islands[i].center),
            _ => self.player_ship().map(|s| s.center()),
        };
        let Some(here) = here else { return };
        let sight = self.outpost.cfg.sight;
        let mut new = Vec::new();
        for k in 0..self.terrain.islands.len() {
            if self.outpost.logged[k] || !self.loggable(k) || !self.charted(k) {
                continue;
            }
            let isl = &self.terrain.islands[k];
            if isl.center.dist(here) <= isl.radius + sight {
                new.push(k);
            }
        }
        for k in new {
            self.outpost.logged[k] = true;
            let isl = &self.terrain.islands[k];
            let (name, at) = (isl.name.clone(), isl.center);
            let hold = self.bands.iter().find(|b| b.settled && b.home == k).map(|b| b.name.clone());
            let text = match hold {
                Some(b) => format!("Logged {} at {}. {} hold it: you can post a bounty at any Crown outpost.", name, self.coords(at), b),
                None => format!("Logged {} at {}", name, self.coords(at)),
            };
            self.msg(text, MsgKind::Info);
        }
    }

    /// Log an island by hand (tests and tools).
    pub fn log_island(&mut self, island: usize) {
        if island < self.outpost.logged.len() {
            self.outpost.logged[island] = true;
        }
    }

    /// How many privateers a squadron against this band needs, and what they'd sail.
    fn squadron_for(&self, band: u32) -> (usize, HullKind) {
        let Some(b) = self.band(band) else { return (0, HullKind::Sloop) };
        let n = (b.members.len() + 1).min(self.outpost.cfg.max_hunters);
        let top = b.members.iter().map(|m| self.ship_tier(m.ship)).max().unwrap_or(0);
        let kind = match top {
            0 => HullKind::Sloop,
            1 => HullKind::Brigantine,
            _ => HullKind::Frigate,
        };
        (n, kind)
    }

    /// The purse for a band, by its fleet as it stands.
    fn purse_for(&self, band: u32) -> Vec<(Item, u32)> {
        let Some(b) = self.band(band) else { return Vec::new() };
        let cfg = &self.outpost.cfg;
        let shares: u32 = b.members.iter().map(|m| cfg.shares[self.ship_tier(m.ship).min(2) as usize]).sum();
        let mut purse = times(&cfg.purse_per_share, shares.max(cfg.min_shares).max(1));
        let big = b.members.iter().filter(|m| self.ship_tier(m.ship) >= 2).count() as u32;
        if big > 0 {
            purse.push((Item::Cannon, big));
        }
        purse
    }

    /// The outpost's board: every pirate hold whose island you've logged, nearest the hub first.
    pub fn bounty_board(&self, hub: usize) -> Vec<HoldRow> {
        let at = self.terrain.islands[self.terrain.hubs[hub]].center;
        let mut rows: Vec<HoldRow> = self
            .bands
            .iter()
            .filter(|b| b.settled && self.logged(b.home))
            .map(|b| {
                let bounty = self.outpost.bounty_on(b.id);
                let afloat = bounty.map(|x| x.hunters.iter().filter(|&&h| self.hunter_afloat(h)).count()).unwrap_or(0);
                let (n, _) = self.squadron_for(b.id);
                HoldRow {
                    island: b.home,
                    band: b.id,
                    band_name: b.name.clone(),
                    coords: self.coords(self.terrain.islands[b.home].center),
                    ships: b.members.len(),
                    flagship: self.ship(b.flagship()).map(|s| s.kind).unwrap_or(HullKind::Cutter),
                    bounty: bounty.map(|x| x.id),
                    hunters_afloat: afloat,
                    stake: times(&self.outpost.cfg.stake_per_hunter, n as u32),
                    purse: bounty.map(|x| x.purse.clone()).unwrap_or_else(|| self.purse_for(b.id)),
                }
            })
            .collect();
        rows.sort_by(|a, b| {
            let da = self.terrain.islands[a.island].center.dist(at);
            let db = self.terrain.islands[b.island].center.dist(at);
            da.partial_cmp(&db).unwrap()
        });
        rows
    }

    /// Pirate holds out there whose coordinates you haven't got (the outpost can't act on them).
    pub fn unlogged_holds(&self) -> usize {
        self.bands.iter().filter(|b| b.settled && !self.logged(b.home)).count()
    }

    fn hunter_afloat(&self, id: u32) -> bool {
        self.ship(id).map(|s| s.alive && s.sinking.is_none() && s.faction == Faction::Hunter).unwrap_or(false)
    }

    /// Post a bounty on the band holding `island`, from the outpost at the hub you're docked at.
    /// Posting again on an island whose privateers have all been sunk hires a fresh squadron.
    pub fn post_bounty(&mut self, island: usize) -> Result<String, String> {
        let PlayerState::Docked(DockSite::Hub(hub)) = self.pstate else {
            return Err("Bounties are posted at a Crown outpost: dock at a hub".into());
        };
        let Some(isl) = self.terrain.islands.get(island) else { return Err("No such island".into()) };
        let name = isl.name.clone();
        if !self.logged(island) {
            return Err(format!("The outpost needs coordinates for {}: sail there and log it first", name));
        }
        let Some(band) = self.bands.iter().find(|b| b.settled && b.home == island) else {
            return Err(format!("No pirate band holds {}", name));
        };
        let (band_id, band_name) = (band.id, band.name.clone());
        let open = self.outpost.bounty_on(band_id).cloned();
        if let Some(b) = &open {
            if b.hunters.iter().any(|&h| self.hunter_afloat(h)) {
                return Err(format!("There's already a bounty on {}, and its privateers are out", band_name));
            }
        } else if self.outpost.bounties.len() >= self.outpost.cfg.max_open {
            return Err(format!("The outpost will only carry {} bounties at once", self.outpost.cfg.max_open));
        }
        let (n, kind) = self.squadron_for(band_id);
        let stake = times(&self.outpost.cfg.stake_per_hunter, n as u32);
        if !self.captain.storage[hub].pay(&stake) {
            return Err(format!("The privateers want {} for the job, in this hub's storage", crate::items::cost_str(&stake)));
        }
        let hunters = self.muster_hunters(hub, n, kind);
        if hunters.is_empty() {
            for &(i, q) in &stake {
                self.captain.storage[hub].add(i, q);
            }
            return Err("There's no room in the harbor for the privateers to muster".into());
        }
        let hn = hunters.len();
        let text = match open {
            Some(b) => {
                let bi = self.outpost.bounties.iter().position(|x| x.id == b.id).unwrap();
                self.outpost.bounties[bi].hunters.extend(hunters);
                format!("A fresh squadron of {} {}s sails for {} after the bounty on {}", hn, kind.spec().name, name, band_name)
            }
            None => {
                let purse = self.purse_for(band_id);
                let id = self.outpost.next_id;
                self.outpost.next_id += 1;
                let text = format!(
                    "Bounty posted on {} at {} ({}). {} privateer {}s sail at once. Purse: {}",
                    band_name,
                    name,
                    self.coords(self.terrain.islands[island].center),
                    hn,
                    kind.spec().name,
                    crate::items::cost_str(&purse)
                );
                self.outpost.bounties.push(Bounty { id, band: band_id, band_name, island, hub, posted: self.tick, purse, hunters });
                text
            }
        };
        self.msg(text.clone(), MsgKind::Good);
        Ok(text)
    }

    /// Crown privateers muster in a hub's harbor, provisioned and ready to sail.
    fn muster_hunters(&mut self, hub: usize, n: usize, kind: HullKind) -> Vec<u32> {
        let dock = self.dock_tile(self.terrain.hub_dock(hub));
        let mut out = Vec::new();
        for _ in 0..n {
            let Some(pos) = self.find_spot(dock, kind, Dir8::S) else { break };
            let name = self.outpost.rng.pick(&HUNTER_NAMES).to_string();
            let cap = self.outpost.rng.pick(&HUNTER_CAPTAINS).to_string();
            let id = self.spawn_ship(kind, Faction::Hunter, &name, &cap, pos, Dir8::S);
            self.outfit(id, crate::upgrades::Outfitter::Hunter);
            let s = self.ship_mut(id).unwrap();
            s.hold = crate::pirates::magazine(kind);
            s.hold.add(Item::Rations, 10);
            s.sail = 1;
            let mut ai = Ai::new(id, Role::Hunter);
            ai.hub = hub;
            self.ais.push(ai);
            out.push(id);
        }
        out
    }

    /// A band is finished: called from `member_lost`. Paid out in `outpost_tick`.
    pub(crate) fn band_finished(&mut self, band: u32, by_you: bool) {
        self.outpost.finished.push((band, by_you));
    }

    /// Log the islands in sight, pay out on bands that are finished, and tell you when a
    /// squadron is lost.
    pub(crate) fn outpost_tick(&mut self) {
        self.log_tick();
        // a band that's moved house (it took your cove, `respawn.rs`): the bounty, and the
        // privateers hunting it, follow it to its new island
        for k in 0..self.outpost.bounties.len() {
            if let Some(home) = self.band(self.outpost.bounties[k].band).filter(|b| b.settled).map(|b| b.home) {
                self.outpost.bounties[k].island = home;
            }
        }
        let mut finished = std::mem::take(&mut self.outpost.finished);
        // a band that's gone without word (shouldn't happen) still settles its bounty
        for b in &self.outpost.bounties {
            if self.band(b.band).is_none() && !finished.iter().any(|f| f.0 == b.band) {
                finished.push((b.band, false));
            }
        }
        for (band, by_you) in finished {
            let Some(bi) = self.outpost.bounties.iter().position(|b| b.band == band) else { continue };
            let b = self.outpost.bounties.remove(bi);
            let paid: Vec<(Item, u32)> = if by_you {
                b.purse.clone()
            } else {
                let k = self.outpost.cfg.informant_share;
                b.purse.iter().map(|&(i, q)| (i, (q as f32 * k).round() as u32)).filter(|&(_, q)| q > 0).collect()
            };
            for &(i, q) in &paid {
                self.captain.storage[b.hub].add(i, q);
            }
            let hub = self.terrain.hub_name(b.hub).to_string();
            let isl = self.terrain.islands[b.island].name.clone();
            let text = if by_you {
                format!(
                    "Bounty claimed! You finished {} at {}. The Crown pays the full purse into {} storage: {}",
                    b.band_name,
                    isl,
                    hub,
                    crate::items::cost_str(&paid)
                )
            } else {
                format!(
                    "{} at {} are finished. The Crown pays your informant's share into {} storage: {}",
                    b.band_name,
                    isl,
                    hub,
                    crate::items::cost_str(&paid)
                )
            };
            self.msg(text, MsgKind::Good);
            self.outpost.settled.push(Settled { band_name: b.band_name, island: b.island, by_you, paid, tick: self.tick });
        }
        // squadrons lost to the last ship: say so once
        let mut lost = Vec::new();
        for b in &mut self.outpost.bounties {
            if !b.hunters.is_empty() && b.hunters.iter().all(|&h| !self_ship_afloat(&self.ships, h)) {
                lost.push((b.band_name.clone(), b.island));
                b.hunters.clear();
            }
        }
        for (band, island) in lost {
            let isl = self.terrain.islands[island].name.clone();
            self.msg(
                format!("The privateers hunting {} at {} are lost. The bounty stands: finish them yourself, or post again to hire more.", band, isl),
                MsgKind::Warn,
            );
        }
    }

    /// A Crown privateer: sail out to the band's island and fight its ships; once the band is
    /// finished (or there's no bounty left), sail home to the hub and stand down.
    pub(crate) fn think_hunter(&mut self, si: usize, ai: &mut Ai) -> Plan {
        let mut plan = Plan::under(2);
        let me = self.ships[si].clone();
        let c = me.center();
        let job = self.outpost.hired_for(me.id).map(|b| (b.band, b.island));
        let Some((band, island)) = job.filter(|j| self.band(j.0).is_some()) else {
            // the job's done: home, and stand down in the harbor
            let dock = self.terrain.hub_dock(ai.hub);
            if self.arrived(si, dock, 5.0) || self.zone_at(c) == crate::world::Zone::Harbor {
                self.ships[si].alive = false;
                plan.sail = 0;
                return plan;
            }
            ai.target = None;
            plan.steer = self.follow_path(si, ai, dock);
            plan.sail = 1;
            return plan;
        };
        // keep a target while it's afloat and in reach; else pick the nearest band ship in sight,
        // or anyone shooting at us
        let sight = self.outpost.cfg.hunt_sight;
        let leash = Leash { range: sight * 1.5, patience: 0, strict: true, forget_route: true };
        self.keep_target(si, ai, leash, true);
        if ai.target.is_none() {
            ai.target = self.pick_target(si, 30.0, |t, d, shot_us| !t.is_longboat() && (t.band == band && d < sight || shot_us));
        }
        if let Some(t) = ai.target {
            // (privateers sink pirates; they don't take prizes: her doctrine)
            let doc = self.doctrine(si, ai.role);
            return self.engage(si, t, doc);
        }
        // no quarry in sight: make for the band's ships near their island, else patrol it
        (plan.steer, plan.sail) = self.sweep_island(si, ai, band, island, |w| w.outpost.rng.f32());
        plan
    }
}

fn self_ship_afloat(ships: &[crate::ship::Ship], id: u32) -> bool {
    ships.iter().any(|s| s.id == id && s.alive && s.sinking.is_none() && s.faction == Faction::Hunter)
}
