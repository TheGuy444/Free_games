//! Sounds the game asks for directly, when the captain does something: footsteps, swinging an
//! axe, a pick ringing on rock, a bow, the store door, the menus. The client knows these the
//! moment they happen (`Game` calls `SoundDirector::cue`); the world doesn't have to.
//!
//! To add one: a [`Cue`] variant, its recipe in [`Cue::sound`], which bus it plays on in
//! [`Cue::bus`], and a line in [`Cue::all`] (the soundboard renders every cue there).

use super::Bus;
use crate::crafting::Station;
use sg_engine::audio::{Layer, Sound, Wave};
use sg_engine::Rng;

/// What's underfoot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    /// Beach and shallows.
    Sand,
    /// Grass, earth, forest floor.
    Earth,
    /// Bare rock and the high ground.
    Stone,
    /// Pier, gangplank, deck.
    Wood,
    /// Wading.
    Shallows,
}

/// What the captain strikes with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weapon {
    Bow,
    Spear,
    /// An axe, a sword, a cutlass: anything swung.
    Blade,
    Bolas,
}

/// What you picked up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Grass,
    Berries,
    Item,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    // --- on foot
    Footstep(Surface, bool),
    SwimStroke,
    SwimUnder,
    /// Ducking under.
    Dive,
    /// Coming up for air.
    Gasp,
    /// Short of breath under water: a heartbeat.
    Heartbeat,
    PickUp(Pick),
    /// An axe biting into a trunk.
    Chop,
    /// A tree going over and crashing down.
    TreeFalls,
    /// A pick on rock.
    Mine,
    /// A chunk of ore breaking free.
    Ore,
    /// A rock or boulder broken up.
    RockBreaks,
    /// A stroke of work at a station.
    Work(Station),
    /// Something made.
    Made,
    Swing(Weapon),
    /// A blow landing on flesh.
    Hit,
    /// A blow that misses.
    Miss,
    /// A spade in the soil.
    Dig,
    /// Bringing in a crop or fruit.
    Harvest,
    OysterCrack,
    /// Oars in the water.
    Row,
    /// Hauling yourself up the side.
    ClimbAboard,
    /// You took a blow.
    Hurt,
    /// The bosun's pipe: an order to the crew.
    Pipe,
    /// Cloth and leather: putting on or taking off.
    Rustle,
    /// The spyglass drawn out or shut.
    Spyglass,
    /// The shop door, and the bell over it.
    ShopDoor,
    /// Hammer on a hull: the shipwright at work.
    Hammer,
    // --- the interface
    UiMove,
    UiTab,
    UiOpen,
    UiClose,
    UiConfirm,
    UiDeny,
    /// Bad news in the log.
    UiAlert,
    /// A trade done: goods change hands.
    Trade,
    /// The chart or the map opened.
    Paper,
    /// The game saved.
    Saved,
    /// Setting sail from the title screen.
    Start,
}

impl Cue {
    /// Every cue, for the soundboard and the tests.
    pub fn all() -> Vec<Cue> {
        let mut v = Vec::new();
        for s in [Surface::Sand, Surface::Earth, Surface::Stone, Surface::Wood, Surface::Shallows] {
            v.push(Cue::Footstep(s, false));
        }
        v.extend([Cue::SwimStroke, Cue::SwimUnder, Cue::Dive, Cue::Gasp, Cue::Heartbeat]);
        v.extend([Cue::PickUp(Pick::Grass), Cue::PickUp(Pick::Berries), Cue::PickUp(Pick::Item)]);
        v.extend([Cue::Chop, Cue::TreeFalls, Cue::Mine, Cue::Ore, Cue::RockBreaks]);
        v.extend([Station::Hand, Station::Smith, Station::Tannery, Station::Forge].map(Cue::Work));
        v.push(Cue::Made);
        v.extend([Weapon::Bow, Weapon::Spear, Weapon::Blade, Weapon::Bolas].map(Cue::Swing));
        v.extend([
            Cue::Hit,
            Cue::Miss,
            Cue::Dig,
            Cue::Harvest,
            Cue::OysterCrack,
            Cue::Row,
            Cue::ClimbAboard,
            Cue::Hurt,
            Cue::Pipe,
            Cue::Rustle,
            Cue::Spyglass,
            Cue::ShopDoor,
            Cue::Hammer,
            Cue::UiMove,
            Cue::UiTab,
            Cue::UiOpen,
            Cue::UiClose,
            Cue::UiConfirm,
            Cue::UiDeny,
            Cue::UiAlert,
            Cue::Trade,
            Cue::Paper,
            Cue::Saved,
            Cue::Start,
        ]);
        v
    }

