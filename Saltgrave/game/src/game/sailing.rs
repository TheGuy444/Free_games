//! At sea: the helm's keys, rowing ashore, and the action prompts along the bottom of the screen.

use super::*;
use crate::audio::{Cue, Weapon};

impl Game {
    /// Put the captain straight ashore on the island you're lying off, as if rowed in: the
    /// headless tools' shortcut. In play, [L] swims you in instead (`swim_for_shore`).
    pub fn row_ashore(&mut self) -> bool {
        match self.world.go_ashore() {
            Ok((isl, at)) => {
                self.pending_landing = Some((isl, at));
                self.walk_sync();
                let name = self.world.terrain.islands[isl].name.clone();
                let land = self.world.terrain.describe_land(isl);
                self.say(format!("You drop anchor and row ashore on {}: {}. [E] at the boat to row back.", name, land), MsgKind::Info);
                true
            }
            Err(e) => {
                self.say(e, MsgKind::Warn);
                false
            }
        }
    }

    /// [L] off an island: let go the anchor and go over the side nearest the shore, to swim in
    /// and wade out onto the beach yourself (see `wade_ashore`). Nobody rows you in.
    pub fn swim_for_shore(&mut self) -> bool {
        let Some((isl, beach)) = self.world.landing_spot() else {
            self.say("No beach close enough to swim to: close the shore", MsgKind::Warn);
            return false;
        };
        if !self.world.at_anchor(self.world.player) {
            match self.world.toggle_anchor() {
                Ok(m) => self.say(m, MsgKind::Info),
                Err(e) => {
                    self.say(e, MsgKind::Warn);
                    return false;
                }
            }
        }
        if self.deck.is_none() {
            if let Err(e) = self.world.leave_helm() {
                self.say(e, MsgKind::Warn);
                return false;
            }
            self.deck_sync();
        }
        // over the rail on the side the beach is on
        let side = {
            let Some(s) = self.world.player_ship() else { return false };
            let sea = self.world.sea.frame_at_tick(self.world.tick, 0.0);
            let (pos, angle) = s.pose(1.0);
            let f = crate::render::models::Frame::of(s, crate::render::ShipPose { pos, angle }, &sea);
            if (beach - s.center()).dot(f.right) >= 0.0 {
                1.0
            } else {
                -1.0
            }
        };
        self.go_over_the_side(side);
        let over = self.world.voyage.station == crate::voyage::Station::Overboard;
        if over {
            if let Some(wk) = self.walker.as_mut() {
                // facing the beach
                let d = beach - wk.pos;
                wk.facing = d.x.atan2(-d.y);
                wk.prev_facing = wk.facing;
                wk.face = wk.facing;
                self.renderer.walk_yaw = wk.facing;
            }
            let name = self.world.terrain.islands[isl].name.clone();
            self.say(format!("Swim for the beach of {} [WASD]: wade out onto the sand to go ashore", name), MsgKind::Info);
        }
        self.drain_events();
        over
    }

