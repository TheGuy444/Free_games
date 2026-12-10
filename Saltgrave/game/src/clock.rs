//! The time of day. A day at sea runs `DAY_TICKS` ticks (24 minutes at the table), starting
//! mid-morning. Night falls from dusk (19:00) to full dark (21:00) and lifts from first light
//! (05:00) to sunrise (07:00).
//!
//! Night is mostly something you see (`render::weather` darkens and cools the frame, lights
//! the stars and the moon, and hangs a lantern on every ship), but some things only happen in
//! the dark: the sea serpent hunts calm water at night (`monsters::serpent`), the ghost ship
//! sails the late hours (`monsters::ghost_ship`), and the dolphins keep to the daylight
//! (`sealife`).

use crate::world::World;
use sg_engine::math::smoothstep;

/// Ticks in a full day (0.6 s each: 24 minutes).
pub const DAY_TICKS: u64 = 2400;
/// The hour a new game starts at.
pub const START_HOUR: f32 = 9.0;
/// Dusk: the light starts to go at `DUSK.0` and it's full dark by `DUSK.1`.
pub const DUSK: (f32, f32) = (19.0, 21.0);
/// Dawn: first light at `DAWN.0`, full day by `DAWN.1`.
pub const DAWN: (f32, f32) = (5.0, 7.0);

/// How dark it is at an hour of the day: 0 broad day .. 1 the dead of night.
pub fn night_at(hour: f32) -> f32 {
    let h = hour.rem_euclid(24.0);
    if h >= 12.0 {
        smoothstep(DUSK.0, DUSK.1, h)
    } else {
        1.0 - smoothstep(DAWN.0, DAWN.1, h)
    }
}

/// "21:40"
pub fn hhmm(hour: f32) -> String {
    let m = (hour.rem_euclid(24.0) * 60.0) as u32;
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// What a sailor would call the hour.
pub fn watch_name(hour: f32) -> &'static str {
    let h = hour.rem_euclid(24.0);
    match h {
        h if h < DAWN.0 => "Night",
        h if h < DAWN.1 => "Dawn",
        h if h < 12.0 => "Morning",
        h if h < 17.0 => "Afternoon",
        h if h < DUSK.0 => "Evening",
        h if h < DUSK.1 => "Dusk",
        _ => "Night",
    }
}

impl World {
    /// The hour of the day, 0..24 (`alpha` is how far into the tick, for drawing).
    pub fn hour_at(&self, alpha: f32) -> f32 {
        let t = (self.tick + self.clock_shift) % DAY_TICKS;
        (START_HOUR + (t as f32 + alpha) / DAY_TICKS as f32 * 24.0).rem_euclid(24.0)
    }
    pub fn hour(&self) -> f32 {
        self.hour_at(0.0)
    }
    /// How dark it is: 0 day .. 1 full night.
    pub fn night_k(&self) -> f32 {
        night_at(self.hour())
    }
    /// How dark it is, between ticks (for drawing).
    pub fn clock_night(&self, alpha: f32) -> f32 {
        night_at(self.hour_at(alpha))
    }
    /// Fully dark (the hours the serpent hunts).
    pub fn is_night(&self) -> bool {
        self.night_k() > 0.8
    }
    /// Wind the clock on (never back) to the next time it's `hour` o'clock.
    pub fn skip_to_hour(&mut self, hour: f32) {
        let now = self.hour();
        let ahead = (hour - now).rem_euclid(24.0);
        self.clock_shift += (ahead / 24.0 * DAY_TICKS as f32).round() as u64;
    }
}
