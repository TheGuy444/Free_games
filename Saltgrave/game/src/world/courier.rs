//! The courier: a safe run home with a hold of goods.

use super::*;

/// Which way a Crown escort takes you.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscortRun {
    /// From Crown waters out to a drop in the Deep.
    Out,
    /// From the Fringe home to the nearest hub's harbor.
    In,
}

impl World {
    pub fn courier_cooldown(&self) -> u64 {
        self.captain.courier_ready.saturating_sub(self.tick)
    }

    pub fn courier_check(&self) -> Result<(), String> {
        let Some(s) = self.player_ship() else { return Err("You need a ship".into()) };
        if !s.spec().courier_ok {
            return Err(format!("The courier never carries a {} — use the shipping lane", s.spec().name));
        }
        if s.hold.load() > COURIER_HOLD_CAP {
            return Err(format!("Light holds only: {} / {} cargo (a Schooner's hold)", s.hold.load(), COURIER_HOLD_CAP));
        }
        let cd = self.courier_cooldown();
        if cd > 0 {
            let secs = (cd as f32 * TICK_SECS) as u32;
            return Err(format!("Courier cooldown: {}:{:02}", secs / 60, secs % 60));
        }
        Ok(())
    }

    /// Outbound: the escort drops you at a random point out in the Deep, with ~60s of cover.
    pub fn courier_out(&mut self) -> Result<(), String> {
        self.courier_check()?;
        let kind = self.player_ship().unwrap().kind;
        let mut spot = None;
        for _ in 0..400 {
            // somewhere in the Fringe, a few minutes' sail outside the Reef Line
            let a = self.rng.range_f(0.0, std::f32::consts::TAU);
            let at = &self.terrain.atlas;
            let rr = at.reef_r(a);
            let p = at.center + sg_engine::math::angle_vec(a) * (rr + self.rng.range_f(0.08, 0.17) * (at.spec.wall_r - rr));
            let facing = Dir8::from_vec(p - self.terrain.center());
            let tp = tile_of(p);
            if self.fits(kind, tp, facing) && !self.blocked(self.player, kind, tp, facing) && self.terrain.current_near(p).is_none() {
                spot = Some((tp, facing));
                break;
            }
        }
        let Some((tp, facing)) = spot else { return Err("No safe drop point found".into()) };
        let tick = self.tick;
        {
            let s = self.ship_mut(self.player).unwrap();
            s.pos = tp;
            s.prev_pos = tp;
            s.set_facing(facing);
            s.prev_facing = facing;
            s.sail = 1;
            s.sub = sg_engine::math::Vec2::ZERO;
            s.rudder = 0.0;
            s.settle();
            s.cover = COURIER_COVER;
            s.move_acc = 0.0;
            s.way = 0.0;
        }
        self.captain.courier_ready = tick + COURIER_COOLDOWN;
        self.pstate = PlayerState::Sailing;
        self.was_safe = false;
        self.dock_ticks = 0;
        // the escort that brought you, sailing off
        let esc_pos = self.find_spot((tp.0 - 20, tp.1 + 14), HullKind::Brigantine, facing.rot(2));
        if let Some(ep) = esc_pos {
            let id = self.spawn_ship(HullKind::Brigantine, Faction::Crown, "Crown escort", "the Crown", ep, facing.rot(-1));
            let s = self.ship_mut(id).unwrap();
            s.ttl = Some(COURIER_COVER);
            s.sail = 2;
            self.ais.push(Ai::new(id, crate::ai::Role::Escort));
        }
        self.start_voyage();
        self.complete(0);
        self.msg("The courier drops you in the Deep. ~60s of cover while the escort leaves.", MsgKind::Info);
        Ok(())
    }

    /// Which way a Crown escort would take you from where you are now, if one will come at
    /// all: out to the Deep from inside Crown waters, or home from the Fringe (the band just
    /// outside the Reef Line, where the courier drops you). Only at sea; it says nothing about
    /// whether you can have one yet (see `escort_check`).
    pub fn escort_offer(&self) -> Option<EscortRun> {
        if self.pstate != PlayerState::Sailing {
            return None;
        }
        let c = self.player_ship()?.center();
        if self.terrain.sd_at(c) < 0.0 {
            Some(EscortRun::Out)
        } else if self.terrain.atlas.band_at(c) == crate::atlas::Band::Fringe {
            Some(EscortRun::In)
        } else {
            None
        }
    }

