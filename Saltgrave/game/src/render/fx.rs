//! Visual-only effects: cannonballs in flight, smoke, splashes, wakes, floating text.
//! None of this feeds back into the simulation.

use super::ShipPose;
use crate::events::Missile;
use crate::gunnery::{HitPart, ImpactKind};
use crate::ship::{Ammo, Ship};
use crate::terrain::Terrain;
use crate::world::{Event, World};
use sg_engine::gfx::Color;
use sg_engine::math::{angle_vec, v2, Camera, Vec2, Vec3};
use sg_engine::Canvas;

#[derive(Clone, Copy, PartialEq)]
enum PKind {
    Dot,
    Smoke,
    Foam,
    Ring,
    Flare,
}

#[derive(Clone)]
struct Particle {
    pos: Vec2,
    z: f32,
    vel: Vec2,
    vz: f32,
    life: f32,
    max: f32,
    color: Color,
    size: f32,
    kind: PKind,
}

/// An impact waiting for the moment (within the tick) its ball actually arrives.
struct Pending {
    wait: f32,
    pos: Vec3,
    ammo: Ammo,
    kind: ImpactKind,
}

struct PendingText {
    wait: f32,
    pos: Vec2,
    text: String,
    color: Color,
}

struct FloatText {
    pos: Vec2,
    z: f32,
    text: String,
    color: Color,
    life: f32,
}

/// An arrow, spear or bolas in the air (or an arrow stuck in the ground where it fell).
struct Flight {
    from: Vec3,
    to: Vec3,
    kind: Missile,
    hit: bool,
    /// Seconds flown, and the whole flight.
    t: f32,
    dur: f32,
    /// How high it arcs over the line between.
    arc: f32,
}

impl Flight {
    fn at(&self, k: f32) -> Vec3 {
        let k = k.clamp(0.0, 1.0);
        let p = self.from + (self.to - self.from) * k;
        Vec3::from2(p.xy(), p.z + 4.0 * self.arc * k * (1.0 - k))
    }
}

/// How long a spent arrow stays stuck in the ground (seconds).
const STUCK_FOR: f32 = 6.0;

#[derive(Default)]
pub struct Fx {
    parts: Vec<Particle>,
    flights: Vec<Flight>,
    pending: Vec<Pending>,
    pending_text: Vec<PendingText>,
    texts: Vec<FloatText>,
    seed: u32,
    /// The last frame's length (seconds), for emitters that run at a rate.
    dt: f32,
}

impl Fx {
    fn rnd(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }
    fn rs(&mut self, a: f32) -> f32 {
        (self.rnd() - 0.5) * 2.0 * a
    }

    fn push(&mut self, pos: Vec2, z: f32, vel: Vec2, vz: f32, life: f32, color: Color, size: f32, kind: PKind) {
        if self.parts.len() > 3000 {
            return;
        }
        self.parts.push(Particle { pos, z, vel, vz, life, max: life, color, size, kind });
    }

