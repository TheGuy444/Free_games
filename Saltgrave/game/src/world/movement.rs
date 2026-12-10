//! Steering and sailing: the player's orders, hull movement, leeway, zones and fog waves.

use super::*;

/// Below this share of her best speed she has too little way on to steer smartly: each
/// turn takes a tick longer.
pub const STEERAGE_WAY: f32 = 0.2;
/// The share of her way she keeps through each 45-degree turn.
pub const TURN_SCRUB: f32 = 0.93;
/// How much of the way to the wheel's new position the helm goes in a tick: over smartly,
/// but she still takes a moment to start and stop swinging.
pub const RUDDER_BITE: f32 = 0.65;
/// With no way on she still turns this much of her best rate (the rudder barely bites); she
/// answers fully from `FULL_STEERAGE` of her best speed.
pub const DEAD_STEERAGE: f32 = 0.3;
pub const FULL_STEERAGE: f32 = 0.45;

/// How far round a hull turns in a tick with the helm hard over and good way on (radians):
/// 45 degrees over her `turn_ticks`.
pub fn turn_rate(kind: HullKind) -> f32 {
    std::f32::consts::FRAC_PI_4 / kind.spec().turn_ticks as f32
}

/// How well the rudder bites at `way` (0..1): she needs way on to steer.
pub fn steerage(kind: HullKind, way: f32) -> f32 {
    if kind.spec().rowed {
        return 1.0;
    }
    let k = (way / (kind.spec().speed * FULL_STEERAGE)).clamp(0.0, 1.0);
    DEAD_STEERAGE + (1.0 - DEAD_STEERAGE) * k
}

/// One tick of a hull gathering or losing way toward `want` (world units per tick). Heavier
/// hulls take longer both ways, and every hull carries her way longer than she takes to
/// gather it. A longboat under oars answers at once.
pub fn gather_way(way: f32, want: f32, kind: HullKind) -> f32 {
    if kind.spec().rowed {
        return want;
    }
    let len = kind.spec().length;
    // ticks to cover ~63% of the gap: a cutter about 1.3 (0.8 s), a galleon about 2.3 (1.4 s)
    let tau = if want > way { 0.4 + 0.4 * len } else { 0.8 + 0.6 * len };
    let k = 1.0 - (-1.0 / tau).exp();
    let next = way + (want - way) * k;
    // don't creep forever: settle once she's within a hair
    if (want - next).abs() < 0.01 {
        want
    } else {
        next
    }
}

impl World {
    pub(super) fn apply_intent(&mut self) {
        let intent = std::mem::take(&mut self.intent);
        if self.pstate != PlayerState::Sailing {
            return;
        }
        if self.crew.mutiny.is_some() {
            // fighting for the ship: no hand on the wheel or the guns
            self.mutiny_tick(intent.deck_move());
            return;
        }
        if self.deck_fight().is_some() {
            // fighting on deck in a boarding: blades, or cut the grapples and break away
            if intent.board {
                self.try_board();
            } else {
                self.deck_fight_tick(intent.deck_move());
            }
            return;
        }
        let pid = self.player;
        let Some(i) = self.ship_idx(pid) else { return };
        {
            let s = &mut self.ships[i];
            s.ctl_turn = intent.turn;
            s.ctl_helm = if intent.helm != 0.0 { intent.helm.clamp(-1.0, 1.0) } else { intent.turn.signum() as f32 };
            if intent.sail != 0 {
                let ns = (s.sail as i8 + intent.sail).clamp(0, 2) as u8;
                if ns != s.sail {
                    s.sail = ns;
                }
            }
            if let Some(a) = intent.ammo {
                s.ammo = a;
            }
            s.ctl_fire = intent.fire;
        }
        if intent.fire_auto {
            let side = self.best_side(i, None);
            match side {
                Some(sd) => self.ships[i].ctl_fire[sd.idx()] = true,
                None => self.msg("No target in either broadside arc", MsgKind::Warn),
            }
        }
        if intent.sail != 0 || intent.turn != 0 {
            if self.work.is_some() && intent.sail > 0 {
                self.work = None;
            }
        }
        if intent.board {
            self.try_board();
        }
        if intent.work {
            self.toggle_work();
        }
        if intent.rod {
            self.rod_action();
        }
        if intent.flare {
            self.courier_flare();
        }
        if intent.plant {
            self.plant_flag();
        }
        if intent.take_command {
            self.take_command();
        }
        if intent.plunder {
            self.plunder();
        }
        if intent.scuttle {
            self.scuttle();
        }
        if intent.join_fleet {
            match self.join_fleet() {
                Ok(m) => self.msg(m, MsgKind::Good),
                Err(e) => self.msg(e, MsgKind::Warn),
            }
        }
        if intent.fleet_order {
            self.fleet_order_toggle();
        }
    }

