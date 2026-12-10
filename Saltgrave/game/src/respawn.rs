//! Death, and what you leave behind. Walking the plank (refusing a ransom, or going down in
//! your longboat) is death: you wake up at your home Crown hub with nothing but the clothes
//! you stand in, and the world goes on without you.
//!
//! - **What you lose.** Everything you carry: the pack (tools and weapons too) and the quiver,
//!   your charms and tattoos, and the longboat with whatever was in her. What you wear (bag,
//!   armor, headdress, and the spyglass and its upgrades), your skills, your hub storage, your hangar and any consorts are kept.
//! - **Your ship is never deleted.** A ship only leaves the world by going to the bottom. When
//!   you lose her by being boarded and taken (or to mutineers), she sails on under her new
//!   colours with everything that was in her hold. A pirate band always takes your ship into
//!   its fleet, whatever ship took her (with the fleet full she sails as a free pirate under her
//!   prize crew), and never breaks her up for a bigger hull. She stays on your chart as one of
//!   your **lost ships** until you take her back (cripple her, board her, win the deck, then
//!   **T** to take command: her hold comes back with her) or she's sunk.
//! - **Your coves.** When you die, the flag over every cove of yours is struck: it flies white
//!   and the island shows as **contested** on the chart and the minimap. You have
//!   [`ReclaimConfig::window`] (30 minutes) to get back there. Bring your own ship to the cove's
//!   dock with no rival lying there and it's yours again.
//! - **Contenders.** While a cove is contested, pirate bands patrolling within
//!   [`ReclaimConfig::contest_range`] send a ship to take it: an escort if the band has one,
//!   else the flagship. A contender that lies at the dock unopposed for
//!   [`ReclaimConfig::hold_ticks`] takes the island. An escort founds a new band there, allied to
//!   the band that sent it; a band's only ship moves the whole band there. The warehouse goes
//!   into her hold. Two bands that both lay claim to the same cove are at war (and their
//!   alliances with them: flares, war patrols, the lot; see `factions.rs`); allies never
//!   contest a cove an ally is already going for. Your ship or a consort at the dock keeps any
//!   contender from holding it, so a cove can be fought over until the window closes.
//! - **Out of time.** If the window closes before anyone has seen a claim through, the cove is
//!   abandoned: the island goes back to unclaimed and the warehouse with it. A contender only
//!   lying at the dock when it closes, part way through her hold, doesn't get it.
//!
//! The contest rolls its own dice (`Afterlife::rng`), so it never shifts the rest of the world's.

use crate::ai::{Ai, Plan, Role};
use crate::items::Item;
use crate::pirates::{band_color, secs, Band, Member, Stage};
use crate::ship::{Ammo, Faction};
use crate::terrain::Owner;
use crate::world::{Event, MsgKind, World};
use sg_engine::math::{v2, Vec2};
use sg_engine::rng::Rng;

/// Tuning for what happens after you die. Times are in sim ticks (0.6 s each).
#[derive(Clone, Debug)]
pub struct ReclaimConfig {
    /// How long a cove stays contested after you die (30 minutes).
    pub window: u64,
    /// Ticks between checks for a band sending a contender to a contested cove.
    pub contest_every: u64,
    /// Chance a check sends one (per contested cove), if a band is in range.
    pub contest_chance: f32,
    /// How far from the cove a band's ship has to be patrolling to go for it.
    pub contest_range: f32,
    /// A ship this close to the cove's dock counts as lying there.
    pub hold_r: f32,
    /// How long a contender has to lie at the dock unopposed to take the island.
    pub hold_ticks: u64,
}

impl Default for ReclaimConfig {
    fn default() -> Self {
        ReclaimConfig { window: secs(30 * 60), contest_every: secs(20), contest_chance: 0.5, contest_range: 140.0, hold_r: 7.0, hold_ticks: secs(60) }
    }
}

/// A band's ship sent to take a contested cove.
#[derive(Clone, Debug)]
pub struct Contender {
    pub band: u32,
    pub ship: u32,
    /// When she was sent, and when she first reached the dock.
    pub since: u64,
    pub landed: Option<u64>,
}

