//! Every kind of NPC captain, one row each in [`ROLES`]: her brain, how she fights, and how the
//! population code treats her. The brains of the roles that belong to a feature live with it
//! (a band's rovers in `pirates.rs`, company ships in `privateers.rs`, the outpost's hunters in
//! `bounty.rs`, your consorts in `holdings.rs`); the free sailors' brains are here.
//!
//! A new role is a [`Role`] variant, its row here (in enum order: a test checks), its name in
//! `save/types.rs`, and its brain, built from the blocks in `ai::tactics`.

use super::tactics::{Doctrine, Leash};
use super::{Ai, Plan, Role};
use crate::ship::Ammo;
use crate::terrain::MAP;
use crate::world::{MsgKind, World, Zone};
use sg_engine::math::{v2, Dir8};

/// One kind of NPC captain.
#[derive(Clone, Copy)]
pub struct RoleDef {
    pub role: Role,
    /// What she's called in tools and logs.
    pub name: &'static str,
    /// Her brain: what she means to do this think, if no monster has a claim on her.
    pub(crate) think: fn(&mut World, usize, &mut Ai) -> Plan,
    /// How she fights a ship she's chosen (`World::engage`); `None` if she never does (she
    /// runs, or fights her own way).
    pub doctrine: Option<Doctrine>,
    /// Idle, unprovoked and far from you, she sails off the edge of the world (fresh ones turn
    /// up nearer, as other players would).
    pub drifts_off: bool,
}

/// Every role, in [`Role`] order.
pub const ROLES: [RoleDef; 10] = [
    RoleDef { role: Role::Pirate, name: "free pirate", think: World::think_pirate, doctrine: Some(Doctrine::LINE), drifts_off: true },
    RoleDef { role: Role::Merchant, name: "merchant", think: World::think_merchant, doctrine: None, drifts_off: true },
    RoleDef { role: Role::Hauler, name: "lane galleon", think: World::think_hauler, doctrine: None, drifts_off: false },
    // she has her own way of fighting: she screens the galleon (`think_lane_escort`)
    RoleDef { role: Role::LaneEscort, name: "lane escort", think: World::think_lane_escort, doctrine: None, drifts_off: false },
    RoleDef { role: Role::Escort, name: "Crown escort", think: World::think_crown_escort, doctrine: None, drifts_off: false },
    RoleDef { role: Role::Longboat, name: "longboat", think: World::think_longboat, doctrine: None, drifts_off: false },
    RoleDef { role: Role::Rover, name: "band ship", think: World::think_rover, doctrine: Some(Doctrine::LINE), drifts_off: false },
    RoleDef { role: Role::Consort, name: "consort", think: World::think_consort, doctrine: Some(Doctrine::LINE), drifts_off: false },
    // the Crown pays them to sink pirates, not to take prizes
    RoleDef { role: Role::Hunter, name: "bounty privateer", think: World::think_hunter, doctrine: Some(Doctrine::SINK), drifts_off: false },
    RoleDef { role: Role::Privateer, name: "company ship", think: World::think_privateer, doctrine: Some(Doctrine::SINK), drifts_off: false },
];

impl Role {
    /// Every role, in table order.
    pub const ALL: [Role; ROLES.len()] = {
        let mut all = [Role::Pirate; ROLES.len()];
        let mut i = 0;
        while i < ROLES.len() {
            all[i] = ROLES[i].role;
            i += 1;
        }
        all
    };

    /// Its row in [`ROLES`] (the table is in enum order: a test checks).
    pub fn def(self) -> &'static RoleDef {
        &ROLES[self as usize]
    }
}

/// How far a merchant sails to its next port.
const MERCHANT_RANGE: f32 = 180.0;

/// A free pirate keeps after a ship while she can still be shot at and is close enough, and
/// gives up a while after losing her.
const PIRATE_LEASH: Leash = Leash { range: 18.0, patience: 15, strict: false, forget_route: false };

