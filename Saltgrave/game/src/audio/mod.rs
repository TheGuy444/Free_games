//! The game's sound: what the world sounds like, made in code by `sg_engine::audio`.
//!
//! The director turns what happens into mixer commands and queues them; the platform layer
//! takes them (`Game::take_sounds`) and plays them. Nothing here touches a sound device, so it
//! runs the same headless, and the simulation never knows it's being listened to.
//!
//! Two sources feed it:
//! - the world's `Event`s each tick (cannon, shot striking, splashes, wreckage, boulders,
//!   boarding steel, flares, ships going down, the ghost ship's horns, level-ups), and
//! - a look at the world each frame: the wind and swell where you are, rain under the storm,
//!   the roar of a whirlpool, thunder after the lightning, the ship's bell on the hour, and the
//!   moments monsters rise, rear, wake, take hurt and die.
//!
//! Sounds are placed by the camera: quieter and duller with distance, panned by bearing, and
//! sent to the echo when far off over the water. Under water everything goes thick and low.
//!
//! Beyond the world, the client tells it what the captain does (`cue`, see [`cues`]): footsteps,
//! tools, weapons, the menus. [`scene`] watches your ship, the water, the beasts, the sea life
//! and the places you're in; [`music`] makes up the score.
//!
//! Everything plays on one of four [`Bus`]es, each with its own volume in the settings (and
//! the master over them all): effects, ambience, music and the interface.
//!
//! To add a sound: a recipe function (layers of tones and noise), then call `play` from
//! `event` (for a world `Event`), from `scene` (for something you can see in the world's
//! state), or add a [`Cue`] for something the client does.

pub mod creatures;
mod cues;
pub mod music;
pub mod scene;

pub use cues::{Cue, Pick, Surface, Weapon};

use crate::events::Event;
use crate::gunnery::ImpactKind;
use crate::settings::Settings;
use crate::world::{PlayerState, World};
use sg_engine::audio::{BedTarget, Cmd, Layer, Sound, Wave};
use sg_engine::math::{v2, Vec2};
use sg_engine::Rng;

/// The beds, by mixer slot.
pub const BED_WIND: usize = 0;
pub const BED_SURF: usize = 1;
pub const BED_RAIN: usize = 2;
pub const BED_ROAR: usize = 3;
/// The bustle of a Crown harbour.
pub const BED_TOWN: usize = 4;
/// The water rushing past your hull, louder the faster she goes.
pub const BED_WAKE: usize = 5;

/// The volume sliders: every sound plays on one (the master is over them all).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bus {
    /// Guns, monsters, beasts, tools, footsteps: things that happen.
    Effects,
    /// The beds, and the incidental life of a place: birds, gulls, creaking timbers.
    Ambience,
    /// The score.
    Music,
    /// Menus, trades, the log's blips.
    Interface,
}

/// The most commands held for the platform layer (older ones are dropped).
const MAX_QUEUED: usize = 256;

/// How the director hears: where the ears are and which way is right.
#[derive(Clone, Copy, Debug)]
pub struct Listener {
    pub pos: Vec2,
    pub right: Vec2,
}

impl Default for Listener {
    fn default() -> Self {
        Listener { pos: v2(0.0, 0.0), right: v2(1.0, 0.0) }
    }
}

/// Distances (world units) a sound carries: full strength within `near`, half at `near * 2`.
const NEAR_GUN: f32 = 10.0;
const NEAR_HORN: f32 = 45.0;
const NEAR_SMALL: f32 = 6.0;
const NEAR_MONSTER: f32 = 18.0;

/// What the director remembers of the world between frames, to hear things change.
#[derive(Clone, Debug, Default)]
struct Seen {
    kraken: Option<(bool, f32)>,
    serpent: Option<(u8, f32)>,
    cyclops: Option<(bool, f32)>,
    megalodon: Option<(u8, f32)>,
    ghost_shown: bool,
    bell_hour: Option<i32>,
    flash: bool,
    rogues: usize,
    squalls: usize,
}

pub struct SoundDirector {
    queue: Vec<Cmd>,
    rng: Rng,
    seen: Seen,
    /// Muzzle flashes this tick: a broadside is one rolling sound, not forty.
    guns: Vec<Vec2>,
    pub listener: Listener,
    /// Volumes from the settings (master folded in).
    fx: f32,
    amb: f32,
    music_vol: f32,
    ui: f32,
    /// Ears under water.
    under: bool,
    /// Seconds of play heard (`advance`): what the timed sounds and the music keep time by.
    /// Nothing timed plays until the clock has started.
    clock: f32,
    /// On the title screen (the title's own music).
    pub title: bool,
    /// How much you're in a Crown harbour (0..1), from the last frame.
    town: f32,
    ears: scene::Ears,
    composer: music::Composer,
}