    pub(super) fn movement(&mut self) {
        for i in 0..self.ships.len() {
            self.ships[i].damage.tick(TICK_SECS);
            let s = &self.ships[i];
            if !s.alive || s.sinking.is_some() || s.boarding.is_some() {
                self.ships[i].speed_now = 0.0;
                self.ships[i].way = 0.0;
                continue;
            }
            let (id, kind) = (s.id, s.kind);
            let is_player = id == self.player;
            if is_player {
                self.free_helm(i);
                continue;
            }
            self.ships[i].free = false;
            self.ships[i].sub = Vec2::ZERO;
            // turning
            if self.ships[i].turn_cd > 0 {
                self.ships[i].turn_cd -= 1;
            }
            let t = self.ships[i].ctl_turn;
            if t != 0 && self.ships[i].turn_cd == 0 && !self.ships[i].derelict {
                let s = &self.ships[i];
                let nf = s.facing.rot(t.signum() as i32);
                // a hull doesn't pivot on a pin: let her slide a few tiles as she comes round
                let pos = s.pos;
                let spot = TURN_SLIDE.iter().map(|&(dx, dy)| (pos.0 + dx, pos.1 + dy)).find(|&p| self.fits(kind, p, nf) && !self.blocked(id, kind, p, nf));
                if let Some(p) = spot {
                    // she answers the helm only with way on her: dead in the water, the
                    // rudder barely bites and she comes round sluggishly
                    let sluggish = !s.is_longboat() && s.way < kind.spec().speed * STEERAGE_WAY;
                    let swing = s.pose(0.0).1;
                    let s = &mut self.ships[i];
                    s.pos = p;
                    s.facing = nf;
                    s.turn_cd = kind.spec().turn_ticks - 1 + sluggish as u8;
                    s.swing_from = swing;
                    s.swing_len = s.turn_cd + 1;
                    s.swing_age = 0;
                    s.move_acc *= 0.65;
                    // putting the helm over scrubs off a little way
                    s.way *= TURN_SCRUB;
                } else if is_player && self.ships[i].aground_cd == 0 {
                    self.ships[i].aground_cd = 6;
                    self.msg("No room to turn here", MsgKind::Warn);
                }
            }
            // sailing: speed is in world units, steps are person-sized tiles. The wind and
            // canvas set the speed she's driving toward; her weight sets how fast she gets
            // there (she gathers way slowly and carries it when the canvas comes in).
            let want = self.effective_speed(&self.ships[i]);
            let v = {
                let s = &mut self.ships[i];
                s.way = gather_way(s.way, want, kind);
                s.way
            };
            let start = self.ships[i].pos;
            self.ships[i].move_acc += v / TILE;
            let mut guard = 0;
            loop {
                let s = &self.ships[i];
                let step = if s.facing.is_diagonal() { 1.414 } else { 1.0 };
                if s.move_acc < step || guard > 24 {
                    break;
                }
                guard += 1;
                let (dx, dy) = s.facing.delta();
                let np = (s.pos.0 + dx, s.pos.1 + dy);
                let fits = self.fits(kind, np, s.facing);
                let hit = if fits { self.blocker(id, kind, np, s.facing) } else { None };
                if fits && hit.is_none() {
                    let s = &mut self.ships[i];
                    s.pos = np;
                    s.move_acc -= step;
                } else if let Some(oi) = hit {
                    // her bow runs into another hull
                    self.ships[i].move_acc = 0.0;
                    self.ships[i].way *= 0.3;
                    self.collide(i, oi, v);
                    break;
                } else {
                    let deep_block = kind.spec().deep && self.fits(HullKind::Cutter, np, self.ships[i].facing);
                    let s = &mut self.ships[i];
                    s.move_acc = 0.0;
                    s.way *= 0.3;
                    if is_player && s.aground_cd == 0 {
                        s.aground_cd = 8;
                        let txt = if deep_block { "Too shallow for a deep hull — big ships keep to the lanes" } else { "Shoal water ahead! Bear away." };
                        self.msg(txt, MsgKind::Warn);
                    }
                    break;
                }
            }
            self.ships[i].heading = self.ships[i].facing.angle();
            self.after_move(i, start, v);
        }
    }

