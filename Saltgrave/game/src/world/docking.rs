//! Docking at hubs and coves, going ashore, the hangar.

use super::*;

/// How far your fairway runs out to sea from the berth. Nobody else may lie in it, so you can
/// always cast off and sail straight out.
pub const FAIRWAY_LEN: f32 = 12.0;
/// How far it runs back from the berth line (behind your stern, under the pier root).
const FAIRWAY_BACK: f32 = 3.0;
/// Its half-width: the broadest hull you could sail, and a little over.
pub const FAIRWAY_HW: f32 = 1.05;
/// Keep clear of the pier by this much (past its half-width).
const PIER_CLEAR: f32 = 0.15;

impl World {
    /// Whether a point lies in a hub's fairway: the water along your berth and out from it to
    /// sea, kept clear so you can always come and go.
    pub fn in_fairway(&self, hub: usize, p: Vec2) -> bool {
        let h = &self.terrain.harbors[hub];
        let d = h.facing.vec();
        let rel = p - h.berth;
        let along = rel.dot(d);
        let across = (rel.x * -d.y + rel.y * d.x).abs();
        along > -FAIRWAY_BACK && along < FAIRWAY_LEN && across < FAIRWAY_HW
    }

    /// Whether a hull lying here would be in the hub's fairway.
    pub fn hull_in_fairway(&self, hub: usize, kind: HullKind, pos: (i32, i32), facing: Dir8) -> bool {
        Ship::footprint_at(kind, pos, facing).into_iter().any(|p| self.in_fairway(hub, p))
    }

    /// A visitor's berth at a hub for a hull of `kind` (ship `id` moving, or 0 for a new one):
    /// bow to seaward like yours, clear of your fairway, the pier and every other hull, the
    /// nearest such spot to `near`.
    pub fn visitor_berth(&self, hub: usize, id: u32, kind: HullKind, near: Vec2) -> Option<(i32, i32)> {
        let h = &self.terrain.harbors[hub];
        let f = h.facing;
        let d = f.vec();
        let side = v2(-d.y, d.x);
        let pier = [h.pier.0 - d * 0.5, h.pier.1];
        let step = 3.0 * TILE;
        let mut spots: Vec<(f32, (i32, i32))> = Vec::new();
        for i in -6..=36 {
            for j in -24..=24 {
                let t = tile_of(h.berth + d * (i as f32 * step) + side * (j as f32 * step));
                spots.push((tile_center(t).dist(near), t));
            }
        }
        spots.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        spots.into_iter().map(|x| x.1).find(|&t| {
            self.fits(kind, t, f)
                && !self.blocked(id, kind, t, f)
                && Ship::footprint_at(kind, t, f)
                    .into_iter()
                    .all(|p| !self.in_fairway(hub, p) && crate::atlas::polyline_dist(p, &pier) > h.pier_hw + PIER_CLEAR)
        })
    }

    /// Bring an NPC ship (index `si`) in to a visitor's berth at a hub and tie her up there,
    /// out of your way. False if the harbor's full: she stays where she is.
    pub(crate) fn moor_visitor(&mut self, si: usize, hub: usize) -> bool {
        let (id, kind, c) = (self.ships[si].id, self.ships[si].kind, self.ships[si].center());
        let Some(t) = self.visitor_berth(hub, id, kind, c) else { return false };
        let f = self.terrain.harbors[hub].facing;
        let s = &mut self.ships[si];
        s.pos = t;
        s.prev_pos = t;
        s.set_facing(f);
        s.prev_facing = f;
        s.sail = 0;
        s.move_acc = 0.0;
        s.way = 0.0;
        s.sub = Vec2::ZERO;
        s.rudder = 0.0;
        s.settle();
        true
    }

    /// The hub whose harbor a point is in and whose berth is yours: where you're docked, or
    /// the harbor your ship is in.
    fn your_harbor(&self) -> Option<usize> {
        match self.pstate {
            PlayerState::Docked(DockSite::Hub(h)) => Some(h),
            _ => self.player_ship().and_then(|s| self.harbor_at(s.center())),
        }
    }

    /// The harbor master keeps your fairway clear: any hull lying stopped in it (come in to
    /// trade, mustering, or stuck against yours) is warped across to a visitor's berth.
    /// `all` moves everyone in it, under way or not (as you cast off).
    pub fn clear_fairway(&mut self, hub: usize, all: bool) {
        for si in 0..self.ships.len() {
            let s = &self.ships[si];
            if s.id == self.player || !s.alive || s.sinking.is_some() || s.boarding.is_some() || s.faction == Faction::Crown {
                continue;
            }
            if !all && s.sail > 0 && s.speed_now > 0.04 {
                continue;
            }
            if s.center().dist(self.terrain.harbors[hub].berth) > FAIRWAY_LEN + 4.0 || !self.hull_in_fairway(hub, s.kind, s.pos, s.facing) {
                continue;
            }
            self.moor_visitor(si, hub);
        }
    }