    pub(super) fn sailing_input(&mut self, inp: &Input, dt: f32) {
        self.helm_now = 0.0;
        let boarding_fight = self.world.deck_fight().is_some();
        if self.world.crew.mutiny.is_some() || boarding_fight {
            // fighting for your ship at the helm, or for a deck in a boarding
            let pack = &self.world.captain.pack;
            let (bow, spear) = (pack.ranged().is_some(), pack.spear().is_some());
            let it = &mut self.world.intent;
            if inp.pressed(Key::Space) {
                it.strike = true;
            }
            if inp.down(Key::Shift) {
                it.guard = true;
            }
            // the bow and the spear fight on deck too
            if inp.pressed(Key::F) {
                it.shoot = true;
            }
            if inp.pressed(Key::R) {
                it.throw = true;
            }
            if boarding_fight && inp.pressed(Key::B) {
                it.board = true;
            }
            let guarding = it.guard;
            if !guarding && inp.pressed(Key::F) && bow {
                self.sfx(Cue::Swing(Weapon::Bow));
            } else if !guarding && inp.pressed(Key::R) && spear {
                self.sfx(Cue::Swing(Weapon::Spear));
            }
            return;
        }
        if inp.pressed(Key::O) {
            self.world.crew_order_toggle();
            self.drain_events();
            return;
        }
        if inp.pressed(Key::L) {
            self.swim_for_shore();
            return;
        }
        if inp.pressed(Key::N) {
            self.open_plot();
            return;
        }
        if inp.pressed(Key::Y) {
            self.leave_helm();
            return;
        }
        if inp.pressed(Key::K) {
            self.anchor_toggle();
            return;
        }
        let it = &mut self.world.intent;
        // the wheel: how long it's held over counts (a tap is a touch of helm)
        let mut helm = 0.0;
        if inp.down(Key::A) {
            it.turn = -1;
            helm -= 1.0;
        }
        if inp.down(Key::D) {
            it.turn = 1;
            helm += 1.0;
        }
        self.helm_now = helm;
        self.helm_held += helm * dt;
        if inp.pressed(Key::W) {
            it.sail += 1;
        }
        if inp.pressed(Key::S) {
            it.sail -= 1;
        }
        it.sail = it.sail.clamp(-2, 2);
        if inp.pressed(Key::Q) {
            it.fire[0] = true;
        }
        if inp.pressed(Key::E) {
            it.fire[1] = true;
        }
        if inp.pressed(Key::Space) {
            it.fire_auto = true;
        }
        if inp.pressed(Key::K1) {
            it.ammo = Some(Ammo::Round);
        }
        if inp.pressed(Key::K2) {
            it.ammo = Some(Ammo::Chain);
        }
        if inp.pressed(Key::K3) {
            it.ammo = Some(Ammo::Grape);
        }
        if inp.pressed(Key::B) {
            it.board = true;
        }
        if inp.pressed(Key::G) {
            it.work = true;
        }
        if inp.pressed(Key::R) {
            it.rod = true;
        }
        if inp.pressed(Key::F) {
            it.flare = true;
        }
        if inp.pressed(Key::P) {
            it.plant = true;
        }
        if inp.pressed(Key::T) {
            it.take_command = true;
        }
        if inp.pressed(Key::U) {
            it.plunder = true;
        }
        if inp.pressed(Key::X) {
            it.scuttle = true;
        }
        if inp.pressed(Key::J) {
            it.join_fleet = true;
        }
        if inp.pressed(Key::V) {
            it.fleet_order = true;
        }
        if inp.pressed(Key::Enter) {
            match self.world.dock_available() {
                Some(site) => {
                    self.world.dock(site);
                    self.ui = DockUi::default();
                    self.drain_events();
                }
                None => self.say("Nowhere to dock here — a Crown harbor or your own cove", MsgKind::Warn),
            }
        }
        if let Some(a) = self.world.intent.ammo {
            if let Some(s) = self.world.player_ship() {
                if s.hold.get(a.item()) == 0 {
                    self.say(format!("No {} in the hold", a.item().name().to_lowercase()), MsgKind::Warn);
                }
            }
        }
    }

    /// The bow and spear keys in a fight on deck, for what you carry.
    fn deck_arms(&self) -> String {
        let pack = &self.world.captain.pack;
        let mut s = String::new();
        if pack.ranged().is_some() {
            s.push_str(&format!("  [F] arrow ({})", pack.quiver));
        }
        if pack.spear().is_some() {
            s.push_str("  [R] throw spear");
        }
        s
    }

