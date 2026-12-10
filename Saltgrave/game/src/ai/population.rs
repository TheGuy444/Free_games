//! NPCs coming and going: merchants turning up near you and sailing off when you've left them
//! far behind, the galleon and her escort coming in by a lane, and what they carry.

use super::{Ai, Role};
use crate::items::{Inv, Item};
use crate::ship::{Faction, HullKind};
use crate::terrain::{in_bounds, MAP};
use crate::world::{MsgKind, World};
use sg_engine::math::{v2, Dir8};

/// NPC ships turn up within this distance of the player...
const SPAWN_RANGE: f32 = 150.0;
/// ...and quietly leave beyond this one.
const DESPAWN_RANGE: f32 = 260.0;

impl World {
    pub fn ai_population(&mut self) {
        if self.spawn_cd > 0 {
            self.spawn_cd -= 1;
        } else {
            self.spawn_cd = 40;
            let count = |w: &World, r: Role| w.ais.iter().filter(|a| a.role == r).count();
            // pirates aren't spawned here: they muster as bands at the Crown hubs (pirates.rs)
            if count(self, Role::Merchant) < 7 {
                self.spawn_npc(Role::Merchant);
            }
            // the sea is big: idle ships that have drifted far from you sail off the edge of
            // the world, and fresh ones turn up nearer (as other players would)
            if let Some(pc) = self.player_ship().map(|p| p.center()) {
                // (never one of your lost ships: she stays in the world until you retake her or
                // she's sunk, `respawn.rs`)
                let ids: Vec<u32> = self
                    .ais
                    .iter()
                    .filter(|a| a.role.def().drifts_off && a.target.is_none() && !a.provoked && !self.afterlife.is_lost(a.ship))
                    .map(|a| a.ship)
                    .collect();
                for id in ids {
                    if let Some(s) = self.ship_mut(id) {
                        if s.center().dist(pc) > DESPAWN_RANGE && s.boarding.is_none() {
                            s.alive = false;
                        }
                    }
                }
            }
        }
        if self.hauler_cd > 0 {
            self.hauler_cd -= 1;
        } else if !self.ais.iter().any(|a| a.role == Role::Hauler) {
            self.spawn_convoy();
            self.hauler_cd = 900;
        }
    }

    fn spawn_point(&mut self, kind: HullKind, min_sd: f32) -> Option<((i32, i32), Dir8)> {
        let pc = self.player_ship().map(|p| p.center());
        for _ in 0..300 {
            // within a few minutes' sail of you, or anywhere if you're ashore
            let p = match pc {
                Some(pc) => {
                    let a = self.rng.range_f(0.0, std::f32::consts::TAU);
                    pc + v2(a.cos(), a.sin()) * self.rng.range_f(40.0, SPAWN_RANGE)
                }
                None => v2(self.rng.range_f(6.0, MAP as f32 - 6.0), self.rng.range_f(6.0, MAP as f32 - 6.0)),
            };
            if !in_bounds(p.x as i32, p.y as i32) {
                continue;
            }
            if self.terrain.sd_at(p) < min_sd || self.in_storm(p) {
                continue;
            }
            if let Some(pc) = pc {
                if pc.dist(p) < 26.0 {
                    continue;
                }
            }
            let f = Dir8(self.rng.range_i(0, 7) as u8);
            let t = self.tile_at(p);
            if self.fits(kind, t, f) && self.find_spot(t, kind, f) == Some(t) {
                return Some((t, f));
            }
        }
        None
    }

    pub fn spawn_npc(&mut self, role: Role) -> Option<u32> {
        let r = self.rng.f32();
        // pirates put to sea as pirates; every other NPC sails as a merchant. The hull is
        // rolled from the role's `spawn` shares in `ship::HULLS`.
        let pirate = role == Role::Pirate;
        let kind = HullKind::roll_for(pirate, r);
        let faction = if pirate { Faction::Pirate } else { Faction::Merchant };
        let (pos, f) = self.spawn_point(kind, 10.0)?;
        let name = self.random_ship_name();
        let cap = self.random_captain();
        let id = self.spawn_ship(kind, faction, &name, &cap, pos, f);
        self.outfit(id, if faction == Faction::Pirate { crate::upgrades::Outfitter::FreePirate } else { crate::upgrades::Outfitter::Merchant });
        let hold = self.npc_cargo(role, kind);
        let s = self.ship_mut(id).unwrap();
        s.hold = hold;
        s.sail = 1;
        self.ais.push(Ai::new(id, role));
        Some(id)
    }

