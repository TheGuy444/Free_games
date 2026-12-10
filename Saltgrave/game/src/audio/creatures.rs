//! The voices of every living thing that isn't a monster: the beasts on the islands, the
//! whales, dolphins and gulls at sea, and the birds and insects of each country.
//!
//! [`call`] gives a beast's voice for a [`Mood`]; the director (`SoundDirector::creatures`)
//! listens to the animals near you each frame and calls when one notices you, turns on you,
//! is struck or dies, and now and then just to be heard.

use crate::atlas::Biome;
use crate::wildlife::{Beast, Blow};
use sg_engine::audio::{Layer, Sound, Wave};
use sg_engine::Rng;

/// What a beast is saying.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    /// Grazing, wandering: just being heard.
    Idle,
    /// It's seen you and bolts.
    Alarm,
    /// It's coming for you, or biting.
    Angry,
    /// Struck.
    Hurt,
    /// Brought down.
    Dies,
}

impl Mood {
    pub const ALL: [Mood; 5] = [Mood::Idle, Mood::Alarm, Mood::Angry, Mood::Hurt, Mood::Dies];
}

/// A voice: a rough, filtered saw (a throat), its pitch, how long, how it bends.
fn voice(f: f32, to: f32, len: f32, rough: f32, bright: f32) -> Layer {
    Layer::new(Wave::Saw, f, 0.6, len * 0.6)
        .env(len * 0.15, len * 0.25, len * 0.6)
        .glide(to)
        .lp(f * bright)
        .vib(if rough > 0.0 { 26.0 } else { 5.0 }, rough.max(0.01))
}

fn breath(gain: f32, cutoff: f32, len: f32) -> Layer {
    Layer::noise(gain, cutoff, len * 0.6).env(len * 0.2, len * 0.2, len * 0.6)
}

