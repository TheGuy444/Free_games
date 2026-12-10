//! Broadsides and sinking.

use super::*;

impl World {
    /// Is `target` within the broadside arc and range of `side`?
    pub fn in_arc(&self, s: &Ship, side: Side, target: Vec2, range: f32) -> bool {
        let v = target - s.center();
        let d = v.len();
        if d > range || d < 0.5 {
            return false;
        }
        v.norm().dot(side.dir(s.facing).vec()) > 0.55
    }

    /// Which side has a valid target (optionally a preferred one)?
    pub fn best_side(&self, i: usize, prefer: Option<u32>) -> Option<Side> {
        let s = &self.ships[i];
        let range = s.gun_range();
        let mut best: Option<(Side, f32)> = None;
        for side in [Side::Port, Side::Starboard] {
            for t in &self.ships {
                if t.id == s.id || !self.hostile(s, t) || !self.attackable(t) || !t.alive {
                    continue;
                }
                if let Some(p) = prefer {
                    if t.id != p {
                        continue;
                    }
                }
                if self.in_arc(s, side, t.center(), range) {
                    let d = t.center().dist(s.center());
                    if best.map(|b| d < b.1).unwrap_or(true) {
                        best = Some((side, d));
                    }
                }
            }
        }
        best.map(|b| b.0)
    }

    pub(super) fn firing(&mut self) {
        for i in 0..self.ships.len() {
            for side in [Side::Port, Side::Starboard] {
                let si = side.idx();
                if self.ships[i].reload[si] > 0 {
                    self.ships[i].reload[si] -= 1;
                }
                if !self.ships[i].ctl_fire[si] {
                    continue;
                }
                self.ships[i].ctl_fire[si] = false;
                self.fire(i, side);
            }
        }
    }

    pub(crate) fn begin_sinking(&mut self, ti: usize) {
        if self.ships[ti].sinking.is_some() || (self.god_mode && self.ships[ti].id == self.player) {
            return;
        }
        self.ships[ti].sinking = Some(SINK_TICKS);
        self.ships[ti].boarding = None;
        // her people in the water as she goes
        let (c, crew) = (self.ships[ti].center(), self.ships[ti].crew);
        self.spill_blood(c, crate::blood::SINKING + crew.min(30.0) * 0.5);
        let id = self.ships[ti].id;
        self.boardings.retain(|b| b.a != id && b.b != id);
        let s = &self.ships[ti];
        let name = s.name.clone();
        if id == self.player {
            self.msg(format!("The {} is going down! Abandon ship!", name), MsgKind::Bad);
        } else if s.last_hit_by == Some(self.player) || s.faction == Faction::Player {
            self.msg(format!("The {} is sinking!", name), MsgKind::Good);
        }
    }

    pub(super) fn sinking_tick(&mut self) {
        for i in 0..self.ships.len() {
            let Some(t) = self.ships[i].sinking else { continue };
            if t > 0 {
                self.ships[i].sinking = Some(t - 1);
                continue;
            }
            self.sink(i);
        }
    }

    /// The hull goes down. GDD salvage share: cargo 25% floats, 25% stays for divers, 50% lost;
    /// each fitted cannon has a 50% chance to stay in the hull; the hull itself is always lost.
    pub(super) fn sink(&mut self, i: usize) {
        let s = self.ships[i].clone();
        self.ships[i].alive = false;
        let c = s.center();
        let mut floating = Inv::new();
        let mut stash = Inv::new();
        for item in ALL_ITEMS {
            let q = s.hold.get(item) as f32;
            if q == 0.0 {
                continue;
            }
            floating.add(item, self.rng.round_stochastic(q * 0.25));
            stash.add(item, self.rng.round_stochastic(q * 0.25));
        }
        for _ in 0..(s.spec().guns * 2) {
            if self.rng.chance(0.5) {
                stash.add(Item::Cannon, 1);
            }
        }
        // split floating wreckage into a few crates
        let mut crates: Vec<Inv> = vec![Inv::new(), Inv::new(), Inv::new()];
        for (item, q) in floating.iter() {
            for _ in 0..q {
                let k = self.rng.range_i(0, 2) as usize;
                crates[k].add(item, 1);
            }
        }
        for inv in crates.into_iter().filter(|c| !c.is_empty()) {
            let off = v2(self.rng.range_f(-1.5, 1.5), self.rng.range_f(-1.5, 1.5));
            let seed = self.rng.next_u32();
            self.crates.push(Crate { pos: c + off, items: inv, ttl: 500, seed });
        }
        if !stash.is_empty() {
            self.wrecks.push(Wreck { pos: c, stash, ttl: 2500, name: s.name.clone() });
        }
        self.events.push(Event::Sunk { pos: c });
        let killer_is_player = s.last_hit_by == Some(self.player);
        if killer_is_player && s.faction != Faction::Player {
            self.captain.ships_sunk += 1;
            self.complete(1);
        }
        if s.id == self.player {
            self.captain.ships_lost += 1;
        }
        // The captain escapes in a longboat (EVE's pod).
        if !s.is_longboat() && !s.derelict && s.faction != Faction::Crown {
            let lb = self.spawn_longboat(&s);
            if s.id == self.player {
                self.player = lb;
                self.work = None;
                self.flare_wait = None;
                self.msg("You escape in the longboat. Row for Crown waters — or get caught.", MsgKind::Bad);
            }
        } else if s.is_longboat() && s.id == self.player {
            // A sunk longboat: walk the plank, effectively.
            self.walk_the_plank();
        }
    }

    pub(crate) fn spawn_longboat(&mut self, from: &Ship) -> u32 {
        // over the side, clear of the hull
        let near = from.pos;
        let side = from.facing.rot(2).delta();
        let pos = (4..30)
            .flat_map(|r| [(near.0 + side.0 * r, near.1 + side.1 * r), (near.0 - side.0 * r, near.1 - side.1 * r)])
            .find(|&t| {
                self.fits(HullKind::Longboat, t, from.facing)
                    && !Ship::covers(from.kind, from.pos, from.facing, tile_center(t), 0.3)
                    && !self.blocked(0, HullKind::Longboat, t, from.facing)
            })
            .unwrap_or(near);
        let id = self.spawn_ship(HullKind::Longboat, from.faction, "longboat", &from.captain, pos, from.facing);
        let s = self.ship_mut(id).unwrap();
        s.sail = 1;
        s.cover = 0;
        if from.faction != Faction::Player {
            s.ttl = Some(260);
            let mut ai = Ai::new(id, crate::ai::Role::Longboat);
            ai.target = from.last_hit_by;
            self.ais.push(ai);
        }
        id
    }
}
