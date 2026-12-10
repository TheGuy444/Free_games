//! The sea state: wind, swell and chop.
//!
//! Everything here belongs to the authoritative simulation and is deterministic for a seed.
//! The water surface is an analytic function of position and time, so the server samples
//! it on ticks (how far a ship is rolled when its broadside fires, whether a ball clears a
//! crest) and the client samples the very same function every frame to draw it. What a
//! captain sees on the water is exactly what the guns feel.
//!
//! Units: one world unit is one tile horizontally and the same distance vertically,
//! about ten metres. Wave heights are significant heights (trough to crest) in units.
//!
//! The pieces:
//! - **Wind** blows toward one of the 8 grid directions (sailing stays on the 8-way grid)
//!   at a Beaufort force that drifts over time. Gust patches ("cat's paws") drift across
//!   the water with the wind and are visible before they reach you.
//! - **Swell** is long, slow, regular waves. It builds over minutes and outlives the wind
//!   that raised it: when the wind shifts, a new swell grows from the new direction while
//!   the old one dies away, so you get confused cross seas for a while.
//! - **Chop** is short wind-waves that follow the wind within seconds. It is steepest where
//!   the wind blows against a current, and it adds jitter a gunner can't predict.
//! - **Exposure**: shallow and sheltered water (most of Crown waters) is calmer; storms
//!   pile on wind and sea.

use crate::freak::Freaks;
use crate::ship::{HullKind, SAIL_LEVELS};
use crate::terrain::{Terrain, MAP};
use crate::world::TICK_SECS;
use sg_engine::math::{angle_vec, smoothstep, v2, value_noise, Dir8, Vec2};
use sg_engine::Rng;

/// Gravity for water waves in tiles/s^2. A tile is ~10 m, so this is real-world g and the
/// waves have real-world periods for their length (a 75 m swell rolls by every ~7 s).
pub const WAVE_G: f32 = 0.98;
/// Metres per world unit, for display.
pub const METRES: f32 = 10.0;
/// Knots per Beaufort step, roughly, for display.
const KNOTS: [f32; 13] = [0.5, 2.0, 5.0, 8.5, 13.5, 19.0, 24.5, 30.5, 37.0, 44.0, 51.5, 59.5, 66.0];

/// One sinusoidal wave train: (direction offset from its system, wavelength, share of height).
const SWELL_SPEC: [(f32, f32, f32); 3] = [(0.0, 7.5, 0.55), (-0.38, 5.2, 0.28), (0.31, 3.9, 0.17)];
const CHOP_SPEC: [(f32, f32, f32); 2] = [(0.22, 1.7, 0.6), (-0.45, 1.1, 0.4)];

#[derive(Clone, Copy, Debug)]
pub(crate) struct Wave {
    /// Direction of travel times wavenumber.
    pub(crate) kdir: Vec2,
    pub(crate) omega: f32,
    /// Amplitude as a fraction of the system's significant height.
    pub(crate) frac: f32,
    pub(crate) phase: f32,
}

impl Wave {
    fn new(angle: f32, lambda: f32, frac: f32, phase: f32) -> Wave {
        let k = std::f32::consts::TAU / lambda;
        Wave { kdir: angle_vec(angle) * k, omega: (WAVE_G * k).sqrt(), frac, phase }
    }
}

/// A swell system: a fixed travel direction and a height that grows or decays.
#[derive(Clone, Debug)]
pub struct Swell {
    /// Direction the swell travels toward (radians, 0 = north, clockwise).
    pub angle: f32,
    /// Significant height in world units.
    pub h: f32,
    pub(crate) waves: [Wave; 3],
}

