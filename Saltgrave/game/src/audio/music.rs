//! The score: music made up as you play, from the same synth as everything else.
//!
//! The title has its own tune. In play, [`Composer`] listens for the [`Mood`] of where you are
//! and what's happening, and now and then plays a short phrase in that mood's mode and voice,
//! with long rests between, so the sea is heard more than the band. When something comes for
//! you the rests stop and a low, driving ostinato and drums take over until it's gone.
//!
//! All of it plays on the music bus (`Settings::music_volume`).

use sg_engine::audio::{Layer, Sound, Wave};
use sg_engine::Rng;

/// What the music should say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Title,
    /// Under way at sea, by day.
    Sea,
    /// At sea or ashore, at night.
    Night,
    /// In a Crown harbour: a jaunty dockside tune.
    Harbor,
    /// Ashore on a wild island.
    Island,
    /// Under the water.
    Deep,
    /// Something is coming for you: a monster, a boarding, beasts, mutiny.
    Danger,
}

impl Mood {
    pub const ALL: [Mood; 7] = [Mood::Title, Mood::Sea, Mood::Night, Mood::Harbor, Mood::Island, Mood::Deep, Mood::Danger];
}

/// Decides when the next phrase comes, and writes it.
#[derive(Clone, Debug)]
pub struct Composer {
    rng: Rng,
    mood: Option<Mood>,
    /// When (director clock, seconds) the next phrase starts.
    next_at: f32,
}

impl Default for Composer {
    fn default() -> Self {
        Composer { rng: Rng::new(0x6d75_7369), mood: None, next_at: 0.0 }
    }
}

/// A semitone above `root`.
fn note(root: f32, semis: i32) -> f32 {
    root * 2f32.powf(semis as f32 / 12.0)
}

impl Composer {
    /// The mood now, and the clock: a phrase to play if one's due.
    pub fn tick(&mut self, now: f32, mood: Mood) -> Option<Sound> {
        if self.mood != Some(mood) {
            let was = self.mood;
            self.mood = Some(mood);
            // danger comes in at once; anything else after a breath, and after danger a
            // longer one, so the fight's end is heard in the quiet
            let wait = match (was, mood) {
                (_, Mood::Danger) | (_, Mood::Title) => 0.3,
                (Some(Mood::Danger), _) => 8.0,
                (None, _) => 4.0,
                _ => 2.5,
            };
            self.next_at = now + wait;
        }
        if now < self.next_at {
            return None;
        }
        let s = phrase(mood, &mut self.rng);
        let len = s.length();
        let rest = match mood {
            Mood::Title => 3.0,
            // back to back while it lasts (a little overlap keeps the drive)
            Mood::Danger => -0.1,
            Mood::Harbor => self.rng.range_f(10.0, 22.0),
            _ => self.rng.range_f(18.0, 45.0),
        };
        self.next_at = now + len + rest;
        Some(s)
    }
}

/// One phrase in a mood: what the composer plays (public for the soundboard).
pub fn phrase(mood: Mood, rng: &mut Rng) -> Sound {
    let mut s = match mood {
        Mood::Title => title_theme(),
        Mood::Danger => danger(rng),
        Mood::Deep => deep(rng),
        _ => wander(mood, rng),
    };
    s.echo = s.echo.max(0.2);
    s.gain *= if mood == Mood::Harbor { 2.2 } else { 1.5 };
    s
}