impl Default for SoundDirector {
    fn default() -> Self {
        SoundDirector::new()
    }
}

impl SoundDirector {
    pub fn new() -> SoundDirector {
        SoundDirector {
            queue: Vec::new(),
            rng: Rng::new(0x5a17_9a7e),
            seen: Seen::default(),
            guns: Vec::new(),
            listener: Listener::default(),
            fx: 0.8,
            amb: 0.8,
            music_vol: 0.56,
            ui: 0.64,
            under: false,
            clock: 0.0,
            title: false,
            town: 0.0,
            ears: scene::Ears::default(),
            composer: music::Composer::default(),
        }
    }

    /// Take the volumes from the settings.
    pub fn set_volumes(&mut self, s: &Settings) {
        self.fx = s.master_volume * s.effects_volume;
        self.amb = s.master_volume * s.ambience_volume;
        self.music_vol = s.master_volume * s.music_volume;
        self.ui = s.master_volume * s.interface_volume;
    }

    /// The volume a bus plays at now (master folded in).
    pub fn volume(&self, bus: Bus) -> f32 {
        match bus {
            Bus::Effects => self.fx,
            Bus::Ambience => self.amb,
            Bus::Music => self.music_vol,
            Bus::Interface => self.ui,
        }
    }

    /// Time passing (seconds, real time, paused or not): call once a frame.
    pub fn advance(&mut self, dt: f32) {
        self.clock += dt.clamp(0.0, 0.25);
    }

    /// Something the captain did, or the interface, at a place (`None`: in your ears).
    pub fn cue(&mut self, c: Cue, at: Option<Vec2>) {
        let s = c.sound(&mut self.rng);
        self.play_on(c.bus(), s, at, NEAR_SMALL);
    }

    /// Everything queued since the last call.
    pub fn take(&mut self) -> Vec<Cmd> {
        std::mem::take(&mut self.queue)
    }

    /// Queue an effect at a place in the world (`None`: in your ears, like a level-up).
    pub fn play(&mut self, s: Sound, at: Option<Vec2>, near: f32) {
        self.play_on(Bus::Effects, s, at, near);
    }

    /// Queue a sound on a bus, at a place in the world (`None`: in your ears). Music and the
    /// interface are never placed or muffled.
    pub fn play_on(&mut self, bus: Bus, mut s: Sound, at: Option<Vec2>, near: f32) {
        let placed = matches!(bus, Bus::Effects | Bus::Ambience);
        let at = at.filter(|_| placed);
        if let Some(p) = at {
            let d = p - self.listener.pos;
            let dist = d.len();
            let k = 1.0 / (1.0 + (dist / near).powi(2));
            s.gain *= k;
            s.muffle *= (1.0 / (1.0 + dist / (near * 3.0))).max(0.08);
            if dist > 0.5 {
                s.pan = (d.norm().dot(self.listener.right) * 0.8).clamp(-1.0, 1.0);
            }
            s.echo = (s.echo + (dist / (near * 4.0)).min(0.5)).min(0.8);
        }
        if self.under && placed {
            s.muffle *= 0.12;
            s.gain *= 0.7;
        }
        s.gain *= self.volume(bus);
        if s.gain > 1e-3 {
            // nobody may be taking these (a headless run): keep only the newest
            if self.queue.len() >= MAX_QUEUED {
                self.queue.remove(0);
            }
            self.queue.push(Cmd::Play(s));
        }
    }

    /// The world's events for a tick.
    pub fn events(&mut self, events: &[Event]) {
        for e in events {
            self.event(e);
        }
        // the guns of a tick, as one broadside: a shot for each up to six, ragged in time
        let guns = std::mem::take(&mut self.guns);
        if !guns.is_empty() {
            let shots = guns.len().min(6);
            let mid = guns.iter().fold(v2(0.0, 0.0), |a, p| a + *p) * (1.0 / guns.len() as f32);
            for i in 0..shots {
                let p = guns[i * guns.len() / shots];
                let mut s = cannon(&mut self.rng);
                s.delay = if i == 0 { 0.0 } else { self.rng.range_f(0.03, 0.22) * i as f32 };
                s.gain *= if shots > 1 { 0.75 } else { 1.0 };
                self.play(s, Some(p), NEAR_GUN);
            }
            if guns.len() > 3 {
                // the roll of a full broadside under it
                self.play(rumble(0.5, 1.6), Some(mid), NEAR_GUN);
            }
        }
    }

