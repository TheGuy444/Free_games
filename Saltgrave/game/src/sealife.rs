//! Life in the sea round the player: pods of whales rolling and spouting in open deep water,
//! dolphins that come and ride your bow wave by day for a few minutes before they peel away,
//! and sharks: circling wherever a ship has gone down (they make diving a wreck a risk), and
//! cruising the deep water, where they come and circle a ship that lies still, worst of all
//! one at anchor over a shoal with fish coming up over the side. They live only near the player (spawned in,
//! and let go once they're well astern), and roll their own dice (`World::wild_rng`) so they
//! never shift the rest of the simulation. How they look is `render::models::sealife`.

use crate::world::{MsgKind, PlayerState, World};
use sg_engine::math::{angle_vec, lerp_angle, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Whale,
    Dolphin,
    Shark,
}

#[derive(Clone, Debug)]
pub struct Creature {
    pub kind: Kind,
    pub pos: Vec2,
    pub prev: Vec2,
    /// Which way it's swimming (radians, 0 = north), and last tick's.
    pub heading: f32,
    pub prev_heading: f32,
    /// Where it is in its cycle, 0..1: a whale's breath (up to blow, then a long dive), a
    /// dolphin's leap.
    pub phase: f32,
    pub seed: u32,
    /// What a shark is circling (a wreck), and how far out.
    pub around: Option<Vec2>,
    pub ring: f32,
    /// A dolphin riding the bow: which side and how far ahead.
    pub slot: (f32, f32),
    /// Ticks left on a dolphin's visit before the pod peels away (0: leaving); for a shark,
    /// ticks until it makes another pass at a swimmer.
    pub ttl: u32,
}

impl Creature {
    /// A whale up at the surface (its back and blow showing), 0..1.
    pub fn surfaced(&self) -> f32 {
        match self.kind {
            Kind::Whale => {
                let p = self.phase;
                if p < 0.25 {
                    (p / 0.05).min(1.0) * ((0.25 - p) / 0.05).min(1.0)
                } else {
                    0.0
                }
            }
            _ => 1.0,
        }
    }
    /// A whale's spout, 0..1 (just as it comes up).
    pub fn blow(&self) -> f32 {
        if self.kind == Kind::Whale && self.phase < 0.08 {
            1.0 - self.phase / 0.08
        } else {
            0.0
        }
    }
}

/// Sea life is only kept this close to the player.
const KEEP_R: f32 = 60.0;
/// Most of each at once.
const MAX_WHALES: usize = 3;
const MAX_DOLPHINS: usize = 6;
/// Sharks circle wrecks this close to the player.
const SHARK_R: f32 = 40.0;
/// Most sharks cruising the open water at once (not counting those round wrecks).
pub const MAX_CRUISING_SHARKS: usize = 3;
/// A cruising shark comes to circle a ship lying still this close by.
const SHARK_NOSE: f32 = 12.0;
/// A ship going slower than this is lying still, as far as a shark's concerned.
const STILL_SPEED: f32 = 0.03;
/// How long a pod of dolphins rides the bow (ticks, 0.6 s each): one and a half to three minutes.
pub const DOLPHIN_VISIT: (i32, i32) = (150, 300);
/// After a pod leaves, the quiet before another comes (ticks): fifteen to thirty minutes.
pub const DOLPHIN_LULL: (i32, i32) = (1500, 3000);
/// Leaving dolphins are let go this far out.
const DOLPHIN_GONE_R: f32 = 25.0;
/// A shark scents a swimmer off your ship this close, and comes for them.
pub const SHARK_SCENT: f32 = 4.0;
/// How much further off a shark smells a swimmer who's bleeding.
pub const BLEEDING_SCENT: f32 = 6.0;
/// Most sharks cruising the open water at once with blood in it (a frenzy).
pub const MAX_FRENZY_SHARKS: usize = 6;
/// How far a shark rushes in a tick when it makes a pass at a swimmer.
const SHARK_RUSH: f32 = 0.15;
/// Close enough to strike a swimmer.
const SHARK_STRIKE_R: f32 = 0.3;
/// Breath a shark's strike knocks out of a swimmer.
pub const SHARK_STRIKE: u32 = 24;
/// Ticks a shark sheers off after a pass before it comes round again (~30 s).
pub const SHARK_PASS_CD: u32 = 50;

impl World {
    /// Where the sea life gathers: the player's ship, while sailing.
    fn life_focus(&self) -> Option<Vec2> {
        if self.pstate != PlayerState::Sailing {
            return None;
        }
        self.player_ship().map(|s| s.center())
    }