    /// Which volume slider it answers to.
    pub fn bus(self) -> Bus {
        match self {
            Cue::UiMove
            | Cue::UiTab
            | Cue::UiOpen
            | Cue::UiClose
            | Cue::UiConfirm
            | Cue::UiDeny
            | Cue::UiAlert
            | Cue::Trade
            | Cue::Paper
            | Cue::Saved
            | Cue::Start => Bus::Interface,
            _ => Bus::Effects,
        }
    }

    /// A short name, for the soundboard's files.
    pub fn name(self) -> String {
        format!("{:?}", self).to_lowercase().replace(['(', ')', ' ', ','], "_").replace("__", "_").trim_end_matches('_').to_string()
    }

    /// The sound itself (a little different each time).
    pub fn sound(self, rng: &mut Rng) -> Sound {
        let k = rng.range_f(0.92, 1.08);
        match self {
            Cue::Footstep(s, run) => footstep(s, run, k),
            Cue::SwimStroke => {
                let mut s =
                    Sound::new(vec![Layer::noise(0.5, 1800.0 * k, 0.35).env(0.04, 0.05, 0.35), Layer::noise(0.3, 700.0, 0.5).env(0.08, 0.05, 0.5).at(0.05)]);
                s.gain = 0.6;
                s
            }
            Cue::SwimUnder => {
                let mut layers = vec![Layer::noise(0.5, 380.0 * k, 0.6).env(0.15, 0.1, 0.6)];
                layers.extend(bubbles(rng, 3, 0.1));
                let mut s = Sound::new(layers);
                s.gain = 0.6;
                s
            }
            Cue::Dive => {
                let mut layers = vec![Layer::noise(0.8, 2200.0, 0.3).env(0.01, 0.03, 0.3), Layer::noise(0.6, 500.0, 0.8).env(0.05, 0.1, 0.8).at(0.1)];
                layers.extend(bubbles(rng, 6, 0.25));
                let mut s = Sound::new(layers);
                s.gain = 0.55;
                s
            }
            Cue::Gasp => {
                let mut s = Sound::new(vec![
                    Layer::noise(0.6, 1600.0, 0.25).env(0.01, 0.02, 0.25),
                    // the breath drawn in: a rising rush of air
                    Layer::noise(0.5, 3200.0, 0.35).env(0.2, 0.05, 0.35).at(0.12),
                ]);
                s.gain = 0.5;
                s
            }
            Cue::Heartbeat => {
                let beat = |t: f32, g: f32| Layer::new(Wave::Sine, 52.0, g, 0.16).glide(38.0).at(t);
                let mut s = Sound::new(vec![beat(0.0, 0.9), beat(0.22, 0.6)]);
                s.gain = 0.55;
                s
            }
            Cue::PickUp(p) => match p {
                Pick::Grass => rustle(0.45, 0.35, k),
                Pick::Berries => {
                    let mut s = rustle(0.3, 0.25, k);
                    s.layers.push(Layer::new(Wave::Sine, 900.0 * k, 0.25, 0.05).glide(500.0).at(0.12));
                    s
                }
                Pick::Item => {
                    let mut s = Sound::new(vec![
                        Layer::noise(0.5, 1200.0 * k, 0.12).env(0.005, 0.02, 0.12),
                        Layer::new(Wave::Triangle, 240.0 * k, 0.4, 0.1).glide(180.0),
                    ]);
                    s.gain = 0.4;
                    s
                }
            },
            Cue::Chop => {
                let mut s = Sound::new(vec![
                    Layer::new(Wave::Triangle, 210.0 * k, 0.9, 0.12).glide(120.0),
                    Layer::noise(0.8, 2600.0 * k, 0.07),
                    Layer::noise(0.3, 900.0, 0.25).env(0.005, 0.02, 0.25),
                ]);
                s.gain = 0.7;
                s
            }
            Cue::TreeFalls => {
                let mut layers = vec![
                    // the trunk tearing, creaking over...
                    Layer::new(Wave::Saw, 180.0, 0.25, 1.2).env(0.3, 0.4, 1.2).lp(700.0).glide(90.0).vib(14.0, 0.08),
                    Layer::noise(0.5, 2400.0, 0.4).env(0.05, 0.2, 0.4).at(0.4),
                    // ...the swish of the crown coming down...
                    Layer::noise(0.6, 1400.0, 0.5).env(0.4, 0.0, 0.5).at(1.0),
                    // ...and the crash
                    Layer::new(Wave::Sine, 48.0, 1.0, 0.7).glide(30.0).at(1.85),
                    Layer::noise(1.0, 800.0, 0.9).env(0.005, 0.08, 0.9).at(1.85),
                    Layer::noise(0.5, 3500.0, 0.6).env(0.005, 0.05, 0.6).at(1.9),
                ];
                for i in 0..4 {
                    layers.push(Layer::noise(0.25, 4000.0, 0.05).at(1.95 + i as f32 * rng.range_f(0.05, 0.12)));
                }
                let mut s = Sound::new(layers);
                s.gain = 0.9;
                s
            }
            Cue::Mine => {
                let f = 1900.0 * k;
                let mut s = Sound::new(vec![
                    Layer::new(Wave::Triangle, f, 0.5, 0.25),
                    Layer::new(Wave::Sine, f * 2.31, 0.25, 0.18),
                    Layer::noise(0.7, 3500.0, 0.06),
                    Layer::noise(0.4, 900.0, 0.18).env(0.003, 0.02, 0.18),
                ]);
                s.gain = 0.55;
                s
            }
            Cue::Ore => {
                let mut layers = vec![Layer::noise(0.7, 1200.0, 0.2).env(0.003, 0.03, 0.2), Layer::new(Wave::Sine, 90.0, 0.5, 0.2).glide(60.0)];
                for i in 0..5 {
                    layers.push(Layer::noise(0.3, 3000.0 * k, 0.04).at(0.08 + i as f32 * rng.range_f(0.03, 0.08)));
                }
                let mut s = Sound::new(layers);
                s.gain = 0.6;
                s
            }
            Cue::RockBreaks => {
                let mut layers = vec![Layer::new(Wave::Sine, 70.0, 0.9, 0.4).glide(40.0), Layer::noise(1.0, 1500.0, 0.5).env(0.003, 0.05, 0.5)];
                for i in 0..8 {
                    layers.push(Layer::noise(0.3, 2500.0, 0.05).at(0.1 + i as f32 * rng.range_f(0.03, 0.09)));
                }
                let mut s = Sound::new(layers);
                s.gain = 0.75;
                s
            }
            Cue::Work(st) => work(st, rng, k),
            Cue::Made => {
                let mut s = Sound::new(vec![
                    Layer::new(Wave::Triangle, 392.0, 0.35, 0.3),
                    Layer::new(Wave::Triangle, 587.3, 0.35, 0.5).at(0.1),
                    Layer::new(Wave::Sine, 1174.7, 0.12, 0.6).at(0.1),
                ]);
                s.gain = 0.4;
                s
            }
            Cue::Swing(w) => swing(w, k),
            Cue::Hit => {
                let mut s = Sound::new(vec![Layer::new(Wave::Sine, 120.0 * k, 0.8, 0.12).glide(60.0), Layer::noise(0.7, 900.0 * k, 0.1)]);
                s.gain = 0.6;
                s
            }
            Cue::Miss => {
                let mut s = Sound::new(vec![Layer::noise(0.5, 2600.0 * k, 0.18).env(0.06, 0.0, 0.18)]);
                s.gain = 0.35;
                s
            }
            Cue::Dig => {
                let mut s = Sound::new(vec![
                    Layer::noise(0.8, 700.0 * k, 0.2).env(0.01, 0.05, 0.2),
                    Layer::noise(0.4, 2000.0, 0.15).env(0.01, 0.03, 0.15).at(0.02),
                    Layer::noise(0.5, 500.0, 0.25).env(0.02, 0.05, 0.25).at(0.35),
                ]);
                s.gain = 0.5;
                s
            }
            Cue::Harvest => {
                let mut s = rustle(0.5, 0.45, k);
                s.layers.push(Layer::noise(0.3, 600.0, 0.2).at(0.3));
                s
            }
            Cue::OysterCrack => {
                let mut layers = vec![Layer::noise(0.6, 2400.0, 0.06), Layer::new(Wave::Triangle, 1300.0 * k, 0.3, 0.08)];
                layers.extend(bubbles(rng, 3, 0.1));
                let mut s = Sound::new(layers);
                s.gain = 0.5;
                s
            }
            Cue::Row => {
                let stroke = |t: f32| {
                    [
                        Layer::new(Wave::Triangle, 160.0, 0.2, 0.08).at(t),
                        Layer::noise(0.5, 1500.0, 0.45).env(0.05, 0.05, 0.45).at(t + 0.05),
                        Layer::noise(0.3, 600.0, 0.5).env(0.2, 0.05, 0.5).at(t + 0.1),
                    ]
                };
                let mut layers: Vec<Layer> = Vec::new();
                for i in 0..3 {
                    layers.extend(stroke(i as f32 * 1.1));
                }
                let mut s = Sound::new(layers);
                s.gain = 0.5;
                s
            }
            Cue::ClimbAboard => {
                let mut s = Sound::new(vec![
                    Layer::noise(0.6, 1500.0, 0.6).env(0.02, 0.1, 0.6),
                    Layer::new(Wave::Triangle, 140.0, 0.4, 0.1).glide(110.0).at(0.4),
                    Layer::new(Wave::Triangle, 130.0, 0.4, 0.1).glide(100.0).at(0.75),
                    Layer::noise(0.3, 400.0, 0.4).at(0.9),
                ]);
                s.gain = 0.5;
                s
            }
            Cue::Hurt => {
                // a grunt: a short, rough, falling voice
                let f = 150.0 * k;
                let mut s = Sound::new(vec![
                    Layer::new(Wave::Saw, f, 0.6, 0.22).env(0.01, 0.06, 0.22).glide(f * 0.7).lp(900.0).vib(28.0, 0.06),
                    Layer::noise(0.3, 1200.0, 0.15).env(0.01, 0.04, 0.15),
                    Layer::new(Wave::Sine, 60.0, 0.5, 0.12).glide(40.0),
                ]);
                s.gain = 0.6;
                s
            }
            Cue::Pipe => {
                // the bosun's call: a high warbling whistle, up, held, falling away
                let mut s = Sound::new(vec![
                    Layer::new(Wave::Sine, 1700.0, 0.4, 0.15).env(0.03, 0.0, 0.15).glide(2400.0).vib(14.0, 0.01),
                    Layer::new(Wave::Sine, 2400.0, 0.4, 0.2).env(0.01, 0.4, 0.2).vib(16.0, 0.015).at(0.18),
                    Layer::new(Wave::Sine, 2400.0, 0.35, 0.3).env(0.01, 0.0, 0.3).glide(1500.0).at(0.78),
                ]);
                s.gain = 0.3;
                s
            }
            Cue::Rustle => rustle(0.5, 0.4, k),
            Cue::Spyglass => {
                let mut s = Sound::new(vec![
                    Layer::noise(0.4, 3800.0, 0.3).env(0.25, 0.0, 0.3).lp(3800.0),
                    Layer::new(Wave::Triangle, 2200.0 * k, 0.2, 0.06).at(0.3),
                    Layer::new(Wave::Sine, 3300.0 * k, 0.1, 0.05).at(0.3),
                ]);
                s.gain = 0.35;
                s
            }
            Cue::ShopDoor => {
                // the latch, the hinge, the little bell over the door
                let bell = |t: f32| [Layer::new(Wave::Sine, 2093.0, 0.3, 0.7).at(t), Layer::new(Wave::Sine, 2093.0 * 2.76, 0.1, 0.25).at(t)];
                let mut layers = vec![
                    Layer::new(Wave::Triangle, 700.0, 0.3, 0.05),
                    Layer::new(Wave::Saw, 330.0, 0.12, 0.35).env(0.05, 0.1, 0.35).glide(290.0).lp(1400.0).vib(20.0, 0.03).at(0.05),
                ];
                layers.extend(bell(0.12));
                layers.extend(bell(0.3));
                let mut s = Sound::new(layers);
                s.gain = 0.45;
                s
            }
            Cue::Hammer => {
                let hit = |t: f32, f: f32| [Layer::new(Wave::Triangle, f, 0.6, 0.1).glide(f * 0.6).at(t), Layer::noise(0.4, 2400.0, 0.05).at(t)];
                let mut layers = Vec::new();
                for i in 0..3 {
                    layers.extend(hit(i as f32 * 0.32, 260.0 * k));
                }
                let mut s = Sound::new(layers);
                s.gain = 0.5;
                s
            }
            // --- the interface: short, soft, dry
            Cue::UiMove => blip(&[(1320.0, 0.0)], 0.05, 0.16),
            Cue::UiTab => blip(&[(880.0, 0.0), (1100.0, 0.03)], 0.06, 0.18),
            Cue::UiOpen => {
                let mut s = blip(&[(660.0, 0.0), (990.0, 0.05)], 0.12, 0.2);
                s.layers.push(Layer::noise(0.2, 2500.0, 0.12).env(0.06, 0.0, 0.12));
                s
            }
            Cue::UiClose => {
                let mut s = blip(&[(990.0, 0.0), (660.0, 0.05)], 0.1, 0.18);
                s.layers.push(Layer::noise(0.2, 2000.0, 0.1));
                s
            }
            Cue::UiConfirm => blip(&[(784.0, 0.0), (1175.0, 0.07)], 0.18, 0.24),
            Cue::UiDeny => {
                let mut s =
                    Sound::new(vec![Layer::new(Wave::Square, 220.0, 0.2, 0.08).lp(900.0), Layer::new(Wave::Square, 175.0, 0.2, 0.14).lp(900.0).at(0.09)]);
                s.gain = 0.6;
                s
            }
            Cue::UiAlert => {
                let mut s = Sound::new(vec![
                    Layer::new(Wave::Triangle, 440.0, 0.4, 0.2),
                    Layer::new(Wave::Triangle, 330.0, 0.4, 0.35).at(0.14),
                    Layer::new(Wave::Sine, 110.0, 0.3, 0.4),
                ]);
                s.gain = 0.28;
                s
            }
            Cue::Trade => {
                // coin and goods: a few bright clinks
                let mut layers = Vec::new();
                for i in 0..4 {
                    let f = rng.range_f(2600.0, 3600.0);
                    let t = i as f32 * rng.range_f(0.05, 0.09);
                    layers.push(Layer::new(Wave::Sine, f, 0.3, 0.18).at(t));
                    layers.push(Layer::new(Wave::Sine, f * 1.52, 0.12, 0.1).at(t));
                }
                layers.push(Layer::noise(0.2, 1200.0, 0.15).at(0.02));
                let mut s = Sound::new(layers);
                s.gain = 0.3;
                s
            }
            Cue::Paper => {
                let mut s =
                    Sound::new(vec![Layer::noise(0.5, 5000.0, 0.12).env(0.02, 0.03, 0.12), Layer::noise(0.4, 3000.0, 0.2).env(0.04, 0.02, 0.2).at(0.08)]);
                s.gain = 0.3;
                s
            }
            Cue::Saved => blip(&[(523.3, 0.0), (659.3, 0.08), (784.0, 0.16)], 0.3, 0.22),
            Cue::Start => {
                // a ship's bell, struck twice
                let mut s = super::bell(2);
                s.gain = 0.45;
                s
            }
        }
    }
}