impl World {
    pub(crate) fn think_pirate(&mut self, si: usize, ai: &mut Ai) -> Plan {
        let me = self.ships[si].clone();
        let c = me.center();
        let mut plan = Plan::under(2);

        // acquire the player
        if ai.target.is_none() && self.tick >= ai.ignore_player_until {
            if let Some(p) = self.player_ship() {
                let d = p.center().dist(c);
                let fogged = self.fog_at(p.center()) > 0.5 && d > 4.0;
                if self.attackable(p) && d < 11.0 && !fogged {
                    ai.target = Some(p.id);
                    let (n, k) = (me.name.clone(), me.spec().name);
                    self.msg(format!("Sail ho! The pirate {} {} comes about to engage", k, n), MsgKind::Bad);
                }
            }
        }
        // lose interest
        self.keep_target(si, ai, PIRATE_LEASH, true);

        let Some(tid) = ai.target else {
            // patrol the Deep
            if ai.goal.map(|g| self.arrived(si, g, 3.0)).unwrap_or(true) {
                ai.goal = None;
                ai.path.clear();
                if let Some(g) = self.random_deep_goal(c, 40.0, me.kind) {
                    ai.goal = Some(g);
                }
            }
            if let Some(g) = ai.goal {
                plan.steer = self.follow_path(si, ai, g);
            }
            plan.sail = 1;
            return plan;
        };
        let doc = self.doctrine(si, ai.role);
        self.engage(si, tid, doc)
    }

    /// A pirate's fight with a chosen target: run when beaten, board when she's slowed and
    /// outmanned, otherwise chain her rig and then round-shot her hull from a broadside.

    pub(crate) fn think_merchant(&mut self, si: usize, ai: &mut Ai) -> Plan {
        let me = self.ships[si].clone();
        let c = me.center();
        let mut plan = Plan::under(2);
        // threatened?
        if let Some(p) = self.player_ship().cloned() {
            let p = &p;
            let d = p.center().dist(c);
            if self.attackable(p) && self.attackable(&me) && !p.is_longboat() && (d < 5.5 || (ai.provoked && d < 14.0)) {
                let away = (c - p.center()).norm();
                plan.steer = Some(c + away * 10.0);
                plan.sail = 2;
                if ai.provoked {
                    plan.fire_at = Some(p.id);
                    ai.target = Some(p.id);
                }
                if ai.wait == 0 && d < 5.5 && !ai.provoked {
                    let n = me.name.clone();
                    self.msg(format!("The merchant {} piles on sail to run from you", n), MsgKind::Info);
                    ai.wait = 1;
                    ai.provoked = true;
                    ai.target = Some(p.id);
                }
                return plan;
            }
        }
        if ai.wait > 1 {
            ai.wait -= 1;
            plan.sail = 0;
            return plan;
        }
        ai.wait = 0;
        // trade route: island to island in the Deep
        if ai.goal.map(|g| self.arrived(si, g, 3.5)).unwrap_or(true) {
            if let Some(g) = ai.goal {
                ai.wait = 40;
                // calling at a Crown hub: she ties up at a visitor's berth, clear of yours
                if let Some(hub) = (0..self.terrain.hubs.len()).find(|&k| self.terrain.hub_dock(k) == g) {
                    self.moor_visitor(si, hub);
                }
            }
            // the next port of call, within a few minutes' sail
            let near: Vec<usize> = (0..self.terrain.islands.len())
                .filter(|&i| {
                    let (x, y) = self.terrain.islands[i].dock;
                    let d = v2(x as f32, y as f32).dist(c);
                    d > 12.0 && d < MERCHANT_RANGE && self.terrain.islands[i].kind != crate::terrain::IslandKind::Rock
                })
                .collect();
            let pick = if near.is_empty() {
                self.rng.range_i(0, self.terrain.islands.len() as i32 - 1) as usize
            } else {
                near[self.rng.range_i(0, near.len() as i32 - 1) as usize]
            };
            ai.goal = Some(self.terrain.islands[pick].dock);
            ai.path.clear();
            return plan;
        }
        let g = ai.goal.unwrap();
        plan.steer = self.follow_path(si, ai, g);
        if plan.steer.is_none() {
            ai.goal = None;
        }
        plan.sail = if self.zone_at(c) == Zone::Deep { 2 } else { 1 };
        plan
    }