/// The instruments.
fn fiddle(f: f32, t: f32, len: f32, g: f32) -> Layer {
    Layer::new(Wave::Saw, f, g, len * 0.5).env(0.06, len * 0.6, len * 0.5).lp(f * 3.5).vib(5.5, 0.006).at(t)
}
fn flute(f: f32, t: f32, len: f32, g: f32) -> Layer {
    Layer::new(Wave::Sine, f, g, len * 0.6).env(0.08, len * 0.5, len * 0.6).vib(4.5, 0.008).at(t)
}
fn pluck(f: f32, t: f32, g: f32) -> [Layer; 2] {
    [Layer::new(Wave::Saw, f, g, 0.5).env(0.003, 0.0, 0.5).lp(f * 4.0).at(t), Layer::new(Wave::Triangle, f * 2.0, g * 0.3, 0.25).at(t)]
}
fn marimba(f: f32, t: f32, g: f32) -> [Layer; 2] {
    [Layer::new(Wave::Sine, f, g, 0.6).at(t), Layer::new(Wave::Sine, f * 4.0, g * 0.15, 0.08).at(t)]
}
fn pad(f: f32, len: f32, g: f32) -> [Layer; 2] {
    [
        Layer::new(Wave::Saw, f, g, len * 0.4).env(len * 0.3, len * 0.3, len * 0.4).lp(f * 2.5),
        Layer::new(Wave::Saw, f * 1.4983, g * 0.6, len * 0.4).env(len * 0.35, len * 0.25, len * 0.4).lp(f * 3.0),
    ]
}
fn drum(t: f32, g: f32) -> [Layer; 2] {
    [Layer::new(Wave::Sine, 78.0, g, 0.25).glide(42.0).at(t), Layer::noise(g * 0.4, 500.0, 0.12).at(t)]
}

/// A tune made up on the spot: a walk round the mode, ending home.
fn wander(mood: Mood, rng: &mut Rng) -> Sound {
    // (root, mode, seconds a beat, notes)
    let (root, mode, beat, n): (f32, &[i32], f32, usize) = match mood {
        // D dorian, unhurried
        Mood::Sea => (293.66, &[0, 2, 3, 5, 7, 9, 10], 0.42, rng.range_i(7, 11) as usize),
        // A minor, slow and low
        Mood::Night => (220.0, &[0, 2, 3, 5, 7, 8, 10], 0.6, rng.range_i(5, 8) as usize),
        // G mixolydian, a dockside jig
        Mood::Harbor => (392.0, &[0, 2, 4, 5, 7, 9, 10], 0.22, rng.range_i(10, 16) as usize),
        // C major pentatonic, bright
        _ => (261.63, &[0, 2, 4, 7, 9], 0.3, rng.range_i(7, 12) as usize),
    };
    let deg = |i: i32| -> i32 {
        let m = mode.len() as i32;
        let oct = i.div_euclid(m);
        mode[i.rem_euclid(m) as usize] + 12 * oct
    };
    let mut layers = Vec::new();
    let mut t = 0.0;
    let mut d: i32 = if rng.chance(0.5) { 0 } else { 4 };
    let lens: &[f32] = if mood == Mood::Harbor { &[1.0, 1.0, 1.0, 2.0, 0.5] } else { &[1.0, 1.0, 2.0, 1.5, 0.5] };
    for i in 0..n {
        let last = i + 1 == n;
        let beats = if last { 3.0 } else { *rng.pick(lens) };
        let f = note(root, deg(d));
        let len = beats * beat;
        match mood {
            Mood::Sea => layers.push(fiddle(f, t, len, 0.3)),
            Mood::Night => layers.push(flute(f, t, len, 0.35)),
            Mood::Harbor => layers.extend(pluck(f, t, 0.3)),
            _ => layers.extend(marimba(f, t, 0.35)),
        }
        t += len;
        // mostly steps, now and then a leap; drift home toward the end
        let step = *rng.pick(&[-2, -1, -1, 1, 1, 2, 3, -3]);
        d = (d + step).clamp(-3, 9);
        if i + 2 == n {
            d = if rng.chance(0.6) { 0 } else { 4 };
        }
    }
    let total = t + 0.6;
    match mood {
        // a drone under the fiddle and the flute
        Mood::Sea | Mood::Night => layers.extend(pad(root / 4.0, total, 0.12)),
        // the jig's bass: root and fifth on the beat
        Mood::Harbor => {
            let mut b = 0.0;
            let mut up = false;
            while b < t {
                layers.extend(pluck(note(root / 4.0, if up { 7 } else { 0 }), b, 0.25));
                up = !up;
                b += beat * 3.0;
            }
        }
        _ => layers.extend(pad(root / 2.0, total, 0.06)),
    }
    let mut s = Sound::new(layers);
    s.gain = 0.3;
    s
}