impl Swell {
    fn new(angle: f32, h: f32, rng: &mut Rng) -> Swell {
        let waves = SWELL_SPEC.map(|(da, l, f)| Wave::new(angle + da, l, f, rng.range_f(0.0, std::f32::consts::TAU)));
        Swell { angle, h, waves }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Chop {
    pub(crate) waves: [Wave; 2],
}

impl Chop {
    fn new(angle: f32, rng: &mut Rng) -> Chop {
        Chop { waves: CHOP_SPEC.map(|(da, l, f)| Wave::new(angle + da, l, f, rng.range_f(0.0, std::f32::consts::TAU))) }
    }
}

/// What the sea is doing at one point.
#[derive(Clone, Copy, Debug, Default)]
pub struct SeaSample {
    /// Surface height above mean sea level (world units).
    pub h: f32,
    /// The swell part of `h`.
    pub swell: f32,
    /// The chop part of `h`.
    pub chop: f32,
    /// Surface gradient (dh/dx, dh/dy).
    pub grad: Vec2,
    /// Gust field here, 0..1 (0.5 = mean wind).
    pub gust: f32,
}

/// How a hull is moving on the waves right now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Motion {
    /// Vertical offset of the waterline from mean sea level.
    pub heave: f32,
    /// Heel in radians; positive = starboard side down. Includes the steady heel from wind.
    pub roll: f32,
    /// The part of `roll` from the wind pressing on the sails (steady, easy to allow for).
    pub heel: f32,
    /// Pitch in radians; positive = bow up.
    pub pitch: f32,
}

#[derive(Clone, Debug)]
pub struct Sea {
    /// Direction the wind blows toward, on the 8-point grid (what sailing uses).
    pub wind: Dir8,
    /// Beaufort force, continuous: 0 calm, 4 moderate breeze, 7 near gale, 9+ storm.
    pub force: f32,
    pub(crate) force_target: f32,
    /// `[0]` is aligned with the wind and building; `[1]` is the old swell dying away.
    pub swells: [Swell; 2],
    /// Significant height of the wind chop in open water.
    pub chop_h: f32,
    pub(crate) chop: [Chop; 2],
    /// Weight of `chop[0]` vs the chop from the previous wind direction.
    pub(crate) chop_blend: f32,
    /// How far the gust field has drifted (advected with the wind).
    pub gust_off: Vec2,
    pub prev_gust_off: Vec2,
    /// Mirrors the world's storm: (center, radius).
    pub storm: (Vec2, f32),
    /// The Storm Wall: (world center, radius where it starts, radius where it's full).
    pub wall: (Vec2, f32, f32),
    /// Per-tile exposure to the open sea, 0 (sheltered shallows) .. 1 (open Deep).
    pub(crate) open: Vec<f32>,
    /// Per-tile current vector (direction * strength), zero outside currents.
    pub(crate) cur: Vec<Vec2>,
    pub(crate) wind_timer: u32,
    pub(crate) force_timer: u32,
    pub(crate) seed: u32,
    /// Freak weather: whirlpools, white squalls and rogue waves (see `freak`).
    pub freaks: Freaks,
}

/// Equilibrium swell for a sustained wind (world units, ~0.8x open-ocean figures).
pub fn swell_eq(force: f32) -> f32 {
    0.008 * force.max(0.0).powf(1.9)
}
/// Equilibrium chop for a wind.
pub fn chop_eq(force: f32) -> f32 {
    0.0045 * force.max(0.0).powf(1.55)
}

pub fn beaufort_name(f: f32) -> &'static str {
    match f.round() as i32 {
        i32::MIN..=0 => "calm",
        1 => "light air",
        2 => "light breeze",
        3 => "gentle breeze",
        4 => "moderate breeze",
        5 => "fresh breeze",
        6 => "strong breeze",
        7 => "near gale",
        8 => "gale",
        9 => "strong gale",
        _ => "storm",
    }
}

/// Douglas sea-state name for a significant wave height in world units.
pub fn sea_name(h: f32) -> &'static str {
    let m = h * METRES;
    if m < 0.1 {
        "glassy"
    } else if m < 0.5 {
        "smooth"
    } else if m < 1.25 {
        "slight"
    } else if m < 2.5 {
        "moderate"
    } else if m < 4.0 {
        "rough"
    } else if m < 6.0 {
        "very rough"
    } else {
        "high"
    }
}