    /// Every few ticks, keep the fairway of the harbor you're in clear.
    pub(crate) fn keep_fairway(&mut self) {
        if self.tick % 5 != 0 {
            return;
        }
        if let Some(hub) = self.your_harbor() {
            self.clear_fairway(hub, false);
        }
    }

    pub fn dock_available(&self) -> Option<DockSite> {
        let p = self.player_ship()?;
        let c = p.center();
        if let Some(h) = self.harbor_at(c) {
            return Some(DockSite::Hub(h));
        }
        for cv in &self.coves {
            let (x, y) = self.terrain.islands[cv.island].dock;
            if v2(x as f32 + 0.5, y as f32 + 0.5).dist(c) < crate::ship::SHORE_REACH {
                return Some(DockSite::Cove(cv.island));
            }
        }
        None
    }

    pub fn dock(&mut self, site: DockSite) {
        self.pstate = PlayerState::Docked(site);
        self.work = None;
        self.dock_ticks = 0;
        let mut longboat_home = false;
        if let Some(s) = self.ship_mut(self.player) {
            s.sail = 0;
            if matches!(site, DockSite::Hub(_) | DockSite::Cove(_)) {
                // NPC deckhands are hired freely in port; upkeep is what costs.
                if !s.is_longboat() {
                    s.crew = s.spec().crew;
                    s.fed = true;
                } else if matches!(site, DockSite::Hub(_)) {
                    longboat_home = true;
                }
            }
        }
        if longboat_home {
            if let Some(s) = self.ship_mut(self.player) {
                s.alive = false;
            }
            self.player = 0;
            self.complete(8);
            let hn = match site {
                DockSite::Hub(h) => self.terrain.hub_name(h).to_string(),
                _ => "the".into(),
            };
            self.msg(format!("You row into {} harbor. Nobody is ever stranded: a free cutter waits at the yard.", hn), MsgKind::Info);
        }
    }

    /// Tie your ship up alongside the hub's pier: on the berth line, bow to seaward, as close
    /// in as her length allows. True if she's there.
    pub fn berth(&mut self, hub: usize) -> bool {
        if self.moored(hub).is_some() {
            return true;
        }
        let h = self.terrain.harbors[hub].clone();
        let Some(s) = self.player_ship() else { return false };
        if s.is_longboat() {
            return false;
        }
        let (kind, id) = (s.kind, s.id);
        let d = h.facing.vec();
        for k in 0..60 {
            let t = tile_of(h.berth + d * (k as f32 * TILE));
            if self.fits(kind, t, h.facing) && !self.blocked(id, kind, t, h.facing) {
                let s = self.ship_mut(id).unwrap();
                s.pos = t;
                s.prev_pos = t;
                s.set_facing(h.facing);
                s.prev_facing = h.facing;
                s.sail = 0;
                s.move_acc = 0.0;
                s.way = 0.0;
                s.sub = sg_engine::math::Vec2::ZERO;
                s.rudder = 0.0;
                s.settle();
                return true;
            }
        }
        false
    }

    /// Your ship, if she's docked here and tied up at the berth.
    pub fn moored(&self, hub: usize) -> Option<&Ship> {
        if self.pstate != PlayerState::Docked(DockSite::Hub(hub)) {
            return None;
        }
        let h = &self.terrain.harbors[hub];
        let d = h.facing.vec();
        self.player_ship().filter(|s| {
            let off = s.center() - h.berth;
            !s.is_longboat() && s.facing == h.facing && (off.x * -d.y + off.y * d.x).abs() < 0.12 && off.dot(d) > -0.1 && off.dot(d) < 9.5
        })
    }

    /// Where you'd row ashore from here: the island and the beach point nearest your ship.
    pub fn landing_spot(&self) -> Option<(usize, Vec2)> {
        let s = self.player_ship()?;
        if s.is_longboat() {
            return None;
        }
        let c = s.center();
        let isl = self.terrain.island_near(c, crate::ship::SHORE_REACH)?;
        let i = &self.terrain.islands[isl];
        if i.kind == IslandKind::Hub {
            return None;
        }
        // row straight in toward the island's heart until there's sand under the keel
        let dir = (i.center - c).norm();
        let mut d = 0.0;
        while d < crate::ship::SHORE_REACH + 2.0 {
            let p = c + dir * d;
            if self.terrain.height_at(p) > 0.06 {
                return Some((isl, p));
            }
            d += 0.05;
        }
        None
    }

    /// Drop anchor and row ashore.
    pub fn go_ashore(&mut self) -> Result<(usize, Vec2), String> {
        if self.pstate != PlayerState::Sailing {
            return Err("Not now".into());
        }
        let (isl, at) = self.landing_spot().ok_or("No beach close enough to row to: close the shore")?;
        let pid = self.player;
        if let Some(s) = self.ship_mut(pid) {
            s.sail = 0;
            s.move_acc = 0.0;
            s.way = 0.0;
        }
        self.pstate = PlayerState::Ashore(isl);
        self.crew.landing = Some(at);
        if self.crew.order == crate::crew::Order::MakeShot && !self.crew.mates.is_empty() {
            self.msg("Your hands row ashore with you to gather stones for shot", MsgKind::Info);
        }
        Ok((isl, at))
    }