    pub fn event(&mut self, e: &Event, _time: f32) {
        match e {
            Event::Impact { pos, ammo, kind, delay } => {
                self.pending.push(Pending { wait: *delay, pos: *pos, ammo: *ammo, kind: *kind });
            }
            Event::Muzzle { pos, dir } => {
                for _ in 0..7 {
                    let v = *dir * (0.6 + self.rnd() * 0.8) + v2(self.rs(0.25), self.rs(0.25));
                    let c = if self.rnd() < 0.5 { 0xd8d4cc } else { 0xb8b4ac };
                    let l = 1.4 + self.rnd() * 1.2;
                    let z = 0.35 + self.rnd() * 0.1;
                    let vz = 0.2 + self.rnd() * 0.2;
                    self.push(*pos, z, v, vz, l, c, 2.0, PKind::Smoke);
                }
                for _ in 0..3 {
                    let v = *dir * 2.0 + v2(self.rs(0.3), self.rs(0.3));
                    self.push(*pos, 0.4, v, 0.0, 0.12, 0xffd060, 2.0, PKind::Dot);
                }
            }
            Event::Missile { from, to, kind, hit } => {
                let d = from.xy().dist(to.xy());
                // an arrow flies flat and fast; a spear lobs; a bolas whirls
                let (speed, arc) = match kind {
                    Missile::Arrow => (6.0, 0.05 + d * 0.06),
                    Missile::Spear => (3.2, 0.04 + d * 0.12),
                    Missile::Bolas => (2.6, 0.05 + d * 0.15),
                };
                let dur = (d / speed).max(0.08);
                self.flights.push(Flight { from: *from, to: *to, kind: *kind, hit: *hit, t: 0.0, dur, arc });
            }
            Event::Splash { pos } => self.splash(*pos, 0.0, 1.0),
            Event::Sunk { pos } => {
                self.splash(*pos, 0.0, 2.6);
                for _ in 0..24 {
                    let v = v2(self.rs(1.0), self.rs(1.0));
                    let l = 1.5 + self.rnd() * 2.0;
                    let o = v2(self.rs(0.8), self.rs(0.8));
                    let vz = 0.3 + self.rnd() * 0.3;
                    self.push(*pos + o, 0.0, v * 0.2, vz, l, 0xdff4ff, 1.2, PKind::Dot);
                }
            }
            Event::Float { pos, text, color } => self.float_text(*pos, text.clone(), *color),
            Event::FloatLater { pos, text, color, delay } => {
                self.pending_text.push(PendingText { wait: *delay, pos: *pos, text: text.clone(), color: *color });
            }
            Event::Flare { pos } => {
                self.push(*pos, 0.6, v2(0.0, 0.0), 5.5, 2.2, 0xff4030, 3.0, PKind::Flare);
            }
            Event::Clash { pos } => {
                for _ in 0..4 {
                    let v = v2(self.rs(1.2), self.rs(1.2));
                    let c = if self.rnd() < 0.5 { 0xfff2b0 } else { 0xffffff };
                    let vz = 1.0 + self.rnd();
                    self.push(*pos, 0.45, v, vz, 0.3, c, 1.0, PKind::Dot);
                }
            }
            Event::Smash { pos, size, wood } => {
                // gravel or splinters and clods flying, and a cloud of dust
                let n = (8.0 * size) as usize + 4;
                for _ in 0..n {
                    let v = v2(self.rs(1.2), self.rs(1.2)) * size.max(0.4);
                    let c = match (wood, self.rnd() < 0.5) {
                        (true, true) => 0x6a4a2c,
                        (true, false) => 0x4a3a28,
                        (false, true) => 0x8a8478,
                        (false, false) => 0x6e6a62,
                    };
                    let vz = 1.0 + self.rnd() * 1.6 * size.max(0.5);
                    let sz = 1.2 + self.rnd() * 1.2;
                    self.push(pos.xy(), pos.z + 0.05, v, vz, 0.9, c, sz, PKind::Dot);
                }
                for _ in 0..(3.0 + 3.0 * size) as usize {
                    let v = v2(self.rs(0.4), self.rs(0.4)) * size.max(0.5);
                    self.push(pos.xy(), pos.z + 0.05, v, 0.2, 1.8, 0xa89a84, 3.0 * size.max(0.5), PKind::Smoke);
                }
            }
            Event::Wreckage { pos, size } => {
                // planks and splinters thrown off a stove-in hull, and a puff of dust
                let n = (5.0 * size) as usize + 3;
                for _ in 0..n {
                    let v = v2(self.rs(1.4), self.rs(1.4));
                    let c = if self.rnd() < 0.6 { 0x7a5232 } else { 0xcfa66c };
                    let vz = 1.2 + self.rnd() * 1.8;
                    let sz = 1.0 + self.rnd() * 0.8;
                    self.push(pos.xy(), pos.z, v, vz, 1.0, c, sz, PKind::Dot);
                }
                for _ in 0..3 {
                    let v = v2(self.rs(0.3), self.rs(0.3));
                    self.push(pos.xy(), pos.z, v, 0.25, 1.4, 0x9a9088, 2.5, PKind::Smoke);
                }
                self.splash(pos.xy(), 0.0, 0.5 * size.min(2.0));
            }
            _ => {}
        }
    }