/// Short clean tones at (pitch, start): the menus.
fn blip(notes: &[(f32, f32)], len: f32, gain: f32) -> Sound {
    let mut s = Sound::new(notes.iter().map(|&(f, t)| Layer::new(Wave::Triangle, f, 0.5, len).at(t)).collect());
    s.gain = gain;
    s
}

/// Cloth, leaves, grass.
fn rustle(gain: f32, len: f32, k: f32) -> Sound {
    let mut s = Sound::new(vec![
        Layer::noise(0.5, 4200.0 * k, len * 0.5).env(len * 0.2, 0.0, len * 0.5),
        Layer::noise(0.4, 2600.0 * k, len * 0.6).env(len * 0.15, 0.0, len * 0.6).at(len * 0.35),
    ]);
    s.gain = gain;
    s
}

/// A few bubbles rising: quick upward chirps.
pub fn bubbles(rng: &mut Rng, n: usize, from: f32) -> Vec<Layer> {
    (0..n)
        .map(|i| {
            let f = rng.range_f(300.0, 700.0);
            Layer::new(Wave::Sine, f, 0.18, 0.05).glide(f * 2.2).at(from + i as f32 * rng.range_f(0.04, 0.12))
        })
        .collect()
}

fn footstep(s: Surface, run: bool, k: f32) -> Sound {
    let mut snd = match s {
        Surface::Sand => Sound::new(vec![Layer::noise(0.6, 2200.0 * k, 0.12).env(0.02, 0.02, 0.12), Layer::noise(0.4, 600.0, 0.1).env(0.01, 0.02, 0.1)]),
        Surface::Earth => {
            Sound::new(vec![Layer::noise(1.0, 650.0 * k, 0.09).env(0.004, 0.02, 0.09), Layer::noise(0.25, 3000.0 * k, 0.08).env(0.02, 0.0, 0.08).at(0.02)])
        }
        Surface::Stone => Sound::new(vec![Layer::noise(0.7, 1800.0 * k, 0.05), Layer::new(Wave::Triangle, 260.0 * k, 0.2, 0.04)]),
        Surface::Wood => Sound::new(vec![
            Layer::new(Wave::Triangle, 120.0 * k, 0.4, 0.09).glide(95.0),
            Layer::noise(0.4, 1100.0 * k, 0.05),
            Layer::new(Wave::Sine, 240.0 * k, 0.15, 0.12),
        ]),
        Surface::Shallows => Sound::new(vec![Layer::noise(0.6, 2000.0 * k, 0.25).env(0.02, 0.04, 0.25), Layer::noise(0.4, 700.0, 0.3).env(0.03, 0.02, 0.3)]),
    };
    snd.gain = if run { 0.75 } else { 0.55 };
    snd
}

