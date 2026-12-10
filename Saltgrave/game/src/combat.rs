//! Combat at sea on the server tick: laying broadsides, flying balls through the sub-steps of
//! a tick, and applying what they hit. The physical model lives in `gunnery`; the sea it
//! flies over lives in `sea`.

use crate::damage::{DamageSource, Hit};
use crate::gunnery::{self, Ball, HitPart, ImpactKind, SUBSTEPS};
use crate::items::Item;
use crate::sea::{right_of, Motion};
use crate::ship::{Ammo, Faction, Ship, Side};
use crate::skills::Skill;
use crate::world::{Event, MsgKind, World, TICK_SECS};
use sg_engine::math::{angle_vec, v2, v3, Vec2, Vec3};
use sg_engine::Rng;

/// Bookkeeping for one broadside, so the shooter can be told how it fell.
#[derive(Clone, Debug)]
pub struct Volley {
    pub id: u32,
    pub shooter: u32,
    pub target: Option<u32>,
    pub origin: Vec2,
    /// Which way the guns pointed (unit): out over the side they were fired from.
    pub dir: Vec2,
    /// Where the target was when the volley fired (used if she's gone by the time it lands).
    pub aim: Vec2,
    pub balls: u32,
    pub left: u32,
    pub hits: u32,
    pub short: u32,
    pub over: u32,
    pub wide: u32,
    pub waterline: bool,
    /// When (seconds into the tick) its last ball came down.
    pub last: f32,
}

/// How a gun crew lays its pieces for one volley. Shared errors (roll, yaw, range guess) are
/// drawn once per volley, which is why a badly timed broadside goes short all together.
struct Laying {
    /// Elevation error from the roll the crew didn't allow for (radians, + = high).
    lay: f32,
    yaw: f32,
    range_err: f32,
    /// Per-gun laying scatter (radians, 1 sigma).
    sigma: f32,
    lead: f32,
    wind_comp: f32,
    wind_acc: Vec2,
    /// Broadside direction (guns traverse at most 45 degrees off it). None: shore battery.
    side_v: Option<Vec2>,
}

/// What happened to a ball during a sub-step, applied after all balls have flown.
struct Strike {
    ball: usize,
    ship: Option<usize>,
    kind: ImpactKind,
    pos: Vec3,
    f: f32,
    speed: f32,
}

