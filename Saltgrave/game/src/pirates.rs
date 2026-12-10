//! Pirate bands. They aren't dropped into the Deep fully formed: a crew of three musters on the
//! pier at a Crown hub, takes a little cutter from the dock and sails out. They pick an island
//! and make it home: a keel goes down on the beach there and, with no materials needed, the hull
//! grows on the slip over time (a Brigantine in ~30 minutes, then a Galleon in ~a day). They stay
//! territorial round that island, ranging further now and then, and pick fights with you or with
//! any ship flying another band's colours. When the new hull is done they sail home, break the
//! old boat up into her hold, row extra hands out from the island to crew her, and set sail
//! again.
//!
//! Every band starts solo, one ship. A band whose ship is a medium or large hull can board
//! another pirate and take her into its fleet (up to five ships), so fleets grow by conquest and
//! mix hull sizes. A band only ever has its one island: upgrades for every ship in the fleet
//! queue for its single slip, flagship first. Lose a ship and the next strongest leads; lose the
//! last and the band is finished: the half-built hull on their beach is swept off the slip and
//! out to sea.

use crate::ai::{Ai, Leash, Plan, Role};
use crate::items::Inv;
use crate::ship::{Faction, HullKind, Ship};
use crate::terrain::IslandKind;
use crate::world::{build_cost, Event, MsgKind, World, Zone};
use sg_engine::math::{smoothstep, v2, Dir8, Vec2};

/// Tuning for the bands. Every time here is in sim ticks (0.6 s each).
#[derive(Clone, Debug)]
pub struct PirateConfig {
    /// Most bands at sea at once.
    pub max_bands: usize,
    /// Most ships in one band's fleet (prizes past this are plundered and scuttled).
    pub max_fleet: usize,
    /// Ticks between new bands mustering at a Crown hub (while under `max_bands`).
    pub spawn_every: u32,
    /// Hull for each tier: the small rig from the Crown dock, the first real pirate ship, the big one.
    pub hulls: [HullKind; 3],
    /// Hands aboard the small rig when they set out.
    pub small_crew: f32,
    /// How long the medium and the large hull take to build on the home slip.
    pub medium_build_ticks: u64,
    pub large_build_ticks: u64,
    /// How far past the home island's shore they patrol, and how far an excursion takes them.
    pub home_radius: f32,
    pub roam_radius: f32,
    /// Chance, each time they pick a new patrol point, that it's an excursion.
    pub roam_chance: f32,
    /// How far they can see a ship worth attacking (further near home).
    pub sight: f32,
    /// Share of the old boat's build cost that goes into the new hull's hold when she's broken up.
    pub salvage: f32,
    /// A ship goes home to refit when her hull or crew falls under this share.
    pub refit_below: f32,
    /// Share of her hull (and sails) the island puts back each tick while she's repairing.
    pub repair_rate: f32,
    /// How far a band's ships come to help one of theirs that's under fire.
    pub rally_radius: f32,
    /// Chance an excursion goes hunting off the nearest rival band's island.
    pub hunt_chance: f32,
}

/// Seconds to ticks.
pub const fn secs(s: u64) -> u64 {
    s * 10 / 6
}

impl Default for PirateConfig {
    fn default() -> Self {
        PirateConfig {
            max_bands: 15,
            max_fleet: 5,
            spawn_every: 120,
            hulls: [HullKind::Cutter, HullKind::Brigantine, HullKind::Galleon],
            small_crew: 3.0,
            medium_build_ticks: secs(30 * 60),
            large_build_ticks: secs(24 * 60 * 60),
            home_radius: 22.0,
            roam_radius: 70.0,
            roam_chance: 0.2,
            sight: 11.0,
            salvage: 0.75,
            refit_below: 0.55,
            repair_rate: 0.01,
            rally_radius: 25.0,
            hunt_chance: 0.5,
        }
    }
}

impl PirateConfig {
    /// Which tier a hull counts as: 0 small, 1 medium, 2 large (by hull strength, so prizes of
    /// other kinds fit in too).
    pub fn tier_of(&self, k: HullKind) -> u8 {
        if k == self.hulls[2] || k.spec().hull >= self.hulls[2].spec().hull {
            2
        } else if k == self.hulls[1] || k.spec().hull >= self.hulls[1].spec().hull {
            1
        } else {
            0
        }
    }

