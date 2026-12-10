//! Life under the surface, round a diver: reef fish in schools, groupers, crabs on the sand,
//! octopuses in the rocks, eels in their dens, rays gliding over the bottom, sea turtles,
//! drifting jellyfish, and sharks out over deeper water.
//!
//! Each kind is one row of [`FAUNA`]: its name, how tough it is, how deep it lives, what it
//! leaves, and what it does to a diver who gets too close. Its behaviour is a branch of
//! `reef_move`, and its look is `render::underwater`.
//!
//! The reef only lives while you're in the water (spawned in round you, let go when you're
//! well away or back ashore), and it rolls its own dice ([`Reef::rng`]) so it never shifts the
//! rest of the simulation.
//!
//! You hunt it with the **spear**, the only weapon that works under water. Crabs you can grab by
//! hand. Turtles you leave be.

use crate::diving::HAND_REACH;
use crate::forage::Thing;
use crate::gear::SPEAR_REACH;
use crate::items::Item;
use crate::skills::Skill;
use crate::world::World;
use sg_engine::math::{angle_vec, lerp_angle, Vec2};
use sg_engine::rng::Rng;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fauna {
    ReefFish,
    Grouper,
    Crab,
    Octopus,
    Eel,
    Ray,
    Turtle,
    Jellyfish,
    Shark,
}

/// How a diver may take one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Take {
    Spear,
    /// By hand (or spear).
    Hand,
    /// Not at all.
    Never,
}

/// Everything the game knows about one kind of reef life. One row per kind in [`FAUNA`].
#[derive(Clone, Copy, Debug)]
pub struct FaunaDef {
    pub kind: Fauna,
    pub name: &'static str,
    /// Spear hits (2 damage each) it takes.
    pub hp: u8,
    /// The water depths it lives in (terrain units).
    pub depth: (f32, f32),
    /// Where in the water it swims: 0 on the seabed .. 1 at the surface.
    pub lift: (f32, f32),
    /// Most of it round you at once.
    pub most: usize,
    /// How often it's picked when there's room for it.
    pub weight: f32,
    /// What a kill leaves for your pack.
    pub loot: (Thing, u8),
    /// Diving experience for taking one.
    pub xp: u32,
    /// Breath it costs you when it stings or bites (0: harmless), and how close it has to be.
    pub harm: u32,
    pub harm_r: f32,
    pub take: Take,
}

const FISH: Thing = Thing::Goods(Item::Fish);

/// The reef's creatures. Add a kind: a [`Fauna`] variant, a row here, a branch in `reef_move`
/// if it behaves differently, and its model in `render::underwater`.
pub const FAUNA: [FaunaDef; 9] = [
    FaunaDef {
        kind: Fauna::ReefFish,
        name: "reef fish",
        hp: 1,
        depth: (0.12, 0.9),
        lift: (0.2, 0.7),
        most: 14,
        weight: 5.0,
        loot: (FISH, 1),
        xp: 6,
        harm: 0,
        harm_r: 0.0,
        take: Take::Spear,
    },
    FaunaDef {
        kind: Fauna::Grouper,
        name: "grouper",
        hp: 2,
        depth: (0.2, 1.4),
        lift: (0.05, 0.3),
        most: 2,
        weight: 1.0,
        loot: (FISH, 3),
        xp: 18,
        harm: 0,
        harm_r: 0.0,
        take: Take::Spear,
    },
    FaunaDef {
        kind: Fauna::Crab,
        name: "crab",
        hp: 1,
        depth: (0.12, 0.5),
        lift: (0.0, 0.0),
        most: 3,
        weight: 1.5,
        loot: (Thing::Meat, 1),
        xp: 5,
        harm: 0,
        harm_r: 0.0,
        take: Take::Hand,
    },
    FaunaDef {
        kind: Fauna::Octopus,
        name: "octopus",
        hp: 2,
        depth: (0.14, 0.8),
        lift: (0.0, 0.02),
        most: 1,
        weight: 0.6,
        loot: (Thing::Meat, 2),
        xp: 20,
        harm: 0,
        harm_r: 0.0,
        take: Take::Spear,
    },
    FaunaDef {
        kind: Fauna::Eel,
        name: "moray eel",
        hp: 2,
        depth: (0.15, 1.0),
        lift: (0.0, 0.03),
        most: 2,
        weight: 0.7,
        loot: (FISH, 2),
        xp: 16,
        harm: 6,
        harm_r: 0.2,
        take: Take::Spear,
    },
    FaunaDef {
        kind: Fauna::Ray,
        name: "stingray",
        hp: 2,
        depth: (0.15, 1.2),
        lift: (0.0, 0.06),
        most: 2,
        weight: 0.8,
        loot: (FISH, 2),
        xp: 14,
        harm: 0,
        harm_r: 0.0,
        take: Take::Spear,
    },
    FaunaDef {
        kind: Fauna::Turtle,
        name: "sea turtle",
        hp: 3,
        depth: (0.15, 1.6),
        lift: (0.3, 0.8),
        most: 1,
        weight: 0.5,
        loot: (Thing::Meat, 0),
        xp: 0,
        harm: 0,
        harm_r: 0.0,
        take: Take::Never,
    },
    FaunaDef {
        kind: Fauna::Jellyfish,
        name: "jellyfish",
        hp: 1,
        depth: (0.3, 1.6),
        lift: (0.3, 0.9),
        most: 4,
        weight: 1.0,
        loot: (Thing::Meat, 0),
        xp: 0,
        harm: 5,
        harm_r: 0.16,
        take: Take::Never,
    },
    FaunaDef {
        kind: Fauna::Shark,
        name: "reef shark",
        hp: 3,
        depth: (0.7, 1.6),
        lift: (0.15, 0.6),
        most: 1,
        weight: 0.35,
        loot: (Thing::Meat, 3),
        xp: 45,
        harm: 12,
        harm_r: 0.24,
        take: Take::Spear,
    },
];