    pub(super) fn prompts(&self) -> Vec<String> {
        let w = &self.world;
        let mut v = Vec::new();
        let Some(p) = w.player_ship() else { return v };
        if w.crew.mutiny.is_some() {
            v.push(format!("Fight for your ship! [Space] swing  [Shift] guard{}", self.deck_arms()));
            return v;
        }
        if let Some(b) = w.deck_fight() {
            let what = if b.a == p.id { "Take her deck!" } else { "Repel boarders!" };
            v.push(format!("{} [Space] swing  [Shift] guard{}  [B] cut loose", what, self.deck_arms()));
            return v;
        }
        if p.boarding.is_some() {
            v.push("Boarding action! [B] cut loose".into());
            return v;
        }
        if let Some((isl, _)) = w.landing_spot() {
            v.push(format!("[L] Anchor and swim ashore on {}", w.terrain.islands[isl].name));
        }
        if let Some(site) = w.dock_available() {
            v.push(match site {
                DockSite::Hub(h) => format!("[Enter] Dock at {}", w.terrain.hub_name(h)),
                DockSite::Cove(_) => "[Enter] Dock at your cove".into(),
            });
        }
        if let Some(tid) = w.board_candidate() {
            let t = w.ship(tid).unwrap();
            if t.faction == Faction::Player && t.derelict {
                let room = w.estate.fleet.len() < crate::holdings::CONSORTS_MAX;
                v.push(format!("[T] take command  [U] plunder  [X] scuttle{}", if room { "  [J] join your fleet" } else { "" }));
            } else if w.estate.fleet.contains(&t.id) {
                v.push(format!("[T] Shift your flag to the {}", t.name));
            } else if t.is_longboat() && t.faction != Faction::Player && w.attackable(t) {
                v.push(format!("[B] Seize Capt. {}", t.captain));
            } else if w.can_board(p, t).is_ok() {
                v.push(format!("[B] Board the {}", t.name));
            }
        }
        if let Some(Work::Shoal(id)) = w.work {
            use crate::fishing::Rod;
            let left = w.fishery.spot(id).map(|s| (s.kind.name(), s.stock)).unwrap_or(("fish", 0));
            v.push(format!("Fishing the {} shoal ({} left) · [G] weigh anchor", left.0, left.1));
            v.push(
                match w.fishery.rod {
                    Rod::Stowed => "[R] Cast your own line",
                    Rod::Cast(_) => "Watching your float... [R] reel in",
                    Rod::Bite(_) => "BITE! [R] strike!",
                }
                .into(),
            );
        } else if w.work.is_some() {
            v.push("Working... [G] stop".into());
        } else if !p.is_longboat() {
            let c = p.center();
            if w.wrecks.iter().any(|wr| wr.pos.dist(c) < 2.6) {
                v.push("[G] Dive the wreck".into());
            } else if let Some(sp) = w.fishery.spot_at(c) {
                let lvl = w.captain.skills.level(crate::skills::Skill::Fishing);
                if lvl >= sp.kind.level() {
                    v.push(format!("[G] Drop anchor and fish the {} shoal", sp.kind.name()));
                } else {
                    v.push(format!("A {} shoal (needs Fishing {})", sp.kind.name(), sp.kind.level()));
                }
            } else if let Some(ii) = w.terrain.island_near(c, crate::ship::WORK_REACH) {
                let isl = &w.terrain.islands[ii];
                if let (Some(_), false) = (isl.resource(), matches!(isl.owner, Owner::Npc(_))) {
                    if w.charted(ii) {
                        let goods = isl.deposits.iter().map(|d| d.item.short()).collect::<Vec<_>>().join("/");
                        v.push(format!("[G] Gather {} ({:.0} left)", goods, isl.stock));
                    } else {
                        v.push(format!("{} — uncharted until wave {}", isl.name, isl.wave + 1));
                    }
                }
            } else if p.sail == 0 {
                v.push("[G] Fish".into());
            }
            if let Some(ii) = w.terrain.island_near(c, crate::ship::SHORE_REACH) {
                let isl = &w.terrain.islands[ii];
                if isl.kind.claimable() && isl.owner == Owner::Unclaimed && w.charted(ii) {
                    let cost = claim_cost(isl.kind).iter().map(|(i, n)| format!("{} {}", n, i.short())).collect::<Vec<_>>().join(", ");
                    v.push(format!("[P] Claim this {} ({})", isl.kind.name().to_lowercase(), cost));
                }
            }
        }
        if w.escort_offer() == Some(crate::world::EscortRun::In) && w.escort_check().is_ok() {
            v.push("[F] Flare for the courier (or Esc > Crown escort home)".into());
        }
        if p.is_longboat() && p.sail == 0 {
            v.push("[W] Row!".into());
        } else if !p.is_longboat() {
            if let Some(c) = &w.voyage.course {
                v.push(format!("The mate is sailing for {} ({:.1} km) · [A/D] take the wheel back", c.dest.name, self.course_km()));
            } else if w.at_anchor(p.id) {
                v.push("Riding at anchor · [K] weigh · [Y] leave the wheel (go over the side for a swim)".into());
            }
            v.push("[N] chart a course  [Y] leave the wheel  [K] anchor".into());
        }
        v
    }
}