impl Sea {
    pub fn new(terrain: &Terrain, seed: u64) -> Sea {
        let mut rng = Rng::new(seed ^ 0x5ea5_7a7e);
        let wind = Dir8::SE;
        let force = 4.0;
        let wa = wind.angle();
        let swells = [Swell::new(wa, swell_eq(force) * 0.9, &mut rng), Swell::new(wa + 1.9, 0.035, &mut rng)];
        let chop = [Chop::new(wa, &mut rng), Chop::new(wa, &mut rng)];
        let (open, cur) = exposure(terrain);
        Sea {
            wind,
            force,
            force_target: force,
            swells,
            chop_h: chop_eq(force),
            chop,
            chop_blend: 1.0,
            gust_off: Vec2::ZERO,
            prev_gust_off: Vec2::ZERO,
            storm: (v2(-100.0, -100.0), 1.0),
            wall: (terrain.center(), terrain.atlas.spec.wall_r - 0.14 * terrain.atlas.spec.span(), terrain.atlas.spec.wall_r - 2.0),
            open,
            cur,
            wind_timer: 80,
            force_timer: 40,
            seed: (seed as u32) ^ 0x9e37_79b9,
            freaks: Freaks::new(seed),
        }
    }

    /// Force the weather (tests, tools, GM events): wind force with a fully developed sea.
    pub fn set_weather(&mut self, force: f32, wind: Dir8) {
        self.force = force;
        self.force_target = force;
        self.wind = wind;
        let wa = wind.angle();
        self.swells[0].angle = wa;
        for (w, (da, _, _)) in self.swells[0].waves.iter_mut().zip(SWELL_SPEC) {
            let k = w.kdir.len();
            w.kdir = angle_vec(wa + da) * k;
        }
        self.swells[0].h = swell_eq(force);
        self.swells[1].h = 0.0;
        self.chop_h = chop_eq(force);
        self.chop_blend = 1.0;
        self.wind_timer = u32::MAX / 2;
        self.force_timer = u32::MAX / 2;
    }

    pub fn knots(&self, force: f32) -> f32 {
        let f = force.clamp(0.0, 12.0);
        let i = f.floor() as usize;
        let t = f - i as f32;
        KNOTS[i] + (KNOTS[(i + 1).min(12)] - KNOTS[i]) * t
    }

    /// Advance one tick. Returns a message when the wind shifts.
    pub fn tick(&mut self, rng: &mut Rng) -> Option<String> {
        let mut msg = None;
        // wind direction: shifts a point at a time
        if self.wind_timer == 0 {
            self.wind_timer = rng.range_i(70, 150) as u32;
            let r = rng.f32();
            let old = self.wind;
            if r < 0.35 {
                self.wind = self.wind.rot(1);
            } else if r < 0.7 {
                self.wind = self.wind.rot(-1);
            }
            if old != self.wind {
                self.on_wind_shift(rng);
                // the wind comes FROM the opposite of where it blows; clockwise = veering
                let verb = if old.rot(1) == self.wind { "veers" } else { "backs" };
                msg = Some(format!("The wind {} — now from the {}. A new sea will build across the old swell.", verb, self.wind.rot(4).name()));
            }
        } else {
            self.wind_timer -= 1;
        }
        // wind force: mean-reverting random walk around a moderate breeze
        if self.force_timer == 0 {
            self.force_timer = rng.range_i(40, 100) as u32;
            let mut t = self.force_target + rng.range_f(-1.8, 1.8);
            t += (4.2 - t) * 0.3;
            self.force_target = t.clamp(1.0, 7.5);
        } else {
            self.force_timer -= 1;
        }
        self.force += (self.force_target - self.force).clamp(-0.03, 0.03);
        // the primary swell builds toward the wind's equilibrium; the old one decays
        let eq = swell_eq(self.force);
        let s0 = &mut self.swells[0];
        if s0.h < eq {
            s0.h += (eq - s0.h) * 0.012;
        } else {
            s0.h += (eq - s0.h) * 0.006;
        }
        self.swells[1].h *= 0.992;
        self.chop_h += (chop_eq(self.force) - self.chop_h) * 0.15;
        self.chop_blend = (self.chop_blend + 0.07).min(1.0);
        // gust patches drift downwind
        self.prev_gust_off = self.gust_off;
        let gust_speed = 0.35 + 0.12 * self.force;
        self.gust_off += self.wind.vec() * (gust_speed * TICK_SECS);
        msg
    }