    /// The end of every hull's move: cooldowns, currents, leeway, and how fast she went.
    fn after_move(&mut self, i: usize, start: (i32, i32), v: f32) {
        let (id, kind) = (self.ships[i].id, self.ships[i].kind);
        let is_player = id == self.player;
        {
            if self.ships[i].aground_cd > 0 {
                self.ships[i].aground_cd -= 1;
            }
            if self.ships[i].ram_cd > 0 {
                self.ships[i].ram_cd -= 1;
            }
            // currents push everything that floats
            if let Some(c) = self.terrain.current_near(self.ships[i].center()).filter(|_| !self.at_anchor(id)) {
                let (cdir, cst) = (c.dir, c.strength);
                self.ships[i].drift_acc += cst / TILE;
                let mut guard = 0;
                while self.ships[i].drift_acc >= 1.0 && guard < 12 {
                    guard += 1;
                    self.ships[i].drift_acc -= 1.0;
                    let pos = self.ships[i].pos;
                    let (dx, dy) = cdir.delta();
                    let np = (pos.0 + dx, pos.1 + dy);
                    let f = self.ships[i].facing;
                    if self.fits(kind, np, f) && !self.blocked(id, kind, np, f) {
                        self.ships[i].pos = np;
                    } else {
                        self.ships[i].drift_acc = 0.0;
                    }
                }
            } else {
                self.ships[i].drift_acc = 0.0;
            }
            self.leeway(i);
            let end = self.ships[i].pos;
            let moved = (((end.0 - start.0).pow(2) + (end.1 - start.1).pow(2)) as f32).sqrt() * TILE;
            self.ships[i].speed_now = self.ships[i].speed_now * 0.5 + moved.max(v.min(1.5)) * 0.5;
            if is_player && moved > 0.0 && self.zone_at(self.ships[i].center()) == Zone::Deep && self.tick % 2 == 0 {
                self.xp(Skill::Navigation, 2);
            }
        }
    }

