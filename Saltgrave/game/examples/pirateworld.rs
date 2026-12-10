//! The pirate world left to run on its own: bands muster at the Crown, settle islands, fight
//! each other, take prizes and get wiped out, and new bands take their place.
//!
//! `cargo run --release --example pirateworld -- [minutes] [seed]`

use saltgrave::ship::Faction;
use saltgrave::world::World;
use std::collections::{HashMap, HashSet};

fn main() {
    let mins: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(60);
    let seed: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(7);
    let mut w = World::new(seed);
    let pid = w.player;
    // you stay in port: this is the pirates' world
    let _ = pid;
    let ticks = saltgrave::pirates::secs(mins * 60);
    let mut seen: HashMap<u32, (usize, u64)> = HashMap::new(); // band -> (home, born)
    let mut fights: HashSet<(u32, u32)> = HashSet::new();
    let (mut wiped, mut prizes, mut max_fleet, mut max_bands) = (0, 0, 0, 0);
    let mut sizes: HashMap<u32, usize> = HashMap::new();
    let mut freed: Vec<usize> = Vec::new();
    let mut reclaimed = 0;
    let t0 = std::time::Instant::now();
    for k in 0..ticks {
        w.step();
        let now: HashSet<u32> = w.bands.iter().map(|b| b.id).collect();
        for b in &w.bands {
            if !seen.contains_key(&b.id) {
                if freed.contains(&b.home) {
                    reclaimed += 1;
                }
                seen.insert(b.id, (b.home, k));
            }
            let n = b.members.len();
            let was = sizes.insert(b.id, n).unwrap_or(1);
            if n > was {
                prizes += n - was;
            }
            max_fleet = max_fleet.max(n);
            // who's fighting whom
            for m in &b.members {
                if let Some(t) = w.ais.iter().find(|a| a.ship == m.ship).and_then(|a| a.target) {
                    if let Some(ts) = w.ship(t) {
                        if ts.faction == Faction::Pirate && ts.band != 0 && ts.band != b.id {
                            fights.insert((b.id.min(ts.band), b.id.max(ts.band)));
                        }
                    }
                }
            }
        }
        max_bands = max_bands.max(w.bands.len());
        for (id, (home, born)) in seen.clone() {
            if !now.contains(&id) && sizes.contains_key(&id) {
                sizes.remove(&id);
                wiped += 1;
                let free = !w.bands.iter().any(|b| b.home == home);
                freed.push(home);
                println!(
                    "{:>6.1} min: band {id} wiped out after {:.1} min; its island is {}",
                    k as f32 * 0.6 / 60.0,
                    (k - born) as f32 * 0.6 / 60.0,
                    if free { "free again" } else { "STILL HELD" }
                );
            }
        }
        if k % saltgrave::pirates::secs(600) == 0 && k > 0 {
            let fleets: Vec<usize> = w.bands.iter().map(|b| b.members.len()).collect();
            let (aboard, full, laid) = manning(&w);
            let pools: f32 = w.bands.iter().map(|b| b.hands).sum::<f32>() / w.bands.len().max(1) as f32;
            println!(
                "{:>6.1} min: {} bands at sea, fleets {:?}; {:.0}% manned, {} waiting at home for hands, {:.0} idle hands per island",
                k as f32 * 0.6 / 60.0,
                w.bands.len(),
                fleets,
                aboard / full.max(1.0) * 100.0,
                laid,
                pools
            );
            let pacts: Vec<usize> = w.factions.alliances.iter().map(|a| a.bands.len()).collect();
            println!("{:>6.1} min: alliances {:?}, {} bands at war", k as f32 * 0.6 / 60.0, pacts, w.factions.wars.len());
        }
    }
    let l = &w.prizes.log;
    println!(
        "\nFights: set out to take {} ships and to sink {} ({:.0}% take), {} gave up and sank her instead; {} boardings ended with a crew striking, {} boarders thrown back",
        l.aimed_take,
        l.aimed_sink,
        l.aimed_take as f32 * 100.0 / (l.aimed_take + l.aimed_sink).max(1) as f32,
        l.gave_up,
        l.struck,
        l.repelled
    );
    println!(
        "Prizes: {} kept in a fleet, {} stripped and scuttled. Hands: {} pressed from beaten crews, {} drafted across as prize crews, {} rowed out from island pools; {:.1} ship-minutes laid up with the pool dry",
        l.kept,
        l.scuttled,
        l.pressed,
        l.drafted,
        l.recruited,
        l.laid_up as f32 * 0.6 / 60.0
    );
    let f = &w.factions.log;
    println!(
        "Factions: {} alliances formed, {} bands joined one, {} wars declared, biggest alliance {} bands, {} dissolved; {} flares sent up, {} answered; {} mutinies ({} broke away, {} flagships took their band out)",
        f.alliances, f.joined, f.wars, f.biggest, f.dissolved, f.flares, f.answered, f.mutinies, f.broke_away, f.left
    );
    println!(
        "\n{} sim minutes in {:.1}s: {} bands mustered, most at once {}, {} rival pairs came to blows, {} prizes taken, biggest fleet {}, {} bands wiped out, {} of their islands claimed again",
        mins,
        t0.elapsed().as_secs_f32(),
        seen.len(),
        max_bands,
        fights.len(),
        prizes,
        max_fleet,
        wiped,
        reclaimed
    );
}

/// Hands aboard band ships, their full crews, and how many are lying at home waiting for hands.
fn manning(w: &World) -> (f32, f32, usize) {
    let (mut aboard, mut full, mut laid) = (0.0, 0.0, 0);
    for b in &w.bands {
        for m in &b.members {
            if let Some(s) = w.ship(m.ship) {
                let tier = w.pirate_cfg.tier_of(s.kind);
                aboard += s.crew;
                full += if tier == 0 { w.pirate_cfg.small_crew.min(s.spec().crew) } else { s.spec().crew };
                if m.stage == saltgrave::pirates::Stage::Repairing && b.hands < 1.0 {
                    laid += 1;
                }
            }
        }
    }
    (aboard, full, laid)
}