impl Fauna {
    pub fn def(self) -> &'static FaunaDef {
        &FAUNA[FAUNA.iter().position(|d| d.kind == self).unwrap()]
    }
    pub fn name(self) -> &'static str {
        self.def().name
    }
}

/// One creature under the water.
#[derive(Clone, Debug)]
pub struct Swimmer {
    pub kind: Fauna,
    pub pos: Vec2,
    pub prev: Vec2,
    /// Radians, 0 = north.
    pub heading: f32,
    pub prev_heading: f32,
    /// Height in the water: 0 on the seabed .. 1 at the surface.
    pub lift: f32,
    pub hp: u8,
    pub seed: u32,
    /// Where it lives (an eel's den, an octopus's rock), or a school's center.
    pub home: Vec2,
    /// Ticks it keeps fleeing from you.
    pub fleeing: u32,
    /// Ticks before it can sting or bite again.
    pub cooldown: u32,
    /// Animation phase (fins, tentacles, bell).
    pub phase: f32,
}

/// The reef round a diver, and the oyster beds they've picked.
#[derive(Clone, Debug)]
pub struct Reef {
    pub rng: Rng,
    pub life: Vec<Swimmer>,
    /// Picked oyster tiles, and the tick each grows back.
    pub picked: HashMap<(i32, i32), u64>,
}

impl Reef {
    pub fn new(seed: u64) -> Reef {
        Reef { rng: Rng::new(seed ^ 0x2eef_15d1), life: Vec::new(), picked: HashMap::new() }
    }
}

/// Reef life is kept this close to the diver.
const KEEP_R: f32 = 9.0;
/// And spawned in this far off.
const SPAWN_R: (f32, f32) = (2.0, 6.0);

/// What came of a spear thrust or a grab.
#[derive(Clone, Debug, PartialEq)]
pub struct Catch {
    pub hit: bool,
    pub killed: bool,
    pub got: u32,
    pub text: String,
}

