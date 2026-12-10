//! Shipbuilding, claiming islets, repair, crafting at the hub, and moving goods.

use super::*;

impl World {
    pub fn build_ship(&mut self, kind: HullKind, at_cove: Option<usize>) -> Result<String, String> {
        let tier = at_cove.map(|ci| self.terrain.islands[ci].kind).unwrap_or(IslandKind::Hub);
        if !yard_hulls(tier).contains(&kind) {
            return Err(format!("A {} yard can't build a {}", tier.name().to_lowercase(), kind.spec().name));
        }
        let cost = build_cost(kind);
        let hub = self.docked_hub();
        let inv = match at_cove {
            None => &mut self.captain.storage[hub],
            Some(ci) => &mut self.coves.iter_mut().find(|c| c.island == ci).ok_or("No cove")?.warehouse,
        };
        if !inv.pay(&cost) {
            return Err(format!("Need: {}", crate::items::cost_str(&cost)));
        }
        let name = self.random_ship_name();
        let (dock, here) = match at_cove {
            None => (self.dock_tile(self.terrain.hub_dock(hub)), self.terrain.hub_name(hub).to_string()),
            Some(ci) => (self.dock_tile(self.terrain.islands[ci].dock), "your cove".to_string()),
        };
        match at_cove {
            None => {
                // current ship goes into the hangar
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
            }
            Some(_) => {
                // current ship stays moored at the cove as a derelict you own (and can lose!)
                if let Some(s) = self.ship_mut(self.player) {
                    s.derelict = true;
                    s.crew = 2.0;
                }
            }
        }
        let pos = self.find_spot(dock, kind, Dir8::SE).ok_or("No room in the yard")?;
        let id = self.spawn_ship(kind, Faction::Player, &name, "You", pos, Dir8::SE);
        self.player = id;
        let sw = 300 / if at_cove.is_some() { 1 } else { 2 };
        self.xp(Skill::Shipwrighting, sw);
        self.complete(7);
        self.crew.earned = true;
        Ok(format!("The shipwrights of {} launch the {} {}", here, kind.spec().name, name))
    }

    pub(super) fn plant_flag(&mut self) {
        let Some(p) = self.player_ship() else { return };
        let c = p.center();
        let Some(ii) = self.terrain.island_near(c, crate::ship::SHORE_REACH) else {
            self.msg("No islet close enough to plant a flag", MsgKind::Warn);
            return;
        };
        let isl = &self.terrain.islands[ii];
        if !isl.kind.claimable() {
            self.msg("Crown islands and bare rocks can't be claimed — only islands in the Deep", MsgKind::Warn);
            return;
        }
        if !self.charted(ii) {
            let (n, w) = (isl.name.clone(), isl.wave + 1);
            self.msg(format!("{} is still uncharted under the fog. It opens in wave {}.", n, w), MsgKind::Warn);
            return;
        }
        if isl.owner != Owner::Unclaimed {
            let m = match isl.owner {
                Owner::Player => match self.try_reclaim(ii) {
                    Some(m) => m,
                    None => "That's already your cove".to_string(),
                },
                Owner::Npc(k) => format!("{} hold {}. Sieges come in a later build.", NPC_CREWS[k as usize].0, isl.name),
                _ => "Already claimed".into(),
            };
            self.msg(m, MsgKind::Warn);
            return;
        }
        // a pirate band's hold (one that took your cove while you were dead, or any other):
        // theirs until the band is finished
        if let Some(b) = self.bands.iter().find(|b| b.settled && b.home == ii) {
            let m = format!("{} hold {}: finish their fleet before you plant your flag here", b.name, isl.name);
            self.msg(m, MsgKind::Warn);
            return;
        }
        let cost = claim_cost(isl.kind);
        let pi = self.ship_idx(self.player).unwrap();
        if !self.ships[pi].hold.pay(&cost) {
            self.msg(format!("Planting a flag and a first hut takes {} in your hold", crate::items::cost_str(&cost)), MsgKind::Warn);
            return;
        }
        let name = self.terrain.islands[ii].name.clone();
        self.terrain.islands[ii].owner = Owner::Player;
        // a sack of seed grain comes ashore with the flag: the fields are yours to sow
        self.coves.push(Cove { island: ii, warehouse: Inv::with(&[(Item::Grain, 4)]) });
        self.ensure_holdings();
        let ctr = self.terrain.islands[ii].center;
        let toward_dock = {
            let (x, y) = self.terrain.islands[ii].dock;
            (v2(x as f32 + 0.5, y as f32 + 0.5) - ctr).norm()
        };
        self.terrain.props.push(crate::terrain::Prop {
            pos: ctr + toward_dock * (self.terrain.islands[ii].radius * 0.35),
            kind: PropKind::House { w: 1.3, d: 1.1, h: 0.8, wall: 0x9a7a52, roof: 0x5a3d2b, face: 0 },
            island: Some(ii),
        });
        self.msg(format!("You plant your flag on {}. It's your cove now — dock there with [Enter].", name), MsgKind::Good);
        self.complete(6);
    }