    /// Smoke from below decks and flames on a badly hurt or burning ship.
    pub fn emit_damage(&mut self, s: &Ship, pose: ShipPose) {
        let dt = self.dt;
        let w = s.wounds();
        if w.smoke <= 0.0 && w.fire <= 0.0 {
            return;
        }
        let fwd = angle_vec(pose.angle);
        let side = fwd.perp();
        let sp = s.spec();
        let deck = sp.freeboard + 0.05;
        // drifts downwind with the ship's own way behind it
        let drift = -fwd * (s.speed_now * 0.4);
        // ~ 4 puffs a second at the worst
        if self.rnd() < w.smoke * 4.0 * dt {
            let o = fwd * self.rs(sp.length * 0.3) + side * self.rs(sp.beam * 0.25);
            let c = if w.fire > 0.3 { 0x2e2a28 } else { 0x5a5650 };
            let vz = 0.35 + self.rnd() * 0.25;
            let v = drift + v2(self.rs(0.1), self.rs(0.1));
            let life = 3.0 + self.rnd() * 1.5;
            self.push(pose.pos + o, deck, v, vz, life, c, 1.6, PKind::Smoke);
        }
        // embers
        if self.rnd() < w.fire * 10.0 * dt {
            let o = fwd * self.rs(sp.length * 0.25) + side * self.rs(sp.beam * 0.2);
            let c = if self.rnd() < 0.5 { 0xffb040 } else { 0xff6a20 };
            let v = v2(self.rs(0.3), self.rs(0.3));
            let vz = 2.0 + self.rnd() * 1.5;
            self.push(pose.pos + o, deck + 0.05, v, vz, 0.7, c, 1.0, PKind::Dot);
        }
    }

    fn float_text(&mut self, pos: Vec2, text: String, color: Color) {
        let z = 1.6 + self.texts.iter().filter(|t| t.pos.dist(pos) < 1.5 && t.life > 1.0).count() as f32 * 0.5;
        self.texts.push(FloatText { pos, z, text, color, life: 1.6 });
    }

    fn splash(&mut self, pos: Vec2, z: f32, scale: f32) {
        self.push(pos, z, Vec2::ZERO, 0.0, 0.9 * scale, 0xe8f6f8, 1.0 * scale, PKind::Ring);
        let n = (10.0 * scale) as i32;
        for _ in 0..n {
            let v = v2(self.rs(0.4), self.rs(0.4)) * scale;
            let vz = (1.5 + self.rnd() * 1.5) * scale.sqrt();
            self.push(pos, z, v, vz, 0.8, 0xf2fbff, 1.4, PKind::Dot);
        }
    }

    /// A ball plunging in: a tall white column, spray and a ring. Round shot throws the
    /// biggest; a grape pellet just spits.
    fn water_column(&mut self, pos: Vec3, ammo: Ammo) {
        let s = match ammo {
            Ammo::Round => 1.0,
            Ammo::Chain => 0.8,
            Ammo::Grape => 0.35,
        };
        self.push(pos.xy(), pos.z, Vec2::ZERO, 0.0, 1.0 * s + 0.2, 0xe8f6f8, 0.9 * s + 0.2, PKind::Ring);
        let n = (16.0 * s) as i32 + 2;
        for _ in 0..n {
            let v = v2(self.rs(0.18), self.rs(0.18)) * s;
            let vz = (2.6 + self.rnd() * 2.2) * s.sqrt();
            let c = if self.rnd() < 0.3 { 0xc8e4ec } else { 0xf6fcff };
            let life = 0.9 + self.rnd() * 0.3;
            self.push(pos.xy(), pos.z, v, vz, life, c, 1.6 * s + 0.6, PKind::Dot);
        }
        for _ in 0..(6.0 * s) as i32 {
            let v = v2(self.rs(0.7), self.rs(0.7)) * s;
            let vz = 0.6 + self.rnd();
            self.push(pos.xy(), pos.z + 0.05, v, vz, 0.9, 0xeaf6fa, 2.0 * s, PKind::Smoke);
        }
    }

