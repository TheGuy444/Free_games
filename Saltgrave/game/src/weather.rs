//! Weather in the simulation: the storm that crosses the Deep, the perpetual Storm Wall at
//! the world's edge, drifting fog banks, and what wind and weather do to ships' rigs and hulls.
//! (The wind and the sea state themselves live in `sea`; how weather looks is
//! `render::weather`.)
//!
//! Everything here runs on server ticks and is deterministic from the world seed.

use crate::damage::{DamageSource, Hit};
use crate::ship::{Faction, TILE};
use crate::terrain::MAP;
use crate::world::{MsgKind, World};
use sg_engine::math::{smoothstep, v2, Dir8, Vec2};

#[derive(Clone, Debug)]
pub struct FogBank {
    pub pos: Vec2,
    pub r: f32,
    /// Fog that sits over an uncharted archipelago until its wave opens. Doesn't drift.
    pub wave: Option<u8>,
}

#[derive(Clone, Debug)]
pub struct Storm {
    pub pos: Vec2,
    pub vel: Vec2,
    pub r: f32,
}

impl World {
    pub fn fog_at(&self, p: Vec2) -> f32 {
        let mut d: f32 = 0.0;
        for f in &self.fog {
            let dist = f.pos.dist(p);
            d = d.max(1.0 - smoothstep(f.r * 0.45, f.r, dist));
        }
        d
    }

    pub fn in_storm(&self, p: Vec2) -> bool {
        self.storm.pos.dist(p) < self.storm.r || self.at_storm_wall(p)
    }

    /// Within the perpetual storm at the edge of the world.
    pub fn at_storm_wall(&self, p: Vec2) -> bool {
        p.dist(self.terrain.center()) > self.terrain.atlas.spec.wall_r - 7.0
    }

    /// Debug: bring the storm's heart right over `p` and hold it there a while.
    pub fn bring_storm_to(&mut self, p: Vec2) {
        self.storm.pos = p;
        self.storm.vel = v2(0.0, 0.0);
        self.sea.storm = (self.storm.pos, self.storm.r);
    }

    /// Debug: send the storm off over the far edge of the map.
    pub fn clear_storm(&mut self) {
        let m = MAP as f32;
        self.storm.pos = v2(m + 14.0, m * 0.5);
        self.storm.vel = v2(-0.15, 0.0);
        self.sea.storm = (self.storm.pos, self.storm.r);
    }

    pub(crate) fn environment(&mut self) {
        self.sea.storm = (self.storm.pos, self.storm.r);
        self.freak_tick();
        if let Some(m) = self.sea.tick(&mut self.weather_rng) {
            self.msg(m, MsgKind::Info);
        }
        self.weather_on_rigs();
        let drift = self.sea.wind.vec() * 0.02;
        for f in self.fog.iter_mut().filter(|f| f.wave.is_none()) {
            f.pos += drift;
            if f.pos.x < 0.0 || f.pos.y < 0.0 || f.pos.x > MAP as f32 || f.pos.y > MAP as f32 {
                f.pos = v2(MAP as f32 - f.pos.x.clamp(0.0, MAP as f32), MAP as f32 - f.pos.y.clamp(0.0, MAP as f32));
            }
        }
        // keep fog out of Crown waters
        let terrain = &self.terrain;
        for f in self.fog.iter_mut().filter(|f| f.wave.is_none()) {
            if terrain.sd_at(f.pos) < 10.0 {
                f.pos += (f.pos - terrain.center()).norm() * 0.2;
            }
        }
    }

    pub(crate) fn storm_tick(&mut self) {
        self.storm.pos += self.storm.vel;
        let m = MAP as f32;
        if self.storm.pos.x < -15.0 || self.storm.pos.y > m + 15.0 || self.storm.pos.x > m + 15.0 || self.storm.pos.y < -15.0 {
            self.storm.pos = v2(m + 10.0, self.weather_rng.range_f(m * 0.3, m * 0.7));
            self.storm.vel = v2(-self.weather_rng.range_f(0.12, 0.22), self.weather_rng.range_f(-0.12, 0.2));
        }
        for i in 0..self.ships.len() {
            let c = self.ships[i].center();
            if !self.in_storm(c) || !self.ships[i].alive || self.ships[i].faction == Faction::Crown {
                continue;
            }
            // canvas set in a storm tears; furled sails mostly survive
            let p_tear = [0.08, 0.2, 0.4][self.ships[i].sail.min(2) as usize];
            if self.weather_rng.chance(p_tear) {
                self.apply_damage(i, Hit::new(DamageSource::Storm).sails(1.2));
            }
            if self.weather_rng.chance(0.12) {
                self.apply_damage(i, Hit::new(DamageSource::Storm).hull(1.0));
                if self.ships[i].hull_hp <= 0.0 {
                    self.begin_sinking(i);
                }
            }
            // storms scatter fleets
            if self.weather_rng.chance(0.18) && self.ships[i].boarding.is_none() {
                let d = Dir8(self.weather_rng.range_i(0, 7) as u8);
                let (dx, dy) = d.delta();
                for _ in 0..(1.0 / TILE) as i32 {
                    let s = &self.ships[i];
                    let np = (s.pos.0 + dx, s.pos.1 + dy);
                    if !self.fits(s.kind, np, s.facing) || self.blocked(s.id, s.kind, np, s.facing) {
                        break;
                    }
                    self.ships[i].pos = np;
                }
            }
            if self.ships[i].id == self.player && self.tick % 25 == 0 {
                let m = if self.ships[i].sail > 0 {
                    "The storm tears at your rigging! Shorten sail [S]."
                } else {
                    "The storm batters your hull. Sails furled, riding it out."
                };
                self.msg(m, MsgKind::Bad);
            }
        }
    }

    /// Strong gusts on full canvas tear sails (outside storms, which do their own damage).
    fn weather_on_rigs(&mut self) {
        for i in 0..self.ships.len() {
            let s = &self.ships[i];
            if !s.alive || s.sail < 2 || s.is_longboat() || s.faction == Faction::Crown {
                continue;
            }
            let c = s.center();
            if self.in_storm(c) {
                continue;
            }
            let f = self.sea.force_at(c);
            if f <= 6.8 {
                continue;
            }
            if self.weather_rng.chance(0.25) {
                self.apply_damage(i, Hit::new(DamageSource::Storm).sails(0.6 * (f - 6.8)));
            }
            if self.ships[i].id == self.player && self.tick % 20 == 0 {
                self.msg(format!("Gusting force {:.0} — full canvas will tear. Shorten sail [S].", f), MsgKind::Warn);
            }
        }
    }
}