    fn event(&mut self, e: &Event) {
        match e {
            Event::Muzzle { pos, .. } => self.guns.push(*pos),
            Event::Impact { pos, kind, delay, .. } => {
                let p = pos.xy();
                let mut s = match kind {
                    ImpactKind::Water | ImpactKind::Skip => splash(&mut self.rng, 0.5),
                    ImpactKind::Land => thud(0.6, false),
                    ImpactKind::Hit(_) => timber(&mut self.rng, 0.9),
                    ImpactKind::Glance => glance(),
                    ImpactKind::Ghost => ghost_burst(),
                };
                s.delay += delay;
                self.play(s, Some(p), NEAR_GUN);
            }
            Event::Splash { pos } => {
                let s = splash(&mut self.rng, 0.6);
                self.play(s, Some(*pos), NEAR_SMALL);
            }
            Event::Wreckage { pos, size } => {
                let s = timber(&mut self.rng, (0.6 + 0.4 * size).min(1.4));
                self.play(s, Some(pos.xy()), NEAR_GUN);
            }
            Event::Smash { pos, size, wood } => {
                let mut s = thud((0.5 + 0.5 * size).min(1.3), *wood);
                if *wood {
                    s.layers.extend(timber(&mut self.rng, 0.6).layers);
                }
                self.play(s, Some(pos.xy()), NEAR_MONSTER);
            }
            Event::Clash { pos } => {
                let s = clash(&mut self.rng);
                self.play(s, Some(*pos), NEAR_SMALL);
            }
            Event::Flare { pos } => self.play(flare(), Some(*pos), NEAR_GUN),
            Event::Sunk { pos } => self.play(sinking(), Some(*pos), NEAR_GUN * 1.5),
            Event::Horn { pos } => self.play(ghost_horn(), Some(*pos), NEAR_HORN),
            Event::LevelUp(..) => self.play(chime(), None, 1.0),
            Event::KnockedOut => self.play(thud(0.8, false), None, 1.0),
            _ => {}
        }
    }