    fn impact(&mut self, p: &Pending) {
        let pos = p.pos;
        match p.kind {
            ImpactKind::Water => self.water_column(pos, p.ammo),
            ImpactKind::Skip => {
                self.push(pos.xy(), pos.z, Vec2::ZERO, 0.0, 0.6, 0xe8f6f8, 0.5, PKind::Ring);
                for _ in 0..6 {
                    let v = v2(self.rs(0.5), self.rs(0.5));
                    let vz = 1.2 + self.rnd();
                    self.push(pos.xy(), pos.z, v, vz, 0.5, 0xf6fcff, 1.0, PKind::Dot);
                }
            }
            ImpactKind::Land => {
                for _ in 0..9 {
                    let v = v2(self.rs(1.0), self.rs(1.0));
                    let c = if self.rnd() < 0.5 { 0x8a6a42 } else { 0xb89a6a };
                    let vz = 1.0 + self.rnd() * 1.4;
                    self.push(pos.xy(), pos.z, v, vz, 0.7, c, 1.4, PKind::Dot);
                }
                for _ in 0..3 {
                    let v = v2(self.rs(0.3), self.rs(0.3));
                    self.push(pos.xy(), pos.z, v, 0.3, 1.3, 0xb8a888, 2.5, PKind::Smoke);
                }
            }
            ImpactKind::Ghost => {
                // a ghost round: a burst of cold green mist, and nothing else
                for _ in 0..5 {
                    let v = v2(self.rs(0.6), self.rs(0.6));
                    let c = if self.rnd() < 0.5 { 0x9af0c8 } else { 0xd8fff0 };
                    let vz = 0.4 + self.rnd() * 0.4;
                    self.push(pos.xy(), pos.z.max(0.05), v, vz, 1.4, c, 2.6, PKind::Smoke);
                }
                for _ in 0..6 {
                    let v = v2(self.rs(1.0), self.rs(1.0));
                    let vz = 0.6 + self.rnd();
                    self.push(pos.xy(), pos.z.max(0.05), v, vz, 0.7, 0xb8ffe0, 1.2, PKind::Dot);
                }
            }
            ImpactKind::Glance => {
                for _ in 0..4 {
                    let v = v2(self.rs(0.8), self.rs(0.8));
                    let vz = 0.8 + self.rnd();
                    self.push(pos.xy(), pos.z, v, vz, 0.4, 0xd8c8a0, 1.0, PKind::Dot);
                }
            }
            ImpactKind::Hit(part) => {
                let (col, n, smoke) = match (part, p.ammo) {
                    (HitPart::Rig, _) => (0xeee6cf, 8, false),
                    (_, Ammo::Grape) => (0xd04040, 4, false),
                    (_, Ammo::Chain) => (0x9a7a52, 6, true),
                    _ => (0x7a5232, 11, true),
                };
                for _ in 0..n {
                    let v = v2(self.rs(1.6), self.rs(1.6));
                    let vz = 1.0 + self.rnd() * 1.6;
                    self.push(pos.xy(), pos.z, v, vz, 0.9, col, 1.5, PKind::Dot);
                }
                if smoke {
                    for _ in 0..3 {
                        let v = v2(self.rs(0.3), self.rs(0.3));
                        self.push(pos.xy(), pos.z, v, 0.3, 1.2, 0x8a8680, 2.5, PKind::Smoke);
                    }
                }
                if part == HitPart::Waterline {
                    self.splash(pos.xy(), pos.z.min(0.05), 0.7);
                }
            }
        }
    }

    pub fn emit_wake(&mut self, s: &Ship, pose: ShipPose, _w: &World, _time: f32) {
        let sp = s.speed_now;
        if sp < 0.15 {
            return;
        }
        if self.rnd() > (sp * 0.9).min(0.95) {
            return;
        }
        let fwd = angle_vec(pose.angle);
        let len = s.spec().length * 0.45;
        let stern = pose.pos - fwd * len;
        let side = fwd.perp();
        let off = self.rs(0.25);
        self.push(stern + side * off, 0.0, -fwd * 0.15 + side * (off * 0.4), 0.0, 2.2, 0xeaf6f6, 1.0, PKind::Foam);
        if self.rnd() < 0.5 {
            // bow spray along the sides
            let bow = pose.pos + fwd * (len * 0.7);
            let sgn = if self.rnd() < 0.5 { -1.0 } else { 1.0 };
            self.push(bow + side * (0.3 * sgn), 0.0, side * (0.35 * sgn) - fwd * 0.2, 0.0, 1.4, 0xeaf6f6, 0.8, PKind::Foam);
        }
    }