    /// Row back out to your ship.
    pub fn return_aboard(&mut self) {
        if matches!(self.pstate, PlayerState::Ashore(_)) {
            self.pstate = PlayerState::Sailing;
            self.crew.landing = None;
            self.mates_come_aboard();
        }
    }

    pub fn undock(&mut self) {
        if self.player == 0 {
            return;
        }
        let from_hub = matches!(self.pstate, PlayerState::Docked(DockSite::Hub(_)));
        if let PlayerState::Docked(DockSite::Hub(h)) = self.pstate {
            self.clear_fairway(h, true);
        }
        self.pstate = PlayerState::Sailing;
        if from_hub {
            self.sign_on_mates();
        }
    }

    /// Big hulls get thrown out of Crown harbors after a while.
    pub fn dock_tick(&mut self) {
        if let PlayerState::Docked(DockSite::Hub(_)) = self.pstate {
            if let Some(s) = self.player_ship() {
                if s.spec().deep {
                    self.dock_ticks += 1;
                    // fair warning first: you may be ashore at the stalls, nowhere near the
                    // store's board that counts it down
                    let left = BIG_HULL_DOCK_LIMIT.saturating_sub(self.dock_ticks);
                    if left == BIG_HULL_WARN_TICKS {
                        self.msg("The harbor master wants your big hull out of the berth within the minute. Finish up ashore", MsgKind::Warn);
                    } else if left == BIG_HULL_WARN_TICKS / 4 {
                        self.msg("The harbor master's shouting from the pier: your hull goes out in a few seconds!", MsgKind::Bad);
                    }
                    if self.dock_ticks > BIG_HULL_DOCK_LIMIT {
                        self.pstate = PlayerState::Sailing;
                        self.msg("The harbor master sends your big hull back out the lane", MsgKind::Warn);
                    }
                }
            }
        }
    }

    pub fn claim_free_cutter(&mut self) -> Result<(), String> {
        if let Some(s) = self.player_ship() {
            if !s.is_longboat() {
                return Err("You already have a ship".into());
            }
        }
        // find her a berth first: if the harbor's full, you keep the longboat
        let dock = self.dock_tile(self.terrain.hub_dock(self.docked_hub()));
        let pos = self.find_spot_ignoring(dock, HullKind::Cutter, Dir8::SE, self.player).ok_or("The harbor is crowded — try again")?;
        if let Some(s) = self.ship_mut(self.player) {
            s.alive = false;
        }
        let name = format!("Driftwood {}", ["II", "III", "IV", "V", "VI", "VII"][(self.captain.ships_lost as usize).min(5)]);
        let id = self.spawn_ship(HullKind::Cutter, Faction::Player, &name, "You", pos, Dir8::SE);
        self.player = id;
        let s = self.ship_mut(id).unwrap();
        s.hold = Inv::with(&[(Item::Powder, 8)]);
        self.ships.retain(|s| s.alive || s.id == id);
        Ok(())
    }

    /// Store current ship in the hub hangar and sail another one.
    pub fn hangar_swap(&mut self, idx: usize) -> Result<(), String> {
        if idx >= self.captain.hangar.len() {
            return Err("No such ship".into());
        }
        let hub = self.docked_hub();
        if self.captain.hangar[idx].hub != hub {
            let at = self.terrain.hub_name(self.captain.hangar[idx].hub).to_string();
            return Err(format!("That ship is laid up at {}", at));
        }
        // find her a berth before anything changes hands: if the harbor's full, both ships
        // stay where they are (the one you sail now gives up her berth)
        let dock = self.dock_tile(self.terrain.hub_dock(hub));
        let pos = self.find_spot_ignoring(dock, self.captain.hangar[idx].kind, Dir8::SE, self.player).ok_or("The harbor is crowded")?;
        let stored = self.captain.hangar.remove(idx);
        if let Some(cur) = self.player_ship().cloned() {
            if !cur.is_longboat() {
                self.captain.hangar.push(StoredShip {
                    hub,
                    kind: cur.kind,
                    name: cur.name.clone(),
                    hold: cur.hold.clone(),
                    hull_hp: cur.hull_hp,
                    sails_hp: cur.sails_hp,
                    refits: cur.refits,
                    guns: cur.guns,
                    plate: cur.plate,
                });
            }
            self.ship_mut(cur.id).unwrap().alive = false;
            self.ships.retain(|s| s.alive);
        }
        let id = self.spawn_ship(stored.kind, Faction::Player, &stored.name, "You", pos, Dir8::SE);
        let s = self.ship_mut(id).unwrap();
        s.hold = stored.hold;
        s.hull_hp = stored.hull_hp;
        s.sails_hp = stored.sails_hp;
        s.refits = stored.refits;
        s.guns = stored.guns;
        s.plate = stored.plate;
        self.player = id;
        if let Some(i) = self.ship_idx(id) {
            self.heal_scars(i);
        }
        Ok(())
    }
}