    /// Once a frame: the beds, and anything you hear by watching the world change.
    /// `flash` is whether the lightning is lit this frame, `paused` dims the ambience.
    pub fn frame(&mut self, w: &World, listener: Listener, flash: bool, paused: bool) {
        self.listener = listener;
        self.under = w.diver.under;
        let at = listener.pos;
        let sea = &w.sea;
        // --- beds
        let force = sea.force_at(at).clamp(0.0, 12.0);
        let storm = storminess(w, at);
        let ashore = matches!(w.pstate, PlayerState::Ashore(_) | PlayerState::Docked(_)) && !w.diver.swimming;
        let amb = self.amb * if paused { 0.35 } else { 1.0 };
        let under = self.under;
        let mute = |g: f32| if under { g * 0.25 } else { g };
        let wind = BedTarget {
            gain: mute(amb * (0.04 + 0.022 * force + 0.12 * storm)),
            cutoff: if under { 120.0 } else { 260.0 + 70.0 * force + 500.0 * storm },
            swell: 0.0,
            swell_hz: 0.1,
            gust: (0.15 + force / 14.0 + storm * 0.4).min(1.0),
        };
        let surf = BedTarget {
            gain: amb
                * if under {
                    0.22
                } else if ashore {
                    0.09
                } else {
                    0.11 + 0.012 * force
                },
            cutoff: if under { 160.0 } else { 520.0 + 40.0 * force },
            swell: if under { 0.3 } else { 0.75 },
            swell_hz: 0.09 + 0.004 * force,
            gust: 0.1,
        };
        let rain = BedTarget { gain: mute(amb * 0.16 * storm), cutoff: 5200.0, swell: 0.0, swell_hz: 0.1, gust: 0.25 };
        // a whirlpool's roar, nearest first
        let wp = sea.freaks.whirlpools.iter().map(|p| (1.0 - (p.pos.dist(at) - p.r) / 30.0).clamp(0.0, 1.0)).fold(0.0, f32::max);
        let roar = BedTarget { gain: mute(amb * (0.3 * wp + 0.08 * storm)), cutoff: 140.0 + 120.0 * wp, swell: 0.4, swell_hz: 0.23, gust: 0.4 };
        // a harbour's bustle: voices, carts, work, all run together into a low murmur
        let town = BedTarget { gain: mute(amb * 0.07 * self.town), cutoff: 650.0, swell: 0.3, swell_hz: 0.13, gust: 0.6 };
        // the water rushing past her, when you're aboard and under way
        let speed = match w.pstate {
            PlayerState::Sailing if !w.diver.swimming => w.player_ship().map(|s| s.speed_now).unwrap_or(0.0).clamp(0.0, 2.0),
            _ => 0.0,
        };
        let wake = BedTarget { gain: mute(amb * 0.09 * speed), cutoff: 600.0 + 900.0 * speed, swell: 0.35, swell_hz: 0.25, gust: 0.3 };
        // only the newest bed levels matter
        self.queue.retain(|c| !matches!(c, Cmd::Bed(..)));
        for (i, t) in [(BED_WIND, wind), (BED_SURF, surf), (BED_RAIN, rain), (BED_ROAR, roar), (BED_TOWN, town), (BED_WAKE, wake)] {
            self.queue.push(Cmd::Bed(i, t));
        }
        if paused {
            self.music(w);
            return;
        }
        // --- thunder after each flash, the nearer the storm the sooner and sharper
        if flash && !self.seen.flash && storm > 0.05 {
            let mut s = thunder(storm);
            s.delay = (1.0 - storm) * 2.5 + self.rng.range_f(0.2, 0.9);
            self.play(s, None, 1.0);
        }
        self.seen.flash = flash;
        // --- the ship's bell at sea, every second hour: two, four, six, then eight bells as
        // the watch runs out (a game hour is a minute at the table, so not too often)
        let hour = w.hour().floor() as i32;
        if w.pstate == PlayerState::Sailing && !self.under {
            if self.seen.bell_hour.is_some_and(|h| h != hour) && hour % 2 == 0 {
                let strikes = ((hour / 2).rem_euclid(4) as usize + 1) * 2;
                let s = bell(strikes);
                let p = w.player_ship().map(|s| s.center());
                self.play(s, p, NEAR_GUN);
            }
            self.seen.bell_hour = Some(hour);
        } else {
            self.seen.bell_hour = None;
        }
        // --- freak weather coming on
        let fr = &sea.freaks;
        if fr.rogues.len() > self.seen.rogues {
            self.play(rumble(0.8, 4.0), None, 1.0);
        }
        if fr.squalls.len() > self.seen.squalls {
            self.play(gust_rise(), None, 1.0);
        }
        self.seen.rogues = fr.rogues.len();
        self.seen.squalls = fr.squalls.len();
        // --- monsters
        self.monsters(w);
        // --- everything else heard by watching: your ship, the water, life, places
        if !self.title {
            self.scene(w);
        }
        self.music(w);
    }

    /// The score: a phrase when one's due, in the mood of the moment.
    fn music(&mut self, w: &World) {
        if self.clock <= 0.0 {
            return;
        }
        let mood = self.mood(w);
        if let Some(s) = self.composer.tick(self.clock, mood) {
            self.play_on(Bus::Music, s, None, 1.0);
        }
    }