    /// Sharks circling near here.
    pub fn sharks_near(&self, p: Vec2, r: f32) -> usize {
        self.sealife.iter().filter(|c| c.kind == Kind::Shark && c.around.map(|a| a.dist(p) < r).unwrap_or(false)).count()
    }

    /// Sharks in the water this close to a point, wherever they're swimming (wrecks, open sea,
    /// circling a ship). For anything that puts a person in the water out at sea.
    pub fn sharks_about(&self, p: Vec2, r: f32) -> usize {
        self.sealife.iter().filter(|c| c.kind == Kind::Shark && c.pos.dist(p) < r).count()
    }

    /// Sharks cruising the open water (not tied to a wreck).
    fn cruising_sharks(&self) -> usize {
        self.sealife.iter().filter(|c| c.kind == Kind::Shark && c.around.is_none()).count()
    }

    fn deep_enough(&self, p: Vec2) -> bool {
        self.terrain.height_at(p) < -0.3
    }

    pub(crate) fn sealife_tick(&mut self) {
        let focus = self.life_focus();
        let night = self.night_k();
        // let go of what's far astern, and sharks round wrecks that are gone
        let wrecks: Vec<Vec2> = self.wrecks.iter().map(|w| w.pos).collect();
        self.sealife.retain(|c| {
            let near = focus.map(|f| f.dist(c.pos) < KEEP_R).unwrap_or(false);
            let has_wreck = c.around.map(|a| wrecks.iter().any(|w| w.dist(a) < 0.5)).unwrap_or(true);
            let gone = c.kind == Kind::Dolphin && c.ttl == 0 && focus.map(|f| f.dist(c.pos) > DOLPHIN_GONE_R).unwrap_or(true);
            near && has_wreck && !gone && !(c.kind == Kind::Dolphin && night > 0.6)
        });
        self.dolphin_lull = self.dolphin_lull.saturating_sub(1);
        let Some(f) = focus else { return };
        if self.tick % 20 == 0 {
            self.sealife_spawn(f, night);
        }
        self.sealife_move(f);
    }