    /// Whether an escort will come for you now: at sea where one's offered, aboard, not in a
    /// fight (grappled, sinking, or hit in the last ~30s), not in mutiny, none already coming,
    /// and the courier's own rules (hull, hold, cooldown).
    pub fn escort_check(&self) -> Result<EscortRun, String> {
        if self.pstate != PlayerState::Sailing {
            return Err("The Crown escorts only answer ships at sea".into());
        }
        let Some(s) = self.player_ship() else { return Err("You need a ship".into()) };
        let Some(run) = self.escort_offer() else {
            return Err("Too far out: the escorts only answer in Crown waters and the Fringe".into());
        };
        if self.flare_wait.is_some() || self.escort_wait.is_some() {
            return Err("An escort is already on its way".into());
        }
        if self.voyage.station == crate::voyage::Station::Overboard {
            return Err("Get back aboard first".into());
        }
        if self.crew.mutiny.is_some() {
            return Err("Not with the crew in mutiny!".into());
        }
        if s.boarding.is_some() || s.sinking.is_some() {
            return Err("Not while you're grappled!".into());
        }
        if s.last_hit_by.is_some() && self.tick.saturating_sub(s.last_hit_tick) < ESCORT_FIGHT_GRACE {
            return Err("Not in the middle of a fight: break off first".into());
        }
        self.courier_check()?;
        Ok(run)
    }

    /// Call a Crown escort from the pause menu (or the flare key): out to the Deep from Crown
    /// waters, or home to the nearest hub from the Fringe. It comes alongside in ~5s.
    pub fn request_escort(&mut self) -> Result<String, String> {
        let run = self.escort_check()?;
        let c = self.player_ship().unwrap().center();
        self.events.push(Event::Flare { pos: c });
        match run {
            EscortRun::Out => {
                self.escort_wait = Some(ESCORT_WAIT);
                Ok("Signal hoisted for the courier. Hold on ~5s for the escort out...".into())
            }
            EscortRun::In => {
                self.flare_wait = Some(ESCORT_WAIT);
                Ok("Signal flare away! Hold on ~5s for the escort...".into())
            }
        }
    }

    /// Inbound by the flare key: as `request_escort`, but only for the run home.
    pub(super) fn courier_flare(&mut self) {
        if self.flare_wait.is_some() {
            return;
        }
        if self.escort_offer() == Some(EscortRun::Out) {
            self.msg("You're already in Crown waters", MsgKind::Info);
            return;
        }
        match self.request_escort() {
            Ok(m) => self.msg(m, MsgKind::Info),
            Err(e) => self.msg(e, MsgKind::Warn),
        }
    }

    /// Why a called escort turns back, if it does: you're fighting, ashore or docked, or in
    /// the water.
    fn escort_called_off(&self) -> Option<&'static str> {
        let Some(p) = self.player_ship() else { return Some("The escort turns back: you've no ship") };
        if self.pstate != PlayerState::Sailing {
            return Some("The escort turns back");
        }
        let hit = p.last_hit_by.is_some() && self.tick.saturating_sub(p.last_hit_tick) < ESCORT_FIGHT_GRACE;
        if p.boarding.is_some() || p.sinking.is_some() || hit {
            return Some("The escort turns back — you're in a fight");
        }
        if self.voyage.station == crate::voyage::Station::Overboard {
            return Some("The escort turns back — you went over the side");
        }
        None
    }

    /// The escort out: it comes alongside, and the courier takes you to the Deep.
    fn escort_out_tick(&mut self) {
        let Some(t) = self.escort_wait else { return };
        if let Some(why) = self.escort_called_off() {
            self.escort_wait = None;
            self.msg(why, MsgKind::Bad);
            return;
        }
        if t > 0 {
            self.escort_wait = Some(t - 1);
            return;
        }
        self.escort_wait = None;
        // the mate's course and the anchor don't come with you
        self.voyage.course = None;
        self.voyage.anchor = None;
        self.work = None;
        if let Err(e) = self.courier_out() {
            self.msg(format!("The escort can't take you: {}", e), MsgKind::Warn);
        }
    }

    pub(super) fn courier_tick(&mut self) {
        self.escort_out_tick();
        let Some(t) = self.flare_wait else { return };
        if let Some(why) = self.escort_called_off() {
            self.flare_wait = None;
            self.msg(why, MsgKind::Bad);
            return;
        }
        let Some(p) = self.player_ship().cloned() else {
            self.flare_wait = None;
            return;
        };
        if t > 0 {
            self.flare_wait = Some(t - 1);
            return;
        }
        self.flare_wait = None;
        let kind = p.kind;
        let hub = self.terrain.nearest_hub(p.center());
        let dock = self.dock_tile(self.terrain.hub_dock(hub));
        let spot = self.find_spot(dock, kind, Dir8::SE).unwrap_or(dock);
        let tick = self.tick;
        let s = self.ship_mut(self.player).unwrap();
        s.pos = spot;
        s.prev_pos = spot;
        s.set_facing(Dir8::SE);
        s.prev_facing = Dir8::SE;
        s.sail = 0;
        s.sub = sg_engine::math::Vec2::ZERO;
        s.rudder = 0.0;
        s.settle();
        s.way = 0.0;
        s.lane_flag = 0;
        self.captain.courier_ready = tick + COURIER_COOLDOWN;
        self.was_safe = true;
        self.work = None;
        self.dock(DockSite::Hub(hub));
        let hn = self.terrain.hub_name(hub).to_string();
        self.msg(format!("The escort brings you safe into {} harbor", hn), MsgKind::Good);
    }
}