    fn monsters(&mut self, w: &World) {
        use crate::kraken::Phase as K;
        use crate::monsters::serpent::Phase as S;
        // the kraken: rising, hurt, dying
        let kraken = w.kraken.as_ref().map(|k| (matches!(k.phase, K::Dying(_)), k.hp));
        let kpos = w.kraken.as_ref().map(|k| k.at);
        match (self.seen.kraken, kraken) {
            (None, Some(_)) => self.play(kraken_rising(), kpos, NEAR_MONSTER),
            (Some((false, _)), Some((true, _))) => self.play(death_groan(55.0), kpos, NEAR_MONSTER),
            (Some((_, hp0)), Some((false, hp))) if hp < hp0 - 0.5 => self.play(groan(70.0, 0.5), kpos, NEAR_MONSTER),
            _ => {}
        }
        self.seen.kraken = kraken;
        // the serpent: surfacing hiss, rearing screech, the strike, hurt, dying
        let code = |p: &S| match p {
            S::Surfacing(_) => 0u8,
            S::Stalking(_) => 1,
            S::Rearing(_) => 2,
            S::Striking(_) => 3,
            S::Sounding(_) => 4,
            S::Running(_) => 5,
            S::Fleeing(_) => 6,
            S::Dying(_) => 7,
        };
        let serpent = w.serpent.as_ref().map(|s| (code(&s.phase), s.hp));
        let spos = w.serpent.as_ref().map(|s| s.pos);
        if let Some((ph, hp)) = serpent {
            let was = self.seen.serpent;
            if was.map(|s| s.0) != Some(ph) {
                match ph {
                    0 | 5 => self.play(hiss(0.6), spos, NEAR_MONSTER),
                    2 => self.play(screech(), spos, NEAR_MONSTER),
                    3 => self.play(hiss(1.0), spos, NEAR_MONSTER),
                    4 => self.play(splash_big(), spos, NEAR_MONSTER),
                    7 => self.play(death_groan(160.0), spos, NEAR_MONSTER),
                    _ => {}
                }
            } else if was.is_some_and(|s| hp < s.1 - 0.5) {
                self.play(screech_short(), spos, NEAR_MONSTER);
            }
        }
        self.seen.serpent = serpent;
        // the Cyclops: it wakes with a roar, bellows when struck, and falls
        let cy = w.giants.cyclops.as_ref().map(|c| (c.dead(), c.hp));
        let cpos = w.giants.cyclops.as_ref().map(|c| c.pos);
        match (self.seen.cyclops, cy) {
            (None, Some(_)) => self.play(roar(1.0), cpos, NEAR_MONSTER),
            (Some((false, _)), Some((true, _))) => self.play(death_groan(65.0), cpos, NEAR_MONSTER),
            (Some((_, h0)), Some((false, h))) if h < h0 - 0.5 => self.play(roar(0.5), cpos, NEAR_MONSTER),
            _ => {}
        }
        self.seen.cyclops = cy;
        // the Megalodon: a shark makes no sound of its own, so it's all water. A deep pulse
        // as the fin breaks the surface, a surge as it rushes in, the breach and the crunch
        // of timber, a thrash when it's hurt, the sea closing over it as it goes down.
        use crate::monsters::megalodon::Phase as M;
        let mcode = |p: &M| match p {
            M::Rising(_) => 0u8,
            M::Roaming => 1,
            M::Feeding(_) => 2,
            M::Stalking(_) => 3,
            M::Charging(_) => 4,
            M::Striking(_) => 5,
            M::Sounding(_) => 6,
            M::Leaving(_) => 7,
            M::Dying(_) => 8,
        };
        let meg = w.megs.beast.as_ref().map(|m| (mcode(&m.phase), m.hp));
        let mpos = w.megs.beast.as_ref().map(|m| m.pos);
        if let Some((ph, hp)) = meg {
            let was = self.seen.megalodon;
            if was.map(|m| m.0) != Some(ph) {
                match ph {
                    0 => self.play(meg_rising(), mpos, NEAR_MONSTER),
                    4 => self.play(meg_charge(), mpos, NEAR_MONSTER),
                    5 => {
                        self.play(splash_big(), mpos, NEAR_MONSTER);
                        let t = timber(&mut self.rng, 1.3);
                        self.play(t, mpos, NEAR_MONSTER);
                    }
                    6 | 7 => self.play(splash_big(), mpos, NEAR_MONSTER),
                    8 => self.play(sinking(), mpos, NEAR_MONSTER),
                    _ => {}
                }
            } else if was.is_some_and(|m| hp < m.1 - 0.5) {
                let t = splash(&mut self.rng, 1.0);
                self.play(t, mpos, NEAR_MONSTER);
            }
        }
        self.seen.megalodon = meg;
        // the ghost ship taking shape out of the mist
        let shown = w.ghost.ship.as_ref().is_some_and(|g| !matches!(g.phase, crate::monsters::ghost_ship::Phase::Horns(_)));
        if shown && !self.seen.ghost_shown {
            let p = w.ghost.ship.as_ref().map(|g| g.pos);
            self.play(ghost_rise(), p, NEAR_HORN);
        }
        self.seen.ghost_shown = shown;
    }
}

/// How deep in weather the listener is (0..1): the storm, the Storm Wall, a squall.
pub fn storminess(w: &World, at: Vec2) -> f32 {
    let d = at.dist(w.storm.pos);
    let k = 1.0 - ((d - (w.storm.r - 4.0)) / 14.0).clamp(0.0, 1.0);
    let k = k * k * (3.0 - 2.0 * k);
    let squall = w.sea.freaks.squall_k(at, w.tick as f32) * 0.75;
    k.max(w.sea.storm_k(at)).max(squall).clamp(0.0, 1.0)
}

// ---------------------------------------------------------------------------------------------
// Recipes. Each is a few layers of tone and filtered noise; gains are about 1 for a loud sound
// close by. They're public so a headless tool (or a test) can render any of them.