/// A beast's voice. Pitch and timing wander a little each time.
pub fn call(b: Beast, mood: Mood, rng: &mut Rng) -> Sound {
    let k = rng.range_f(0.9, 1.1);
    // hurt goes up and short, dying falls away long, anger is rougher and louder
    let (pk, lk, rough, gain) = match mood {
        Mood::Idle => (1.0, 1.0, 0.0, 0.5),
        Mood::Alarm => (1.15, 0.7, 0.02, 0.6),
        Mood::Angry => (0.9, 1.1, 0.09, 0.85),
        Mood::Hurt => (1.35, 0.55, 0.05, 0.75),
        Mood::Dies => (0.85, 1.6, 0.04, 0.7),
    };
    let fall = if mood == Mood::Dies { 0.6 } else { 0.9 };
    let p = k * pk;
    let mut layers = match b {
        // a bleat: a nasal, wavering cry
        Beast::Goat => {
            let mut v = vec![Layer::new(Wave::Saw, 430.0 * p, 0.5, 0.45 * lk).env(0.04, 0.2 * lk, 0.45 * lk).lp(2600.0).glide(380.0 * p * fall).vib(9.0, 0.05)];
            if mood == Mood::Idle {
                v.push(Layer::new(Wave::Saw, 450.0 * p, 0.4, 0.3).env(0.03, 0.1, 0.3).lp(2400.0).glide(400.0 * p).vib(9.0, 0.06).at(0.8));
            }
            v
        }
        // grunts, squeals when hurt
        Beast::Boar => match mood {
            Mood::Hurt | Mood::Dies => vec![voice(900.0 * p, 600.0 * p * fall, 0.5 * lk, 0.04, 3.0), breath(0.3, 3000.0, 0.4)],
            _ => (0..if mood == Mood::Angry { 4 } else { 3 })
                .flat_map(|i| {
                    let t = i as f32 * 0.22 * lk;
                    [voice(95.0 * p, 80.0 * p, 0.16, 0.12 + rough, 6.0).at(t), breath(0.4, 700.0, 0.14).at(t)]
                })
                .collect(),
        },
        // clicking claws and a bubbling hiss
        Beast::Crab => {
            let n = if mood == Mood::Idle { 3 } else { 6 };
            let mut v: Vec<Layer> = (0..n).map(|i| Layer::noise(0.5, 5500.0, 0.025).at(i as f32 * rng.range_f(0.05, 0.11))).collect();
            if mood != Mood::Idle {
                v.push(breath(0.25, 4000.0, 0.4));
            }
            v
        }
        // a slow hiss of breath
        Beast::Turtle => vec![breath(0.5, 2200.0 * p, 0.9 * lk), Layer::new(Wave::Sine, 70.0, 0.2, 0.5 * lk).env(0.2, 0.1, 0.5)],
        // a sharp bark of alarm; a long bleat dying
        Beast::Deer => match mood {
            Mood::Idle => vec![voice(700.0 * p, 520.0 * p, 0.35, 0.0, 2.5)],
            Mood::Dies => vec![voice(600.0 * p, 300.0 * p, 1.1, 0.03, 2.5)],
            _ => vec![voice(520.0 * p, 380.0 * p, 0.14, 0.05, 3.0), breath(0.6, 2000.0, 0.12)],
        },
        // a growl, a roar when it rears
        Beast::Bear => {
            let len = if mood == Mood::Angry { 1.6 } else { 1.0 } * lk;
            vec![voice(70.0 * p, 58.0 * p, len, 0.12 + rough, 9.0), voice(105.0 * p, 85.0 * p, len * 0.9, 0.1 + rough, 8.0), breath(0.6, 900.0, len)]
        }
        // barking, "ork, ork"
        Beast::Seal => (0..if mood == Mood::Idle { 3 } else { 2 })
            .map(|i| Layer::new(Wave::Square, 330.0 * p, 0.4, 0.14 * lk).env(0.02, 0.05, 0.14 * lk).glide(240.0 * p * fall).lp(1400.0).at(i as f32 * 0.3))
            .collect(),
        // a long, low bellow
        Beast::Ox => vec![
            Layer::new(Wave::Saw, 105.0 * p, 0.6, 1.0 * lk).env(0.25, 0.6 * lk, 1.0 * lk).glide(90.0 * p * fall).lp(700.0).vib(3.0, 0.02 + rough),
            Layer::new(Wave::Saw, 210.0 * p, 0.2, 0.8 * lk).env(0.3, 0.5 * lk, 0.8 * lk).lp(900.0),
        ],
        // a deep rumble, and a hiss when you come close
        Beast::Crocodile => match mood {
            Mood::Idle | Mood::Dies => {
                vec![Layer::new(Wave::Sine, 42.0 * p, 0.9, 1.4 * lk).env(0.3, 0.6, 1.4 * lk).vib(11.0, 0.12), breath(0.3, 300.0, 1.4 * lk)]
            }
            _ => vec![breath(0.8, 3500.0, 0.8 * lk), Layer::new(Wave::Sine, 55.0, 0.6, 0.6).vib(12.0, 0.15)],
        },
        // a dry hiss
        Beast::Lizard => vec![breath(0.6, 4800.0 * p, 0.5 * lk), breath(0.3, 2000.0, 0.3)],
        // a howl, or a snarl
        Beast::Wolf => match mood {
            Mood::Idle => vec![
                Layer::new(Wave::Triangle, 420.0 * p, 0.5, 0.5).env(0.5, 0.0, 0.5).glide(560.0 * p).vib(5.0, 0.01),
                Layer::new(Wave::Triangle, 560.0 * p, 0.5, 1.4).env(0.02, 0.8, 1.4).glide(400.0 * p).vib(5.5, 0.015).at(0.5),
                Layer::new(Wave::Sine, 1120.0 * p, 0.08, 1.4).env(0.02, 0.8, 1.4).glide(800.0 * p).at(0.5),
            ],
            Mood::Hurt => vec![Layer::new(Wave::Triangle, 900.0 * p, 0.5, 0.3).glide(650.0 * p).vib(12.0, 0.04)],
            Mood::Dies => vec![Layer::new(Wave::Triangle, 700.0 * p, 0.5, 1.0).env(0.05, 0.2, 1.0).glide(300.0 * p).vib(6.0, 0.03)],
            _ => vec![voice(140.0 * p, 120.0 * p, 0.9 * lk, 0.16, 8.0), breath(0.5, 1800.0, 0.9 * lk)],
        },
        // the jaguar's rasping "saw": a run of short coughing grunts
        Beast::Jaguar => match mood {
            Mood::Hurt | Mood::Dies => vec![voice(260.0 * p, 160.0 * p, 0.6 * lk, 0.08, 5.0), breath(0.4, 1500.0, 0.5 * lk)],
            _ => (0..if mood == Mood::Angry { 6 } else { 4 })
                .flat_map(|i| {
                    let t = i as f32 * 0.3;
                    [voice(120.0 * p, 100.0 * p, 0.18, 0.14, 7.0).at(t), breath(0.5, 1400.0, 0.16).at(t)]
                })
                .collect(),
        },
        // the elk's bugle: a whistle that climbs and breaks into grunts
        Beast::Elk => match mood {
            Mood::Idle | Mood::Angry => vec![
                Layer::new(Wave::Sine, 700.0 * p, 0.45, 0.9).env(0.3, 0.4, 0.9).glide(1250.0 * p).vib(6.0, 0.02),
                Layer::new(Wave::Saw, 180.0 * p, 0.2, 0.9).env(0.3, 0.4, 0.9).lp(900.0),
                voice(110.0 * p, 95.0 * p, 0.2, 0.1, 6.0).at(1.4),
                voice(110.0 * p, 95.0 * p, 0.2, 0.1, 6.0).at(1.7),
            ],
            _ => vec![voice(200.0 * p, 140.0 * p * fall, 0.7 * lk, 0.05, 4.0)],
        },
        // the whoop, climbing; a cackle when the pack is on you
        Beast::Hyena => match mood {
            Mood::Idle | Mood::Alarm => {
                (0..2).map(|i| Layer::new(Wave::Triangle, 380.0 * p, 0.5, 0.5).env(0.1, 0.1, 0.5).glide(900.0 * p).at(i as f32 * 0.9)).collect()
            }
            Mood::Angry => (0..7).map(|i| Layer::new(Wave::Saw, 620.0 * p, 0.35, 0.07).lp(2200.0).glide(560.0 * p).at(i as f32 * 0.11)).collect(),
            _ => vec![Layer::new(Wave::Triangle, 900.0 * p, 0.5, 0.6 * lk).glide(450.0 * p).vib(10.0, 0.05)],
        },
    };
    if mood == Mood::Dies {
        // and it drops: the thump of the body
        layers.push(Layer::new(Wave::Sine, 60.0, 0.6, 0.25).glide(40.0).at(0.7 * lk));
        layers.push(Layer::noise(0.4, 600.0, 0.2).at(0.7 * lk));
    }
    let mut s = Sound::new(layers);
    s.gain = gain;
    s
}