    /// Your own ship at the helm: she sails on any heading. The wheel puts the rudder over
    /// (a tap a touch, held hard over), the rudder swings her at a rate that grows with the way
    /// on her, and she runs a straight line on whatever heading she's on, a tile at a time in
    /// each axis. Her footprint and broadsides go by the nearest of the eight (`facing`).
    fn free_helm(&mut self, i: usize) {
        let (id, kind) = (self.ships[i].id, self.ships[i].kind);
        {
            let s = &mut self.ships[i];
            // something else put her on a new heading (moored, thrown about, an old save):
            // take it as it is
            if Dir8::from_vec(angle_vec(s.heading)) != s.facing {
                s.heading = s.facing.angle();
                s.rudder = 0.0;
            }
            s.free = true;
            s.swing_age = u8::MAX;
            s.move_acc = 0.0;
        }
        // the helm
        let rate = turn_rate(kind);
        let want = {
            let s = &mut self.ships[i];
            let cmd = match s.ctl_heading.take() {
                // the mate steers for a heading, easing the helm off as she comes onto it
                Some(h) => (crate::ship::wrap(h - s.heading) / rate).clamp(-1.0, 1.0),
                // the wheel as you held it this tick (or as the orders put it)
                None if s.ctl_turn == 0 => 0.0,
                None if s.ctl_helm * s.ctl_turn as f32 > 0.0 => s.ctl_helm.clamp(-1.0, 1.0),
                None => s.ctl_turn.signum() as f32,
            };
            let cmd = if s.derelict { 0.0 } else { cmd };
            s.rudder += (cmd - s.rudder) * RUDDER_BITE;
            if s.rudder.abs() < 0.01 && cmd == 0.0 {
                s.rudder = 0.0;
            }
            s.rudder * rate * steerage(kind, s.way)
        };
        if want != 0.0 {
            let s = &self.ships[i];
            let nh = (s.heading + want).rem_euclid(std::f32::consts::TAU);
            let nf = Dir8::from_vec(angle_vec(nh));
            if nf == s.facing {
                self.ships[i].heading = nh;
            } else {
                // her footprint comes round to the next of the eight: let her slide a little
                let pos = s.pos;
                let spot = TURN_SLIDE.iter().map(|&(dx, dy)| (pos.0 + dx, pos.1 + dy)).find(|&p| self.fits(kind, p, nf) && !self.blocked(id, kind, p, nf));
                if let Some(p) = spot {
                    let s = &mut self.ships[i];
                    s.pos = p;
                    s.facing = nf;
                    s.heading = nh;
                } else {
                    // no room: she comes round as far as her present footprint allows
                    let s = &mut self.ships[i];
                    let edge = s.facing.angle() + want.signum() * (std::f32::consts::FRAC_PI_8 - 1e-3);
                    s.heading = edge.rem_euclid(std::f32::consts::TAU);
                    s.rudder *= 0.5;
                    if s.aground_cd == 0 {
                        s.aground_cd = 6;
                        self.msg("No room to turn here", MsgKind::Warn);
                    }
                }
            }
            // putting the helm over scrubs off a little way
            let turned = (want.abs() / std::f32::consts::FRAC_PI_4).min(1.0);
            self.ships[i].way *= TURN_SCRUB.powf(turned);
        }
        // way, as for every hull
        let want_v = self.effective_speed(&self.ships[i]);
        let v = {
            let s = &mut self.ships[i];
            s.way = gather_way(s.way, want_v, kind);
            s.way
        };
        let start = self.ships[i].pos;
        let dir = angle_vec(self.ships[i].heading);
        self.ships[i].sub += dir * (v / TILE);
        let mut guard = 0;
        loop {
            let s = &self.ships[i];
            let dx = if s.sub.x > 0.5 {
                1
            } else if s.sub.x < -0.5 {
                -1
            } else {
                0
            };
            let dy = if s.sub.y > 0.5 {
                1
            } else if s.sub.y < -0.5 {
                -1
            } else {
                0
            };
            if (dx == 0 && dy == 0) || guard > 48 {
                break;
            }
            guard += 1;
            let (pos, facing) = (s.pos, s.facing);
            let try_step = |ddx: i32, ddy: i32| -> Result<(i32, i32), Option<usize>> {
                let np = (pos.0 + ddx, pos.1 + ddy);
                if !self.fits(kind, np, facing) {
                    return Err(None);
                }
                match self.blocker(id, kind, np, facing) {
                    Some(oi) => Err(Some(oi)),
                    None => Ok(np),
                }
            };
            // straight on; failing that, slide along whatever's in the way
            let mut tries = vec![(dx, dy)];
            if dx != 0 && dy != 0 {
                tries.push((dx, 0));
                tries.push((0, dy));
            }
            let mut first_err = None;
            let mut took = None;
            for &(a, b) in &tries {
                match try_step(a, b) {
                    Ok(np) => {
                        took = Some((a, b, np));
                        break;
                    }
                    Err(e) => {
                        if first_err.is_none() {
                            first_err = Some(e);
                        }
                    }
                }
            }
            match took {
                Some((a, b, np)) => {
                    let s = &mut self.ships[i];
                    s.pos = np;
                    s.sub -= v2(a as f32, b as f32);
                    if (a, b) != (dx, dy) {
                        // scraping along: the blocked way is spent, and it drags at her
                        if a == 0 {
                            s.sub.x = s.sub.x.clamp(-0.5, 0.5);
                        }
                        if b == 0 {
                            s.sub.y = s.sub.y.clamp(-0.5, 0.5);
                        }
                        s.way *= 0.9;
                    }
                }
                None => {
                    {
                        let s = &mut self.ships[i];
                        s.sub = v2(s.sub.x.clamp(-0.5, 0.5), s.sub.y.clamp(-0.5, 0.5));
                        s.way *= 0.3;
                    }
                    match first_err.flatten() {
                        // her bow runs into another hull
                        Some(oi) => self.collide(i, oi, v),
                        None => {
                            let deep_block = kind.spec().deep && self.fits(HullKind::Cutter, (pos.0 + dx, pos.1 + dy), facing);
                            let s = &mut self.ships[i];
                            if s.aground_cd == 0 {
                                s.aground_cd = 8;
                                let txt =
                                    if deep_block { "Too shallow for a deep hull — big ships keep to the lanes" } else { "Shoal water ahead! Bear away." };
                                self.msg(txt, MsgKind::Warn);
                            }
                        }
                    }
                    break;
                }
            }
        }
        self.after_move(i, start, v);
    }