    /// Her bow driving down into a sea (`slam`: how fast it's falling, world units a second)
    /// throws sheets of spray out to either side and a mist that blows away down the wind.
    pub fn emit_slam(&mut self, s: &Ship, pose: ShipPose, slam: f32, bow_z: f32, wind: Vec2) {
        let k = ((slam - 0.12) * 3.0).min(2.0);
        if k <= 0.0 || self.rnd() > (k * self.dt * 30.0).min(1.0) {
            return;
        }
        let fwd = angle_vec(pose.angle);
        let side = fwd.perp();
        let len = s.spec().length * 0.45;
        let bow = pose.pos + fwd * (len * 0.8);
        let n = 2 + (k * 5.0) as i32;
        for _ in 0..n {
            let sgn = if self.rnd() < 0.5 { -1.0 } else { 1.0 };
            let out = 0.5 + self.rnd() * 0.9;
            let v = side * (sgn * out) + fwd * (0.2 + self.rs(0.3)) + wind * 0.15;
            let vz = 1.4 + self.rnd() * 1.6 * k.sqrt();
            let c = if self.rnd() < 0.3 { 0xd4ecf0 } else { 0xf4fcff };
            let (life, size) = (0.7 + self.rnd() * 0.3, 1.2 + self.rnd() * 0.6);
            self.push(bow + side * (0.22 * sgn), bow_z, v, vz, life, c, size, PKind::Dot);
        }
        if self.rnd() < 0.6 {
            let v = wind * 0.6 + v2(self.rs(0.2), self.rs(0.2));
            let vz = 0.5 + self.rnd() * 0.4;
            self.push(bow, bow_z + 0.1, v, vz, 1.1, 0xe6f2f6, 1.4 * k.max(0.6), PKind::Smoke);
        }
    }

    pub fn update(&mut self, dt: f32, _t: &Terrain) {
        self.dt = dt;
        for p in &mut self.parts {
            p.life -= dt;
            p.pos += p.vel * dt;
            p.z += p.vz * dt;
            match p.kind {
                PKind::Dot => {
                    p.vz -= 6.0 * dt;
                    if p.z < 0.0 {
                        p.life = p.life.min(0.0);
                    }
                }
                PKind::Smoke => {
                    p.vel = p.vel * (1.0 - dt * 1.5);
                    p.vz *= 1.0 - dt;
                    p.size += dt * 3.0;
                }
                PKind::Foam => {
                    p.vel = p.vel * (1.0 - dt * 1.2);
                    p.size += dt * 0.6;
                }
                PKind::Ring => p.size += dt * 2.5,
                PKind::Flare => {
                    p.vz *= 1.0 - dt * 0.9;
                }
            }
        }
        self.parts.retain(|p| p.life > 0.0);
        // arrows and spears coming down
        let mut landed = Vec::new();
        for f in &mut self.flights {
            let was = f.t;
            f.t += dt;
            if was < f.dur && f.t >= f.dur {
                landed.push((f.to, f.hit, f.kind));
            }
        }
        // a spent arrow stands in the ground a while; a spear lies in the world (`Land::dropped`)
        self.flights.retain(|f| f.t < f.dur || (!f.hit && f.kind == Missile::Arrow && f.t < f.dur + STUCK_FOR));
        for (at, hit, kind) in landed {
            let n = if kind == Missile::Spear { 7 } else { 4 };
            for _ in 0..n {
                let v = v2(self.rs(0.5), self.rs(0.5));
                let (c, vz) =
                    if hit { (if self.rnd() < 0.5 { 0x8a1c18 } else { 0xb02a22 }, 0.6 + self.rnd() * 0.6) } else { (0x8a7a60, 0.4 + self.rnd() * 0.5) };
                self.push(at.xy(), at.z + 0.01, v, vz, 0.45, c, 1.0, PKind::Dot);
            }
            if !hit {
                self.push(at.xy(), at.z + 0.01, v2(0.0, 0.0), 0.08, 0.8, 0xa89a84, 1.2, PKind::Smoke);
            }
        }
        // impacts fire when their ball gets there
        let mut due = Vec::new();
        for p in &mut self.pending {
            p.wait -= dt;
        }
        self.pending.retain(|p| {
            if p.wait <= 0.0 {
                due.push(Pending { wait: 0.0, pos: p.pos, ammo: p.ammo, kind: p.kind });
                false
            } else {
                true
            }
        });
        for p in &due {
            self.impact(p);
        }
        for t in &mut self.pending_text {
            t.wait -= dt;
        }
        let mut ready = Vec::new();
        self.pending_text.retain(|t| {
            if t.wait <= 0.0 {
                ready.push((t.pos, t.text.clone(), t.color));
                false
            } else {
                true
            }
        });
        for (p, t, c) in ready {
            self.float_text(p, t, c);
        }
        for t in &mut self.texts {
            t.life -= dt;
            t.z += dt * 0.6;
        }
        self.texts.retain(|t| t.life > 0.0);
    }

