//! Pirate against pirate: put two band fleets to sea within sight of each other, many times
//! over, and count what becomes of every ship on the losing side: sunk by gunfire, boarded and
//! taken into the winner's fleet, boarded and stripped and scuttled, or got away. Also how
//! often boarders were thrown back, how many beaten hands were pressed into service, and how
//! the winner's hands were spread across its fleet afterwards.
//!
//! `cargo run --release --example boardlab -- [trials]`

use saltgrave::ai::Role;
use saltgrave::ship::{tile_of, HullKind};
use saltgrave::world::World;
use sg_engine::math::{angle_vec, Dir8, Vec2};
use std::collections::{HashMap, HashSet};

use HullKind::{Brigantine as B, Cutter as C, Galleon as G};

const MATCHES: [(&str, &[HullKind], &[HullKind]); 7] = [
    ("Brig v Cutter", &[B], &[C]),
    ("Brig v Brig", &[B], &[B]),
    ("2 Brig v Brig", &[B, B], &[B]),
    ("Galleon v Brig", &[G], &[B]),
    ("Galleon v Galleon", &[G], &[G]),
    ("3 fleet v 2 fleet", &[B, C, B], &[B, C]),
    ("5 fleet v 3 fleet", &[B, C, B, C, B], &[B, C, B]),
];

fn quiet_world(seed: u64) -> World {
    let mut w = World::new(seed);
    let npc: Vec<u32> = w.ais.iter().filter(|a| matches!(a.role, Role::Pirate | Role::Merchant)).map(|a| a.ship).collect();
    for id in npc {
        w.ship_mut(id).unwrap().alive = false;
    }
    w.ais.retain(|a| !matches!(a.role, Role::Pirate | Role::Merchant));
    w.spawn_cd = u32::MAX;
    w.hauler_cd = u32::MAX;
    w.band_cd = u32::MAX;
    w.monsters.kraken = false;
    w.monsters.serpent = false;
    w.undock();
    w
}

fn open_sea(w: &World, skip: usize) -> Vec2 {
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.35;
    let c = w.terrain.center();
    let roomy = |p: Vec2| w.open_deep(p) && (0..8).all(|i| w.open_deep(p + angle_vec(i as f32 / 8.0 * 6.283) * 12.0));
    (0..720).map(|k| c + angle_vec(k as f32 / 720.0 * 6.283) * r).filter(|&p| roomy(p)).cycle().nth(skip).expect("open deep water")
}

#[derive(Default, Clone, Copy)]
struct Tally {
    trials: u32,
    /// Fates of the beaten side's ships, and of the winners' own.
    ships: u32,
    sunk: u32,
    taken: u32,
    scuttled: u32,
    escaped: u32,
    own_sunk: u32,
    own_taken: u32,
    /// Grapples, grapples thrown back, colours struck.
    grapples: u32,
    repelled: u32,
    struck: u32,
    pressed: u32,
    /// Winner's fleet after the fight: ships and crew ratio of the least-manned ship.
    fleet_after: u32,
    worst_manned: f32,
    ticks: u64,
}