/// One gun: the crack, the boom, and the low thump in your chest.
pub fn cannon(rng: &mut Rng) -> Sound {
    let k = rng.range_f(0.9, 1.1);
    let mut s = Sound::new(vec![
        Layer::noise(0.9, 3800.0 * k, 0.09),
        Layer::noise(1.1, 700.0 * k, 0.75).env(0.002, 0.03, 0.75),
        Layer::new(Wave::Sine, 62.0 * k, 0.9, 0.45).glide(34.0),
        Layer::noise(0.35, 240.0, 1.4).env(0.02, 0.1, 1.4),
    ]);
    s.echo = 0.25;
    s
}

/// A long low roll: a broadside's tail, a rogue wave's roar coming (`len` seconds).
pub fn rumble(gain: f32, len: f32) -> Sound {
    let mut s = Sound::new(vec![
        Layer::noise(1.0, 160.0, len * 0.6).env(len * 0.25, len * 0.15, len * 0.6),
        Layer::new(Wave::Sine, 38.0, 0.4, len * 0.5).env(len * 0.3, 0.0, len * 0.5),
    ]);
    s.gain = gain;
    s
}

/// Shot or something smaller going into the sea.
pub fn splash(rng: &mut Rng, gain: f32) -> Sound {
    let k = rng.range_f(0.85, 1.15);
    let mut s = Sound::new(vec![
        Layer::noise(0.8, 2600.0 * k, 0.45).env(0.01, 0.02, 0.45),
        Layer::noise(0.6, 900.0 * k, 0.7).env(0.03, 0.05, 0.7),
        Layer::new(Wave::Sine, 420.0 * k, 0.12, 0.12).glide(160.0),
    ]);
    s.gain = gain;
    s
}

/// Something big going under: the serpent sounding.
pub fn splash_big() -> Sound {
    Sound::new(vec![Layer::noise(1.0, 1400.0, 1.4).env(0.05, 0.2, 1.4), Layer::noise(0.6, 300.0, 1.8).env(0.1, 0.2, 1.8)])
}

/// Shot striking timber: a hard knock and splinters.
pub fn timber(rng: &mut Rng, gain: f32) -> Sound {
    let k = rng.range_f(0.85, 1.15);
    let mut s = Sound::new(vec![
        Layer::new(Wave::Triangle, 150.0 * k, 0.9, 0.16).glide(70.0),
        Layer::noise(0.9, 2200.0 * k, 0.12),
        Layer::noise(0.4, 5000.0, 0.05).at(0.03),
        Layer::noise(0.35, 3200.0, 0.06).at(0.08),
    ]);
    s.gain = gain;
    s
}

/// Something heavy hitting the ground (`wood`: a tree).
pub fn thud(gain: f32, wood: bool) -> Sound {
    let mut s =
        Sound::new(vec![Layer::new(Wave::Sine, 55.0, 1.0, 0.5).glide(30.0), Layer::noise(0.8, if wood { 900.0 } else { 450.0 }, 0.7).env(0.004, 0.04, 0.7)]);
    s.gain = gain;
    s
}

/// A ball glancing off a hull it can't harm.
pub fn glance() -> Sound {
    Sound::new(vec![Layer::new(Wave::Triangle, 720.0, 0.4, 0.25).glide(540.0), Layer::noise(0.3, 3000.0, 0.05)])
}

/// A ghost round bursting into cold mist.
pub fn ghost_burst() -> Sound {
    let mut s = Sound::new(vec![Layer::noise(0.6, 1800.0, 0.9).env(0.02, 0.05, 0.9), Layer::new(Wave::Sine, 880.0, 0.25, 1.0).glide(220.0).vib(6.0, 0.02)]);
    s.echo = 0.5;
    s
}

/// Steel on steel at the rail.
pub fn clash(rng: &mut Rng) -> Sound {
    let f = rng.range_f(1700.0, 2300.0);
    Sound::new(vec![Layer::new(Wave::Square, f, 0.22, 0.28).lp(6000.0), Layer::new(Wave::Sine, f * 1.47, 0.25, 0.35), Layer::noise(0.5, 6000.0, 0.04)])
}

/// A flare going up.
pub fn flare() -> Sound {
    Sound::new(vec![Layer::noise(0.5, 2500.0, 0.6).env(0.15, 0.2, 0.6), Layer::new(Wave::Sine, 300.0, 0.15, 0.8).env(0.1, 0.1, 0.8).glide(1400.0)])
}

/// A ship going down: groaning timber and the sea closing over her.
pub fn sinking() -> Sound {
    let mut s = Sound::new(vec![
        Layer::new(Wave::Saw, 70.0, 0.25, 2.4).lp(300.0).glide(48.0).env(0.4, 0.5, 2.4).vib(0.7, 0.03),
        Layer::noise(0.9, 500.0, 3.0).env(0.6, 0.6, 3.0),
        Layer::noise(0.4, 1600.0, 1.2).at(1.4),
    ]);
    s.echo = 0.2;
    s
}