    pub fn draw_ground(&self, cv: &mut Canvas, cam: &Camera, _time: f32) {
        for p in &self.parts {
            if !matches!(p.kind, PKind::Foam | PKind::Ring) {
                continue;
            }
            let at = Vec3::from2(p.pos, p.z);
            let d = cam.depth(at);
            if d < cam.near {
                continue;
            }
            let s = cam.ppu(at) * 0.9 / 16.0;
            cv.depth = Some(d - 0.5);
            let k = (p.life / p.max).clamp(0.0, 1.0);
            let sp = cam.to_screen3(at);
            match p.kind {
                PKind::Foam => cv.ellipse(sp.x, sp.y, p.size * 2.0 * s, p.size * 2.0 * s * cam.flat, p.color, 0.5 * k),
                _ => cv.ellipse_outline(sp.x, sp.y, p.size * 8.0 * s, p.size * 8.0 * s * cam.flat, p.color, 0.8 * k),
            }
        }
        cv.depth = None;
    }

    /// Cannonballs, drawn from the simulation's own flight paths (no visual guesswork):
    /// the ball, a short motion trail, and its shadow on the water below.
    pub fn draw_balls(&self, cv: &mut Canvas, cam: &Camera, w: &World, alpha: f32, time: f32) {
        for b in &w.balls {
            let Some(p) = b.at(alpha) else { continue };
            let d = cam.depth(p);
            if d < cam.near {
                continue;
            }
            cv.depth = Some(d - 0.3);
            let iso = &cam.at(p);
            let s = (iso.hw / 16.0).max(0.8);
            let shadow = iso.to_screen(p.xy(), 0.0);
            let sp = iso.to_screen3(p);
            // shadow fades as the ball climbs
            let sa = (0.45 - p.z * 0.25).clamp(0.08, 0.45);
            cv.ellipse(shadow.x, shadow.y, 1.6 * s, 1.6 * s * cam.flat, 0x0a1a28, sa);
            if let Some(q) = b.at((alpha - 0.07).max(0.0)) {
                let tp = iso.to_screen3(q);
                cv.line_a(tp.x as i32, tp.y as i32, sp.x as i32, sp.y as i32, if b.ghost { 0x9af0c8 } else { 0xd8d4cc }, 90);
            }
            if b.ghost {
                // a ghost round: a pale green ball of cold light
                cv.circle(sp.x, sp.y, 2.6 * s, 0x6ae8b0, 0.25);
                cv.circle(sp.x, sp.y, 1.4 * s, 0xc8ffe8, 0.9);
                continue;
            }
            match b.ammo {
                Ammo::Round => {
                    cv.circle(sp.x, sp.y, 1.4 * s, 0x161616, 1.0);
                    cv.put(sp.x as i32 - 1, sp.y as i32 - 1, 0x6a6a6a);
                }
                Ammo::Chain => {
                    let d = v2(b.vel.x, b.vel.y).norm().perp() * 0.2;
                    let spin = (time * 22.0 + b.id as f32).sin();
                    let a = iso.to_screen3(p + Vec3::from2(d * spin, 0.0));
                    let c = iso.to_screen3(p - Vec3::from2(d * spin, 0.0));
                    cv.line_v(a, c, 0x555555);
                    cv.circle(a.x, a.y, 1.1 * s, 0x222222, 1.0);
                    cv.circle(c.x, c.y, 1.1 * s, 0x222222, 1.0);
                }
                Ammo::Grape => {
                    cv.fill_rect(sp.x as i32, sp.y as i32, 2, 2, 0x202020);
                }
            }
        }
    }

