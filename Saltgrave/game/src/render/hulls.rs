//! Hulls with weight: how ships actually move on the water on screen.
//!
//! The simulation takes the waves' push as it comes: at any instant a hull's heave, pitch and
//! roll are read straight off the wave field under her. That's right for gunnery, but drawn
//! that way a ship is glued to the surface like a cork on a stick. Here every ship near the
//! camera is a mass on springs instead: buoyancy pulls her toward where the waves would put
//! her, and her own weight makes her lag behind, carry through and overshoot a little. Small
//! hulls are lively and quick; a galleon wallows slowly and shrugs off the chop.
//!
//! On top of the waves:
//! - **Turning** heels her outboard, harder the faster she's going and the tighter she turns.
//! - **Gathering way** lifts her bow, and losing it (striking canvas, ramming) dips it.
//! - **Speed** raises her bow onto her own bow wave.
//! - **The wheel**: your own bow starts to answer the moment you put the helm over, a few
//!   degrees, before the turn itself comes on the next tick; let go and it eases back.
//!
//! - **A seaway** works on her harder than the bare slope of the water: she rolls on past it
//!   and pitches into the swells (`ROLL_GAIN`, `PITCH_GAIN`), so you feel every sea.
//!
//! All of this is for show; the simulation never reads it.

use super::*;
use crate::sea::HullSway;
use std::collections::HashMap;

/// One hull's springs and what we remember of her motion from the last frame.
#[derive(Clone, Copy, Debug)]
struct HullDyn {
    heave: (f32, f32),
    pitch: (f32, f32),
    roll: (f32, f32),
    /// The bow answering the wheel (radians), on a spring.
    yaw: (f32, f32),
    pos: Vec2,
    angle: f32,
    /// Filtered speed (world units / s), turn rate (rad / s) and acceleration (units / s^2).
    speed: f32,
    yaw_rate: f32,
    accel: f32,
    /// Seen this frame (stale hulls are dropped).
    seen: bool,
}

/// The tracked hulls, by ship id.
#[derive(Default)]
pub struct Hulls {
    map: HashMap<u32, HullDyn>,
    /// How far the wheel of your ship is held over right now (-1 a-port .. 1 a-starboard),
    /// set by the game each frame.
    pub helm: f32,
}

/// How far your bow leads the turn when you put the wheel hard over (radians), and the
/// period (s) and damping of that spring.
const HELM_LEAD: f32 = 0.06;
const HELM_PERIOD: f32 = 0.9;
const HELM_ZETA: f32 = 0.75;

/// Heel outboard per (speed x turn rate), before her stability.
const TURN_HEEL: f32 = 0.08;
/// Bow up per unit of acceleration, and per unit of speed.
const SURGE_PITCH: f32 = 0.045;
const SPEED_PITCH: f32 = 0.01;
/// How much harder than the water's own slope she rolls and pitches: a hull carries her
/// motion on past where the sea would leave her, and that is what tells you she's afloat.
const ROLL_GAIN: f32 = 1.9;
const PITCH_GAIN: f32 = 1.5;
/// Only hulls this close to the camera get springs (beyond it nobody can tell).
const NEAR: f32 = 70.0;

/// Natural period (s) and damping ratio of a hull's roll, pitch and heave.
fn tuning(kind: crate::ship::HullKind) -> [(f32, f32); 3] {
    let len = kind.spec().length;
    let roll_t = 1.7 + 0.55 * len;
    [(roll_t, 0.16), (roll_t * 0.62, 0.34), (roll_t * 0.55, 0.42)]
}

/// How much her bow can answer the wheel: as her rudder bites (way on her).
fn steer_k(s: &crate::ship::Ship) -> f32 {
    crate::world::steerage(s.kind, s.way)
}

/// One step of a damped spring toward `target`.
#[inline]
fn spring(x: (f32, f32), target: f32, period: f32, zeta: f32, dt: f32) -> (f32, f32) {
    let w = std::f32::consts::TAU / period;
    let a = w * w * (target - x.0) - 2.0 * zeta * w * x.1;
    let v = x.1 + a * dt;
    (x.0 + v * dt, v)
}

/// Exponential smoothing factor for a time constant `tau` over `dt`.
#[inline]
fn ease(dt: f32, tau: f32) -> f32 {
    1.0 - (-dt / tau).exp()
}