/// One of your coves, open to whoever takes it, after you died.
#[derive(Clone, Debug)]
pub struct Contest {
    pub island: usize,
    pub opened: u64,
    /// When the window closes.
    pub until: u64,
    pub contenders: Vec<Contender>,
    /// The band lying at the dock unopposed, and since when.
    pub held: Option<(u32, u64)>,
}

impl Contest {
    /// Ticks left to reclaim it.
    pub fn left(&self, now: u64) -> u64 {
        self.until.saturating_sub(now)
    }
}

/// A ship of yours that was taken (by boarding or mutiny) and is still afloat somewhere.
#[derive(Clone, Debug)]
pub struct LostShip {
    pub id: u32,
    pub name: String,
    /// Who took her, as you'd hear it ("Black Tom's crew", "the mutineers").
    pub taken_by: String,
    pub when: u64,
}

/// What's happened since you started dying, for tuning and the tests.
#[derive(Clone, Debug, Default)]
pub struct AfterlifeLog {
    pub deaths: u32,
    pub contested: u32,
    pub contenders: u32,
    pub reclaimed: u32,
    pub taken: u32,
    pub abandoned: u32,
    pub ships_lost: u32,
    pub ships_retaken: u32,
    /// Lost ships of yours that went to the bottom before you got them back.
    pub ships_sunk: u32,
}

#[derive(Clone, Debug)]
pub struct Afterlife {
    pub cfg: ReclaimConfig,
    pub contests: Vec<Contest>,
    pub lost: Vec<LostShip>,
    pub log: AfterlifeLog,
    pub rng: Rng,
    pub(crate) contest_cd: u64,
}

impl Afterlife {
    pub fn new(seed: u64) -> Afterlife {
        Afterlife {
            cfg: ReclaimConfig::default(),
            contests: Vec::new(),
            lost: Vec::new(),
            log: Default::default(),
            rng: Rng::new(seed ^ 0xdead_5a17),
            contest_cd: 0,
        }
    }

    /// Whether this ship is one of yours that was taken.
    pub fn is_lost(&self, ship: u32) -> bool {
        self.lost.iter().any(|l| l.id == ship)
    }

    pub fn contest(&self, island: usize) -> Option<&Contest> {
        self.contests.iter().find(|c| c.island == island)
    }

    /// Whether a cove of yours is open to be taken.
    pub fn contested(&self, island: usize) -> bool {
        self.contest(island).is_some()
    }

    /// The contested cove a ship has been sent to take, if any.
    pub fn contending(&self, ship: u32) -> Option<usize> {
        self.contests.iter().find(|c| c.contenders.iter().any(|x| x.ship == ship)).map(|c| c.island)
    }
}

/// The flag over a contested cove: struck colours, white.
pub const CONTESTED_COLOR: u32 = 0xe8e4d8;

impl World {
    /// You're dead: what you carried is gone, and every cove of yours is open to be taken.
    /// Called by `walk_the_plank`, after it has put you back at your home hub.
    pub(crate) fn die(&mut self) {
        self.afterlife.log.deaths += 1;
        let pack = &mut self.captain.pack;
        let carried = pack.slots.len() + pack.quiver as usize;
        pack.slots.clear();
        pack.quiver = 0;
        if carried > 0 {
            self.msg("Everything you carried went over the side with you: your pack is empty.", MsgKind::Bad);
        }
        // your coves: the flag comes down, and the clock starts
        let now = self.tick;
        let until = now + self.afterlife.cfg.window;
        let coves: Vec<usize> = self.coves.iter().map(|c| c.island).collect();
        for island in coves {
            if self.afterlife.contested(island) {
                continue; // the window that's already running stands
            }
            self.afterlife.contests.push(Contest { island, opened: now, until, contenders: Vec::new(), held: None });
            self.afterlife.log.contested += 1;
            // no raid carries on into the contest: it's the island itself they're after now
            self.estate.raids.retain(|r| r.island != island);
            let name = self.terrain.islands[island].name.clone();
            let mins = self.afterlife.cfg.window as f32 * crate::world::TICK_SECS / 60.0;
            self.msg(
                format!("Word spreads you're dead: your colours come down at {}. Get back there within {:.0} minutes or lose it.", name, mins),
                MsgKind::Bad,
            );
        }
        // where your ships went
        let lost: Vec<(String, String, Option<Vec2>)> =
            self.afterlife.lost.iter().map(|l| (l.name.clone(), l.taken_by.clone(), self.ship(l.id).map(|s| s.center()))).collect();
        for (name, by, at) in lost {
            if at.is_some() {
                self.msg(format!("The {} still sails with {}, her hold as you left it. Take her back.", name, by), MsgKind::Warn);
            }
        }
    }