    pub(crate) fn npc_cargo(&mut self, role: Role, kind: HullKind) -> Inv {
        let cap = kind.spec().hold as f32;
        let mut inv = Inv::with(&[(Item::Powder, 30), (Item::RoundShot, 20)]);
        match role {
            Role::Pirate => {
                inv.add(Item::ChainShot, 12);
                inv.add(Item::Grape, 12);
                inv.add(Item::Rum, self.rng.range_i(2, 10) as u32);
                let loot = [Item::Iron, Item::Rum, Item::Cotton, Item::Hardwood];
                let it = *self.rng.pick(&loot);
                inv.add(it, (cap * self.rng.range_f(0.1, 0.25)) as u32);
            }
            _ => {
                let goods = [Item::Hardwood, Item::Iron, Item::Rum, Item::Cotton, Item::Sugar, Item::Pine, Item::Rations];
                for _ in 0..3 {
                    let it = *self.rng.pick(&goods);
                    inv.add(it, (cap * self.rng.range_f(0.1, 0.25)) as u32);
                }
                if self.rng.chance(0.4) {
                    inv.add(Item::Cannon, 1);
                }
            }
        }
        inv
    }

    fn spawn_convoy(&mut self) {
        // galleons can only come in by a lane: spawn out past a lane mouth
        let li = self.rng.range_i(0, self.terrain.atlas.lanes.len() as i32 - 1) as usize;
        let lane = self.terrain.atlas.lanes[li].clone();
        let mouth = lane.mouth();
        let start = mouth + (mouth - self.terrain.center()).norm() * 14.0;
        let t = self.tile_at(start);
        let Some(pos) = self.find_spot(t, HullKind::Galleon, Dir8::NW) else { return };
        let name = self.random_ship_name();
        let cap = self.random_captain();
        let gid = self.spawn_ship(HullKind::Galleon, Faction::Merchant, &name, &cap, pos, Dir8::NW);
        self.outfit(gid, crate::upgrades::Outfitter::Treasure);
        let mut hold = Inv::new();
        for (it, q) in
            [(Item::Hardwood, 60), (Item::Iron, 40), (Item::Rum, 40), (Item::Cotton, 30), (Item::Powder, 70), (Item::RoundShot, 50), (Item::Cannon, 3)]
        {
            hold.add(it, (q as f32 * self.rng.range_f(0.6, 1.0)) as u32);
        }
        let s = self.ship_mut(gid).unwrap();
        s.hold = hold;
        s.sail = 2;
        let mut hai = Ai::new(gid, Role::Hauler);
        hai.hub = lane.crown;
        self.ais.push(hai);
        if let Some(epos) = self.find_spot((pos.0 + 30, pos.1 + 30), HullKind::Sloop, Dir8::NW) {
            let en = self.random_ship_name();
            let ec = self.random_captain();
            let eid = self.spawn_ship(HullKind::Sloop, Faction::Merchant, &en, &ec, epos, Dir8::NW);
            self.outfit(eid, crate::upgrades::Outfitter::Treasure);
            let h = self.npc_cargo(Role::Pirate, HullKind::Sloop);
            self.ship_mut(eid).unwrap().hold = h;
            let mut ai = Ai::new(eid, Role::LaneEscort);
            ai.leader = Some(gid);
            self.ais.push(ai);
        }
        let hub = self.terrain.hub_name(lane.crown).to_string();
        self.msg(format!("Word on the docks: the galleon {} is making for the {} lane with an escort", name, hub), MsgKind::Info);
    }
}