/// The bite, kick or goring itself: by how the beast's blow lands (its `blow` in
/// `wildlife::BEASTS`).
pub fn bite(b: Beast, rng: &mut Rng) -> Sound {
    blow(b.def().blow, rng)
}

/// A blow landing: jaws, hooves or a pinch.
pub fn blow(how: Blow, rng: &mut Rng) -> Sound {
    let k = rng.range_f(0.9, 1.1);
    let mut s = match how {
        Blow::Pincers => Sound::new(vec![Layer::noise(0.6, 4500.0, 0.04), Layer::new(Wave::Triangle, 1600.0 * k, 0.3, 0.05)]),
        Blow::Hooves => Sound::new(vec![
            // hooves and a heavy blow
            Layer::noise(0.5, 700.0, 0.06),
            Layer::noise(0.5, 700.0, 0.06).at(0.08),
            Layer::new(Wave::Sine, 80.0 * k, 0.9, 0.2).glide(45.0).at(0.14),
            Layer::noise(0.6, 1200.0, 0.12).at(0.14),
        ]),
        Blow::Jaws => Sound::new(vec![
            // jaws snapping shut
            Layer::noise(0.8, 2800.0 * k, 0.05),
            Layer::new(Wave::Triangle, 300.0 * k, 0.4, 0.06).glide(150.0),
            Layer::noise(0.4, 900.0, 0.15).at(0.03),
        ]),
    };
    s.gain = 0.7;
    s
}

/// A whale blowing at the surface: a great rushing breath out.
pub fn whale_blow() -> Sound {
    let mut s = Sound::new(vec![
        Layer::noise(0.9, 1300.0, 1.2).env(0.08, 0.3, 1.2),
        Layer::noise(0.4, 400.0, 1.5).env(0.1, 0.3, 1.5),
        Layer::noise(0.3, 900.0, 0.8).at(1.7),
    ]);
    s.gain = 0.7;
    s
}

/// Whalesong carried up through the hull: long, slow, bending moans.
pub fn whale_song(rng: &mut Rng) -> Sound {
    let mut layers = Vec::new();
    let mut t = 0.0;
    for _ in 0..rng.range_i(2, 4) {
        let f = rng.range_f(140.0, 320.0);
        let to = f * rng.range_f(0.6, 1.7);
        let len = rng.range_f(1.2, 2.4);
        layers.push(Layer::new(Wave::Sine, f, 0.5, len).env(len * 0.4, len * 0.2, len).glide(to).vib(4.0, 0.01).at(t));
        layers.push(Layer::new(Wave::Triangle, f * 2.0, 0.12, len).env(len * 0.4, len * 0.2, len).glide(to * 2.0).at(t));
        t += len * rng.range_f(0.8, 1.4);
    }
    let mut s = Sound::new(layers);
    s.gain = 0.35;
    s.echo = 0.6;
    s
}

/// Dolphins: a quick chatter of clicks and a whistle or two.
pub fn dolphin(rng: &mut Rng) -> Sound {
    let mut layers: Vec<Layer> = (0..rng.range_i(5, 10)).map(|i| Layer::noise(0.35, 6000.0, 0.012).at(i as f32 * 0.035)).collect();
    for i in 0..rng.range_i(1, 3) {
        let f = rng.range_f(5000.0, 8000.0);
        layers.push(Layer::new(Wave::Sine, f, 0.25, 0.25).env(0.03, 0.05, 0.25).glide(f * rng.range_f(0.7, 1.4)).at(0.35 + i as f32 * 0.4));
    }
    let mut s = Sound::new(layers);
    s.gain = 0.4;
    s
}