    fn on_wind_shift(&mut self, rng: &mut Rng) {
        let wa = self.wind.angle();
        let aligned = |s: &Swell| angle_diff(s.angle, wa) < 0.6;
        if aligned(&self.swells[1]) && !aligned(&self.swells[0]) {
            self.swells.swap(0, 1);
        } else if !aligned(&self.swells[0]) {
            if self.swells[0].h >= self.swells[1].h {
                self.swells[1] = self.swells[0].clone();
            }
            self.swells[0] = Swell::new(wa, 0.0, rng);
        }
        self.chop[1] = self.chop[0].clone();
        self.chop[0] = Chop::new(wa, rng);
        self.chop_blend = 0.0;
    }

    // ------------------------------------------------------------- local factors

    fn grid(&self, v: &[f32], p: Vec2) -> f32 {
        let fx = (p.x - 0.5).clamp(0.0, MAP as f32 - 1.001);
        let fy = (p.y - 0.5).clamp(0.0, MAP as f32 - 1.001);
        let (x0, y0) = (fx as usize, fy as usize);
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let m = MAP as usize;
        let a = v[y0 * m + x0];
        let b = v[y0 * m + x0 + 1];
        let c = v[(y0 + 1) * m + x0];
        let d = v[(y0 + 1) * m + x0 + 1];
        let top = a + (b - a) * tx;
        top + (c + (d - c) * tx - top) * ty
    }

    /// Exposure to the open sea at a point, 0..1.
    pub fn open_at(&self, p: Vec2) -> f32 {
        if p.x < 0.0 || p.y < 0.0 || p.x >= MAP as f32 || p.y >= MAP as f32 {
            return 1.0;
        }
        self.grid(&self.open, p)
    }

    /// How deep in the storm a point is, 0..1. The Storm Wall at the world's edge is a storm
    /// that never moves.
    pub fn storm_k(&self, p: Vec2) -> f32 {
        let (c, r) = self.storm;
        let roving = 1.0 - smoothstep(r * 0.5, r + 5.0, p.dist(c));
        let (wc, w0, w1) = self.wall;
        roving.max(smoothstep(w0, w1, p.dist(wc)))
    }

    /// Gust field, 0..1 (0.5 = the mean wind). Pass the interpolated drift for smooth visuals.
    pub fn gust01_with(&self, p: Vec2, off: Vec2) -> f32 {
        let q = (p - off) * 0.11;
        let n = value_noise(q.x, q.y, self.seed) * 0.7 + value_noise(q.x * 2.3 + 7.1, q.y * 2.3, self.seed ^ 77) * 0.3;
        smoothstep(0.2, 0.8, n)
    }

    pub fn gust01(&self, p: Vec2) -> f32 {
        self.gust01_with(p, self.gust_off)
    }

    /// Wind force (Beaufort) felt at a point: base wind, gusts and storm.
    pub fn force_at(&self, p: Vec2) -> f32 {
        self.force_with(p, self.gust01(p), self.freaks.now as f32)
    }

    /// Wind force at a point for a gust value and a time in ticks: the base wind, its gusts,
    /// the storm and any squall. Beaufort tops out at 12 (hurricane), however they stack.
    pub fn force_with(&self, p: Vec2, gust: f32, t_ticks: f32) -> f32 {
        (self.force * (0.8 + 0.4 * gust) + 4.8 * self.storm_k(p) + self.freaks.squall_force(p, t_ticks)).min(12.0)
    }