    /// Leeway: wind pushes every hull sideways to leeward. Small, light hulls drift most;
    /// sheltered water and the harbor barely at all. Drifting onto a lee shore is a real risk.
    pub(super) fn leeway(&mut self, i: usize) {
        let s = &self.ships[i];
        if s.is_longboat() || s.boarding.is_some() || !s.alive || s.sinking.is_some() {
            return;
        }
        // riding to her anchor over a shoal
        if self.fishery.anchored(s.id).is_some() || self.at_anchor(s.id) {
            self.ships[i].leeway_acc = 0.0;
            return;
        }
        let c = s.center();
        let open = self.sea.open_at(c);
        if self.in_dock_zone(c) || (s.sail == 0 && open < 0.5) {
            self.ships[i].leeway_acc = 0.0;
            return;
        }
        let size = (s.spec().length / 2.2).max(0.6);
        let windage = [0.55, 0.8, 1.0][s.sail.min(2) as usize];
        let f = self.sea.force_at(c);
        let (fwd, id, kind, facing) = (s.facing.vec(), s.id, s.kind, s.facing);
        self.ships[i].leeway_acc += 0.0045 * f * windage * (0.3 + 0.7 * open) / size / TILE;
        if self.ships[i].leeway_acc < 1.0 {
            return;
        }
        self.ships[i].leeway_acc -= 1.0;
        let pos = self.ships[i].pos;
        let wv = self.sea.wind.vec();
        let d = Dir8::from_vec(wv - fwd * (wv.dot(fwd) * 0.8));
        let (dx, dy) = d.delta();
        let np = (pos.0 + dx, pos.1 + dy);
        if self.fits(kind, np, facing) && !self.blocked(id, kind, np, facing) {
            self.ships[i].pos = np;
        } else if id == self.player && self.ships[i].aground_cd == 0 {
            self.ships[i].aground_cd = 8;
            self.msg("The wind is setting you down onto the shoals!", MsgKind::Warn);
        }
    }