/// Under water: slow sliding tones, far off.
fn deep(rng: &mut Rng) -> Sound {
    let mut layers = Vec::new();
    let mut t = 0.0;
    for _ in 0..rng.range_i(3, 5) {
        let f = note(110.0, *rng.pick(&[0, 3, 5, 7, 10, 12]));
        let len = rng.range_f(2.5, 4.0);
        layers.push(Layer::new(Wave::Sine, f, 0.4, len).env(len * 0.5, 0.0, len).glide(f * rng.range_f(0.97, 1.03)).at(t));
        layers.push(Layer::new(Wave::Sine, f * 2.0, 0.1, len).env(len * 0.5, 0.0, len).at(t + 0.1));
        t += len * 0.6;
    }
    let mut s = Sound::new(layers);
    s.gain = 0.3;
    s.echo = 0.6;
    s
}

/// Something's coming: a low ostinato in D phrygian over drums, two bars.
fn danger(rng: &mut Rng) -> Sound {
    let root = 73.42; // D2
    let beat = 0.2;
    let figures: [&[i32]; 3] = [&[0, 0, 1, 0, 0, 3, 1, 0], &[0, 0, 1, 0, 5, 3, 1, 0], &[0, 1, 0, 3, 0, 1, 7, 5]];
    let fig = *rng.pick(&figures);
    let mut layers = Vec::new();
    for bar in 0..2 {
        for (i, &semi) in fig.iter().enumerate() {
            let t = (bar * fig.len() + i) as f32 * beat;
            layers.push(Layer::new(Wave::Saw, note(root, semi), 0.45, beat * 0.9).env(0.005, beat * 0.3, beat * 0.9).lp(500.0).at(t));
            if i % 4 == 0 {
                layers.extend(drum(t, 0.7));
            } else if i % 4 == 2 {
                layers.extend(drum(t, 0.35));
            }
        }
    }
    let len = 2.0 * fig.len() as f32 * beat;
    // and a high held fifth, now and then, for dread
    if rng.chance(0.5) {
        layers.push(Layer::new(Wave::Saw, note(root * 4.0, 7), 0.12, len * 0.4).env(len * 0.4, len * 0.2, len * 0.4).lp(1400.0).vib(5.0, 0.01));
    }
    let mut s = Sound::new(layers);
    s.gain = 0.3;
    s
}

/// The title's own tune: a sea song in D dorian, in six-eight, fiddle over a plucked bass.
pub fn title_theme() -> Sound {
    let root = 293.66;
    let e = 0.19; // an eighth
                  // (semitones above D, eighths)
    let tune: [(i32, f32); 26] = [
        (0, 2.0),
        (3, 1.0),
        (7, 2.0),
        (5, 1.0),
        (7, 3.0),
        (10, 2.0),
        (7, 1.0),
        (5, 2.0),
        (3, 1.0),
        (2, 2.0),
        (0, 1.0),
        (2, 3.0),
        (-3, 3.0),
        (0, 2.0),
        (3, 1.0),
        (7, 2.0),
        (5, 1.0),
        (7, 3.0),
        (12, 3.0),
        (10, 2.0),
        (7, 1.0),
        (5, 2.0),
        (3, 1.0),
        (2, 2.0),
        (3, 1.0),
        (0, 6.0),
    ];
    let mut layers = Vec::new();
    let mut t = 0.0;
    for &(semi, eighths) in &tune {
        let len = eighths * e;
        layers.push(fiddle(note(root, semi), t, len, 0.32));
        t += len;
    }
    // the bass, on each dotted quarter: D, D, C, D, then D, F, C, D
    let bass = [0, 0, -2, 0, 0, 3, -2, 0, 0, 0, -2, 0, 0, 3, -2, 0];
    for (i, &b) in bass.iter().enumerate() {
        let bt = i as f32 * 3.0 * e;
        if bt < t {
            layers.extend(pluck(note(root / 4.0, b), bt, 0.3));
        }
    }
    layers.extend(pad(root / 4.0, t + 0.8, 0.08));
    let mut s = Sound::new(layers);
    s.gain = 0.32;
    s
}