    /// A ship of yours has been taken from you (boarded or by mutineers). She stays in the
    /// world, and on your chart, until you retake her or she's sunk.
    pub(crate) fn ship_taken(&mut self, ship: u32, by: String) {
        if self.afterlife.is_lost(ship) {
            return;
        }
        let Some(name) = self.ship(ship).map(|s| s.name.clone()) else { return };
        self.afterlife.lost.push(LostShip { id: ship, name, taken_by: by, when: self.tick });
        self.afterlife.log.ships_lost += 1;
    }

    /// You've boarded and taken back a ship of yours. Returns whether she was one.
    pub(crate) fn ship_retaken(&mut self, ship: u32) -> bool {
        let Some(k) = self.afterlife.lost.iter().position(|l| l.id == ship) else { return false };
        let l = self.afterlife.lost.remove(k);
        self.afterlife.log.ships_retaken += 1;
        self.msg(format!("The {} is yours again! Whatever they didn't drink is still in her hold. [T] take command", l.name), MsgKind::Good);
        true
    }

    /// Your lost ships that are still afloat: (name, who has her, where she is).
    pub fn lost_ships(&self) -> Vec<(String, String, Vec2)> {
        self.afterlife.lost.iter().filter_map(|l| self.ship(l.id).map(|s| (l.name.clone(), l.taken_by.clone(), s.center()))).collect()
    }

    /// Who's sailing a ship, as you'd hear it.
    pub(crate) fn sailed_by(&self, ship: u32) -> String {
        let Some(s) = self.ship(ship) else { return "pirates".into() };
        match self.band(s.band) {
            Some(b) => b.name.clone(),
            None => format!("Captain {}", s.captain),
        }
    }

    /// Your ship at a contested cove's dock: if no contender is lying there, it's yours again.
    /// Returns a message for the player if this cove is contested (whether or not it worked).
    pub(crate) fn try_reclaim(&mut self, island: usize) -> Option<String> {
        let c = self.afterlife.contest(island)?;
        let dock = self.dock_point(island);
        let rival = self.rival_at(c, self.afterlife.cfg.hold_r * 1.5);
        let name = self.terrain.islands[island].name.clone();
        if let Some(rn) = rival {
            return Some(format!("The {} is lying off your cove at {}: drive her off or sink her to raise your flag again", rn, name));
        }
        self.afterlife.contests.retain(|c| c.island != island);
        self.afterlife.log.reclaimed += 1;
        self.events.push(Event::Float { pos: dock, text: "reclaimed!".into(), color: 0x9ae07a });
        Some(format!("You raise your colours over {} again. The cove is yours.", name))
    }

    /// A contender lying within `r` of a contested cove's dock: her name.
    fn rival_at(&self, c: &Contest, r: f32) -> Option<String> {
        let dock = self.dock_point(c.island);
        c.contenders.iter().filter_map(|x| self.ship(x.ship)).find(|s| s.alive && s.sinking.is_none() && s.center().dist(dock) < r).map(|s| s.name.clone())
    }

    fn dock_point(&self, island: usize) -> Vec2 {
        let d = self.terrain.islands[island].dock;
        v2(d.0 as f32 + 0.5, d.1 as f32 + 0.5)
    }

    pub(crate) fn afterlife_tick(&mut self) {
        // lost ships that are gone, or are yours again by some other road
        let lost = std::mem::take(&mut self.afterlife.lost);
        for l in lost {
            match self.ship(l.id) {
                Some(s) if s.alive && s.sinking.is_none() && s.faction != Faction::Player => self.afterlife.lost.push(l),
                Some(s) if s.faction == Faction::Player && s.alive => {}
                _ => {
                    self.afterlife.log.ships_sunk += 1;
                    self.msg(format!("The {}, your old ship, has gone to the bottom. She's lost for good.", l.name), MsgKind::Bad);
                }
            }
        }
        if self.afterlife.contests.is_empty() {
            return;
        }
        self.contest_upkeep();
        if self.afterlife.contest_cd > 0 {
            self.afterlife.contest_cd -= 1;
        } else {
            self.afterlife.contest_cd = self.afterlife.cfg.contest_every;
            self.send_contenders();
        }
        self.contest_holds();
    }