    pub fn cove_mut(&mut self, island: usize) -> Option<&mut Cove> {
        self.coves.iter_mut().find(|c| c.island == island)
    }

    pub fn repair_cost(&self) -> (u32, u32) {
        let Some(s) = self.player_ship() else { return (0, 0) };
        let wood = ((s.max_hull() - s.hull_hp).max(0.0) / 8.0).ceil() as u32;
        let rope = ((s.spec().sails - s.sails_hp).max(0.0) / 8.0).ceil() as u32;
        (wood, rope)
    }

    /// Repair from a store (hub storage or cove warehouse). Timber for hull, hemp or cotton for sails.
    pub fn repair(&mut self, at_cove: Option<usize>) -> String {
        let (wood, rope) = self.repair_cost();
        let pid = self.player;
        let hub = self.docked_hub();
        let inv = match at_cove {
            None => &mut self.captain.storage[hub],
            Some(ci) => match self.coves.iter_mut().find(|c| c.island == ci) {
                Some(c) => &mut c.warehouse,
                None => return "No cove".into(),
            },
        };
        let mut w_used = inv.take(Item::Pine, wood);
        w_used += inv.take(Item::Hardwood, wood - w_used);
        // worked sailcloth and rope first, raw fibre at a pinch
        let mut r_used = inv.take(Item::Canvas, rope);
        r_used += inv.take(Item::Rope, rope - r_used);
        r_used += inv.take(Item::Hemp, rope - r_used);
        r_used += inv.take(Item::Cotton, rope - r_used);
        let Some(s) = self.ships.iter_mut().find(|s| s.id == pid) else { return "No ship".into() };
        s.hull_hp = (s.hull_hp + w_used as f32 * 8.0).min(s.max_hull());
        s.sails_hp = (s.sails_hp + r_used as f32 * 8.0).min(s.spec().sails);
        if let Some(i) = self.ship_idx(pid) {
            self.heal_scars(i);
        }
        let msg = format!("Repaired using {} timber and {} rope/canvas", w_used, r_used);
        self.xp(Skill::Shipwrighting, (w_used + r_used) * 2);
        msg
    }
}

/// What each hull takes to build: her `cost` in `ship::HULLS`. That's what ties the map to
/// the shipyard.
pub fn build_cost(kind: HullKind) -> Vec<(Item, u32)> {
    kind.spec().cost.to_vec()
}

/// The biggest hulls each yard can build (GDD: the island's tier sets the cap).
pub fn yard_hulls(t: IslandKind) -> &'static [HullKind] {
    match t {
        // the Crown builds just enough to get you off the ground; real ships come from the Deep
        IslandKind::Hub => &[HullKind::Cutter, HullKind::Lugger],
        IslandKind::Islet => &[HullKind::Lugger, HullKind::Sloop, HullKind::Schooner, HullKind::Brigantine],
        IslandKind::Isle => &[HullKind::Sloop, HullKind::Schooner, HullKind::Brigantine, HullKind::Frigate],
        IslandKind::Stronghold => &[HullKind::Sloop, HullKind::Schooner, HullKind::Brigantine, HullKind::Frigate, HullKind::Galleon],
        _ => &[],
    }
}