/// A standard normal deviate.
pub fn gauss(rng: &mut Rng) -> f32 {
    let u1 = rng.f32().max(1e-7);
    let u2 = rng.f32();
    (-2.0 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos()
}

fn rotate(v: Vec2, a: f32) -> Vec2 {
    let (s, c) = a.sin_cos();
    v2(v.x * c - v.y * s, v.x * s + v.y * c)
}

/// A ship's pose and how it floats, a fraction `f` through tick `tick`.
fn floating(w_sea: &crate::sea::Sea, s: &Ship, tick: u64, f: f32) -> (Vec2, Vec2, Motion) {
    let (c, a) = s.pose(f);
    let fwd = angle_vec(a);
    let m = w_sea.frame_at_tick(tick, f).motion(s.kind, c, fwd, s.sail);
    (c, fwd, m)
}

/// World point -> the ship's frame (x to the bow, y to starboard, z up from its waterline).
fn to_local(p: Vec3, c: Vec2, fwd: Vec2, m: &Motion) -> Vec3 {
    let d = p.xy() - c;
    let u = d.dot(fwd);
    let v = d.dot(right_of(fwd));
    let z = p.z - m.heave + v * m.roll.sin() - u * m.pitch.sin();
    v3(u, v, z)
}

impl World {
    /// Gunnery level behind a ship's guns.
    pub fn gun_skill(&self, s: &Ship) -> f32 {
        // (her faction's `gun_skill` in `ship::FACTIONS`; the player's is their own)
        s.faction.def().gun_skill.unwrap_or_else(|| self.captain.skills.level(Skill::Gunnery) as f32)
    }

    /// How far off a broadside would be laid by the roll if it fired at `tick` from this pose
    /// (radians; positive = guns pointing high, the shot goes long; negative = short).
    pub fn lay_error_at(&self, s: &Ship, side: Side, tick: u64, center: Vec2, heading: f32) -> f32 {
        let fwd = angle_vec(heading);
        let m = self.sea.frame_at_tick(tick, 0.0).motion(s.kind, center, fwd, s.sail);
        let (cr, ch) = gunnery::compensation(self.gun_skill(s));
        let resid = (1.0 - cr) * (m.roll - m.heel) + (1.0 - ch) * m.heel;
        let sgn = if side == Side::Starboard { 1.0 } else { -1.0 };
        -sgn * resid
    }

    /// The lay error if this ship's guns fired on the next tick (what the HUD shows).
    pub fn next_lay_error(&self, s: &Ship, side: Side) -> f32 {
        self.lay_error_at(s, side, self.tick + 1, s.center(), s.facing.angle())
    }

    pub(crate) fn fire(&mut self, i: usize, side: Side) {
        let is_player = self.ships[i].id == self.player;
        let s = &self.ships[i];
        if !s.can_fight() || s.spec().guns == 0 {
            return;
        }
        if s.reload[side.idx()] > 0 {
            if is_player {
                self.msg(format!("The {} guns are still reloading", side.name()), MsgKind::Warn);
            }
            return;
        }
        if !self.attackable(s) {
            let s = s.clone();
            if is_player {
                let m = if s.cover > 0 {
                    "Under courier cover — firing would end it. Fire again to break cover."
                } else {
                    "Guns lashed: no fighting in Crown waters"
                };
                self.msg(m, MsgKind::Warn);
                if s.cover > 0 {
                    self.ships[i].cover = 0;
                }
            }
            return;
        }
        let ammo = s.ammo;
        let n = s.spec().guns.min(s.hold.get(ammo.item())).min(s.hold.get(Item::Powder));
        if n == 0 {
            if is_player {
                self.msg(format!("Out of {} or powder!", ammo.name().to_lowercase()), MsgKind::Bad);
            }
            return;
        }
        // pick a target: the AI's chosen one if it bears, else the nearest that bears
        let range = s.range_of(ammo);
        let prefer = self.ais.iter().find(|a| a.ship == s.id).and_then(|a| a.target);
        let mut target: Option<(u32, f32)> = None;
        for t in &self.ships {
            if t.id == s.id || !self.hostile(s, t) || !self.attackable(t) {
                continue;
            }
            let c = t.center();
            if !self.in_arc(s, side, c, range) {
                continue;
            }
            let score = c.dist(s.center()) - if Some(t.id) == prefer { 100.0 } else { 0.0 };
            if target.map(|b| score < b.1).unwrap_or(true) {
                target = Some((t.id, score));
            }
        }
        let reload = self.reload_ticks(&self.ships[i]);
        let gunnery = self.gun_skill(&self.ships[i]);
        let crew_eff = self.crew_eff(&self.ships[i]);
        {
            let s = &mut self.ships[i];
            s.hold.take(ammo.item(), n);
            s.hold.take(Item::Powder, n);
            s.reload[side.idx()] = reload;
            s.cover = 0;
        }
        let s = self.ships[i].clone();
        let sp = s.spec();
        let (c0, fwd, m) = floating(&self.sea, &s, self.tick, 0.0);
        let sgn = if side == Side::Starboard { 1.0 } else { -1.0 };
        let side_v = right_of(fwd) * sgn;
        let lay = self.lay_error_at(&s, side, self.tick, c0, s.pose(0.0).1);
        let tgt = target.and_then(|(tid, _)| self.ship(tid).cloned());
        let fog = tgt.as_ref().map(|t| if self.fog_at(t.center()) > 0.5 { 0.06 } else { 0.0 }).unwrap_or(0.0);
        let (_, chop) = self.sea.heights_at(c0);
        let laying = Laying {
            lay,
            yaw: gauss(&mut self.rng) * (chop / 0.05) * 0.012 * (1.4 - 0.4 * crew_eff),
            range_err: gauss(&mut self.rng) * ((0.10 - 0.0008 * gunnery).max(0.025) + fog),
            sigma: (1.8 - 0.013 * gunnery).max(0.45).to_radians() * (1.4 - 0.4 * crew_eff) * s.gun_def().scatter,
            lead: (0.55 + 0.004 * gunnery).min(0.95),
            wind_comp: (0.3 + 0.005 * gunnery).min(0.8),
            wind_acc: self.sea.wind.vec() * (self.sea.force_at(c0) * ammo.windage()),
            side_v: Some(side_v),
        };
        let aim = tgt.as_ref().map(|t| {
            let (tc, tf, tm) = floating(&self.sea, t, self.tick, 0.0);
            let vel = if t.speed_now > 0.05 && t.sail > 0 { tf * (t.speed_now / TICK_SECS) } else { Vec2::ZERO };
            (tc, vel, tm.heave + gunnery::aim_height(t.spec(), ammo, t.sail))
        });
        let vid = self.new_volley(s.id, tgt.as_ref().map(|t| t.id), c0, side_v);
        self.events.push(Event::Muzzle { pos: c0 + side_v * (sp.beam * 0.5), dir: side_v });
        for k in 0..n {
            let along = if n > 1 { (k as f32 / (n - 1) as f32 - 0.5) * sp.length * 0.62 } else { 0.0 };
            let xy = c0 + side_v * (sp.beam * 0.5 + 0.06) + fwd * along;
            let z = m.heave + sp.freeboard * 0.62 - sgn * m.roll.sin() * sp.beam * 0.5;
            let muzzle = Vec3::from2(xy, z);
            for vel in lay_gun(&mut self.rng, muzzle, aim, ammo, s.guns, &laying) {
                self.launch(vid, s.id, Some(s.faction), tgt.as_ref().map(|t| t.id), ammo, s.guns, muzzle, vel, false);
            }
        }
    }

    fn new_volley(&mut self, shooter: u32, target: Option<u32>, origin: Vec2, dir: Vec2) -> u32 {
        self.next_volley += 1;
        let id = self.next_volley;
        let aim = target.and_then(|t| self.ship(t)).map(|t| t.center()).unwrap_or(origin);
        self.volleys.push(Volley {
            id,
            shooter,
            target,
            origin,
            dir,
            aim,
            balls: 0,
            left: 0,
            hits: 0,
            short: 0,
            over: 0,
            wide: 0,
            waterline: false,
            last: 0.0,
        });
        id
    }

    #[allow(clippy::too_many_arguments)]
    fn launch(&mut self, volley: u32, shooter: u32, faction: Option<Faction>, target: Option<u32>, ammo: Ammo, guns: u8, pos: Vec3, vel: Vec3, ghost: bool) {
        self.next_ball += 1;
        let weight = 1.0 / ammo.pellets() as f32;
        self.balls.push(Ball {
            id: self.next_ball,
            volley,
            shooter,
            faction,
            target,
            ammo,
            guns,
            pos,
            vel,
            weight,
            bounces: 0,
            through: None,
            scored: false,
            ghost,
            age: 0.0,
            path: vec![pos],
            dead: None,
        });
        if let Some(v) = self.volleys.iter_mut().find(|v| v.id == volley) {
            v.balls += 1;
            v.left += 1;
        }
    }

    /// NPC shore batteries: fixed guns, no roll, fair gunners.
    pub(crate) fn batteries(&mut self) {
        let Some(p) = self.player_ship() else { return };
        if !self.attackable(p) {
            return;
        }
        let p = p.clone();
        let pc = p.center();
        for k in 0..self.terrain.islands.len() {
            let isl = self.terrain.islands[k].clone();
            if !matches!(isl.owner, crate::terrain::Owner::Npc(_)) {
                continue;
            }
            let d = isl.center.dist(pc) - isl.radius * 0.6;
            if isl.battery_reload > 0 {
                self.terrain.islands[k].battery_reload -= 1;
                continue;
            }
            if d > 8.5 {
                continue;
            }
            let from = isl.center + (pc - isl.center).norm() * (isl.radius * 0.6);
            self.terrain.islands[k].battery_reload = 7;
            if self.tick % 3 == 0 {
                self.msg(format!("The battery on {} opens fire!", isl.name), MsgKind::Bad);
            }
            self.events.push(Event::Muzzle { pos: from, dir: (pc - from).norm() });
            let (tc, tf, tm) = floating(&self.sea, &p, self.tick, 0.0);
            let vel = if p.speed_now > 0.05 { tf * (p.speed_now / TICK_SECS) } else { Vec2::ZERO };
            let aim = Some((tc, vel, tm.heave + gunnery::aim_height(p.spec(), Ammo::Round, p.sail)));
            let laying = Laying {
                lay: 0.0,
                yaw: 0.0,
                range_err: gauss(&mut self.rng) * 0.05,
                sigma: 0.75f32.to_radians(),
                lead: 0.6,
                wind_comp: 0.4,
                wind_acc: self.sea.wind.vec() * (self.sea.force_at(from) * Ammo::Round.windage()),
                side_v: None,
            };
            let vid = self.new_volley(0, Some(p.id), from, (pc - from).norm());
            let z0 = self.terrain.height_at(from).max(0.0) + 0.35;
            for g in 0..3 {
                let muzzle = Vec3::from2(from + (pc - from).norm().perp() * ((g as f32 - 1.0) * 0.4), z0);
                for v in lay_gun(&mut self.rng, muzzle, aim, Ammo::Round, 0, &laying) {
                    self.launch(vid, 0, None, Some(p.id), Ammo::Round, 0, muzzle, v, false);
                }
            }
        }
    }

    /// The ghost ship's guns at one ship (`monsters::ghost_ship`): steady gunners on a hull
    /// that doesn't roll, firing from `from` along a keel pointing `fwd`. `ghosts` has one entry
    /// a gun: true for a ghost round, false for real iron. Rolls only `rng` (hers).
    pub(crate) fn ghost_broadside(&mut self, from: Vec2, fwd: Vec2, target: u32, ghosts: &[bool], rng: &mut Rng) {
        use crate::monsters::ghost_ship::GHOST_ID;
        let Some(t) = self.ship(target).cloned() else { return };
        let (tc, tf, tm) = floating(&self.sea, &t, self.tick, 0.0);
        let vel = if t.speed_now > 0.05 { tf * (t.speed_now / TICK_SECS) } else { Vec2::ZERO };
        let aim = Some((tc, vel, tm.heave + gunnery::aim_height(t.spec(), Ammo::Round, t.sail)));
        let laying = Laying {
            lay: 0.0,
            yaw: 0.0,
            range_err: gauss(rng) * 0.08,
            sigma: 1.5f32.to_radians(),
            lead: 0.8,
            wind_comp: 0.6,
            wind_acc: self.sea.wind.vec() * (self.sea.force_at(from) * Ammo::Round.windage()),
            side_v: None,
        };
        let dir = (tc - from).norm();
        let vid = self.new_volley(GHOST_ID, Some(target), from, dir);
        let n = ghosts.len() as f32;
        for (g, &ghost) in ghosts.iter().enumerate() {
            let along = fwd * ((g as f32 - (n - 1.0) * 0.5) * 0.35);
            let muzzle = Vec3::from2(from + along + dir * 0.4, 0.5);
            if g % 2 == 0 {
                self.events.push(Event::Muzzle { pos: muzzle.xy(), dir });
            }
            for v in lay_gun(rng, muzzle, aim, Ammo::Round, 0, &laying) {
                self.launch(vid, GHOST_ID, None, Some(target), Ammo::Round, 0, muzzle, v, ghost);
            }
        }
    }

    /// Fly every ball through this tick's sub-steps, then apply what they struck.
    pub(crate) fn ballistics(&mut self) {
        self.balls.retain(|b| b.dead.is_none());
        if self.balls.is_empty() {
            return;
        }
        let strikes = {
            let World { balls, ships, sea, terrain, rng, tick, .. } = self;
            fly(balls, ships, sea, terrain, rng, *tick)
        };
        self.resolve(strikes);
    }

    fn resolve(&mut self, strikes: Vec<Strike>) {
        // per-target damage this tick, for one floating number each
        let mut tally: Vec<(u32, f32, f32, f32, f32)> = Vec::new();
        let now = self.tick;
        for st in strikes {
            let b = self.balls[st.ball].clone();
            let delay = st.f * TICK_SECS;
            let mut kind = st.kind;
            let ghost_ship = b.shooter == crate::monsters::ghost_ship::GHOST_ID;
            if b.ghost {
                // a ghost round: it bursts into mist against whatever it meets
                if let (ImpactKind::Hit(_), Some(ti)) = (st.kind, st.ship) {
                    let t = self.ships[ti].clone();
                    self.ghost_ball_struck(&t, true);
                }
                kind = ImpactKind::Ghost;
            } else if let (ImpactKind::Hit(part), Some(ti)) = (st.kind, st.ship) {
                let t = &self.ships[ti];
                let harm = self.attackable(t)
                    && match b.faction {
                        // the ghost ship's iron: anyone she fires on
                        None if ghost_ship => true,
                        None => t.faction == Faction::Player,
                        // the shooter's own feuds (pirate bands fight each other), else by flag
                        Some(f) => match self.ship(b.shooter) {
                            Some(sh) => self.hostile(sh, t),
                            None => f.fights(t.faction),
                        },
                    };
                if !harm {
                    kind = ImpactKind::Glance;
                } else {
                    let r = self.rng.f32();
                    let (dh, ds, dc) = gunnery::damage(b.ammo, part, r);
                    // harder from a better-cast gun; softer the slower it's going when it lands
                    let gun = &crate::upgrades::GUNS[(b.guns as usize).min(crate::upgrades::TIERS - 1)];
                    let k = b.weight * gun.punch * (st.speed / (b.ammo.muzzle_speed() * gun.muzzle)).clamp(0.55, 1.1);
                    let (dh, ds, dc) = (dh * k, ds * k, dc * k);
                    let tid = t.id;
                    // where on her it struck, in her own frame, so the scar lands there
                    let (c, fwd, m) = floating(&self.sea, t, now, st.f);
                    let local = to_local(st.pos, c, fwd, &m);
                    let src = DamageSource::Cannon(b.ammo, part);
                    let hit = Hit::new(src).hull(dh).sails(ds).crew(dc).at(local).by(b.shooter);
                    // her plate takes some of it (`apply_damage`); the tally shows what got through
                    let dh = dh * crate::upgrades::plate_factor(&self.ships[ti], src);
                    self.apply_damage(ti, hit);
                    if ghost_ship {
                        let t = self.ships[ti].clone();
                        self.ghost_ball_struck(&t, false);
                    }
                    match tally.iter_mut().find(|x| x.0 == tid) {
                        Some(x) => {
                            x.1 += dh;
                            x.2 += ds;
                            x.3 += dc;
                            x.4 = x.4.max(delay);
                        }
                        None => tally.push((tid, dh, ds, dc, delay)),
                    }
                    // round and grape count when they strike the hull or deck; chain when it
                    // strikes anything (cutting rigging is its job)
                    let counts = b.ammo == Ammo::Chain || part != HitPart::Rig;
                    if counts && !b.scored {
                        self.balls[st.ball].scored = true;
                        if let Some(v) = self.volleys.iter_mut().find(|v| v.id == b.volley) {
                            v.hits += 1;
                            if part == HitPart::Waterline {
                                v.waterline = true;
                            }
                        }
                    }
                    if b.shooter == self.player && self.player != 0 {
                        self.xp(Skill::Gunnery, ((6.0 * b.weight).round() as u32).max(1));
                        if let Some(a) = self.ais.iter_mut().find(|a| a.ship == tid) {
                            a.provoke(b.shooter);
                        }
                    }
                    if tid == self.player && part == HitPart::Waterline && self.tick % 4 == 0 {
                        self.msg("Holed between wind and water! Get her repaired.", MsgKind::Bad);
                    }
                }
            }
            self.events.push(Event::Impact { pos: st.pos, ammo: b.ammo, kind, delay });
            let ends = !(matches!(kind, ImpactKind::Skip) || (matches!(kind, ImpactKind::Hit(_)) && gunnery::passes_through(b.ammo, part_of(kind))));
            if ends {
                if let Some(v) = self.volleys.iter_mut().find(|v| v.id == b.volley) {
                    v.last = delay;
                }
                self.ball_done(st.ball, Some(st.pos));
            }
        }
        // balls that simply ran out of flight
        for i in 0..self.balls.len() {
            if self.balls[i].dead.is_some() && !self.balls[i].path.is_empty() && self.balls[i].age < 0.0 {
                self.ball_done(i, None);
            }
        }
        for (tid, dh, ds, dc, delay) in tally {
            let Some(ti) = self.ship_idx(tid) else { continue };
            let pos = self.ships[ti].center();
            let (txt, col) = if dh >= 1.0 {
                (format!("-{:.0}", dh), 0xff6a4a)
            } else if ds >= 1.0 {
                (format!("sails -{:.0}", ds), 0xf0e0a0)
            } else if dc >= 0.3 {
                (format!("crew -{:.0}", dc.max(1.0)), 0xff9aa0)
            } else {
                continue;
            };
            self.events.push(Event::FloatLater { pos, text: txt, color: col, delay });
            if self.ships[ti].hull_hp <= 0.0 && self.ships[ti].sinking.is_none() {
                self.begin_sinking(ti);
            }
        }
        self.volley_reports();
    }

    /// Book a ball's end against its volley (short / over / wide when it missed).
    fn ball_done(&mut self, bi: usize, at: Option<Vec3>) {
        let b = &self.balls[bi];
        let (vid, scored) = (b.volley, b.scored);
        let Some(v) = self.volleys.iter().position(|v| v.id == vid) else { return };
        if self.volleys[v].left == 0 {
            return;
        }
        self.volleys[v].left -= 1;
        let mine = self.volleys[v].shooter == self.player && self.player != 0;
        if mine {
            self.gun_stats[0] += 1;
            if scored {
                self.gun_stats[1] += 1;
            }
        }
        if scored {
            return;
        }
        let Some(at) = at else {
            self.volleys[v].over += 1;
            if mine {
                self.gun_stats[3] += 1;
            }
            return;
        };
        if self.volleys[v].target.is_none() {
            return;
        }
        let tc = self.volleys[v].target.and_then(|t| self.ship(t)).map(|t| t.center()).unwrap_or(self.volleys[v].aim);
        let dir = (tc - self.volleys[v].origin).norm();
        let rel = at.xy() - tc;
        let along = rel.dot(dir);
        let across = rel.dot(dir.perp()).abs();
        let vol = &mut self.volleys[v];
        let k = if across > 1.3 + along.abs() * 0.3 {
            vol.wide += 1;
            4
        } else if along < 0.0 {
            vol.short += 1;
            2
        } else {
            vol.over += 1;
            3
        };
        if mine {
            self.gun_stats[k] += 1;
        }
    }

    fn volley_reports(&mut self) {
        let done: Vec<Volley> = self.volleys.iter().filter(|v| v.left == 0).cloned().collect();
        self.volleys.retain(|v| v.left > 0);
        for v in done {
            if v.shooter != self.player || self.player == 0 || v.target.is_none() {
                continue;
            }
            let Some(t) = v.target.and_then(|t| self.ship(t)) else { continue };
            let pos = t.center();
            let mut parts = Vec::new();
            if v.hits > 0 {
                parts.push(if v.hits == v.balls { "all hit!".to_string() } else { format!("{} hit", v.hits) });
            }
            for (n, w) in [(v.short, "short"), (v.over, "over"), (v.wide, "wide")] {
                if n > 0 {
                    parts.push(if n == v.balls { format!("all {}", w) } else { format!("{} {}", n, w) });
                }
            }
            if parts.is_empty() {
                continue;
            }
            let col = if v.hits * 2 >= v.balls {
                0x9af09a
            } else if v.hits > 0 {
                0xd8e8a0
            } else {
                0x9ac8e0
            };
            self.events.push(Event::FloatLater { pos: pos + v2(0.0, 0.0), text: parts.join(" · "), color: col, delay: v.last + 0.15 });
            if v.waterline {
                self.msg("Between wind and water! She's holed low.", MsgKind::Good);
            }
        }
    }
}

fn part_of(k: ImpactKind) -> HitPart {
    match k {
        ImpactKind::Hit(p) => p,
        _ => HitPart::Hull,
    }
}

/// Lay one gun: the velocity of each ball it throws (one, or a spread of grape).
fn lay_gun(rng: &mut Rng, muzzle: Vec3, aim: Option<(Vec2, Vec2, f32)>, ammo: Ammo, guns: u8, l: &Laying) -> Vec<Vec3> {
    let gun = &crate::upgrades::GUNS[(guns as usize).min(crate::upgrades::TIERS - 1)];
    let v0 = ammo.muzzle_speed() * gun.muzzle;
    let m2 = muzzle.xy();
    let (mut dir, elev) = match aim {
        Some((tc, tvel, tz)) => {
            let mut p = tc;
            let mut tf = tc.dist(m2) / v0;
            for _ in 0..3 {
                p = tc + tvel * (tf * l.lead);
                let d = p.dist(m2);
                let a = gunnery::solve_elevation(v0, d, tz - muzzle.z);
                tf = d / (v0 * a.cos()).max(0.1);
            }
            let p_aim = p - l.wind_acc * (0.5 * tf * tf * l.wind_comp);
            let d = p_aim.dist(m2) * (1.0 + l.range_err);
            ((p_aim - m2).norm(), gunnery::solve_elevation(v0, d, tz - muzzle.z))
        }
        None => {
            let sv = l.side_v.unwrap_or(v2(1.0, 0.0));
            (sv, gunnery::solve_elevation(v0, ammo.range() * gun.range * 0.85, -muzzle.z))
        }
    };
    // carriage guns only traverse so far off the beam
    if let Some(sv) = l.side_v {
        let lim = std::f32::consts::FRAC_PI_4;
        let ang = sv.cross(dir).atan2(sv.dot(dir));
        if ang.abs() > lim {
            dir = rotate(sv, lim * ang.signum());
        }
    }
    let n = ammo.pellets();
    let spread = if n > 1 { 2.5f32.to_radians() } else { 0.0 };
    let base_e = elev + l.lay + gauss(rng) * l.sigma;
    let base_a = l.yaw + gauss(rng) * l.sigma * 0.8;
    (0..n)
        .map(|_| {
            let e = (base_e + gauss(rng) * spread).clamp(-0.5, 0.9);
            let hd = rotate(dir, base_a + gauss(rng) * spread);
            v3(hd.x * v0 * e.cos(), hd.y * v0 * e.cos(), v0 * e.sin())
        })
        .collect()
}

/// Integrate every live ball through one tick. Pure with respect to the world except for the
/// balls themselves and the RNG; returns what they struck, in order.
fn fly(balls: &mut [Ball], ships: &[Ship], sea: &crate::sea::Sea, terrain: &crate::terrain::Terrain, rng: &mut Rng, tick: u64) -> Vec<Strike> {
    let dt = TICK_SECS / SUBSTEPS as f32;
    let frames: Vec<_> = (0..=SUBSTEPS).map(|k| sea.frame_at_tick(tick, k as f32 / SUBSTEPS as f32)).collect();
    let map = crate::terrain::MAP as f32;
    let mut out = Vec::new();
    for (bi, b) in balls.iter_mut().enumerate() {
        b.path.clear();
        b.path.push(b.pos);
        for k in 0..SUBSTEPS {
            let (f0, f1) = (k as f32 / SUBSTEPS as f32, (k + 1) as f32 / SUBSTEPS as f32);
            let force = sea.force_at(b.pos.xy());
            let wa = sea.wind.vec() * (force * b.ammo.windage());
            let acc = v3(wa.x, wa.y, -gunnery::GRAVITY);
            let p0 = b.pos;
            let p1 = p0 + b.vel * dt + acc * (0.5 * dt * dt);
            let v1 = b.vel + acc * dt;
            // what does this segment meet first?
            let mut best: Option<(f32, ImpactKind, Option<usize>)> = None;
            let consider = |t: f32, k: ImpactKind, s: Option<usize>, best: &mut Option<(f32, ImpactKind, Option<usize>)>| {
                if best.map(|b| t < b.0).unwrap_or(true) {
                    *best = Some((t, k, s));
                }
            };
            // the sea surface (moving with the waves)
            let g0 = p0.z - frames[k].height(p0.xy());
            let g1 = p1.z - frames[k + 1].height(p1.xy());
            if g0 <= 0.0 {
                consider(0.0, ImpactKind::Water, None, &mut best);
            } else if g1 <= 0.0 {
                consider(g0 / (g0 - g1), ImpactKind::Water, None, &mut best);
            }
            // land
            for s in 1..=3 {
                let t = s as f32 / 3.0;
                let q = p0.lerp(p1, t);
                let th = terrain.height_at(q.xy());
                if th > 0.0 && q.z <= th + 0.04 {
                    consider(t - 1.0 / 6.0, ImpactKind::Land, None, &mut best);
                    break;
                }
            }
            // ships, posed exactly as drawn this sub-step
            let mid = p0.lerp(p1, 0.5).xy();
            for (si, s) in ships.iter().enumerate() {
                if !s.alive || s.sinking.is_some() || s.id == b.shooter || b.through == Some(s.id) {
                    continue;
                }
                let sp = s.spec();
                if s.center().dist(mid) > sp.length * 0.6 + 2.0 {
                    continue;
                }
                let (ca, fa) = {
                    let (c, a) = s.pose(f0);
                    (c, angle_vec(a))
                };
                let (cb, fb) = {
                    let (c, a) = s.pose(f1);
                    (c, angle_vec(a))
                };
                let m = frames[k].motion(s.kind, ca.lerp(cb, 0.5), fa, s.sail);
                let la = to_local(p0, ca, fa, &m);
                let lb = to_local(p1, cb, fb, &m);
                let vol = gunnery::volumes(sp, s.sail);
                if let Some(t) = gunnery::seg_box(la, lb, vol.hull.0, vol.hull.1) {
                    let z = la.lerp(lb, t).z;
                    let part = if z < sp.freeboard * 0.3 { HitPart::Waterline } else { HitPart::Hull };
                    consider(t, ImpactKind::Hit(part), Some(si), &mut best);
                }
                if let Some(t) = gunnery::seg_box(la, lb, vol.deck.0, vol.deck.1) {
                    consider(t, ImpactKind::Hit(HitPart::Deck), Some(si), &mut best);
                }
                if let Some((lo, hi)) = vol.rig {
                    if let Some(t) = gunnery::seg_box(la, lb, lo, hi) {
                        if best.map(|x| t < x.0).unwrap_or(true) {
                            if rng.f32() < vol.rig_density {
                                consider(t, ImpactKind::Hit(HitPart::Rig), Some(si), &mut best);
                            } else {
                                b.through = Some(s.id);
                            }
                        }
                    }
                }
            }
            b.age += dt;
            match best {
                None => {
                    b.pos = p1;
                    b.vel = v1;
                    b.path.push(p1);
                }
                Some((t, kind, ship)) => {
                    let at = p0.lerp(p1, t);
                    let vt = b.vel.lerp(v1, t);
                    let speed = vt.len();
                    let f = f0 + (f1 - f0) * t;
                    match kind {
                        ImpactKind::Water => {
                            let vh = v2(vt.x, vt.y).len();
                            let descent = (-vt.z).atan2(vh);
                            if b.ammo == Ammo::Round && !b.ghost && b.bounces < 2 && descent < gunnery::SKIP_ANGLE && vh > 3.0 {
                                // ricochet: skips off the surface and flies on, slower
                                let jit = (rng.f32() - 0.5) * 0.2;
                                let h = rotate(v2(vt.x, vt.y), jit) * 0.62;
                                b.vel = v3(h.x, h.y, (-vt.z).abs() * 0.45 + 0.15);
                                b.pos = v3(at.x, at.y, at.z + 0.02);
                                b.bounces += 1;
                                b.path.push(b.pos);
                                out.push(Strike { ball: bi, ship: None, kind: ImpactKind::Skip, pos: at, f, speed });
                                continue;
                            }
                            b.dead = Some(f);
                        }
                        ImpactKind::Hit(part) if gunnery::passes_through(b.ammo, part) && !b.ghost => {
                            // round shot punches through canvas and rigging and carries on
                            b.through = ship.map(|si| ships[si].id);
                            b.pos = p1;
                            b.vel = v1 * 0.9;
                            b.path.push(p1);
                            out.push(Strike { ball: bi, ship, kind, pos: at, f, speed });
                            continue;
                        }
                        _ => b.dead = Some(f),
                    }
                    b.pos = at;
                    b.path.push(p1);
                    out.push(Strike { ball: bi, ship, kind, pos: at, f, speed });
                    break;
                }
            }
            if b.age > 5.0 || b.pos.x < -5.0 || b.pos.y < -5.0 || b.pos.x > map + 5.0 || b.pos.y > map + 5.0 || b.pos.z < -2.0 {
                b.dead = Some(f1);
                b.age = -1.0; // flag: ended without striking anything
                break;
            }
        }
    }
    out
}