fn swing(w: Weapon, k: f32) -> Sound {
    let mut s = match w {
        Weapon::Bow => Sound::new(vec![
            // the string's twang and the arrow's hiss
            Layer::new(Wave::Triangle, 180.0 * k, 0.6, 0.18).glide(150.0).vib(30.0, 0.02),
            Layer::new(Wave::Saw, 360.0 * k, 0.15, 0.1).lp(1500.0),
            Layer::noise(0.3, 5000.0, 0.25).env(0.02, 0.05, 0.25).at(0.03),
        ]),
        Weapon::Spear => Sound::new(vec![Layer::noise(0.6, 1800.0 * k, 0.2).env(0.08, 0.0, 0.2)]),
        Weapon::Blade => Sound::new(vec![Layer::noise(0.6, 3200.0 * k, 0.15).env(0.07, 0.0, 0.15), Layer::new(Wave::Sine, 520.0 * k, 0.05, 0.15).glide(300.0)]),
        Weapon::Bolas => {
            // whirling overhead, then let fly
            let mut l: Vec<Layer> = (0..4).map(|i| Layer::noise(0.4, 1400.0 * k, 0.12).env(0.06, 0.0, 0.12).at(i as f32 * 0.16)).collect();
            l.push(Layer::noise(0.5, 2400.0, 0.3).env(0.05, 0.0, 0.3).at(0.66));
            Sound::new(l)
        }
    };
    s.gain = 0.5;
    s
}