    pub(crate) fn think_hauler(&mut self, si: usize, ai: &mut Ai) -> Plan {
        let me = self.ships[si].clone();
        let c = me.center();
        let mut plan = Plan::under(2);
        if ai.provoked {
            if let Some(t) = ai.target {
                plan.fire_at = Some(t);
            }
        }
        match ai.stage {
            0 => {
                let dock = self.terrain.hub_dock(ai.hub);
                if self.arrived(si, dock, 4.0) || self.harbor_at(c) == Some(ai.hub) {
                    // tie up at a visitor's berth, clear of yours
                    self.moor_visitor(si, ai.hub);
                    ai.stage = 1;
                    ai.wait = 90;
                    plan.sail = 0;
                    return plan;
                }
                plan.steer = self.follow_path(si, ai, dock);
                plan.sail = if self.zone_at(c) == Zone::Deep { 2 } else { 1 };
            }
            1 => {
                plan.sail = 0;
                if ai.wait > 0 {
                    ai.wait -= 1;
                } else {
                    ai.stage = 2;
                    ai.path.clear();
                    ai.goal = None;
                }
            }
            _ => {
                // back out the lane it came in by, and away over the horizon
                let out = match self.terrain.atlas.lanes.iter().find(|l| l.crown == ai.hub) {
                    Some(l) => {
                        let m = l.mouth() + (l.mouth() - self.terrain.center()).norm() * 24.0;
                        (m.x as i32, m.y as i32)
                    }
                    None => (MAP - 6, MAP - 10),
                };
                if self.arrived(si, out, 6.0) {
                    self.ships[si].alive = false;
                    self.hauler_cd = 500;
                    return plan;
                }
                plan.steer = self.follow_path(si, ai, out);
            }
        }
        plan
    }

    pub(crate) fn think_lane_escort(&mut self, si: usize, ai: &mut Ai) -> Plan {
        let me = self.ships[si].clone();
        let c = me.center();
        let mut plan = Plan::under(2);
        let leader = ai.leader.and_then(|l| self.ship(l)).cloned();
        // defend the convoy
        if let Some(p) = self.player_ship() {
            let near_leader = leader.as_ref().map(|l| l.center().dist(p.center()) < 7.0).unwrap_or(false);
            if self.attackable(p)
                && self.attackable(&me)
                && !p.is_longboat()
                && (ai.provoked || near_leader || leader.as_ref().map(|l| l.last_hit_by == Some(p.id)).unwrap_or(false))
            {
                ai.target = Some(p.id);
                ai.role = Role::LaneEscort;
            }
        }
        if let Some(t) = ai.target {
            if let Some(tt) = self.ship(t).cloned() {
                if self.attackable(&tt) && tt.center().dist(c) < 14.0 {
                    let rel = tt.center() - c;
                    let d = rel.len();
                    plan.fire_at = Some(t);
                    plan.ammo = if tt.sail_ratio() > 0.5 { Ammo::Chain } else { Ammo::Round };
                    if d > 5.5 {
                        plan.steer = Some(tt.center());
                    } else {
                        let h = Dir8::from_vec(rel.perp());
                        let h = if Dir8::steps_between(h, me.facing) <= 2 { h } else { h.rot(4) };
                        plan.steer = Some(c + h.vec() * 5.0);
                        plan.sail = 1;
                    }
                    return plan;
                }
            }
            ai.target = None;
        }
        match leader {
            Some(l) => {
                let behind = l.center() - l.facing.vec() * 4.0 + l.facing.rot(2).vec() * 1.5;
                let (steer, sail) = self.hold_station(si, behind, &l);
                plan.steer = Some(steer);
                plan.sail = sail;
            }
            None => {
                // convoy gone: become a merchant
                ai.role = Role::Merchant;
            }
        }
        plan
    }

    pub(crate) fn think_crown_escort(&mut self, si: usize, _ai: &mut Ai) -> Plan {
        let c = self.ships[si].center();
        let away = (c - self.terrain.center()).norm();
        let away = if let Some(p) = self.player_ship() { ((c - p.center()).norm() + away).norm() } else { away };
        Plan::steer(c + away * 8.0, 2)
    }

    pub(crate) fn think_longboat(&mut self, si: usize, ai: &mut Ai) -> Plan {
        let c = self.ships[si].center();
        let threat = ai.target.and_then(|t| self.ship(t)).map(|t| t.center()).or_else(|| self.player_ship().map(|p| p.center()));
        let steer = match threat {
            Some(tp) if tp.dist(c) < 12.0 => c + (c - tp).norm() * 8.0,
            _ => c + self.ships[si].facing.vec() * 5.0,
        };
        Plan::steer(steer, 1)
    }

    // ------------------------------------------------------------------ population
}