/// The ghost ship's horn: two long, low, beating saw tones and a fifth over them, swelling
/// and dying away, with the echo coming back off the water.
pub fn ghost_horn() -> Sound {
    let mut s = Sound::new(vec![
        Layer::new(Wave::Saw, 73.0, 0.55, 2.2).env(1.1, 2.2, 2.2).lp(480.0).vib(0.25, 0.006),
        Layer::new(Wave::Saw, 73.7, 0.5, 2.2).env(1.2, 2.1, 2.2).lp(460.0),
        Layer::new(Wave::Saw, 109.5, 0.28, 2.0).env(1.5, 1.8, 2.0).lp(520.0).vib(0.31, 0.008),
        Layer::new(Wave::Sine, 36.5, 0.4, 2.4).env(1.4, 2.0, 2.4),
    ]);
    s.gain = 1.1;
    s.echo = 0.55;
    s
}

/// The ghost ship coming out of the mist: a cold breath and a high thin tone.
pub fn ghost_rise() -> Sound {
    let mut s = Sound::new(vec![
        Layer::noise(0.5, 900.0, 3.0).env(2.0, 0.5, 3.0),
        Layer::new(Wave::Sine, 660.0, 0.12, 3.0).env(1.5, 1.0, 3.0).vib(4.0, 0.01).glide(620.0),
    ]);
    s.echo = 0.6;
    s
}

/// The ship's bell: `strikes` strokes in pairs, as the watch is rung.
pub fn bell(strikes: usize) -> Sound {
    let mut layers = Vec::new();
    for i in 0..strikes {
        let t = (i / 2) as f32 * 1.2 + (i % 2) as f32 * 0.38;
        // a bell's partials sit off the harmonic series: that's what makes it a bell
        layers.push(Layer::new(Wave::Sine, 830.0, 0.5, 2.4).at(t));
        layers.push(Layer::new(Wave::Sine, 830.0 * 2.76, 0.18, 1.0).at(t));
        layers.push(Layer::new(Wave::Sine, 830.0 * 5.40, 0.08, 0.4).at(t));
        layers.push(Layer::new(Wave::Sine, 830.0 * 0.5, 0.2, 2.8).at(t));
    }
    let mut s = Sound::new(layers);
    s.gain = 0.5;
    s.echo = 0.2;
    s
}

/// A level-up: a quick rising chime.
pub fn chime() -> Sound {
    let notes = [523.25, 659.25, 783.99, 1046.5];
    let mut s = Sound::new(notes.iter().enumerate().map(|(i, &f)| Layer::new(Wave::Triangle, f, 0.35, 0.6).at(i as f32 * 0.08)).collect());
    s.gain = 0.45;
    s
}

/// Thunder: a crack when the storm is on you, then the long roll.
pub fn thunder(near: f32) -> Sound {
    let mut s = Sound::new(vec![
        Layer::noise(0.8 * near, 3200.0, 0.25).env(0.01, 0.05, 0.25),
        Layer::noise(1.1, 220.0 + 300.0 * near, 3.2).env(0.08, 0.5, 3.2),
        Layer::noise(0.6, 110.0, 4.0).env(0.4, 0.8, 4.0),
    ]);
    s.gain = 0.9 + 0.9 * near;
    s.echo = 0.15;
    s
}

/// The wind getting up as a squall comes down.
pub fn gust_rise() -> Sound {
    Sound::new(vec![Layer::noise(0.6, 900.0, 2.5).env(2.5, 1.0, 2.5)])
}

/// The Megalodon's fin breaking the surface: a slow deep pulse under a surge of water.
pub fn meg_rising() -> Sound {
    let mut s = Sound::new(vec![
        Layer::new(Wave::Sine, 46.0, 0.8, 0.6).env(0.05, 0.1, 0.6),
        Layer::new(Wave::Sine, 46.0, 0.8, 0.6).env(0.05, 0.1, 0.6).at(0.9),
        Layer::new(Wave::Sine, 46.0, 0.9, 0.9).env(0.05, 0.1, 0.9).at(1.6),
        Layer::noise(0.7, 900.0, 1.6).env(0.6, 0.6, 1.6).at(1.2),
    ]);
    s.echo = 0.3;
    s
}