    /// How much a current opposes the wind here, 0..1 (wind against tide = steep, ugly chop).
    pub fn opposition_at(&self, p: Vec2) -> f32 {
        let (x, y) = (p.x as i32, p.y as i32);
        if x < 0 || y < 0 || x >= MAP || y >= MAP {
            return 0.0;
        }
        let c = self.cur[(y * MAP + x) as usize];
        if c.len_sq() < 1e-6 {
            return 0.0;
        }
        (-c.norm().dot(self.wind.vec())).max(0.0)
    }

    /// Multipliers that turn open-sea swell/chop heights into local ones.
    pub fn local_scales(&self, p: Vec2, gust: f32) -> (f32, f32) {
        let open = self.open_at(p);
        let storm = self.storm_k(p);
        let swell = (0.2 + 0.8 * open) * (1.0 + 1.8 * storm);
        let squall = if self.freaks.squalls.is_empty() { 0.0 } else { self.freaks.squall_k(p, self.freaks.now as f32) };
        let chop = (0.3 + 0.7 * open) * (1.0 + 2.2 * storm) * (1.0 + 1.3 * self.opposition_at(p)) * (0.7 + 0.6 * gust) * (1.0 + 1.6 * squall);
        (swell, chop)
    }

    /// Local significant heights: (swell, chop).
    pub fn heights_at(&self, p: Vec2) -> (f32, f32) {
        let (ss, cs) = self.local_scales(p, self.gust01(p));
        let sw = (self.swells[0].h.powi(2) + self.swells[1].h.powi(2)).sqrt();
        (sw * ss, self.chop_h * cs)
    }

    /// The wave field frozen at time `t` (seconds), ready to sample many points.
    pub fn frame(&self, t: f32, gust_off: Vec2) -> SeaFrame<'_> {
        let tt = t as f64;
        let mut swell = Vec::with_capacity(6);
        for s in &self.swells {
            if s.h < 0.002 {
                continue;
            }
            for w in &s.waves {
                let off = (w.phase as f64 - w.omega as f64 * tt).rem_euclid(std::f64::consts::TAU) as f32;
                swell.push((w.kdir, s.h * 0.5 * w.frac, off));
            }
        }
        let mut chop = Vec::with_capacity(4);
        for (ci, c) in self.chop.iter().enumerate() {
            let wgt = if ci == 0 { self.chop_blend } else { 1.0 - self.chop_blend };
            if wgt < 0.01 {
                continue;
            }
            for w in &c.waves {
                let off = (w.phase as f64 - w.omega as f64 * tt).rem_euclid(std::f64::consts::TAU) as f32;
                chop.push((w.kdir, self.chop_h * 0.5 * w.frac * wgt, off));
            }
        }
        SeaFrame { sea: self, swell, chop, gust_off, t, extra: self.freaks.any(), hulls: Vec::new() }
    }

    /// The frame at the start of tick `tick` (what the simulation uses).
    pub fn frame_at_tick(&self, tick: u64, sub: f32) -> SeaFrame<'_> {
        let t = (tick as f64 + sub as f64) * TICK_SECS as f64;
        let off = self.prev_gust_off.lerp(self.gust_off, sub);
        self.frame(t as f32, off)
    }
}

/// Slowly varying local conditions (gusts, exposure, storm, currents) at a point.
#[derive(Clone, Copy, Debug, Default)]
pub struct Local {
    pub gust: f32,
    /// Multipliers from open-sea to local swell and chop.
    pub swell_scale: f32,
    pub chop_scale: f32,
    /// Wind force felt here.
    pub force: f32,
    /// Local significant heights.
    pub swell_h: f32,
    pub chop_h: f32,
}