/// A dolphin's leap: out of the water and back in.
pub fn dolphin_leap(rng: &mut Rng) -> Sound {
    let k = rng.range_f(0.85, 1.15);
    let mut s = Sound::new(vec![Layer::noise(0.4, 2400.0 * k, 0.15), Layer::noise(0.6, 1800.0 * k, 0.35).env(0.01, 0.05, 0.35).at(0.6)]);
    s.gain = 0.4;
    s
}

/// A gull's cry: "kee-ow", sometimes a few.
pub fn gull(rng: &mut Rng) -> Sound {
    let mut layers = Vec::new();
    for i in 0..rng.range_i(1, 4) {
        let f = rng.range_f(1300.0, 1700.0);
        let t = i as f32 * rng.range_f(0.28, 0.45);
        layers.push(Layer::new(Wave::Saw, f, 0.4, 0.22).env(0.04, 0.05, 0.22).glide(f * 0.72).lp(3500.0).vib(18.0, 0.02).at(t));
        layers.push(Layer::new(Wave::Sine, f * 2.0, 0.1, 0.2).glide(f * 1.4).at(t));
    }
    let mut s = Sound::new(layers);
    s.gain = 0.35;
    s
}

/// What sings ashore, by country and time of day: a short call or chorus.
pub fn land_chorus(biome: Biome, night: bool, rng: &mut Rng) -> Sound {
    let mut s = if night {
        match biome {
            // frogs in the warm wet
            Biome::Tropical | Biome::Temperate if rng.chance(0.4) => {
                let f = rng.range_f(160.0, 260.0);
                Sound::new((0..rng.range_i(2, 5)).map(|i| Layer::new(Wave::Square, f, 0.35, 0.08).glide(f * 0.8).lp(900.0).at(i as f32 * 0.22)).collect())
            }
            // an owl in the northern woods
            Biome::Boreal | Biome::Temperate if rng.chance(0.5) => {
                let f = rng.range_f(360.0, 420.0);
                Sound::new(vec![
                    Layer::new(Wave::Sine, f, 0.5, 0.3).env(0.05, 0.05, 0.3),
                    Layer::new(Wave::Sine, f * 0.95, 0.5, 0.6).env(0.05, 0.2, 0.6).at(0.5),
                ])
            }
            // crickets: trills of a high pure tone
            _ => {
                let f = rng.range_f(4200.0, 5200.0);
                let mut l = Vec::new();
                for c in 0..rng.range_i(2, 5) {
                    for p in 0..4 {
                        l.push(Layer::new(Wave::Sine, f, 0.25, 0.012).at(c as f32 * 0.45 + p as f32 * 0.03));
                    }
                }
                Sound::new(l)
            }
        }
    } else {
        match biome {
            // a parrot's squawk or a whooping jungle bird
            Biome::Tropical => {
                if rng.chance(0.5) {
                    let f = rng.range_f(1200.0, 1600.0);
                    Sound::new(vec![Layer::new(Wave::Saw, f, 0.4, 0.2).glide(f * 0.7).lp(4000.0).vib(30.0, 0.04), Layer::noise(0.2, 4000.0, 0.15)])
                } else {
                    Sound::new((0..3).map(|i| Layer::new(Wave::Sine, 900.0, 0.4, 0.2).env(0.02, 0.05, 0.2).glide(1500.0).at(i as f32 * 0.3)).collect())
                }
            }
            // a crow's caw on the cold and the burnt ground
            Biome::Boreal | Biome::Volcanic if rng.chance(0.5) => Sound::new(
                (0..rng.range_i(1, 4)).map(|i| Layer::new(Wave::Saw, 620.0, 0.4, 0.22).glide(480.0).lp(1800.0).vib(40.0, 0.05).at(i as f32 * 0.45)).collect(),
            ),
            // the dry country: the buzz of cicadas
            Biome::Arid => Sound::new(vec![Layer::new(Wave::Saw, 5200.0, 0.5, 1.6).env(0.4, 0.8, 1.6).lp(7000.0).vib(60.0, 0.02)]),
            // songbirds: a run of quick chirps
            _ => {
                let mut l = Vec::new();
                let base = rng.range_f(2600.0, 4200.0);
                let mut t = 0.0;
                for _ in 0..rng.range_i(4, 9) {
                    let f = base * rng.range_f(0.8, 1.3);
                    l.push(Layer::new(Wave::Sine, f, 0.35, 0.07).glide(f * rng.range_f(0.7, 1.4)).at(t));
                    t += rng.range_f(0.06, 0.16);
                }
                Sound::new(l)
            }
        }
    };
    s.gain = 0.28;
    s
}