/// The Megalodon rushing in just under the surface.
pub fn meg_charge() -> Sound {
    Sound::new(vec![Layer::noise(0.9, 700.0, 0.8).env(1.0, 0.3, 0.8), Layer::new(Wave::Sine, 60.0, 0.5, 0.8).env(1.0, 0.2, 0.8).glide(90.0)])
}

/// The kraken coming up: the sea heaving, a groan from far down, water pouring off its arms.
pub fn kraken_rising() -> Sound {
    let mut s = Sound::new(vec![
        Layer::new(Wave::Sine, 42.0, 0.9, 3.0).env(1.5, 1.0, 3.0).glide(28.0),
        Layer::noise(0.9, 260.0, 3.0).env(1.2, 1.2, 3.0),
        Layer::new(Wave::Saw, 58.0, 0.35, 2.5).env(1.0, 1.0, 2.5).lp(240.0).glide(44.0).vib(0.6, 0.04),
        Layer::noise(0.8, 1800.0, 2.0).env(0.3, 0.6, 2.0).at(1.8),
        Layer::noise(0.5, 2400.0, 1.5).env(0.2, 0.3, 1.5).at(2.6),
    ]);
    s.gain = 1.1;
    s.echo = 0.3;
    s
}

/// A beast's groan of pain (pitch in Hz).
pub fn groan(hz: f32, gain: f32) -> Sound {
    let mut s =
        Sound::new(vec![Layer::new(Wave::Saw, hz, 0.7, 0.8).env(0.08, 0.2, 0.8).lp(hz * 5.0).glide(hz * 0.8).vib(5.0, 0.03), Layer::noise(0.3, hz * 8.0, 0.6)]);
    s.gain = gain;
    s
}

/// A beast dying: a long groan falling away.
pub fn death_groan(hz: f32) -> Sound {
    let mut s = Sound::new(vec![
        Layer::new(Wave::Saw, hz, 0.7, 2.5).env(0.2, 0.6, 2.5).lp(hz * 6.0).glide(hz * 0.55).vib(3.0, 0.04),
        Layer::new(Wave::Saw, hz * 1.5, 0.25, 2.0).env(0.3, 0.4, 2.0).lp(hz * 6.0).glide(hz * 0.8),
        Layer::noise(0.4, hz * 6.0, 2.5).env(0.3, 0.5, 2.5),
    ]);
    s.echo = 0.3;
    s
}

/// The serpent's hiss.
pub fn hiss(gain: f32) -> Sound {
    let mut s = Sound::new(vec![Layer::noise(0.7, 7000.0, 1.0).env(0.1, 0.4, 1.0), Layer::noise(0.3, 2200.0, 0.8).env(0.15, 0.3, 0.8)]);
    s.gain = gain;
    s
}

/// The serpent rearing up: a rising scream.
pub fn screech() -> Sound {
    let mut s = Sound::new(vec![
        Layer::new(Wave::Saw, 380.0, 0.45, 0.9).env(0.15, 0.5, 0.9).glide(720.0).lp(2600.0).vib(9.0, 0.03),
        Layer::new(Wave::Saw, 571.0, 0.25, 0.8).env(0.2, 0.4, 0.8).glide(1080.0).lp(3000.0),
        Layer::noise(0.4, 6000.0, 1.0).env(0.1, 0.5, 1.0),
    ]);
    s.echo = 0.3;
    s
}

/// The serpent hurt.
pub fn screech_short() -> Sound {
    Sound::new(vec![Layer::new(Wave::Saw, 640.0, 0.4, 0.35).glide(420.0).lp(2800.0).vib(11.0, 0.04), Layer::noise(0.3, 5000.0, 0.3)])
}

/// The Cyclops's roar (`gain` 1 waking, less when it's struck).
pub fn roar(gain: f32) -> Sound {
    let mut s = Sound::new(vec![
        Layer::new(Wave::Saw, 92.0, 0.7, 1.4).env(0.2, 0.8, 1.4).lp(700.0).glide(74.0).vib(7.0, 0.05),
        Layer::new(Wave::Saw, 138.0, 0.35, 1.2).env(0.25, 0.7, 1.2).lp(900.0).glide(110.0).vib(6.3, 0.04),
        Layer::noise(0.5, 1200.0, 1.4).env(0.2, 0.8, 1.4),
    ]);
    s.gain = gain;
    s.echo = 0.25;
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_recipe_ends() {
        let mut r = Rng::new(1);
        for s in [cannon(&mut r), ghost_horn(), kraken_rising(), bell(8), thunder(1.0), roar(1.0), screech(), sinking()] {
            let l = s.length();
            assert!(l > 0.05 && l < 12.0, "{l}");
        }
    }
}