/// Planting a flag and a first building, carried in the hold.
pub fn claim_cost(t: IslandKind) -> Vec<(Item, u32)> {
    match t {
        IslandKind::Isle => vec![(Item::Hardwood, 25), (Item::Rope, 10), (Item::Iron, 5)],
        IslandKind::Stronghold => vec![(Item::Hardwood, 40), (Item::Rope, 20), (Item::Iron, 15), (Item::Cannon, 2)],
        _ => vec![(Item::Pine, 15), (Item::Hemp, 10)],
    }
}

pub struct Recipe {
    pub name: &'static str,
    pub out: (Item, u32),
    pub cost: &'static [(Item, u32)],
    pub skill: Skill,
}

/// The hub workbench: ship's stores and food, worked in bulk from hub storage. Metal work
/// (smelting, shot, cannon) is done at the Forge ashore (`crafting::CRAFTS`).
pub const RECIPES: [Recipe; 8] = [
    Recipe { name: "Twist rope", out: (Item::Rope, 1), cost: &[(Item::Hemp, 2)], skill: Skill::Shipwrighting },
    Recipe { name: "Weave sailcloth", out: (Item::Canvas, 1), cost: &[(Item::Cotton, 2)], skill: Skill::Shipwrighting },
    Recipe { name: "Boil pine tar", out: (Item::Tar, 1), cost: &[(Item::Pine, 2)], skill: Skill::Shipwrighting },
    Recipe { name: "Mill powder", out: (Item::Powder, 6), cost: &[(Item::Saltpeter, 2), (Item::Sulfur, 1), (Item::Pine, 1)], skill: Skill::Founding },
    Recipe { name: "Distil rum", out: (Item::Rum, 1), cost: &[(Item::Sugar, 3)], skill: Skill::Farming },
    Recipe { name: "Pack rations", out: (Item::Rations, 2), cost: &[(Item::Fish, 3)], skill: Skill::Fishing },
    Recipe { name: "Bake ship's biscuit", out: (Item::Rations, 2), cost: &[(Item::Sugar, 1), (Item::Fish, 1)], skill: Skill::Farming },
    Recipe { name: "Bake hardtack", out: (Item::Rations, 2), cost: &[(Item::Grain, 3)], skill: Skill::Farming },
];

impl World {
    pub fn craft(&mut self, r: usize, times: u32) -> Result<String, String> {
        let rec = &RECIPES[r];
        let hub = self.docked_hub();
        let mut made = 0;
        for _ in 0..times {
            if !self.captain.storage[hub].pay(rec.cost) {
                break;
            }
            self.captain.storage[hub].add(rec.out.0, rec.out.1);
            made += 1;
        }
        if made == 0 {
            return Err(format!("Need {} in hub storage", crate::items::cost_str(rec.cost)));
        }
        let (skill, xp) = (rec.skill, 10 * made);
        let out = (rec.out.0, rec.out.1 * made);
        self.xp(skill, xp);
        Ok(format!("Made {} {}", out.1, out.0.name()))
    }

    /// Move goods between the player's hold and a store.
    pub fn transfer(&mut self, item: Item, n: u32, to_hold: bool, at_cove: Option<usize>) -> u32 {
        let pid = self.player;
        let Some(pi) = self.ships.iter().position(|s| s.id == pid) else { return 0 };
        let hub = self.docked_hub();
        let inv = match at_cove {
            None => &mut self.captain.storage[hub],
            Some(ci) => match self.coves.iter_mut().find(|c| c.island == ci) {
                Some(c) => &mut c.warehouse,
                None => return 0,
            },
        };
        if to_hold {
            let want = n.min(inv.get(item));
            let fit = self.ships[pi].stow(item, want);
            inv.take(item, fit);
            fit
        } else {
            let got = self.ships[pi].hold.take(item, n);
            inv.add(item, got);
            got
        }
    }
}