    /// Contenders whose ship is gone or has left the band are out of it; coves that are no
    /// longer yours are no longer contested.
    fn contest_upkeep(&mut self) {
        let mut contests = std::mem::take(&mut self.afterlife.contests);
        contests.retain(|c| self.coves.iter().any(|cv| cv.island == c.island));
        for c in &mut contests {
            c.contenders.retain(|x| {
                self.ship(x.ship).map(|s| s.alive && s.sinking.is_none() && s.band == x.band && s.faction == Faction::Pirate && !s.derelict).unwrap_or(false)
                    && self.band(x.band).is_some()
            });
        }
        self.afterlife.contests = contests;
    }

    /// Maybe send a band's ship to each contested cove: one patrolling within range, not allied
    /// to anyone already going for it. A rival band going for the same cove means war.
    fn send_contenders(&mut self) {
        let cfg = self.afterlife.cfg.clone();
        for k in 0..self.afterlife.contests.len() {
            if !self.afterlife.rng.chance(cfg.contest_chance) {
                continue;
            }
            let island = self.afterlife.contests[k].island;
            let c = self.terrain.islands[island].center;
            let already: Vec<u32> = self.afterlife.contests[k].contenders.iter().map(|x| x.band).collect();
            let busy: Vec<u32> = self.afterlife.contests.iter().flat_map(|c| c.contenders.iter().map(|x| x.ship)).collect();
            let raiding: Vec<u32> = self.estate.raids.iter().map(|r| r.ship).collect();
            let mut best: Option<(u32, u32, f32)> = None;
            for b in &self.bands {
                if !b.settled || already.contains(&b.id) || already.iter().any(|&o| self.factions.allied(o, b.id)) {
                    continue;
                }
                // an escort if they have one (the flagship stays home), else the flagship
                let pool: Vec<&Member> = if b.members.len() > 1 { b.members[1..].iter().collect() } else { b.members.iter().collect() };
                for m in pool {
                    if m.stage != Stage::Patrol || busy.contains(&m.ship) || raiding.contains(&m.ship) || self.afterlife.is_lost(m.ship) {
                        continue;
                    }
                    let Some(s) = self.ship(m.ship) else { continue };
                    let d = s.center().dist(c);
                    if d < cfg.contest_range && best.map(|x| d < x.2).unwrap_or(true) {
                        best = Some((b.id, s.id, d));
                    }
                }
            }
            let Some((band, ship, _)) = best else { continue };
            self.afterlife.contests[k].contenders.push(Contender { band, ship, since: self.tick, landed: None });
            self.afterlife.log.contenders += 1;
            if let Some(ai) = self.ais.iter_mut().find(|a| a.ship == ship) {
                ai.goal = None;
                ai.path.clear();
            }
            let (bn, sn, isl) = (
                self.band(band).map(|b| b.name.clone()).unwrap_or_default(),
                self.ship(ship).map(|s| s.name.clone()).unwrap_or_default(),
                self.terrain.islands[island].name.clone(),
            );
            self.msg(format!("Word from {}: {}'s {} is standing in to take your cove while your colours are down!", isl, bn, sn), MsgKind::Bad);
            // the pirate faction fights: whoever else wants it is at war with them for it
            for o in already {
                if !self.factions.at_war(o, band) {
                    self.factions.declare_war(o, band);
                    self.factions.log.wars += 1;
                    let on = self.band(o).map(|b| b.name.clone()).unwrap_or_default();
                    self.msg(format!("{} and {} both lay claim to {}: it's war for the island", bn, on, isl), MsgKind::Warn);
                }
            }
        }
    }