    pub(super) fn zones(&mut self) {
        for i in 0..self.ships.len() {
            let c = self.ships[i].center();
            if self.terrain.in_lane_at(c) && !self.in_dock_zone(c) {
                if self.ships[i].id == self.player && self.ships[i].lane_flag == 0 {
                    self.msg("Shipping lane: open PvP. You stay flagged 30s after leaving it.", MsgKind::Warn);
                }
                self.ships[i].lane_flag = LANE_FLAG;
            } else if self.ships[i].lane_flag > 0 {
                self.ships[i].lane_flag -= 1;
            }
            if self.ships[i].cover > 0 {
                self.ships[i].cover -= 1;
                if self.ships[i].cover == 0 && self.ships[i].id == self.player {
                    self.msg("The Crown escort sails off. You're on your own.", MsgKind::Warn);
                }
            }
            if let Some(t) = self.ships[i].ttl {
                if t == 0 {
                    self.ships[i].alive = false;
                } else {
                    self.ships[i].ttl = Some(t - 1);
                }
            }
        }
        // Voyages: crossing from Crown waters into the Deep starts one (crew upkeep).
        if let Some(p) = self.player_ship() {
            let z = self.zone_at(p.center());
            let safe = matches!(z, Zone::Crown | Zone::Harbor);
            if self.was_safe && z == Zone::Deep {
                self.start_voyage();
            }
            if safe && !self.was_safe {
                if let Some(s) = self.ship_mut(self.player) {
                    s.fed = true;
                }
            }
            self.was_safe = safe;
        }
        // Lookout trains while you're out in the Deep watching the horizon.
        if self.tick % 10 == 0 {
            if let Some(p) = self.player_ship() {
                if self.zone_at(p.center()) == Zone::Deep {
                    self.xp(Skill::Lookout, 3);
                }
            }
        }
    }

    pub fn start_voyage(&mut self) {
        let Some(i) = self.ship_idx(self.player) else { return };
        if self.ships[i].is_longboat() {
            return;
        }
        let crew = self.ships[i].crew;
        let need_r = (crew / 4.0).ceil() as u32;
        let need_rum = (crew / 8.0).ceil() as u32;
        let s = &mut self.ships[i];
        let have_r = s.hold.get(Item::Rations) + s.hold.get(Item::Fish);
        let ok = have_r >= need_r && s.hold.get(Item::Rum) >= need_rum;
        if ok {
            let r = s.hold.take(Item::Rations, need_r);
            s.hold.take(Item::Fish, need_r - r);
            s.hold.take(Item::Rum, need_rum);
            s.fed = true;
            self.msg(format!("New voyage: the crew eats {} rations and drinks {} rum", need_r, need_rum), MsgKind::Info);
        } else {
            s.fed = false;
            self.msg("No rations or rum for the crew! They'll work at 75% this voyage.", MsgKind::Bad);
        }
        self.xp(Skill::Command, 15);
    }

    /// The fog lifts over the next ring of archipelagos (GDD: the Deep opens in waves).
    pub fn waves_tick(&mut self) {
        if self.open_wave + 1 >= self.terrain.atlas.spec.waves {
            return;
        }
        self.wave_timer = self.wave_timer.saturating_sub(5);
        if self.wave_timer > 0 {
            return;
        }
        self.open_next_wave();
    }

    pub fn open_next_wave(&mut self) {
        if self.open_wave + 1 >= self.terrain.atlas.spec.waves {
            return;
        }
        self.open_wave += 1;
        self.wave_timer = WAVE_TICKS;
        let w = self.open_wave;
        self.fog.retain(|f| f.wave.map(|fw| fw > w).unwrap_or(true));
        let names: Vec<String> = self.terrain.atlas.archipelagos.iter().filter(|a| a.wave == w).map(|a| a.name.clone()).collect();
        let n = self.terrain.islands.iter().filter(|i| i.wave == w && i.kind.claimable()).count();
        self.msg(format!("The fog lifts! {} new islands charted: {}", n, names.join(", ")), MsgKind::Good);
    }
}