    fn sealife_spawn(&mut self, f: Vec2, night: f32) {
        let count = |w: &World, k: Kind| w.sealife.iter().filter(|c| c.kind == k).count();
        // whales: a pod rolling past, out in open deep water
        if count(self, Kind::Whale) == 0 && self.wild_rng.chance(0.2) {
            let a = self.wild_rng.range_f(0.0, std::f32::consts::TAU);
            let p = f + angle_vec(a) * self.wild_rng.range_f(18.0, 30.0);
            if self.open_deep(p) && self.sea.force_at(p) < 8.0 {
                let heading = self.wild_rng.range_f(0.0, std::f32::consts::TAU);
                let n = self.wild_rng.range_i(1, MAX_WHALES as i32);
                for k in 0..n {
                    let off = angle_vec(heading + std::f32::consts::FRAC_PI_2) * (k as f32 * 2.2 - 1.0) + angle_vec(heading) * (-(k as f32) * 1.5);
                    self.add_life(Kind::Whale, p + off, heading, k as f32 * 0.11);
                }
            }
        }
        // dolphins: by day, in a working breeze, they come and play at your bow
        let force = self.sea.force_at(f);
        if night < 0.4
            && (1.0..=6.0).contains(&force)
            && count(self, Kind::Dolphin) == 0
            && self.dolphin_lull == 0
            && self.deep_enough(f)
            && self.wild_rng.chance(0.08)
        {
            let a = self.wild_rng.range_f(0.0, std::f32::consts::TAU);
            let p = f + angle_vec(a) * 16.0;
            if self.deep_enough(p) {
                let n = self.wild_rng.range_i(3, MAX_DOLPHINS as i32);
                let to = f - p;
                let heading = to.x.atan2(-to.y);
                let visit = self.wild_rng.range_i(DOLPHIN_VISIT.0, DOLPHIN_VISIT.1) as u32;
                for k in 0..n {
                    let jitter = angle_vec(self.wild_rng.range_f(0.0, std::f32::consts::TAU)) * self.wild_rng.range_f(0.3, 1.5);
                    let ph = self.wild_rng.f32();
                    self.add_life(Kind::Dolphin, p + jitter, heading, ph);
                    let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                    let ahead = 0.2 + (k / 2) as f32 * 0.45;
                    let last = self.sealife.last_mut().unwrap();
                    last.slot = (side * (0.3 + 0.15 * (k / 2) as f32), ahead * 0.5);
                    last.ttl = visit;
                }
            }
        }
        // sharks: two or three round every wreck nearby
        let wrecks: Vec<Vec2> = self.wrecks.iter().map(|w| w.pos).filter(|w| w.dist(f) < SHARK_R).collect();
        for w in wrecks {
            if self.sharks_near(w, 0.5) > 0 {
                continue;
            }
            let n = self.wild_rng.range_i(2, 3);
            for _ in 0..n {
                let a = self.wild_rng.range_f(0.0, std::f32::consts::TAU);
                let ring = self.wild_rng.range_f(0.9, 2.0);
                self.add_life(Kind::Shark, w + angle_vec(a) * ring, a + std::f32::consts::FRAC_PI_2, 0.0);
                let last = self.sealife.last_mut().unwrap();
                last.around = Some(w);
                last.ring = ring;
                last.phase = a;
            }
        }
        // sharks out in the deep water: one now and then, cruising; more often round a ship
        // lying still, and most of all one at anchor over a shoal (fish and blood in the water)
        let blood = self.blood_near(f, 25.0);
        let most = if blood > 2.0 { MAX_FRENZY_SHARKS } else { MAX_CRUISING_SHARKS };
        if self.cruising_sharks() < most && self.deep_enough(f) {
            let still = self.player_ship().map(|s| s.speed_now < STILL_SPEED).unwrap_or(false);
            let fishing = self.player_ship().map(|s| self.fishery.anchored(s.id).is_some()).unwrap_or(false);
            let base = if fishing {
                0.12
            } else if still {
                0.04
            } else {
                0.015
            };
            // blood in the water brings them up from all round
            let chance = (base + (blood / 10.0).min(1.0) * 0.2) * (1.0 - night * 0.3);
            if self.wild_rng.chance(chance) {
                let a = self.wild_rng.range_f(0.0, std::f32::consts::TAU);
                let p = f + angle_vec(a) * self.wild_rng.range_f(9.0, 14.0);
                if self.deep_enough(p) {
                    let heading = self.wild_rng.range_f(0.0, std::f32::consts::TAU);
                    self.add_life(Kind::Shark, p, heading, 0.0);
                    let last = self.sealife.last_mut().unwrap();
                    last.ring = 0.0;
                }
            }
        }
    }

    /// Put a creature in the sea (debug and tests; normally they come on their own).
    pub fn add_life(&mut self, kind: Kind, pos: Vec2, heading: f32, phase: f32) {
        let seed = self.wild_rng.next_u32();
        self.sealife.push(Creature { kind, pos, prev: pos, heading, prev_heading: heading, phase, seed, around: None, ring: 0.0, slot: (0.0, 0.0), ttl: 0 });
    }

    /// Where you're swimming off your own ship, if you are (the sharks' prey).
    fn swimmer_off_ship(&self) -> Option<Vec2> {
        let off = self.pstate == PlayerState::Sailing && self.voyage.station == crate::voyage::Station::Overboard;
        (off && self.diver.swimming).then_some(self.diver.pos)
    }

    /// Whether sharks are close round you while you swim off your ship: you can't catch your
    /// breath with them about.
    pub fn sharks_at_you(&self) -> bool {
        self.swimmer_off_ship().is_some_and(|p| self.sharks_about(p, SHARK_SCENT) > 0)
    }

