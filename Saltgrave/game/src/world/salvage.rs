//! Work at sea (gathering, diving wrecks) and floating crates.

use super::*;

impl World {
    pub(super) fn toggle_work(&mut self) {
        if self.work.is_some() {
            self.work = None;
            self.msg("You stop working", MsgKind::Info);
            return;
        }
        let Some(p) = self.player_ship() else { return };
        if p.is_longboat() {
            self.msg("Nothing to work with in a longboat", MsgKind::Warn);
            return;
        }
        let c = p.center();
        // wreck first
        if let Some(wi) = self.wrecks.iter().position(|w| w.pos.dist(c) < 2.6) {
            self.work = Some(Work::Dive(wi));
            self.ship_mut(self.player).unwrap().sail = 0;
            self.msg(format!("Divers go over the side into the wreck of the {}", self.wrecks[wi].name), MsgKind::Info);
            return;
        }
        // a shoal, gulls over it: anchor and fish it
        if self.start_fishing_spot() {
            return;
        }
        if let Some(ii) = self.terrain.island_near(c, crate::ship::WORK_REACH) {
            let isl = &self.terrain.islands[ii];
            let name = isl.name.clone();
            if isl.resource().is_some() && !self.charted(ii) {
                let w = isl.wave + 1;
                self.msg(format!("{} is uncharted under the fog until wave {}", name, w), MsgKind::Warn);
                return;
            }
            match (isl.resource(), isl.owner) {
                (_, Owner::Npc(k)) => {
                    self.msg(format!("{} belongs to the {} — their batteries guard it", name, NPC_CREWS[k as usize].0), MsgKind::Bad);
                    return;
                }
                (Some(_), _) => {
                    let goods = isl.deposits.iter().map(|d| d.item.name().to_lowercase()).collect::<Vec<_>>().join(", ");
                    self.work = Some(Work::Gather(ii));
                    self.ship_mut(self.player).unwrap().sail = 0;
                    self.msg(format!("Your crew goes ashore on {} for {}", name, goods), MsgKind::Info);
                    return;
                }
                _ => {}
            }
        }
        self.work = Some(Work::Fish);
        self.ship_mut(self.player).unwrap().sail = 0;
        self.msg("Lines over the side — fishing", MsgKind::Info);
    }

    pub(super) fn work_tick(&mut self) {
        let Some(w) = self.work else { return };
        let Some(pi) = self.ship_idx(self.player) else {
            self.work = None;
            return;
        };
        let c = self.ships[pi].center();
        if self.ships[pi].sail > 0 || self.ships[pi].boarding.is_some() || self.pstate != PlayerState::Sailing {
            self.work = None;
            return;
        }
        if self.ships[pi].hold_free() == 0 {
            self.work = None;
            self.msg("The hold is full", MsgKind::Warn);
            return;
        }
        self.work_timer += 1;
        match w {
            Work::Gather(ii) => {
                let isl = &self.terrain.islands[ii];
                if isl.shore_dist(c) > 3.6 {
                    self.work = None;
                    return;
                }
                // which deposit this haul comes from, weighted by richness
                let total: f32 = isl.deposits.iter().map(|d| d.rich).sum();
                let mut roll = self.rng.f32() * total;
                let mut r = isl.deposits[0].item;
                for d in &isl.deposits {
                    roll -= d.rich;
                    if roll <= 0.0 {
                        r = d.item;
                        break;
                    }
                }
                let skill = r.def().gathered_by;
                let every = (4 - (self.captain.skills.level(skill) / 15) as i32).max(1) as u32;
                if self.work_timer % every != 0 {
                    return;
                }
                if isl.stock < 1.0 {
                    self.work = None;
                    let n = isl.name.clone();
                    self.msg(format!("{} is picked clean for now", n), MsgKind::Warn);
                    return;
                }
                self.terrain.islands[ii].stock -= 1.0;
                self.ships[pi].stow(r, 1);
                self.events.push(Event::Float { pos: c, text: format!("+1 {}", r.name()), color: 0xb8f08a });
                self.xp(skill, 12);
                if self.terrain.islands[ii].kind.claimable() {
                    self.complete(3);
                }
            }
            Work::Dive(wi) => {
                if wi >= self.wrecks.len() || self.wrecks[wi].pos.dist(c) > 3.0 {
                    self.work = None;
                    return;
                }
                // sharks circling the wreck: now and then one takes a diver
                let wp = self.wrecks[wi].pos;
                if self.sharks_near(wp, 0.5) > 0 && self.ships[pi].crew > 1.0 && self.wild_rng.chance(0.03) {
                    self.ships[pi].crew -= 1.0;
                    self.msg("A shark takes one of the divers! The water clouds red.", MsgKind::Bad);
                }
                let chance = 0.28 + 0.01 * self.captain.skills.level(Skill::Diving) as f32;
                if !self.rng.chance(chance) {
                    return;
                }
                let present: Vec<(Item, u32)> = self.wrecks[wi].stash.iter().collect();
                if present.is_empty() {
                    self.wrecks.remove(wi);
                    self.work = None;
                    self.msg("Nothing left down there", MsgKind::Info);
                    return;
                }
                let (it, q) = *self.rng.pick(&present);
                let n = if it == Item::Cannon { 1 } else { q.min(self.rng.range_i(1, 4) as u32) };
                let got = self.ships[pi].stow(it, n);
                if got == 0 {
                    self.work = None;
                    self.msg("No room in the hold for that", MsgKind::Warn);
                    return;
                }
                self.wrecks[wi].stash.take(it, got);
                self.events.push(Event::Float { pos: c, text: format!("+{} {}", got, it.name()), color: 0x9fe0ff });
                self.xp(Skill::Diving, 12);
                self.complete(4);
                if self.wrecks[wi].stash.is_empty() {
                    self.wrecks.remove(wi);
                    self.work = None;
                    self.msg("You've stripped the wreck bare", MsgKind::Good);
                }
            }
            Work::Shoal(id) => self.shoal_work(pi, id),
            Work::Fish => {
                let chance = 0.12 + 0.004 * self.captain.skills.level(Skill::Fishing) as f32;
                if self.rng.chance(chance) {
                    self.ships[pi].stow(Item::Fish, 1);
                    self.events.push(Event::Float { pos: c, text: "+1 Fish".into(), color: 0x9fd0ff });
                    self.xp(Skill::Fishing, 8);
                }
            }
        }
    }