fn trial(seed: u64, a_kinds: &[HullKind], b_kinds: &[HullKind]) -> Tally {
    let mut w = quiet_world(seed);
    let skip = (seed as usize * 37) % 40;
    let sea = open_sea(&w, skip);
    let pid = w.player;
    {
        let far = open_sea(&w, (skip + 300) % 600);
        let s = w.ship_mut(pid).unwrap();
        s.pos = tile_of(far);
        s.prev_pos = s.pos;
        s.sail = 0;
    }
    let face = Dir8((seed % 8) as u8);
    let a = w.debug_band_fleet(a_kinds, sea, face).expect("fleet a");
    let b = w.debug_band_fleet(b_kinds, sea + face.vec() * 10.0, face.rot(4)).expect("fleet b");
    let a_ids: Vec<u32> = w.band(a).unwrap().members.iter().map(|m| m.ship).collect();
    let b_ids: Vec<u32> = w.band(b).unwrap().members.iter().map(|m| m.ship).collect();
    let pressed0 = w.prizes.log.pressed;
    let scuttled0 = w.prizes.log.scuttled;
    let struck0 = w.prizes.log.struck;
    let repelled0 = w.prizes.log.repelled;
    let mut changed: HashMap<u32, u32> = HashMap::new(); // ship -> band that took her
    let mut grapples: HashSet<(u32, u32)> = HashSet::new();
    let mut quiet = 0;
    let mut t = Tally { trials: 1, ..Default::default() };
    for k in 0..1500u64 {
        w.step();
        t.ticks = k;
        for g in &w.boardings {
            grapples.insert((g.a, g.b));
        }
        for &id in a_ids.iter().chain(&b_ids) {
            if let Some(s) = w.ship(id) {
                let home = if a_ids.contains(&id) { a } else { b };
                if s.band != 0 && s.band != home {
                    changed.insert(id, s.band);
                }
            }
        }
        let fighting = w.bands.iter().filter(|x| x.id == a || x.id == b).any(|band| {
            band.members.iter().any(|m| {
                w.ais.iter().find(|x| x.ship == m.ship).and_then(|x| x.target).and_then(|t| w.ship(t)).map(|s| s.band == a || s.band == b).unwrap_or(false)
            })
        }) || !w.boardings.is_empty();
        let a_up = w.band(a).is_some();
        let b_up = w.band(b).is_some();
        quiet = if fighting { 0 } else { quiet + 1 };
        if !a_up || !b_up || quiet > 40 {
            break;
        }
    }
    // let the last sinkings finish
    for _ in 0..40 {
        w.step();
    }
    let a_left = w.band(a).map(|x| x.members.len()).unwrap_or(0);
    let b_left = w.band(b).map(|x| x.members.len()).unwrap_or(0);
    // the winner is the side with more ships left (a, on a tie)
    let (win, win_ids, lose_ids) = if a_left >= b_left { (a, &a_ids, &b_ids) } else { (b, &b_ids, &a_ids) };
    let fate = |id: u32, t: &mut Tally, own: bool| {
        let s = w.ship(id);
        let afloat = s.map(|s| s.alive && s.sinking.is_none()).unwrap_or(false);
        let took = changed.get(&id).copied();
        match (afloat, took) {
            (true, Some(_)) if !own => t.taken += 1,
            (true, Some(_)) => t.own_taken += 1,
            (false, Some(_)) if !own => t.scuttled += 1,
            (false, Some(_)) => t.own_taken += 1,
            (false, None) if !own => t.sunk += 1,
            (false, None) => t.own_sunk += 1,
            (true, None) if !own => t.escaped += 1,
            _ => {}
        }
    };
    for &id in lose_ids {
        t.ships += 1;
        fate(id, &mut t, false);
    }
    for &id in win_ids {
        fate(id, &mut t, true);
    }
    // prizes stripped and scuttled never fly the winner's colours: the log has them
    let scuttled = w.prizes.log.scuttled - scuttled0;
    let moved = scuttled.min(t.sunk);
    t.sunk -= moved;
    t.scuttled += moved;
    t.grapples = grapples.len() as u32;
    t.repelled = w.prizes.log.repelled - repelled0;
    t.struck = w.prizes.log.struck - struck0;
    t.pressed = w.prizes.log.pressed - pressed0;
    if let Some(band) = w.band(win) {
        t.fleet_after = band.members.len() as u32;
        t.worst_manned = band.members.iter().filter_map(|m| w.ship(m.ship)).map(|s| s.crew / s.spec().crew).fold(1.0, f32::min);
    }
    t
}

fn pct(n: u32, d: u32) -> String {
    if d == 0 {
        "-".into()
    } else {
        format!("{:.0}%", n as f32 * 100.0 / d as f32)
    }
}

fn main() {
    let trials: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(12);
    println!("| Match | Beaten ships sunk | Taken into fleet | Taken, stripped, scuttled | Got away | Winner's ships lost | Grapples | Thrown back | Struck | Hands pressed | Fleet after | Least-manned ship |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|");
    for (name, a, b) in MATCHES {
        let mut s = Tally::default();
        for seed in 1..=trials {
            let t = trial(seed, a, b);
            s.trials += 1;
            s.ships += t.ships;
            s.sunk += t.sunk;
            s.taken += t.taken;
            s.scuttled += t.scuttled;
            s.escaped += t.escaped;
            s.own_sunk += t.own_sunk;
            s.own_taken += t.own_taken;
            s.grapples += t.grapples;
            s.repelled += t.repelled;
            s.struck += t.struck;
            s.pressed += t.pressed;
            s.fleet_after += t.fleet_after;
            s.worst_manned += t.worst_manned;
            s.ticks += t.ticks;
        }
        let n = s.trials as f32;
        println!(
            "| {} | {} | {} | {} | {} | {:.2} sunk, {:.2} taken | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.0}% |",
            name,
            pct(s.sunk, s.ships),
            pct(s.taken, s.ships),
            pct(s.scuttled, s.ships),
            pct(s.escaped, s.ships),
            s.own_sunk as f32 / n,
            s.own_taken as f32 / n,
            s.grapples as f32 / n,
            s.repelled as f32 / n,
            s.struck as f32 / n,
            s.pressed as f32 / n,
            s.fleet_after as f32 / n,
            s.worst_manned / n * 100.0,
        );
    }
}