    fn sealife_move(&mut self, f: Vec2) {
        let ship = self.player_ship().map(|s| (s.center(), s.facing.vec(), s.speed_now, s.spec().length * 0.5, s.kind));
        let swimmer = self.swimmer_off_ship();
        // a bleeding swimmer is smelled from much further off
        let scent_r = if self.blood.swimmer_bleed > 0 { SHARK_SCENT + BLEEDING_SCENT } else { SHARK_SCENT };
        let mut struck = false;
        let mut greeted = false;
        let mut left = false;
        let n = self.sealife.len();
        for i in 0..n {
            let mut c = self.sealife[i].clone();
            c.prev = c.pos;
            c.prev_heading = c.heading;
            match c.kind {
                Kind::Whale => {
                    c.phase = (c.phase + 1.0 / 70.0).fract();
                    // a slow drift of heading, and away from shoal water
                    let wob = ((self.tick as f32 * 0.01) + (c.seed % 97) as f32).sin() * 0.004;
                    c.heading += wob;
                    let next = c.pos + angle_vec(c.heading) * 0.05;
                    if self.open_deep(next) || self.terrain.height_at(next) < -0.6 {
                        c.pos = next;
                    } else {
                        c.heading += 0.25;
                    }
                }
                Kind::Dolphin if c.ttl == 0 => {
                    // the visit's over: the pod peels off and runs out ahead, away from her
                    c.phase = (c.phase + 1.0 / 11.0).fract();
                    let away = c.pos - f;
                    let out = if away.len() > 1e-3 { away * (1.0 / away.len()) } else { angle_vec(c.heading) };
                    let want = out.x.atan2(-out.y);
                    c.heading = lerp_angle(c.heading, want, 0.15);
                    c.pos += angle_vec(c.heading) * 0.5;
                }
                Kind::Dolphin => {
                    c.phase = (c.phase + 1.0 / 11.0).fract();
                    c.ttl -= 1;
                    if c.ttl == 0 {
                        left = true;
                    }
                    let goal = match ship {
                        // off her bow, either side, riding the pressure wave
                        Some((sc, fwd, speed, half, kind)) if speed > 0.02 && !kind.spec().rowed => sc + fwd * (half + 0.25 + c.slot.1) + fwd.perp() * c.slot.0,
                        // she's hove to: they mill round her
                        _ => {
                            let a = self.tick as f32 * 0.05 + (c.seed % 628) as f32 * 0.01;
                            f + angle_vec(a) * 2.5
                        }
                    };
                    let to = goal - c.pos;
                    let d = to.len();
                    let speed = ship.map(|s| s.2).unwrap_or(0.0);
                    let step = if d > 6.0 { 0.6 } else { speed + d * 0.5 };
                    if d > 1e-3 {
                        // match her heading once alongside, so they swim with her
                        let want = match ship {
                            Some((_, fwd, speed, _, _)) if d < 1.0 && speed > 0.02 => fwd.x.atan2(-fwd.y),
                            _ => to.x.atan2(-to.y),
                        };
                        c.heading = lerp_angle(c.heading, want, 0.35);
                        c.pos += to * (step.min(d) / d);
                    }
                    // the first time the pod reaches her, the lookout sings out
                    if d < 1.2 && c.ring == 0.0 {
                        greeted = true;
                    }
                }
                Kind::Shark => {
                    c.ttl = c.ttl.saturating_sub(1);
                    if let Some(w) = c.around {
                        c.phase += 0.06 * (1.0 + (c.seed % 3) as f32 * 0.15);
                        c.pos = w + angle_vec(c.phase) * c.ring;
                        c.heading = c.phase + std::f32::consts::FRAC_PI_2;
                    } else if let Some(you) = swimmer.filter(|&p| c.ttl == 0 && c.pos.dist(p) < scent_r) {
                        // you're in the water: it leaves off circling and makes a pass at you
                        let to = you - c.pos;
                        c.heading = lerp_angle(c.heading, to.x.atan2(-to.y), 0.35);
                        c.pos += angle_vec(c.heading) * SHARK_RUSH.min(to.len());
                        if c.pos.dist(you) < SHARK_STRIKE_R {
                            struck = true;
                            c.ttl = SHARK_PASS_CD;
                            // it sheers off and comes back round to the ring
                            c.heading += std::f32::consts::PI * 0.7;
                        }
                    } else {
                        self.shark_cruise(&mut c, ship.map(|s| (s.0, s.2, s.3)));
                    }
                }
            }
            self.sealife[i] = c;
        }
        if struck && self.diver.hurt == 0 {
            self.lose_breath(SHARK_STRIKE, "A shark comes up out of the deep and bites into you! You're bleeding: get back aboard [E]");
            let at = self.diver.pos;
            self.swimmer_bitten(at);
            if self.diver.breath == 0 {
                self.black_out();
            }
        }
        if greeted {
            for c in self.sealife.iter_mut().filter(|c| c.kind == Kind::Dolphin) {
                c.ring = 1.0;
            }
            self.msg("Dolphins! A pod has come to ride the bow wave.", MsgKind::Good);
        }
        if left {
            for c in self.sealife.iter_mut().filter(|c| c.kind == Kind::Dolphin) {
                c.ttl = 0;
            }
            self.dolphin_lull = self.wild_rng.range_i(DOLPHIN_LULL.0, DOLPHIN_LULL.1) as u32;
            self.msg("The dolphins peel away from the bow and are gone.", MsgKind::Info);
        }
        self.shark_takes_a_fish();
    }