    pub(super) fn crates_tick(&mut self) {
        let drift = self.sea.wind.vec() * 0.025;
        let mut k = 0;
        while k < self.crates.len() {
            let mut cr = self.crates[k].clone();
            cr.pos += drift;
            if let Some(c) = self.terrain.current_at(cr.pos.x as i32, cr.pos.y as i32) {
                cr.pos += c.dir.vec() * c.strength * 0.8;
            }
            cr.ttl = cr.ttl.saturating_sub(1);
            // picked up?
            let mut picked = false;
            for i in 0..self.ships.len() {
                let s = &self.ships[i];
                if !s.alive || s.sinking.is_some() || s.is_longboat() || s.derelict || s.faction == Faction::Crown {
                    continue;
                }
                if s.center().dist(cr.pos) < s.spec().length * 0.5 + 1.0 && s.footprint().iter().any(|p| p.dist(cr.pos) < 0.6) {
                    let is_player = s.id == self.player;
                    let mut got = Vec::new();
                    for (it, q) in cr.items.clone().iter() {
                        let n = self.ships[i].stow(it, q);
                        cr.items.take(it, n);
                        if n > 0 {
                            got.push(format!("{} {}", n, it.name()));
                        }
                    }
                    if is_player && !got.is_empty() {
                        let pos = self.ships[i].center();
                        self.events.push(Event::Float { pos, text: "salvage!".into(), color: 0xffe08a });
                        self.msg(format!("Fished wreckage aboard: {}", got.join(", ")), MsgKind::Good);
                    }
                    if cr.items.is_empty() {
                        picked = true;
                    }
                    break;
                }
            }
            if picked || cr.ttl == 0 || !in_bounds(cr.pos.x as i32, cr.pos.y as i32) {
                self.crates.remove(k);
            } else {
                self.crates[k] = cr;
                k += 1;
            }
        }
        for w in &mut self.wrecks {
            w.ttl = w.ttl.saturating_sub(1);
        }
        self.wrecks.retain(|w| w.ttl > 0);
        if let Some(Work::Dive(wi)) = self.work {
            if wi >= self.wrecks.len() {
                self.work = None;
            }
        }
        // islets regrow
        if self.tick % 20 == 0 {
            for isl in &mut self.terrain.islands {
                isl.stock = (isl.stock + 1.0).min(isl.max_stock);
            }
        }
    }
}
