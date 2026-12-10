//! A fingerprint of how the AI plays out, for checking a refactor of the AI changes nothing:
//! run it before and after, and the lines must match.
//!
//! Each line is one scenario on one seed: the pirate and Crown world left to run with you in
//! port, and you at sea with a band, a privateer at war with you, and the monsters called up
//! among them. The hash covers every ship's place, heading, sail, hull, rig and crew, every AI's
//! role, target and goal, and the main dice, every tick.
//!
//! `cargo run --release --example aiprint -- [minutes] [seeds]`

use saltgrave::world::World;

struct Fnv(u64);
impl Fnv {
    fn eat(&mut self, x: u64) {
        for b in x.to_le_bytes() {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x100_0000_01b3);
        }
    }
}

fn fold(w: &World, h: &mut Fnv) {
    for s in &w.ships {
        h.eat(s.id as u64);
        h.eat(s.alive as u64 | (s.sinking.is_some() as u64) << 1);
        h.eat((s.pos.0 as u64) << 32 | s.pos.1 as u32 as u64);
        h.eat(s.facing.0 as u64 | (s.sail as u64) << 8);
        h.eat(s.hull_hp.to_bits() as u64 | (s.sails_hp.to_bits() as u64) << 32);
        h.eat(s.crew.to_bits() as u64);
    }
    for a in &w.ais {
        h.eat(a.ship as u64 | (a.target.unwrap_or(0) as u64) << 32);
        h.eat(format!("{:?}", a.role).len() as u64 ^ (a.provoked as u64) << 8);
    }
    h.eat(w.bands.len() as u64);
    h.eat(format!("{:?}", w.rng).bytes().fold(0u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64)));
}

fn in_port(seed: u64, ticks: u64) -> u64 {
    let mut w = World::new(seed);
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    for _ in 0..ticks {
        w.step();
        w.events.clear();
        fold(&w, &mut h);
    }
    h.0
}

fn at_sea(seed: u64, ticks: u64) -> u64 {
    let mut w = World::new(seed);
    w.undock();
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    for k in 0..ticks {
        match k {
            20 => {
                let _ = w.debug_pirates_near_you();
            }
            30 => {
                let _ = w.debug_privateer_near_you(true);
            }
            200 => {
                let _ = w.debug_pirates_near_you();
            }
            400 => {
                if let Some(id) = w.ships.iter().find(|s| s.alive && s.band != 0).map(|s| s.id) {
                    w.force_kraken(id);
                }
            }
            900 => {
                w.force_megalodon();
            }
            1400 => {
                if let Some(id) = w.ships.iter().find(|s| s.alive && s.band != 0).map(|s| s.id) {
                    w.force_serpent(id);
                }
            }
            _ => {}
        }
        w.step();
        w.events.clear();
        fold(&w, &mut h);
    }
    h.0
}

fn main() {
    let mins: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(30);
    let seeds: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(3);
    let ticks = saltgrave::pirates::secs(mins * 60);
    for seed in 1..=seeds {
        println!("seed {seed} in port {:016x}", in_port(seed, ticks));
        println!("seed {seed} at sea  {:016x}", at_sea(seed, ticks));
    }
}