    pub fn build_ticks(&self, tier: u8) -> u64 {
        if tier >= 2 {
            self.large_build_ticks
        } else {
            self.medium_build_ticks
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The crew walking down the pier to the cutter.
    Mustering,
    /// Sailing out to the island they've picked.
    Outbound,
    /// Home: patrolling round the island while the hull builds.
    Patrol,
    /// The new hull is ready: making for the home dock.
    Returning,
    /// At the home dock, about to change ships (done by the band tick).
    Swapping,
    /// Extra hands rowing out from the island to the new ship.
    Recruiting,
    /// Knocked about, short-handed or short of shot: making for home to refit.
    Refitting,
    /// Lying off the home dock while the island patches her up, fills her magazine and sends
    /// out fresh hands.
    Repairing,
}

/// A hull growing on a band's home beach.
#[derive(Clone, Debug)]
pub struct Build {
    /// The fleet ship she'll replace.
    pub for_ship: u32,
    pub kind: HullKind,
    pub name: String,
    /// Slipway center on the beach, which way she points, and the way out to sea.
    pub site: Vec2,
    pub angle: f32,
    pub out: Vec2,
    pub started: u64,
    pub ticks: u64,
}

impl Build {
    pub fn progress(&self, tick: u64) -> f32 {
        if self.ticks == 0 {
            return 1.0;
        }
        (tick.saturating_sub(self.started) as f32 / self.ticks as f32).min(1.0)
    }
    pub fn done(&self, tick: u64) -> bool {
        tick >= self.started + self.ticks
    }
}

/// One ship of a band's fleet and what she's doing.
#[derive(Clone, Debug)]
pub struct Member {
    pub ship: u32,
    pub stage: Stage,
    /// Closest she's come to the home dock on this run in, and ticks since she last got closer
    /// (reefs round some islands keep a hull off the dock itself: then home waters will do).
    pub(crate) best_d: f32,
    pub(crate) stall: u32,
}

impl Member {
    pub(crate) fn new(ship: u32, stage: Stage) -> Member {
        Member { ship, stage, best_d: f32::MAX, stall: 0 }
    }
}

#[derive(Clone, Debug)]
pub struct Band {
    pub id: u32,
    pub name: String,
    pub color: u32,
    /// The Crown hub they mustered at.
    pub hub: usize,
    /// Their one island.
    pub home: usize,
    /// Their ships, flagship first. Every band starts as one ship and grows by taking prizes.
    pub members: Vec<Member>,
    /// The one hull on their slip, for whichever fleet ship is next in the queue.
    pub build: Option<Build>,
    /// They've reached their island (and laid claim to its beach).
    pub settled: bool,
    /// Idle hands on their island, waiting to be rowed out to a ship (see `prizes.rs`).
    pub hands: f32,
}

impl Band {
    pub fn flagship(&self) -> u32 {
        self.members[0].ship
    }
    /// What the flagship is doing.
    pub fn stage(&self) -> Stage {
        self.members[0].stage
    }
    pub fn member(&self, ship: u32) -> Option<usize> {
        self.members.iter().position(|m| m.ship == ship)
    }
}

/// Men walking (and maybe rowing) out to a ship to join her crew.
#[derive(Clone, Debug)]
pub struct Muster {
    pub ship: u32,
    /// Where they walk, in order; the last leg to the ship is rowed if `row`.
    pub walk: Vec<Vec2>,
    pub row: bool,
    pub n: u32,
    pub start: u64,
    pub ticks: u32,
}

impl Muster {
    /// Where man `k` is at time `t` (ticks since start, fractional), and whether he's in the boat.
    /// None once he's aboard.
    pub fn man(&self, k: u32, t: f32, ship_at: Vec2) -> Option<(Vec2, bool, f32)> {
        let lag = k as f32 * 0.07;
        let f = (t / self.ticks as f32) - lag;
        if f < 0.0 {
            return Some((self.walk[0], false, 0.0));
        }
        let span = 1.0 - 0.07 * (self.n.min(MUSTER_SHOWN) as f32 - 1.0).max(0.0);
        let f = f / span.max(0.3);
        if f >= 1.0 {
            return None;
        }
        let mut pts = self.walk.clone();
        pts.push(ship_at);
        let walk_share = if self.row { 0.6 } else { 1.0 };
        let (legs, u, rowing) = if f < walk_share {
            (&pts[..pts.len() - if self.row { 1 } else { 0 }], f / walk_share, false)
        } else {
            (&pts[pts.len() - 2..], (f - walk_share) / (1.0 - walk_share), true)
        };
        let total: f32 = legs.windows(2).map(|w| w[0].dist(w[1])).sum::<f32>().max(1e-3);
        let mut d = u * total;
        for w in legs.windows(2) {
            let l = w[0].dist(w[1]);
            if d <= l || l < 1e-4 {
                let p = w[0].lerp(w[1], if l < 1e-4 { 1.0 } else { d / l });
                let dir = w[1] - w[0];
                return Some((p, rowing, dir.x.atan2(-dir.y)));
            }
            d -= l;
        }
        let last = *legs.last().unwrap();
        Some((last, rowing, 0.0))
    }
}

/// Close enough to the home island to count as home, if she can't get right in to the dock.
const HOME_WATERS: f32 = 30.0;

/// A band ship keeps after a ship that can still fight back while she's close and they're out
/// roving or near home, and gives up a while after losing her (at once if she's strayed past
/// home's leash).
const ROVER_LEASH: Leash = Leash { range: 18.0, patience: 15, strict: true, forget_route: true };

/// At most this many men are drawn walking out, however many join.
pub const MUSTER_SHOWN: u32 = 8;

/// A cancelled hull being swept off its slip and out to sea.
#[derive(Clone, Debug)]
pub struct Swept {
    pub at: Vec2,
    pub out: Vec2,
    pub angle: f32,
    pub kind: HullKind,
    pub progress: f32,
    pub start: u64,
}

/// How long the sweep takes (~8 s).
pub const SWEEP_TICKS: u32 = 14;

impl Swept {
    /// 0..1 through the animation.
    pub fn t(&self, tick: u64, alpha: f32) -> f32 {
        ((tick.saturating_sub(self.start) as f32 + alpha) / SWEEP_TICKS as f32).clamp(0.0, 1.0)
    }
    /// The swell rolling in first, 0..1 (1 = the crest is on the slip).
    pub fn surge(t: f32) -> f32 {
        smoothstep(0.0, 0.22, t)
    }
    /// Where the slip and hull are: position, heading, how far off the beach (0 on land, 1 afloat),
    /// and how far under she's gone.
    pub fn pose(&self, t: f32) -> (Vec2, f32, f32, f32) {
        let u = smoothstep(0.2, 0.7, t);
        let side = v2(-self.out.y, self.out.x);
        let wob = (t * 22.0).sin() * 0.25 * u * (1.0 - t);
        let pos = self.at + self.out * (u * 7.0) + side * wob;
        let spin = ((t - 0.2).max(0.0)).powi(2) * 9.0;
        let sink = smoothstep(0.6, 1.0, t) * 1.4;
        (pos, self.angle + spin, u, sink)
    }
}

const BAND_COLORS: [u32; 6] = [0xb02020, 0x1d1d1d, 0x5b2c83, 0xc8641e, 0x1e6e6e, 0x7a7a10];

/// A band's flag colour.
pub fn band_color(id: u32) -> u32 {
    BAND_COLORS[(id as usize).wrapping_sub(1) % BAND_COLORS.len()]
}

impl World {
    pub fn band(&self, id: u32) -> Option<&Band> {
        self.bands.iter().find(|b| b.id == id)
    }

    /// The band and fleet slot a ship sails in.
    pub(crate) fn member_of(&self, ship: u32) -> Option<(usize, usize)> {
        self.bands.iter().enumerate().find_map(|(b, band)| band.member(ship).map(|m| (b, m)))
    }

    /// The tier of a ship's hull (0 small, 1 medium, 2 large).
    pub fn ship_tier(&self, ship: u32) -> u8 {
        self.ship(ship).map(|s| self.pirate_cfg.tier_of(s.kind)).unwrap_or(0)
    }

    fn near_player(&self, p: Vec2, r: f32) -> bool {
        self.player_ship().map(|s| s.center().dist(p) < r).unwrap_or(false)
    }

    /// Where on an island's beach a hull goes on the slip: up the shore from its dock.
    /// Returns (site, heading, way out to sea).
    pub fn build_site(&self, island: usize) -> (Vec2, f32, Vec2) {
        let isl = &self.terrain.islands[island];
        let d = v2(isl.dock.0 as f32 + 0.5, isl.dock.1 as f32 + 0.5);
        let inl = (isl.center - d).norm();
        let mut p = d;
        for _ in 0..400 {
            if self.terrain.height_at(p) > 0.02 {
                break;
            }
            p = p + inl * 0.1;
        }
        let site = p + inl * 1.4;
        let out = -inl;
        (site, out.x.atan2(-out.y), out)
    }

    /// Islands a band might make home, nearest to `hp` first: workable, not yours, not another
    /// band's, and with water off the dock deep enough for the big hull.
    pub(crate) fn home_candidates(&self, hp: Vec2) -> Vec<usize> {
        let big = self.pirate_cfg.hulls[2];
        let mut c: Vec<(usize, f32)> = (0..self.terrain.islands.len())
            .filter(|&i| {
                let isl = &self.terrain.islands[i];
                matches!(isl.kind, IslandKind::Islet | IslandKind::Isle | IslandKind::Stronghold)
                    && self.charted(i)
                    && isl.owner != crate::terrain::Owner::Player
                    && !self.bands.iter().any(|b| b.home == i)
                    && self.zone_at(isl.center) == Zone::Deep
            })
            .map(|i| (i, self.terrain.islands[i].center.dist(hp)))
            .filter(|&(_, d)| d > 25.0)
            .collect();
        c.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
        c.into_iter()
            .filter(|&(i, _)| {
                let dock = self.dock_tile(self.terrain.islands[i].dock);
                self.find_spot(dock, big, Dir8::N).is_some()
            })
            .take(6)
            .map(|x| x.0)
            .collect()
    }

    /// Muster a new band at a Crown hub (random if `None`): three hands and a cutter, solo.
    /// Returns the band id.
    pub fn spawn_band(&mut self, hub: Option<usize>) -> Option<u32> {
        let hub = hub.unwrap_or_else(|| self.rng.range_i(0, self.terrain.hubs.len() as i32 - 1) as usize);
        let (hx, hy) = self.terrain.hub_dock(hub);
        let homes = self.home_candidates(v2(hx as f32, hy as f32));
        if homes.is_empty() {
            return None;
        }
        let home = homes[self.rng.range_i(0, homes.len() as i32 - 1) as usize];
        let kind = self.pirate_cfg.hulls[0];
        let h = self.terrain.harbors[hub].clone();
        // the cutter waiting at a visitor's berth off the end of the pier (never in your
        // fairway: you're to be able to cast off whatever's mustering)
        let pos = self.visitor_berth(hub, 0, kind, h.pier.1).or_else(|| self.find_spot(self.dock_tile(h.berth_cell), kind, h.facing))?;
        let id = self.next_band;
        self.next_band += 1;
        let cap = self.random_captain();
        let name = format!("{}'s crew", cap);
        let sname = self.random_ship_name();
        let sid = self.spawn_ship(kind, Faction::Pirate, &sname, &cap, pos, h.facing);
        self.outfit(sid, crate::upgrades::Outfitter::Band);
        let hold = self.npc_cargo(Role::Pirate, kind);
        {
            let s = self.ship_mut(sid).unwrap();
            s.band = id;
            s.crew = 0.0;
            s.sail = 0;
            s.hold = hold;
        }
        self.ais.push(Ai::new(sid, Role::Rover));
        // three of them stroll down from the store and climb aboard
        let ship_at = crate::ship::tile_center(pos);
        let pier_end = closest_on(h.pier, ship_at);
        self.musters.push(Muster {
            ship: sid,
            walk: vec![h.door, h.pier.0, pier_end],
            // alongside the pier they step aboard; further off they row out
            row: pier_end.dist(ship_at) > h.pier_hw + 0.9,
            n: self.pirate_cfg.small_crew as u32,
            start: self.tick,
            ticks: 16,
        });
        self.bands.push(Band {
            id,
            name: name.clone(),
            color: band_color(id),
            hub,
            home,
            members: vec![Member::new(sid, Stage::Mustering)],
            build: None,
            settled: false,
            hands: self.fresh_pool(home),
        });
        if self.near_player(h.berth, 30.0) || self.pstate == crate::world::PlayerState::Docked(crate::world::DockSite::Hub(hub)) {
            self.msg(
                format!("Three hard-looking hands swagger down the pier at {} and take the cutter {}: {}", self.terrain.hub_name(hub), sname, name),
                MsgKind::Warn,
            );
        }
        Some(id)
    }

    /// Lay the next keel on the band's beach, for the first ship in the fleet (flagship first)
    /// that still has a bigger hull to grow into. One slip, one hull at a time.
    pub(crate) fn next_build(&mut self, b: usize) {
        if self.bands[b].build.is_some() || !self.bands[b].settled {
            return;
        }
        // (never your old ship: she's kept as she is, for you to come and take back)
        let next = self.bands[b].members.iter().map(|m| m.ship).find(|&s| self.ship_tier(s) < 2 && !self.afterlife.is_lost(s));
        let Some(for_ship) = next else { return };
        let tier = self.ship_tier(for_ship);
        let kind = self.pirate_cfg.hulls[tier as usize + 1];
        let (site, angle, out) = self.build_site(self.bands[b].home);
        let name = self.random_ship_name();
        let ticks = self.pirate_cfg.build_ticks(tier + 1);
        self.bands[b].build = Some(Build { for_ship, kind, name, site, angle, out, started: self.tick, ticks });
        if self.near_player(site, 40.0) {
            let isl = self.terrain.islands[self.bands[b].home].name.clone();
            self.msg(format!("{} lay the keel of a {} on the beach at {}", self.bands[b].name, kind.spec().name, isl), MsgKind::Warn);
        }
    }

    /// The new hull is done and the ship she's for is at the dock: break up the old boat into
    /// her hold, move the crew across, and row extra hands out from the island.
    fn swap_ships(&mut self, b: usize, m: usize) {
        let old_id = self.bands[b].members[m].ship;
        let ready = self.bands[b].build.as_ref().map(|x| x.for_ship == old_id && x.done(self.tick)).unwrap_or(false);
        if !ready {
            self.bands[b].members[m].stage = Stage::Patrol;
            return;
        }
        let build = self.bands[b].build.take().unwrap();
        let Some(old) = self.ship(old_id).cloned() else { return };
        let home = self.bands[b].home;
        let isl = self.terrain.islands[home].clone();
        let face = Dir8::from_vec(build.out);
        // she's warped out from the slip to wherever they've brought the old boat up
        let dock_c = v2(isl.dock.0 as f32 + 0.5, isl.dock.1 as f32 + 0.5);
        let near = if old.center().dist(dock_c) < 8.0 { self.dock_tile(isl.dock) } else { old.pos };
        let Some(pos) = self.find_spot(near, build.kind, face).or_else(|| self.find_spot(old.pos, build.kind, Dir8::N)) else {
            // nowhere to float her yet: try again next tick
            self.bands[b].build = Some(build);
            return;
        };
        let nid = self.spawn_ship(build.kind, Faction::Pirate, &build.name, &old.captain, pos, face);
        self.outfit(nid, crate::upgrades::Outfitter::Band);
        // the old boat, broken up into the new hull's hold (her timbers first, then what she carried)
        let mut salvage = Inv::new();
        for (item, n) in build_cost(old.kind) {
            salvage.add(item, self.rng.round_stochastic(n as f32 * self.pirate_cfg.salvage));
        }
        // and she comes off the slip with her magazine filled for her guns
        let mut supplies = magazine(build.kind);
        supplies.add(crate::items::Item::Rum, 4 + build.kind.spec().guns);
        let crew = old.crew;
        let band_id = self.bands[b].id;
        {
            let s = self.ship_mut(nid).unwrap();
            s.band = band_id;
            s.crew = crew.min(s.spec().crew);
            s.sail = 0;
            s.hold = Inv::new();
            for (item, n) in salvage.iter().chain(supplies.iter()).chain(old.hold.iter()) {
                s.stow(item, n);
            }
        }
        if let Some(oi) = self.ship_idx(old_id) {
            self.ships[oi].alive = false;
        }
        self.events.push(Event::Splash { pos: old.center() });
        self.events.push(Event::Float { pos: old.center(), text: "broken up".into(), color: 0xd8b070 });
        self.ais.retain(|a| a.ship != old_id);
        self.ais.push(Ai::new(nid, Role::Rover));
        self.bands[b].members[m] = Member::new(nid, Stage::Recruiting);
        // and her crew rows out from the island, as many as its pool of idle hands can spare
        let need = self.draw_hands(b, (build.kind.spec().crew - crew).ceil()) as u32;
        let inland = isl.center + (build.site - isl.center) * 0.35;
        let ship_at = crate::ship::tile_center(pos);
        self.musters.push(Muster { ship: nid, walk: vec![inland, build.site + build.out * 0.6], row: true, n: need, start: self.tick, ticks: 20 });
        if self.near_player(ship_at, 50.0) {
            self.msg(
                format!(
                    "{} launch the {} {} at {} and break up their old {} for her timbers. Hands row out from the island to crew her.",
                    self.bands[b].name,
                    build.kind.spec().name,
                    build.name,
                    isl.name,
                    old.spec().name
                ),
                MsgKind::Warn,
            );
        }
    }

    /// Send a cancelled hull off the slip and out to sea.
    pub(crate) fn sweep_build(&mut self, bd: Build) {
        let progress = bd.progress(self.tick);
        self.events.push(Event::Float { pos: bd.site, text: "swept away!".into(), color: 0xbfe8ff });
        self.swept.push(Swept { at: bd.site, out: bd.out, angle: bd.angle, kind: bd.kind, progress, start: self.tick });
    }

    /// A fleet ship is gone (sunk, sinking or taken). The next strongest leads; the hull on the
    /// slip goes to the next ship in the queue if it fits her, or is swept away. With no ships
    /// left the band is finished.
    pub(crate) fn member_lost(&mut self, b: usize, m: usize) {
        let lost = self.bands[b].members.remove(m);
        self.musters.retain(|x| x.ship != lost.ship);
        let by_you = self.ship(lost.ship).map(|s| s.last_hit_by == Some(self.player) || s.faction == Faction::Player).unwrap_or(false);
        let isl = self.terrain.islands[self.bands[b].home].name.clone();
        if self.bands[b].members.is_empty() {
            let band = self.bands.remove(b);
            self.band_finished(band.id, by_you);
            if let Some(bd) = band.build {
                let (site, kind) = (bd.site, bd.kind);
                self.sweep_build(bd);
                if by_you || self.near_player(site, 60.0) {
                    self.msg(
                        format!(
                            "{} are finished. A great wave takes their half-built {} off the beach at {} and out to sea.",
                            band.name,
                            kind.spec().name,
                            isl
                        ),
                        MsgKind::Good,
                    );
                }
            } else if by_you {
                self.msg(format!("{} are finished.", band.name), MsgKind::Good);
            }
            return;
        }
        // the strongest ship left takes the lead
        if m == 0 {
            let cfg = self.pirate_cfg.clone();
            let mut ms = std::mem::take(&mut self.bands[b].members);
            ms.sort_by_key(|x| std::cmp::Reverse(self.ship(x.ship).map(|s| cfg.tier_of(s.kind)).unwrap_or(0)));
            self.bands[b].members = ms;
        }
        let for_lost = self.bands[b].build.as_ref().map(|x| x.for_ship == lost.ship).unwrap_or(false);
        if for_lost {
            let kind = self.bands[b].build.as_ref().unwrap().kind;
            let heir = self.bands[b]
                .members
                .iter()
                .map(|x| x.ship)
                .find(|&s| self.ship_tier(s) < 2 && !self.afterlife.is_lost(s) && self.pirate_cfg.hulls[self.ship_tier(s) as usize + 1] == kind);
            match heir {
                Some(s) => self.bands[b].build.as_mut().unwrap().for_ship = s,
                None => {
                    let bd = self.bands[b].build.take().unwrap();
                    let site = bd.site;
                    self.sweep_build(bd);
                    if by_you || self.near_player(site, 60.0) {
                        self.msg(
                            format!("With the ship she was for lost, {} abandon the hull on their slip at {}: the sea takes it.", self.bands[b].name, isl),
                            MsgKind::Good,
                        );
                    }
                    self.next_build(b);
                }
            }
        }
    }

    /// A band ship has taken a prize by boarding, with `survivors` of her crew still standing
    /// (a crew that struck). A medium or large ship takes her into the fleet (up to `max_fleet`
    /// ships) and mans her with pressed hands and a prize crew from the band, and she sails home
    /// to be manned in full; a small one, or a full fleet, strips her hold, presses what hands it
    /// has room for and scuttles her. See `prizes.rs`.
    pub(crate) fn band_takes_prize(&mut self, winner: u32, prize: u32, survivors: f32) {
        let Some((b, _)) = self.member_of(winner) else { return };
        if self.bands[b].member(prize).is_some() {
            return; // she's theirs already
        }
        let (Some(wi), Some(pi)) = (self.ship_idx(winner), self.ship_idx(prize)) else { return };
        let tier = self.pirate_cfg.tier_of(self.ships[wi].kind);
        let room = self.bands[b].members.len() < self.pirate_cfg.max_fleet;
        // your ship is never stripped and scuttled: she's kept, hold and all (`respawn.rs`)
        let yours = self.afterlife.is_lost(prize);
        if yours && !room && !self.ships[pi].is_longboat() {
            // no room in the fleet: she sails as a free pirate under a prize crew
            let need = self.prizes.cfg.prize_crew_for(self.ships[pi].spec().crew);
            let give = (self.ships[wi].crew - 1.0).max(0.0).min(need).floor().max(1.0);
            self.ships[wi].crew = (self.ships[wi].crew - give).max(1.0);
            self.ships[pi].crew = give;
            self.ships[pi].band = 0;
            self.ships[pi].faction = Faction::Pirate;
            self.ships[pi].derelict = false;
            self.ais.retain(|a| a.ship != prize);
            self.ais.push(Ai::new(prize, Role::Pirate));
            self.prizes.log.kept += 1;
            return;
        }
        let tier = if yours { tier.max(1) } else { tier };
        let at = self.ships[pi].center();
        let pname = self.ships[pi].name.clone();
        let bname = self.bands[b].name.clone();
        if tier >= 1 && room && !self.ships[pi].is_longboat() {
            let id = self.bands[b].id;
            self.ships[pi].band = id;
            self.ships[pi].faction = Faction::Pirate;
            self.ships[pi].derelict = false;
            let aboard = self.man_prize(winner, prize, survivors);
            self.prizes.log.kept += 1;
            self.ais.retain(|a| a.ship != prize);
            self.ais.push(Ai::new(prize, Role::Rover));
            // she sails home under her prize crew to be manned in full
            let stage = if self.bands[b].settled { Stage::Refitting } else { Stage::Patrol };
            self.bands[b].members.push(Member::new(prize, stage));
            if self.near_player(at, 40.0) {
                let full = self.ships[pi].spec().crew;
                self.msg(
                    format!(
                        "{} take the {} and add her to their fleet ({} ships). A prize crew of {} of her {} sails her home.",
                        bname,
                        pname,
                        self.bands[b].members.len(),
                        aboard,
                        full
                    ),
                    MsgKind::Warn,
                );
            }
            self.next_build(b);
        } else {
            // no hands to spare for a prize crew, or no room for her: plunder and scuttle
            let loot = std::mem::take(&mut self.ships[pi].hold);
            for (item, n) in loot.iter() {
                self.ships[wi].stow(item, n);
            }
            let full = self.full_crew(&self.ships[wi]);
            let room = (full - self.ships[wi].crew).max(0.0);
            let pressed = (self.rng.round_stochastic(survivors * self.prizes.cfg.press_share) as f32).min(room.floor());
            self.prizes.log.pressed += pressed as u32;
            self.prizes.log.scuttled += 1;
            self.ships[wi].crew += pressed;
            self.ships[pi].band = 0;
            self.ships[pi].crew = 0.0;
            self.ships[pi].hull_hp = 0.0;
            self.begin_sinking(pi);
            if self.near_player(at, 40.0) {
                self.msg(format!("{} strip the {} and scuttle her", bname, pname), MsgKind::Info);
            }
        }
    }

    pub(crate) fn pirates_tick(&mut self) {
        // new bands muster at the Crown hubs
        if self.band_cd > 0 {
            self.band_cd -= 1;
        } else {
            self.band_cd = self.pirate_cfg.spawn_every;
            if self.bands.len() < self.pirate_cfg.max_bands {
                self.spawn_band(None);
            }
        }
        // fleet ships that are sunk, sinking or taken are lost to their band
        let mut b = self.bands.len();
        while b > 0 {
            b -= 1;
            let mut m = self.bands[b].members.len();
            while m > 0 {
                m -= 1;
                let (id, ship) = (self.bands[b].id, self.bands[b].members[m].ship);
                let ok =
                    self.ship(ship).map(|s| s.alive && s.sinking.is_none() && s.band == id && s.faction == Faction::Pirate && !s.derelict).unwrap_or(false);
                if !ok {
                    self.member_lost(b, m);
                    if b >= self.bands.len() || self.bands[b].id != id {
                        break; // the band is gone
                    }
                }
            }
        }
        // crews that have finished walking aboard
        let now = self.tick;
        let done: Vec<Muster> = self.musters.iter().filter(|m| now >= m.start + m.ticks as u64).cloned().collect();
        self.musters.retain(|m| now < m.start + m.ticks as u64);
        for mu in done {
            if let Some(s) = self.ship_mut(mu.ship) {
                s.crew = (s.crew + mu.n as f32).min(s.spec().crew);
            }
            if let Some((b, m)) = self.member_of(mu.ship) {
                match self.bands[b].members[m].stage {
                    Stage::Mustering => self.bands[b].members[m].stage = Stage::Outbound,
                    Stage::Recruiting => {
                        self.bands[b].members[m].stage = Stage::Patrol;
                        self.next_build(b);
                    }
                    _ => {}
                }
            }
        }
        for b in 0..self.bands.len() {
            for m in 0..self.bands[b].members.len() {
                if self.bands[b].members[m].stage == Stage::Swapping {
                    self.swap_ships(b, m);
                }
            }
        }
        self.refit_tick();
        // swept hulls tumbling out to sea
        let now = self.tick;
        let mut splashes = Vec::new();
        for s in &self.swept {
            let k = now - s.start;
            if k > 0 && k % 3 == 0 {
                let (p, _, _, _) = s.pose(k as f32 / SWEEP_TICKS as f32);
                splashes.push(p);
            }
        }
        for p in splashes {
            self.events.push(Event::Splash { pos: p });
        }
        self.swept.retain(|s| now < s.start + SWEEP_TICKS as u64);
    }

    /// Whether a band ship should go home and refit: badly knocked about, short-handed, or
    /// down to her last few broadsides.
    pub fn needs_refit(&self, s: &Ship) -> bool {
        let lim = self.pirate_cfg.refit_below;
        let g = s.spec().guns;
        let shot = s.hold.get(crate::items::Item::RoundShot) + s.hold.get(crate::items::Item::ChainShot) + s.hold.get(crate::items::Item::Grape);
        let low = g > 0 && (s.hold.get(crate::items::Item::Powder) < g * 2 || shot < g * 2);
        s.hull_ratio() < lim || s.sail_ratio() < lim * 0.8 || s.crew < self.full_crew(s) * lim || low
    }

    /// The hands a band ship sails with when she's fully manned: the small rig only ever
    /// carries her few, the bigger hulls a full crew.
    fn full_crew(&self, s: &Ship) -> f32 {
        if self.pirate_cfg.tier_of(s.kind) == 0 {
            self.pirate_cfg.small_crew.min(s.spec().crew)
        } else {
            s.spec().crew
        }
    }

    /// Ships lying off home: the island patches them up, fills the magazine and sends out hands.
    /// When she's whole again she goes back out.
    fn refit_tick(&mut self) {
        let rate = self.pirate_cfg.repair_rate;
        for b in 0..self.bands.len() {
            for m in 0..self.bands[b].members.len() {
                if self.bands[b].members[m].stage != Stage::Repairing {
                    continue;
                }
                let id = self.bands[b].members[m].ship;
                let Some(si) = self.ship_idx(id) else { continue };
                // no patching her up while she's being shot at
                if self.tick.saturating_sub(self.ships[si].last_hit_tick) < 30 && self.ships[si].last_hit_by.is_some() {
                    continue;
                }
                let full = magazine(self.ships[si].kind);
                let mc = self.full_crew(&self.ships[si]);
                // fresh hands row out from the island's pool, one at a time
                let hand = if self.tick % 4 == 0 && self.ships[si].crew < mc { self.draw_hands(b, 1.0) } else { 0.0 };
                let manned = self.manned_enough(b, self.ships[si].crew + hand, mc);
                let s = &mut self.ships[si];
                let (mh, ms) = (s.max_hull(), s.spec().sails);
                s.hull_hp = (s.hull_hp + mh * rate).min(mh);
                s.sails_hp = (s.sails_hp + ms * rate).min(ms);
                s.crew = (s.crew + hand).min(mc);
                for (item, n) in full.iter() {
                    let have = s.hold.get(item);
                    if have < n {
                        s.stow(item, n - have);
                    }
                }
                let done = s.hull_hp >= mh - 0.01 && s.sails_hp >= ms - 0.01 && manned;
                if done {
                    self.bands[b].members[m].stage = Stage::Patrol;
                    let at = self.ships[si].center();
                    if self.near_player(at, 40.0) {
                        let (bn, sn) = (self.bands[b].name.clone(), self.ships[si].name.clone());
                        self.msg(format!("{}'s {} is patched up, full of shot and fresh hands, and puts to sea again", bn, sn), MsgKind::Info);
                    }
                }
            }
        }
    }

    /// Who's shooting at one of this band's ships near `c`, if anyone: the whole band turns on
    /// them. Nearest first.
    fn band_attacker(&self, band: &Band, me: &Ship) -> Option<u32> {
        let c = me.center();
        let mut best: Option<(u32, f32)> = None;
        for m in &band.members {
            let Some(s) = self.ship(m.ship) else { continue };
            let Some(by) = s.last_hit_by else { continue };
            if self.tick.saturating_sub(s.last_hit_tick) > 60 || by == me.id {
                continue;
            }
            let Some(t) = self.ship(by) else { continue };
            if t.band == band.id || !t.can_fight() || !self.attackable(t) || !self.hostile(me, t) || t.is_longboat() {
                continue;
            }
            let d = t.center().dist(c);
            if d > self.pirate_cfg.rally_radius {
                continue;
            }
            if best.map(|b| d < b.1).unwrap_or(true) {
                best = Some((by, d));
            }
        }
        best.map(|b| b.0)
    }

    /// Something worth a fight: you, or a pirate not of this band. They only take on what they
    /// reckon they can beat, unless it's already shooting at them.
    fn rover_target(&self, si: usize, band: &Band) -> Option<u32> {
        let me = &self.ships[si];
        if !self.attackable(me) {
            return None;
        }
        let c = me.center();
        let home = self.terrain.islands[band.home].center;
        let sight = self.pirate_cfg.sight * if c.dist(home) < self.terrain.islands[band.home].radius + self.pirate_cfg.home_radius { 1.3 } else { 1.0 };
        // her weight in a fight: hull behind her plate, guns by their casting, and hands
        let strength = |s: &Ship| s.hull_hp / s.plate_def().shot * (s.spec().guns as f32 * s.gun_def().punch + 1.0) * s.crew_ratio().max(0.2);
        // the fleet's weight counts when it's close at hand
        let mine: f32 =
            band.members.iter().filter_map(|m| self.ship(m.ship)).filter(|s| s.center().dist(c) < 12.0).map(strength).sum::<f32>().max(strength(me));
        // whoever's shooting at them counts as much nearer
        self.pick_target(si, 50.0, |t, d, shooting_us| {
            matches!(t.faction, Faction::Player | Faction::Pirate | Faction::Hunter)
                && (!t.is_longboat() || t.id == self.player)
                && (shooting_us || !(d > sight || (self.fog_at(t.center()) > 0.5 && d > 4.0) || mine < strength(t) * 0.55))
        })
    }

    /// A band ship's brain: join the band's fights (the flagship's first, then whoever's
    /// shooting at one of theirs, then an ally's flare, then whatever's worth it), raid and take
    /// your coves, and otherwise sail by her stage: out to settle, territorial patrols round
    /// home, back to fetch a new ship or to refit, and the escorts on the flagship's quarters.
    pub(crate) fn think_rover(&mut self, si: usize, ai: &mut Ai) -> Plan {
        let mut plan = Plan::under(0);
        let me = self.ships[si].clone();
        let Some((b, m)) = self.member_of(me.id) else { return plan };
        let band = self.bands[b].clone();
        let stage = band.members[m].stage;
        let escort = m > 0;
        let flag = band.flagship();
        let c = me.center();
        let isl = &self.terrain.islands[band.home];
        let (home_c, home_r, dock) = (isl.center, isl.radius, isl.dock);
        if matches!(stage, Stage::Mustering | Stage::Swapping | Stage::Recruiting) {
            return plan;
        }
        // fights: pick them out of Crown waters, and give up chasing too far from home
        let leash = home_r + self.pirate_cfg.roam_radius * 1.4;
        // an ally's signal flare within reach: they come to its help (see `factions.rs`)
        let call = if matches!(stage, Stage::Patrol | Stage::Outbound) { self.flare_call(&band, c) } else { None };
        let roving = stage == Stage::Outbound || (escort && band.stage() == Stage::Outbound) || call.is_some();
        self.keep_target(si, ai, ROVER_LEASH, roving || c.dist(home_c) < leash);
        if ai.target.is_none() && stage != Stage::Returning {
            // escorts join the flagship's fight first
            let flag_target = if escort { self.ais.iter().find(|a| a.ship == flag).and_then(|a| a.target) } else { None };
            // then whoever's shooting at any of their ships, then whatever's worth a fight
            let pick = flag_target
                .filter(|&t| self.ship(t).map(|t| t.can_fight() && self.attackable(t) && self.hostile(&me, t)).unwrap_or(false))
                .or_else(|| self.band_attacker(&band, &me))
                .or_else(|| {
                    // whoever the flare's against, once they're in reach
                    call.map(|x| x.1)
                        .filter(|&t| self.ship(t).map(|t| t.center().dist(c) < 18.0 && self.attackable(t) && self.hostile(&me, t)).unwrap_or(false))
                })
                .or_else(|| if stage == Stage::Refitting { None } else { self.rover_target(si, &band) });
            if let Some(t) = pick {
                ai.target = Some(t);
                ai.goal = None;
                ai.path.clear();
                if t == self.player && escort {
                    // only say so if it's the escorts turning on you to cover one of theirs
                } else if t == self.player {
                    self.msg(format!("Sail ho! {}'s {} {} comes about to engage", band.name, me.spec().name, me.name), MsgKind::Bad);
                } else if self.estate.fleet.contains(&t) && !escort {
                    let other = self.ship(t).map(|s| s.name.clone()).unwrap_or_default();
                    self.msg(format!("{}'s {} {} comes about to engage your consort the {}", band.name, me.spec().name, me.name, other), MsgKind::Bad);
                } else if t != self.player && !escort && self.near_player(c, 30.0) {
                    let other = self.ship(t).map(|s| s.name.clone()).unwrap_or_default();
                    self.msg(format!("Pirates at each other's throats: the {} runs out her guns at the {}", me.name, other), MsgKind::Info);
                }
            }
        }
        if let Some(t) = ai.target {
            let doc = self.doctrine(si, ai.role);
            return self.engage(si, t, doc);
        }
        // raiding your cove (see `holdings.rs`)
        if let Some(p) = self.raider_plan(si, ai) {
            return p;
        }
        // going to take a cove of yours while your colours are down (see `respawn.rs`)
        if let Some(p) = self.contender_plan(si, ai) {
            return p;
        }
        match stage {
            Stage::Repairing => {
                // lying off home, hove to, while they patch her up (unless a fight has drawn
                // her off, when she makes for home again)
                if c.dist(home_c) > home_r + HOME_WATERS * 2.0 {
                    self.bands[b].members[m].stage = Stage::Refitting;
                }
                plan.sail = 0;
            }
            Stage::Outbound | Stage::Returning | Stage::Refitting => {
                let dd = c.dist(v2(dock.0 as f32 + 0.5, dock.1 as f32 + 0.5));
                let mb = &mut self.bands[b].members[m];
                if dd < mb.best_d - 0.5 {
                    mb.best_d = dd;
                    mb.stall = 0;
                } else {
                    mb.stall += 1;
                }
                let home_waters = c.dist(home_c) < home_r + HOME_WATERS && mb.stall > 60;
                if mb.stall > 150 && !home_waters {
                    if stage == Stage::Outbound && !band.settled {
                        // there's no getting in to that island: they'll settle for another
                        let alt = self.home_candidates(c).into_iter().find(|&i| i != band.home);
                        if let Some(h) = alt {
                            self.bands[b].home = h;
                            self.bands[b].hands = self.fresh_pool(h);
                        }
                    }
                    let mb = &mut self.bands[b].members[m];
                    mb.best_d = f32::MAX;
                    mb.stall = 0;
                    if stage == Stage::Returning {
                        // she can't get right in: they'll swap where she lies
                        mb.stage = Stage::Swapping;
                    } else if stage == Stage::Refitting && c.dist(home_c) < home_r + HOME_WATERS * 2.0 {
                        // near enough: the boats can come out to her
                        mb.stage = Stage::Repairing;
                    }
                    ai.goal = None;
                    ai.path.clear();
                    return plan;
                }
                if self.arrived(si, dock, 5.0) || home_waters {
                    let mb = &mut self.bands[b].members[m];
                    mb.best_d = f32::MAX;
                    mb.stall = 0;
                    if stage == Stage::Outbound {
                        mb.stage = Stage::Patrol;
                        self.bands[b].settled = true;
                        self.next_build(b);
                        // neighbours in the region: allies or enemies (see `factions.rs`)
                        self.band_settled(band.id);
                    } else if stage == Stage::Refitting {
                        mb.stage = Stage::Repairing;
                    } else {
                        mb.stage = Stage::Swapping;
                    }
                    ai.goal = None;
                    ai.path.clear();
                    return plan;
                }
                plan.steer = self.follow_path(si, ai, dock);
                if plan.steer.is_none() {
                    // no route for her hull: just head for it
                    plan.steer = Some(v2(dock.0 as f32 + 0.5, dock.1 as f32 + 0.5));
                }
                plan.sail = 2;
            }
            _ => {
                if band.build.as_ref().map(|bd| bd.for_ship == me.id && bd.done(self.tick)).unwrap_or(false) {
                    self.bands[b].members[m].stage = Stage::Returning;
                    if self.near_player(c, 40.0) {
                        self.msg(
                            format!(
                                "{}'s new {} is finished: the {} makes for {} to fetch her",
                                band.name,
                                band.build.as_ref().unwrap().kind.spec().name,
                                me.name,
                                self.terrain.islands[band.home].name
                            ),
                            MsgKind::Info,
                        );
                    }
                    ai.goal = None;
                    ai.path.clear();
                    return plan;
                }
                if band.settled && self.needs_refit(&me) {
                    self.bands[b].members[m].stage = Stage::Refitting;
                    if self.near_player(c, 40.0) {
                        self.msg(format!("The {} of {} breaks off and limps for home to refit", me.name, band.name), MsgKind::Info);
                    }
                    ai.goal = None;
                    ai.path.clear();
                    return plan;
                }
                if escort {
                    // keep station off the flagship's quarter, further back the further down the line
                    if let Some(l) = self.ship(flag).cloned() {
                        let (steer, sail) = self.hold_station(si, World::station_off(&l, m), &l);
                        plan.steer = Some(steer);
                        plan.sail = sail;
                    }
                    return plan;
                }
                // answering an ally's flare: crack on for it
                if let Some((p, _)) = call {
                    self.answer_flare(band.id, p, c);
                    let g = (p.x as i32, p.y as i32);
                    plan.steer = self.follow_path(si, ai, g).or(Some(p));
                    plan.sail = 2;
                    return plan;
                }
                // territorial: work round the home island, ranging further now and then
                if ai.goal.map(|g| self.arrived(si, g, 3.0)).unwrap_or(true) {
                    ai.goal = None;
                    ai.path.clear();
                    let roam = self.rng.chance(self.pirate_cfg.roam_chance);
                    let r = if roam { self.pirate_cfg.roam_radius } else { self.pirate_cfg.home_radius };
                    // a band with a real ship under it goes looking for its neighbours on some of
                    // its excursions: off the nearest rival's island, to pick a fight
                    let rival = if roam && self.ship_tier(me.id) >= 1 && self.rng.chance(self.pirate_cfg.hunt_chance) {
                        self.bands
                            .iter()
                            .filter(|o| o.id != band.id && o.settled)
                            .map(|o| self.terrain.islands[o.home].center)
                            .filter(|p| p.dist(home_c) < self.pirate_cfg.roam_radius * 2.0)
                            .min_by(|a, b| a.dist(home_c).partial_cmp(&b.dist(home_c)).unwrap())
                    } else {
                        None
                    };
                    // a band at war sends some of its patrols to the enemy's waters (`factions.rs`)
                    let rival = match self.war_target(band.id, home_c) {
                        Some(p) => Some(p),
                        None => rival,
                    };
                    ai.goal = match rival {
                        Some(p) => self.random_deep_goal(p, self.pirate_cfg.home_radius, me.kind),
                        None => self.random_deep_goal(home_c, home_r + r, me.kind),
                    };
                }
                if let Some(g) = ai.goal {
                    plan.steer = self.follow_path(si, ai, g);
                    if plan.steer.is_none() {
                        ai.goal = None;
                    }
                }
                plan.sail = 1;
            }
        }
        plan
    }
}

/// A full magazine for a hull's guns: what a new ship comes off the slip with, and what the
/// island tops her up to when she refits.
pub fn magazine(kind: HullKind) -> Inv {
    let g = kind.spec().guns;
    Inv::with(&[
        (crate::items::Item::Powder, g * 8),
        (crate::items::Item::RoundShot, g * 6),
        (crate::items::Item::ChainShot, g * 2),
        (crate::items::Item::Grape, g * 2),
    ])
}

/// Nearest point to `p` on a segment.
fn closest_on(seg: (Vec2, Vec2), p: Vec2) -> Vec2 {
    let (a, b) = seg;
    let ab = b - a;
    let l2 = ab.dot(ab).max(1e-6);
    a + ab * ((p - a).dot(ab) / l2).clamp(0.0, 1.0)
}

impl World {
    /// Debug and tuning: put a band to sea at `at`, already settled on the nearest island it
    /// could claim, with a fleet of the given hulls (flagship first), fully manned and with
    /// full magazines, keeping station in a loose line astern. Returns the band id.
    pub fn debug_band_fleet(&mut self, kinds: &[HullKind], at: Vec2, facing: Dir8) -> Option<u32> {
        if kinds.is_empty() {
            return None;
        }
        let home = self.home_candidates(at).into_iter().next()?;
        let id = self.next_band;
        self.next_band += 1;
        let cap = self.random_captain();
        let mut members = Vec::new();
        for (k, &kind) in kinds.iter().enumerate() {
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            let back = if k == 0 { 0.0 } else { (5.0 + 2.5 * ((k - 1) / 2) as f32) * crate::ship::HULL_SCALE };
            let off = if k == 0 { 0.0 } else { 2.2 * side };
            let p = at - facing.vec() * back + facing.rot(2).vec() * off;
            let pos = self.find_spot(crate::ship::tile_of(p), kind, facing)?;
            let sname = self.random_ship_name();
            let sid = self.spawn_ship(kind, Faction::Pirate, &sname, &cap, pos, facing);
            self.outfit(sid, crate::upgrades::Outfitter::Band);
            let g = kind.spec().guns;
            let s = self.ship_mut(sid).unwrap();
            s.band = id;
            s.crew = s.spec().crew;
            s.sail = 1;
            s.hold = Inv::with(&[
                (crate::items::Item::Powder, g * 30 + 20),
                (crate::items::Item::RoundShot, g * 24 + 20),
                (crate::items::Item::ChainShot, g * 4),
                (crate::items::Item::Grape, g * 4),
            ]);
            self.ais.push(Ai::new(sid, Role::Rover));
            members.push(Member::new(sid, Stage::Patrol));
        }
        let hands = self.fresh_pool(home);
        self.bands.push(Band { id, name: format!("{}'s crew", cap), color: band_color(id), hub: 0, home, members, build: None, settled: true, hands });
        Some(id)
    }
}