    /// Who's lying at each contested dock, and whether anyone has held it long enough. Closes
    /// windows that have run out.
    fn contest_holds(&mut self) {
        let now = self.tick;
        let cfg = self.afterlife.cfg.clone();
        let mut won: Vec<(usize, u32, u32)> = Vec::new();
        let mut abandoned: Vec<usize> = Vec::new();
        // you're back at the dock in your own ship: if no rival is lying there, it's yours again
        let mine = self.player_ship().filter(|s| !s.is_longboat() && s.sinking.is_none()).map(|s| s.center());
        if let Some(at) = mine {
            let back: Vec<usize> = self.afterlife.contests.iter().map(|c| c.island).filter(|&i| at.dist(self.dock_point(i)) < cfg.hold_r).collect();
            for island in back {
                let rival = self.afterlife.contest(island).map(|c| self.rival_at(c, cfg.hold_r * 1.5).is_some()).unwrap_or(false);
                if !rival {
                    if let Some(m) = self.try_reclaim(island) {
                        self.msg(m, MsgKind::Good);
                    }
                }
            }
        }
        for k in 0..self.afterlife.contests.len() {
            let c = self.afterlife.contests[k].clone();
            let dock = self.dock_point(c.island);
            // your ship or a consort at the dock: nobody holds it
            let defended = self.ships.iter().any(|s| {
                s.faction == Faction::Player && s.alive && s.sinking.is_none() && !s.derelict && !s.is_longboat() && s.center().dist(dock) < cfg.hold_r
            });
            let at_dock: Vec<(u32, u32)> = c
                .contenders
                .iter()
                .filter(|x| x.landed.is_some())
                .filter(|x| self.ship(x.ship).map(|s| s.center().dist(dock) < cfg.hold_r).unwrap_or(false))
                .map(|x| (x.band, x.ship))
                .collect();
            let holder = match at_dock.first() {
                Some(&(b, _)) if !defended && at_dock.iter().all(|&(o, _)| o == b || self.factions.allied(o, b)) => Some(b),
                _ => None,
            };
            let held = match (holder, c.held) {
                (Some(b), Some((h, since))) if h == b => Some((b, since)),
                (Some(b), _) => Some((b, now)),
                _ => None,
            };
            self.afterlife.contests[k].held = held;
            if let Some((b, since)) = held {
                // they have to see the claim through: lying at the dock when the window
                // closes isn't enough
                if now >= since + cfg.hold_ticks {
                    let ship = at_dock.iter().find(|x| x.0 == b).map(|x| x.1).unwrap();
                    won.push((c.island, b, ship));
                    continue;
                }
            }
            if now >= c.until {
                abandoned.push(c.island);
            }
        }
        for (island, band, ship) in won {
            self.cove_taken(island, band, ship);
        }
        for island in abandoned {
            self.cove_abandoned(island);
        }
    }

    /// Your cove is gone: the island goes back to unclaimed. Returns what was in the warehouse.
    fn lose_cove(&mut self, island: usize) -> crate::items::Inv {
        self.afterlife.contests.retain(|c| c.island != island);
        self.estate.raids.retain(|r| r.island != island);
        let wh = match self.coves.iter().position(|c| c.island == island) {
            Some(k) => self.coves.remove(k).warehouse,
            None => crate::items::Inv::new(),
        };
        self.terrain.islands[island].owner = Owner::Unclaimed;
        if let crate::holdings::FleetOrder::Guard(i) = self.estate.order {
            if i == island {
                self.estate.order = crate::holdings::FleetOrder::Follow;
            }
        }
        self.ensure_holdings();
        wh
    }

    fn cove_abandoned(&mut self, island: usize) {
        self.lose_cove(island);
        self.afterlife.log.abandoned += 1;
        let name = self.terrain.islands[island].name.clone();
        self.msg(
            format!("Nobody came back for {}. The cove is abandoned, the warehouse picked clean by drifters: the island is anyone's now.", name),
            MsgKind::Bad,
        );
    }