    /// Arrows, spears and bolas in the air, and spent arrows standing in the ground.
    fn draw_flights(&self, cv: &mut Canvas, cam: &Camera, time: f32) {
        for f in &self.flights {
            let k = f.t / f.dur;
            let p = f.at(k);
            let d = cam.depth(p);
            if d < cam.near {
                continue;
            }
            cv.depth = Some(d - 0.2);
            let iso = &cam.at(p);
            let s = (iso.hw / 16.0).max(0.8);
            // which way it points: along its path, nose down as it comes in
            let ahead = if k < 1.0 { f.at(k + 0.04) } else { f.at(1.0) + (f.at(1.0) - f.at(0.96)) };
            let dir = {
                let v = ahead - p;
                let l = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt().max(1e-5);
                v * (1.0 / l)
            };
            match f.kind {
                Missile::Arrow => {
                    // in flight, or stuck slanting out of the ground after a miss
                    let (tip, tail) = if k < 1.0 { (p + dir * 0.03, p - dir * 0.03) } else { (p, p - dir * 0.045) };
                    let fl = tail + dir * 0.012;
                    let (a, b, c) = (iso.to_screen3(tip), iso.to_screen3(tail), iso.to_screen3(fl));
                    cv.line_v(a, b, 0x8a6a42);
                    // the fletching
                    cv.line_v(b, c, 0xe8e2d2);
                    cv.line_v(b + v2(1.0, 0.0), c + v2(1.0, 0.0), 0xe8e2d2);
                    if k < 1.0 {
                        // a faint streak behind it
                        let q = iso.to_screen3(f.at((k - 0.12).max(0.0)));
                        cv.line_a(b.x as i32, b.y as i32, q.x as i32, q.y as i32, 0xd8d4cc, 50);
                    }
                }
                Missile::Spear => {
                    let (a, b) = (iso.to_screen3(p + dir * 0.07), iso.to_screen3(p - dir * 0.07));
                    let head = iso.to_screen3(p + dir * 0.055);
                    cv.line_v(a, b, 0xb89a68);
                    cv.line_v(a + v2(0.0, 1.0), b + v2(0.0, 1.0), 0x8a6a42);
                    // the knapped stone head
                    cv.line_v(a, head, 0x6e6a62);
                    cv.line_v(a + v2(1.0, 0.0), head + v2(1.0, 0.0), 0x9a968c);
                }
                Missile::Bolas => {
                    let spin = time * 18.0;
                    let r = 0.025;
                    let mut pts = [v2(0.0, 0.0); 3];
                    for (j, q) in pts.iter_mut().enumerate() {
                        let a = spin + j as f32 * std::f32::consts::TAU / 3.0;
                        *q = iso.to_screen3(p + Vec3::from2(angle_vec(a) * r, 0.0));
                    }
                    let c = iso.to_screen3(p);
                    for q in pts {
                        cv.line_a(c.x as i32, c.y as i32, q.x as i32, q.y as i32, 0x6a4a2a, 200);
                        cv.circle(q.x, q.y, (1.0 * s).min(3.0), 0x9a968c, 1.0);
                    }
                }
            }
        }
    }

    pub fn draw_top(&self, cv: &mut Canvas, cam: &Camera, time: f32) {
        self.draw_flights(cv, cam, time);
        cv.depth = None;
        for p in &self.parts {
            let at = Vec3::from2(p.pos, p.z);
            let d = cam.depth(at);
            if d < cam.near || matches!(p.kind, PKind::Foam | PKind::Ring) {
                continue;
            }
            cv.depth = Some(d - 0.4);
            let iso = &cam.at(at);
            let s = iso.hw / 16.0;
            let k = (p.life / p.max).clamp(0.0, 1.0);
            let sp = iso.to_screen(p.pos, p.z);
            match p.kind {
                PKind::Dot => cv.fill_rect(sp.x as i32, sp.y as i32, (p.size * s).max(1.0) as i32, (p.size * s).max(1.0) as i32, p.color),
                PKind::Smoke => cv.circle(sp.x, sp.y, p.size * s * 1.4, p.color, 0.55 * k),
                PKind::Flare => {
                    cv.circle(sp.x, sp.y, 2.0 * s + 1.0, 0xffe0c0, 1.0);
                    cv.circle(sp.x, sp.y, 8.0 * s * (1.0 + (1.0 - k)), p.color, 0.35 * k);
                    let tail = iso.to_screen(p.pos, (p.z - 0.8).max(0.0));
                    cv.line_a(sp.x as i32, sp.y as i32, tail.x as i32, tail.y as i32, 0xffb080, 160);
                }
                _ => {}
            }
        }
        cv.depth = None;
    }

    /// Floating numbers and words (on the HUD layer, with a camera scaled to it).
    pub fn draw_texts(&self, cv: &mut Canvas, cam: &Camera) {
        for t in &self.texts {
            if cam.depth(Vec3::from2(t.pos, t.z)) < cam.near {
                continue;
            }
            let sp = cam.to_screen(t.pos, t.z);
            let w = sg_engine::font::width(&t.text);
            let a = (t.life / 0.4).min(1.0);
            if a > 0.3 {
                cv.text_sh(sp.x as i32 - w / 2, sp.y as i32, &t.text, t.color);
            }
        }
    }
}