impl Local {
    #[inline]
    pub fn lerp(a: &Local, b: &Local, t: f32) -> Local {
        let l = |x: f32, y: f32| x + (y - x) * t;
        Local {
            gust: l(a.gust, b.gust),
            swell_scale: l(a.swell_scale, b.swell_scale),
            chop_scale: l(a.chop_scale, b.chop_scale),
            force: l(a.force, b.force),
            swell_h: l(a.swell_h, b.swell_h),
            chop_h: l(a.chop_h, b.chop_h),
        }
    }
}

/// Evaluates the wave trains along a straight run of points (a screen row) by rotating each
/// wave's phase incrementally: a handful of multiplies per point instead of a sine each.
pub struct RowWaves {
    n: usize,
    nsw: usize,
    s: [f32; 12],
    c: [f32; 12],
    rs: [f32; 12],
    rc: [f32; 12],
    amp: [f32; 12],
    kx: [f32; 12],
    ky: [f32; 12],
}

impl RowWaves {
    #[inline]
    pub fn sample(&self, swell_scale: f32, chop_scale: f32) -> SeaSample {
        let (mut sw, mut gsx, mut gsy) = (0.0, 0.0, 0.0);
        for i in 0..self.nsw {
            sw += self.amp[i] * self.s[i];
            let a = self.amp[i] * self.c[i];
            gsx += self.kx[i] * a;
            gsy += self.ky[i] * a;
        }
        let (mut ch, mut gcx, mut gcy) = (0.0, 0.0, 0.0);
        for i in self.nsw..self.n {
            ch += self.amp[i] * self.s[i];
            let a = self.amp[i] * self.c[i];
            gcx += self.kx[i] * a;
            gcy += self.ky[i] * a;
        }
        let (sw, ch) = (sw * swell_scale, ch * chop_scale);
        SeaSample { h: sw + ch, swell: sw, chop: ch, grad: v2(gsx * swell_scale + gcx * chop_scale, gsy * swell_scale + gcy * chop_scale), gust: 0.5 }
    }
    /// Move one step along the row.
    #[inline]
    pub fn step(&mut self) {
        for i in 0..self.n {
            let s = self.s[i] * self.rc[i] + self.c[i] * self.rs[i];
            let c = self.c[i] * self.rc[i] - self.s[i] * self.rs[i];
            self.s[i] = s;
            self.c[i] = c;
        }
    }
}

/// The wave field at one instant.
pub struct SeaFrame<'a> {
    pub sea: &'a Sea,
    swell: Vec<(Vec2, f32, f32)>,
    chop: Vec<(Vec2, f32, f32)>,
    pub gust_off: Vec2,
    /// The time this frame is frozen at (seconds).
    pub t: f32,
    /// Whether there's freak weather in the water to add (`Sea::extra`).
    pub extra: bool,
    /// How each hull the renderer is tracking is actually moving on the water this frame
    /// (by ship id): her weight lags, carries and overshoots the waves' push, see
    /// `render::hulls`. Empty in the simulation, which takes the waves' push as it comes.
    pub hulls: Vec<(u32, HullSway)>,
}

/// A hull's own heave, pitch and roll on screen, from the renderer's buoyancy springs.
/// Same units and signs as [`Motion`], already scaled for the screen (`WAVE_VIS`).
#[derive(Clone, Copy, Debug, Default)]
pub struct HullSway {
    pub heave: f32,
    pub pitch: f32,
    pub roll: f32,
    /// Her bow answering the wheel before the turn itself comes (radians, + to starboard).
    pub yaw: f32,
}