/// A stroke of work at a station.
fn work(st: Station, rng: &mut Rng, k: f32) -> Sound {
    let mut s = match st {
        // knotting, whittling, lashing: cloth and a knife
        Station::Hand => Sound::new(vec![
            Layer::noise(0.4, 3800.0 * k, 0.15).env(0.03, 0.0, 0.15),
            Layer::noise(0.3, 1800.0 * k, 0.12).env(0.02, 0.0, 0.12).at(0.2),
            Layer::new(Wave::Triangle, 900.0 * k, 0.1, 0.04).at(0.3),
        ]),
        // hammer on the anvil: a bright ring
        Station::Smith => {
            let f = 1450.0 * k;
            Sound::new(vec![
                Layer::new(Wave::Sine, f, 0.5, 0.7),
                Layer::new(Wave::Sine, f * 2.71, 0.2, 0.35),
                Layer::new(Wave::Sine, f * 4.1, 0.1, 0.15),
                Layer::noise(0.5, 4000.0, 0.03),
                // and the bounce
                Layer::new(Wave::Sine, f, 0.2, 0.3).at(0.14),
            ])
        }
        // scraping a hide on the frame
        Station::Tannery => {
            Sound::new(vec![Layer::noise(0.5, 1300.0 * k, 0.3).env(0.12, 0.05, 0.3), Layer::noise(0.4, 1100.0 * k, 0.3).env(0.12, 0.05, 0.3).at(0.4)])
        }
        // bellows and the roar of the fire
        Station::Forge => {
            let mut l = vec![Layer::noise(0.7, 600.0, 0.5).env(0.25, 0.1, 0.5), Layer::noise(0.3, 2400.0, 0.4).env(0.2, 0.05, 0.4)];
            for i in 0..3 {
                l.push(Layer::noise(0.2, 5000.0, 0.02).at(0.2 + i as f32 * rng.range_f(0.05, 0.2)));
            }
            Sound::new(l)
        }
    };
    s.gain = match st {
        Station::Smith => 0.45,
        _ => 0.7,
    };
    s
}