impl World {
    /// Reef creatures within `r` of `p`, nearest first.
    pub fn reef_near(&self, p: Vec2, r: f32) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.reef.life.len()).filter(|&i| self.reef.life[i].pos.dist(p) < r).collect();
        v.sort_by(|&a, &b| self.reef.life[a].pos.dist(p).total_cmp(&self.reef.life[b].pos.dist(p)));
        v
    }

    pub(crate) fn reef_tick(&mut self) {
        let f = self.diver.pos;
        self.reef.life.retain(|c| c.pos.dist(f) < KEEP_R && c.hp > 0);
        if self.tick % 4 == 0 {
            self.reef_spawn(f);
        }
        self.reef_move(f);
    }

    fn reef_spawn(&mut self, f: Vec2) {
        let a = self.reef.rng.range_f(0.0, std::f32::consts::TAU);
        let p = f + angle_vec(a) * self.reef.rng.range_f(SPAWN_R.0, SPAWN_R.1);
        let d = self.water_depth(p);
        if d <= 0.03 {
            return;
        }
        let room: Vec<&FaunaDef> =
            FAUNA.iter().filter(|k| d >= k.depth.0 && d <= k.depth.1 && self.reef.life.iter().filter(|c| c.kind == k.kind).count() < k.most).collect();
        let total: f32 = room.iter().map(|k| k.weight).sum();
        if total <= 0.0 {
            return;
        }
        let mut roll = self.reef.rng.range_f(0.0, total);
        let mut pick = room[0];
        for k in &room {
            if roll < k.weight {
                pick = k;
                break;
            }
            roll -= k.weight;
        }
        let heading = self.reef.rng.range_f(0.0, std::f32::consts::TAU);
        if pick.kind == Fauna::ReefFish {
            // a school
            let n = self.reef.rng.range_i(4, 7).min((pick.most - self.reef.life.iter().filter(|c| c.kind == Fauna::ReefFish).count()) as i32);
            let lift = self.reef.rng.range_f(pick.lift.0, pick.lift.1);
            for _ in 0..n {
                let o = angle_vec(self.reef.rng.range_f(0.0, std::f32::consts::TAU)) * self.reef.rng.range_f(0.05, 0.35);
                let l = (lift + self.reef.rng.range_f(-0.08, 0.08)).clamp(0.05, 0.9);
                self.add_swimmer(Fauna::ReefFish, p + o, heading, l);
                if let Some(c) = self.reef.life.last_mut() {
                    c.home = p;
                }
            }
        } else {
            let lift = self.reef.rng.range_f(pick.lift.0, pick.lift.1);
            self.add_swimmer(pick.kind, p, heading, lift);
        }
    }

    /// Put a creature in the water (tests and screenshots; normally they come on their own).
    pub fn add_swimmer(&mut self, kind: Fauna, pos: Vec2, heading: f32, lift: f32) {
        let seed = self.reef.rng.next_u32();
        let phase = (seed % 1000) as f32 * 0.001;
        self.reef.life.push(Swimmer {
            kind,
            pos,
            prev: pos,
            heading,
            prev_heading: heading,
            lift,
            hp: kind.def().hp,
            seed,
            home: pos,
            fleeing: 0,
            cooldown: 0,
            phase,
        });
    }

    fn reef_move(&mut self, diver: Vec2) {
        let under = self.diver.under;
        let mut hurts: Vec<(u32, String)> = Vec::new();
        for i in 0..self.reef.life.len() {
            let mut c = self.reef.life[i].clone();
            c.prev = c.pos;
            c.prev_heading = c.heading;
            c.cooldown = c.cooldown.saturating_sub(1);
            c.fleeing = c.fleeing.saturating_sub(1);
            let def = c.kind.def();
            let to_diver = diver - c.pos;
            let near = to_diver.len();
            let away = (-to_diver).x.atan2(to_diver.y);
            let toward = to_diver.x.atan2(-to_diver.y);
            let wob = ((self.tick as f32 * 0.07) + (c.seed % 97) as f32).sin();
            let (want, speed) = match c.kind {
                Fauna::ReefFish => {
                    c.phase = (c.phase + 0.25).fract();
                    if under && near < 0.6 || c.fleeing > 0 {
                        (away, 0.09)
                    } else {
                        // round and round their patch of reef
                        let back = c.home - c.pos;
                        let h = if back.len() > 0.8 { back.x.atan2(-back.y) } else { c.heading + wob * 0.15 };
                        (h, 0.03)
                    }
                }
                Fauna::Grouper | Fauna::Turtle => {
                    c.phase = (c.phase + 0.05).fract();
                    if c.fleeing > 0 {
                        (away, 0.06)
                    } else {
                        (c.heading + wob * 0.05, if c.kind == Fauna::Turtle { 0.035 } else { 0.015 })
                    }
                }
                Fauna::Crab => {
                    c.phase = (c.phase + 0.2).fract();
                    // scuttles a bit, then sits
                    if under && near < 0.4 || c.fleeing > 0 {
                        (away, 0.025)
                    } else if (self.tick + c.seed as u64) % 30 < 8 {
                        (c.heading + std::f32::consts::FRAC_PI_2 * wob.signum(), 0.012)
                    } else {
                        (c.heading, 0.0)
                    }
                }
                Fauna::Octopus => {
                    c.phase = (c.phase + 0.04).fract();
                    if c.fleeing > 0 {
                        (away, 0.08)
                    } else {
                        let back = c.home - c.pos;
                        (back.x.atan2(-back.y), (back.len() * 0.3).min(0.02))
                    }
                }
                Fauna::Eel => {
                    // stays in its den, and lunges at a diver who comes too close
                    c.phase = (c.phase + 0.1).fract();
                    if under && def.harm > 0 && near < def.harm_r && c.cooldown == 0 {
                        hurts.push((def.harm, "A moray eel lunges out of the rocks and bites you!".into()));
                        c.cooldown = 15;
                    }
                    (c.heading + wob * 0.05, 0.0)
                }
                Fauna::Ray => {
                    c.phase = (c.phase + 0.03).fract();
                    if c.fleeing > 0 {
                        (away, 0.07)
                    } else {
                        (c.heading + 0.03 + wob * 0.02, 0.03)
                    }
                }
                Fauna::Jellyfish => {
                    c.phase = (c.phase + 0.06).fract();
                    c.lift = (c.lift + wob * 0.004).clamp(def.lift.0, def.lift.1);
                    if under && near < def.harm_r && c.cooldown == 0 {
                        hurts.push((def.harm, "A jellyfish stings you: it burns!".into()));
                        c.cooldown = 10;
                    }
                    (c.heading + wob * 0.02, 0.006)
                }
                Fauna::Shark => {
                    c.phase = (c.phase + 0.08).fract();
                    if c.fleeing > 0 || !under {
                        (away, 0.07)
                    } else if c.cooldown == 0 && near < 2.5 {
                        // a pass at you
                        if near < def.harm_r {
                            hurts.push((def.harm, "A reef shark slams into you!".into()));
                            c.cooldown = 40;
                            c.fleeing = 12;
                        }
                        (toward, 0.08)
                    } else {
                        // circling at a distance
                        (toward + std::f32::consts::FRAC_PI_2 * 1.1, 0.05)
                    }
                }
            };
            c.heading = lerp_angle(c.heading, want, 0.3);
            if speed > 0.0 {
                let next = c.pos + angle_vec(c.heading) * speed;
                let d = self.water_depth(next);
                if d >= def.depth.0 * 0.5 && d > 0.03 {
                    c.pos = next;
                } else {
                    c.heading += 0.8;
                }
            }
            self.reef.life[i] = c;
        }
        for (n, why) in hurts {
            self.lose_breath(n, why);
        }
    }

    /// Thrust your spear at creature `i`, or grab it by hand if it's a crab beside you.
    pub fn spear_fish(&mut self, i: usize) -> Result<Catch, String> {
        if !self.diver.under {
            return Err("Dive down first [Space]".into());
        }
        let c = self.reef.life.get(i).ok_or("It's gone")?.clone();
        let def = c.kind.def();
        let d = c.pos.dist(self.diver.pos);
        let by_hand = def.take == Take::Hand && d < HAND_REACH;
        match def.take {
            Take::Never if c.kind == Fauna::Turtle => return Err("Leave the turtle be: sailors say they guide the lost home".into()),
            Take::Never => return Err(format!("You can't catch a {}", def.name)),
            _ => {}
        }
        let kit = self.captain.pack.spear();
        if !by_hand && kit.is_none() {
            return Err(format!("You need a spear to hunt the {} under water [K]", def.name));
        }
        if !by_hand && d >= SPEAR_REACH {
            return Err(format!("The {} is out of reach", def.name));
        }
        let (dmg, chance) = if by_hand { (1, 0.75) } else { kit.map(|k| (k.dmg, k.chance_at(self.level()))).unwrap() };
        let hit = self.reef.rng.chance(chance);
        if !by_hand {
            self.wear_tool(Thing::Spear);
        }
        let mut out = Catch { hit, killed: false, got: 0, text: String::new() };
        let verb = if by_hand { "You grab at" } else { "Your spear strikes" };
        if !hit {
            let ink = if c.kind == Fauna::Octopus { " in a cloud of ink" } else { "" };
            out.text = if by_hand { format!("The {} scuttles out of your fingers", def.name) } else { format!("You miss: the {} darts away{}", def.name, ink) };
            if let Some(s) = self.reef.life.get_mut(i) {
                s.fleeing = 15;
            }
            return Ok(out);
        }
        let s = &mut self.reef.life[i];
        s.hp = s.hp.saturating_sub(dmg);
        if s.hp > 0 {
            s.fleeing = 10;
            out.text = format!("{} the {}!", verb, def.name);
            return Ok(out);
        }
        out.killed = true;
        let (t, n) = def.loot;
        for _ in 0..n {
            if self.captain.pack.add(t) {
                out.got += 1;
            }
        }
        self.reef.life.remove(i);
        let what = if out.got == 0 {
            "but your pack is full and it drifts away".to_string()
        } else {
            format!("{} {} into your pack", out.got, t.name().to_lowercase())
        };
        out.text = if by_hand { format!("You catch the {}: {}", def.name, what) } else { format!("You spear the {}: {}", def.name, what) };
        self.xp(Skill::Diving, def.xp);
        self.xp(Skill::Fishing, def.xp / 2);
        Ok(out)
    }

    /// What E would do to creature `i` from where the diver is, as a prompt; `None` if nothing.
    pub fn reef_prompt(&self, i: usize) -> Option<String> {
        let c = self.reef.life.get(i)?;
        let def = c.kind.def();
        let d = c.pos.dist(self.diver.pos);
        match def.take {
            Take::Never if d < SPEAR_REACH => Some(format!("A {} drifts by", def.name)),
            Take::Never => None,
            Take::Hand if d < HAND_REACH => Some(format!("[E] Grab the {}", def.name)),
            _ if d < SPEAR_REACH && self.captain.pack.spear().is_some() => Some(format!("[E] Spear the {}", def.name)),
            _ if d < SPEAR_REACH => Some(format!("A {}: you'd need a spear [K]", def.name)),
            _ => None,
        }
    }
}