impl<'a> SeaFrame<'a> {
    /// Sum the wave trains at a point with the given local scales.
    #[inline]
    pub fn raw(&self, p: Vec2, swell_scale: f32, chop_scale: f32) -> SeaSample {
        let mut s = 0.0;
        let mut g = Vec2::ZERO;
        for &(k, a, off) in &self.swell {
            let (sn, cs) = (k.dot(p) + off).sin_cos();
            s += a * sn;
            g += k * (a * cs);
        }
        let mut c = 0.0;
        let mut gc = Vec2::ZERO;
        for &(k, a, off) in &self.chop {
            let (sn, cs) = (k.dot(p) + off).sin_cos();
            c += a * sn;
            gc += k * (a * cs);
        }
        let (mut s, c) = (s * swell_scale, c * chop_scale);
        let mut g = g * swell_scale + gc * chop_scale;
        if self.extra {
            // whirlpools and rogue waves move the water like a swell does
            let e = self.sea.extra(p, self.t);
            s += e.h;
            g += e.grad;
        }
        SeaSample { h: s + c, swell: s, chop: c, grad: g, gust: 0.5 }
    }

    /// Start evaluating along `p0 + dp * i`.
    pub fn row(&self, p0: Vec2, dp: Vec2) -> RowWaves {
        let mut r = RowWaves { n: 0, nsw: 0, s: [0.0; 12], c: [0.0; 12], rs: [0.0; 12], rc: [0.0; 12], amp: [0.0; 12], kx: [0.0; 12], ky: [0.0; 12] };
        for (list, is_swell) in [(&self.swell, true), (&self.chop, false)] {
            for &(k, a, off) in list.iter() {
                if r.n >= 12 {
                    break;
                }
                let i = r.n;
                let (sn, cs) = (k.dot(p0) + off).sin_cos();
                let (ds, dc) = k.dot(dp).sin_cos();
                r.s[i] = sn;
                r.c[i] = cs;
                r.rs[i] = ds;
                r.rc[i] = dc;
                r.amp[i] = a;
                r.kx[i] = k.x;
                r.ky[i] = k.y;
                r.n += 1;
                if is_swell {
                    r.nsw += 1;
                }
            }
        }
        r
    }

    /// Slowly varying conditions at a point (sample sparsely and interpolate).
    pub fn local(&self, p: Vec2) -> Local {
        let sea = self.sea;
        let gust = sea.gust01_with(p, self.gust_off);
        let (ss, cs) = sea.local_scales(p, gust);
        let sw = (sea.swells[0].h.powi(2) + sea.swells[1].h.powi(2)).sqrt();
        Local { gust, swell_scale: ss, chop_scale: cs, force: sea.force_with(p, gust, self.t / TICK_SECS), swell_h: sw * ss, chop_h: sea.chop_h * cs }
    }

    /// Full sample with exposure, storm, currents and gusts applied.
    pub fn sample(&self, p: Vec2) -> SeaSample {
        let g = self.sea.gust01_with(p, self.gust_off);
        let (ss, cs) = self.sea.local_scales(p, g);
        let mut s = self.raw(p, ss, cs);
        s.gust = g;
        s
    }

    /// Surface height at a point.
    #[inline]
    pub fn height(&self, p: Vec2) -> f32 {
        self.sample(p).h
    }

    /// How a hull of this kind floats here, heading along `fwd` (unit), with `sail` set.
    /// The renderer's sway for a ship, if it's tracking her.
    #[inline]
    pub fn sway(&self, id: u32) -> Option<HullSway> {
        self.hulls.iter().find(|h| h.0 == id).map(|h| h.1)
    }

    pub fn motion(&self, kind: HullKind, center: Vec2, fwd: Vec2, sail: u8) -> Motion {
        let sp = kind.spec();
        let right = right_of(fwd);
        let hl = sp.length * 0.4;
        let hb = sp.beam * 0.5 + 0.08;
        let g = self.sea.gust01_with(center, self.gust_off);
        let (ss, cs) = self.sea.local_scales(center, g);
        let c = self.raw(center, ss, cs);
        let bow = self.raw(center + fwd * hl, ss, cs);
        let stern = self.raw(center - fwd * hl, ss, cs);
        let port = self.raw(center - right * hb, ss, cs);
        let stbd = self.raw(center + right * hb, ss, cs);
        let heave = (bow.h + stern.h + port.h + stbd.h + 2.0 * c.h) / 6.0;
        let pitch = ((bow.h - stern.h) / (2.0 * hl)).atan() * 0.9;
        let lively = 1.35 / sp.stability.sqrt();
        let wave_roll = lively * (1.7 * (port.swell - stbd.swell) + 0.6 * (port.chop - stbd.chop)) / (2.0 * hb);
        // steady heel from wind on the sails, to leeward
        let f = self.sea.force_with(center, g, self.t / TICK_SECS);
        let wv = self.sea.wind.vec();
        let cross = wv.dot(right);
        let canvas = if kind.spec().rowed { 0.0 } else { SAIL_LEVELS[sail.min(2) as usize] };
        let heel = (0.0061 * f * f * canvas * cross / sp.stability).clamp(-0.38, 0.38);
        Motion { heave, roll: wave_roll + heel, heel, pitch }
    }
}