impl Hulls {
    /// Step every ship near `eye` through `dt` seconds of the sea in `sea`.
    pub fn step(&mut self, w: &World, sea: &SeaFrame, alpha: f32, dt: f32, eye: Vec2) {
        for h in self.map.values_mut() {
            h.seen = false;
        }
        let dt = dt.clamp(0.0, 0.1);
        for s in &w.ships {
            if !s.alive {
                continue;
            }
            let pose = ship_pose(s, alpha);
            if pose.pos.dist(eye) > NEAR && s.id != w.player {
                continue;
            }
            let fwd = angle_vec(pose.angle);
            let mo = sea.motion(s.kind, pose.pos, fwd, s.sail);
            // (the steady heel from the wind is felt as it is: only the sea's push is driven harder)
            let wave = (mo.heave * WAVE_VIS, mo.pitch * WAVE_VIS * PITCH_GAIN, (mo.heel + (mo.roll - mo.heel) * ROLL_GAIN) * WAVE_VIS);
            let fresh = HullDyn {
                heave: (wave.0, 0.0),
                pitch: (wave.1, 0.0),
                roll: (wave.2, 0.0),
                yaw: (0.0, 0.0),
                pos: pose.pos,
                angle: pose.angle,
                speed: 0.0,
                yaw_rate: 0.0,
                accel: 0.0,
                seen: true,
            };
            let h = self.map.entry(s.id).or_insert(fresh);
            if h.pos.dist(pose.pos) > 3.0 {
                // moored, towed or otherwise put somewhere new: start over
                *h = fresh;
                continue;
            }
            h.seen = true;
            if dt <= 0.0 {
                continue;
            }
            // how she's actually moving: speed, turn rate, surge
            let speed = h.pos.dist(pose.pos) / dt;
            let yaw = {
                let mut d = (pose.angle - h.angle).rem_euclid(std::f32::consts::TAU);
                if d > std::f32::consts::PI {
                    d -= std::f32::consts::TAU;
                }
                d / dt
            };
            let k = ease(dt, 0.25);
            let prev_speed = h.speed;
            h.speed += (speed - h.speed) * k;
            h.yaw_rate += (yaw - h.yaw_rate) * k;
            let acc = (h.speed - prev_speed) / dt;
            h.accel += (acc - h.accel) * ease(dt, 0.4);
            h.pos = pose.pos;
            h.angle = pose.angle;

            // where the waves and her own way would put her
            let sp = s.spec();
            let under_way = s.sinking.is_none() && s.boarding.is_none();
            let (turn_heel, surge) = if under_way {
                // a turn to starboard (yaw > 0) throws her weight to port (roll < 0)
                let heel = (-TURN_HEEL * h.speed * h.yaw_rate / sp.stability).clamp(-0.2, 0.2);
                let surge = (SURGE_PITCH * h.accel + SPEED_PITCH * h.speed).clamp(-0.08, 0.08);
                (heel, surge)
            } else {
                (0.0, 0.0)
            };
            let [r, p, hv] = tuning(s.kind);
            // a few small steps keep the springs steady on a slow frame
            let n = (dt / (1.0 / 90.0)).ceil().max(1.0) as usize;
            let sdt = dt / n as f32;
            let lead = if s.id == w.player && under_way { self.helm.clamp(-1.0, 1.0) * HELM_LEAD * steer_k(s) } else { 0.0 };
            for _ in 0..n {
                h.yaw = spring(h.yaw, lead, HELM_PERIOD, HELM_ZETA, sdt);
                h.roll = spring(h.roll, wave.2 + turn_heel, r.0, r.1, sdt);
                h.pitch = spring(h.pitch, wave.1 + surge, p.0, p.1, sdt);
                h.heave = spring(h.heave, wave.0, hv.0, hv.1, sdt);
            }
            h.roll.0 = h.roll.0.clamp(-0.7, 0.7);
            h.yaw.0 = h.yaw.0.clamp(-0.12, 0.12);
            h.pitch.0 = h.pitch.0.clamp(-0.45, 0.45);
        }
        self.map.retain(|_, h| h.seen);
    }

    /// How hard her bow is driving down into the sea right now (0 when it isn't): the bow's
    /// fall speed in world units a second, for spray thrown off it.
    pub fn slam(&self, id: u32, half_len: f32) -> f32 {
        self.map.get(&id).map(|h| (-(h.heave.1 + h.pitch.1 * half_len)).max(0.0)).unwrap_or(0.0)
    }

    /// This frame's sway for every tracked hull, to hand to the sea frame.
    pub fn sway(&self) -> Vec<(u32, HullSway)> {
        self.map.iter().map(|(&id, h)| (id, HullSway { heave: h.heave.0, pitch: h.pitch.0, roll: h.roll.0, yaw: h.yaw.0 })).collect()
    }

    pub fn clear(&mut self) {
        self.map.clear();
    }
}