    /// A shark out in the open water. It cruises, wandering, until it finds a ship lying still
    /// nearby; then it circles her, a little way off the hull, round and round. A ship under
    /// way it doesn't chase: she leaves it astern. (`ring` is how far out it circles once it
    /// has found her; 0 while cruising.)
    fn shark_cruise(&self, c: &mut Creature, ship: Option<(Vec2, f32, f32)>) {
        let jitter = (c.seed % 3) as f32 * 0.15;
        // blood in the water: it goes to the strongest it smells and circles there, unless
        // that's at the ship lying still (then it circles her, as below)
        let slick = self.strongest_blood(c.pos, crate::blood::shark_reach).map(|s| s.pos);
        let at_ship = |p: Vec2| ship.is_some_and(|(sc, speed, half)| speed < STILL_SPEED && sc.dist(p) < half + 1.5);
        if let Some(b) = slick.filter(|&b| !at_ship(b)) {
            let ring = 0.7 + (c.seed % 5) as f32 * 0.15;
            let d = c.pos.dist(b);
            if d > ring + 0.4 {
                let to = b - c.pos;
                c.heading = lerp_angle(c.heading, to.x.atan2(-to.y), 0.25);
                // it comes fast to blood
                let next = c.pos + angle_vec(c.heading) * 0.25f32.min(d);
                if self.deep_enough(next) {
                    c.pos = next;
                } else {
                    c.heading += 0.4;
                }
                c.ring = 0.0;
            } else {
                // round and round the slick, quick and tight: a frenzy
                let n = c.pos - b;
                let mut ph = n.x.atan2(-n.y);
                ph += 0.18 * (1.0 + jitter) / ring;
                c.pos = b + angle_vec(ph) * ring;
                c.heading = ph + std::f32::consts::FRAC_PI_2;
                c.ring = 0.0;
            }
            return;
        }
        match ship {
            Some((sc, speed, half)) if speed < STILL_SPEED && sc.dist(c.pos) < SHARK_NOSE => {
                if c.ring == 0.0 {
                    c.ring = half + 0.8 + (c.seed % 7) as f32 * 0.15;
                    let d = c.pos - sc;
                    c.phase = d.x.atan2(-d.y);
                }
                // close in on the ring, then go round it
                let d = c.pos.dist(sc);
                if (d - c.ring).abs() > 0.3 {
                    let to = (sc + angle_vec(c.phase) * c.ring) - c.pos;
                    let want = to.x.atan2(-to.y);
                    c.heading = lerp_angle(c.heading, want, 0.2);
                    c.pos += angle_vec(c.heading) * 0.12f32.min(to.len());
                    let n = c.pos - sc;
                    c.phase = n.x.atan2(-n.y);
                } else {
                    c.phase += 0.08 * (1.0 + jitter) / c.ring.max(1.0);
                    c.pos = sc + angle_vec(c.phase) * c.ring;
                    c.heading = c.phase + std::f32::consts::FRAC_PI_2;
                }
            }
            _ => {
                c.ring = 0.0;
                let wob = ((self.tick as f32 * 0.03) + (c.seed % 89) as f32).sin() * 0.03;
                c.heading += wob;
                let next = c.pos + angle_vec(c.heading) * (0.08 + jitter * 0.1);
                if self.deep_enough(next) {
                    c.pos = next;
                } else {
                    c.heading += 0.4;
                }
            }
        }
    }

    /// At anchor over a shoal with sharks circling: now and then one takes a fish off a line
    /// before the crew can get it aboard (it comes out of the shoal, not out of your hold).
    fn shark_takes_a_fish(&mut self) {
        let Some(a) = self.fishery.anchor else { return };
        let Some(s) = self.ship(a.ship) else { return };
        let c = s.center();
        let circling = self.sealife.iter().filter(|x| x.kind == Kind::Shark && x.around.is_none() && x.ring > 0.0 && x.pos.dist(c) < x.ring + 0.5).count();
        if circling == 0 || !self.wild_rng.chance(0.004 * circling as f32) {
            return;
        }
        let Some(spot) = self.fishery.spots.iter_mut().find(|sp| sp.id == a.spot && sp.live()) else { return };
        spot.stock -= 1;
        let name = spot.kind.name();
        self.msg(format!("A shark tears a {name} off the line! Fins all round the hull."), MsgKind::Warn);
    }
}