    /// A contender has held your cove's dock long enough: the island is theirs. An escort founds
    /// a new band there, allied to the one that sent her; a band's only ship moves the band.
    fn cove_taken(&mut self, island: usize, band: u32, ship: u32) {
        let wh = self.lose_cove(island);
        self.afterlife.log.taken += 1;
        let Some(si) = self.ship_idx(ship) else { return };
        let mut took = 0;
        let mut goods: Vec<(Item, u32)> = wh.iter().collect();
        goods.sort_by(|a, b| b.0.npc_value().partial_cmp(&a.0.npc_value()).unwrap());
        for (item, n) in goods {
            took += self.ships[si].stow(item, n);
        }
        let sname = self.ships[si].name.clone();
        let isl = self.terrain.islands[island].name.clone();
        let Some(b) = self.bands.iter().position(|x| x.id == band) else { return };
        let bname = self.bands[b].name.clone();
        let Some(m) = self.bands[b].member(ship) else { return };
        let dock = self.dock_point(island);
        self.events.push(Event::Float { pos: dock, text: "taken!".into(), color: 0xff6050 });
        if self.bands[b].members.len() > 1 {
            // an escort: she founds a band of her own here, allied to the one that sent her
            self.member_lost(b, m);
            let id = self.next_band;
            self.next_band += 1;
            let hub = self.bands.iter().find(|x| x.id == band).map(|x| x.hub).unwrap_or(0);
            let cap = self.ships[si].captain.clone();
            self.ships[si].band = id;
            self.ships[si].faction = Faction::Pirate;
            self.ais.retain(|a| a.ship != ship);
            self.ais.push(Ai::new(ship, Role::Rover));
            self.bands.push(Band {
                id,
                name: format!("{}'s crew", cap),
                color: band_color(id),
                hub,
                home: island,
                members: vec![Member::new(ship, Stage::Patrol)],
                build: None,
                settled: true,
                hands: self.fresh_pool(island),
            });
            let nb = self.bands.len() - 1;
            if self.band(band).is_some() {
                self.settle_pact(id, band, crate::factions::Pact::Allied);
            }
            self.band_settled(id);
            self.next_build(nb);
            self.msg(
                format!(
                    "{} have taken your cove at {}: the {} stays to hold it under Captain {}, and {} of your goods go into her hold.",
                    bname, isl, sname, cap, took
                ),
                MsgKind::Bad,
            );
        } else {
            // the band's only ship: they up sticks and make it their home
            if let Some(bd) = self.bands[b].build.take() {
                self.sweep_build(bd);
            }
            self.bands[b].home = island;
            self.bands[b].hands = self.fresh_pool(island);
            self.bands[b].members[m].stage = Stage::Patrol;
            self.band_settled(band);
            self.next_build(b);
            self.msg(
                format!("{} have taken your cove at {} and made it their home. {} of your goods are in the {}'s hold.", bname, isl, took, sname),
                MsgKind::Bad,
            );
        }
    }

    /// A band ship sent to take a contested cove: sail in to its dock and lie there. None if she
    /// isn't contending.
    pub(crate) fn contender_plan(&mut self, si: usize, ai: &mut Ai) -> Option<Plan> {
        let id = self.ships[si].id;
        let k = self.afterlife.contests.iter().position(|c| c.contenders.iter().any(|x| x.ship == id))?;
        let island = self.afterlife.contests[k].island;
        let dock = self.terrain.islands[island].dock;
        let mut plan = Plan { steer: None, sail: 0, ammo: Ammo::Round, fire_at: None, board: None };
        let here = self.ships[si].center().dist(self.dock_point(island)) < self.afterlife.cfg.hold_r * 0.8;
        if here || self.arrived(si, dock, 5.0) {
            let x = self.afterlife.contests[k].contenders.iter_mut().find(|x| x.ship == id).unwrap();
            if x.landed.is_none() {
                x.landed = Some(self.tick);
                ai.goal = None;
                ai.path.clear();
                let (sn, name) = (self.ships[si].name.clone(), self.terrain.islands[island].name.clone());
                self.msg(format!("The {} has come in to {} and run up her colours over your cove!", sn, name), MsgKind::Bad);
                let c = self.ships[si].center();
                self.events.push(Event::Float { pos: c, text: "claiming!".into(), color: 0xff7060 });
            }
            return Some(plan);
        }
        plan.steer = self.follow_path(si, ai, dock).or(Some(self.dock_point(island)));
        plan.sail = 2;
        Some(plan)
    }
}