/// Unit vector to starboard of a heading (world +x east, +y south; headings clockwise).
#[inline]
pub fn right_of(fwd: Vec2) -> Vec2 {
    v2(-fwd.y, fwd.x)
}

fn angle_diff(a: f32, b: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    let d = (a - b).rem_euclid(tau);
    d.min(tau - d)
}

/// Per-tile exposure (depth and distance from land) and current vectors.
fn exposure(t: &Terrain) -> (Vec<f32>, Vec<Vec2>) {
    let n = (MAP * MAP) as usize;
    // chamfer distance to land
    let mut dist = vec![f32::MAX; n];
    for y in 0..MAP {
        for x in 0..MAP {
            if t.h_tile(x, y) > -0.02 {
                dist[(y * MAP + x) as usize] = 0.0;
            }
        }
    }
    let m = MAP as usize;
    let d1 = 1.0;
    let d2 = std::f32::consts::SQRT_2;
    for y in 0..m {
        for x in 0..m {
            let i = y * m + x;
            let mut d = dist[i];
            if x > 0 {
                d = d.min(dist[i - 1] + d1);
            }
            if y > 0 {
                d = d.min(dist[i - m] + d1);
                if x > 0 {
                    d = d.min(dist[i - m - 1] + d2);
                }
                if x + 1 < m {
                    d = d.min(dist[i - m + 1] + d2);
                }
            }
            dist[i] = d;
        }
    }
    for y in (0..m).rev() {
        for x in (0..m).rev() {
            let i = y * m + x;
            let mut d = dist[i];
            if x + 1 < m {
                d = d.min(dist[i + 1] + d1);
            }
            if y + 1 < m {
                d = d.min(dist[i + m] + d1);
                if x + 1 < m {
                    d = d.min(dist[i + m + 1] + d2);
                }
                if x > 0 {
                    d = d.min(dist[i + m - 1] + d2);
                }
            }
            dist[i] = d;
        }
    }
    let mut open = vec![0.0; n];
    let mut cur = vec![Vec2::ZERO; n];
    for y in 0..MAP {
        for x in 0..MAP {
            let i = (y * MAP + x) as usize;
            let depth = (-t.h_tile(x, y)).max(0.0);
            let deep = smoothstep(0.03, 0.42, depth);
            let far = smoothstep(0.5, 6.0, dist[i].min(1e6));
            // the harbor boom and the Crown's reef fringe break the sea
            let c = v2(x as f32 + 0.5, y as f32 + 0.5);
            let near_hub = t
                .hubs
                .iter()
                .map(|&h| {
                    let (dx, dy) = t.islands[h].dock;
                    c.dist(v2(dx as f32 + 0.5, dy as f32 + 0.5))
                })
                .fold(f32::MAX, f32::min);
            let harbor = 0.15 + 0.85 * smoothstep(3.0, 10.0, near_hub);
            let crown = 0.55 + 0.45 * smoothstep(-3.0, 3.0, t.sd_at(c));
            open[i] = (deep * far).sqrt() * harbor * crown;
            if let Some(c) = t.current_at(x, y) {
                cur[i] = c.dir.vec() * c.strength;
            }
        }
    }
    (open, cur)
}
