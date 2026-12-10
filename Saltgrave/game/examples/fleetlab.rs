//! Pirate fleets against the monsters: for fleets of 1 to 5 ships, raise the kraken (in a
//! storm) and the sea serpent (on a calm night) under the flagship, many times over, and
//! report how each fleet size fares.
//!
//! `cargo run --release --example fleetlab -- [trials]`

use saltgrave::ai::Role;
use saltgrave::ship::{tile_of, HullKind};
use saltgrave::world::World;
use sg_engine::math::{angle_vec, v2, Dir8, Vec2};

/// The fleet a band builds up by conquest: a Brigantine (the first hull that can take prizes),
/// then whatever it captured, big and small.
pub const LINEUP: [HullKind; 5] = [HullKind::Brigantine, HullKind::Cutter, HullKind::Brigantine, HullKind::Cutter, HullKind::Brigantine];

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
    // with room round it for a whole fleet to manoeuvre
    let roomy = |p: Vec2| w.open_deep(p) && (0..8).all(|i| w.open_deep(p + angle_vec(i as f32 / 8.0 * 6.283) * 9.0));
    (0..720).map(|k| c + angle_vec(k as f32 / 720.0 * 6.283) * r).filter(|&p| roomy(p)).cycle().nth(skip).expect("open deep water")
}

#[derive(Default, Clone, Copy)]
struct Tally {
    trials: u32,
    slain: u32,
    fled: u32,
    gave_up: u32,
    ticks: u64,
    sunk: u32,
    hull_lost: f32,
    crew_lost: f32,
    fired: f32,
    /// Kraken: heaves with both sets of arms on (topple tries), second sets beaten back.
    /// Serpent: keels it bucked up under.
    heaves: u32,
    repels: u32,
    bucks: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum Monster {
    Kraken,
    Serpent,
}

fn trial(seed: u64, kinds: &[HullKind], m: Monster) -> (Tally, Vec<String>) {
    let mut w = quiet_world(seed);
    let skip = (seed as usize * 37) % 40;
    let sea = open_sea(&w, skip);
    let far = open_sea(&w, (skip + 300) % 600);
    let pid = w.player;
    {
        let s = w.ship_mut(pid).unwrap();
        s.pos = tile_of(far);
        s.prev_pos = s.pos;
        s.sail = 0;
    }
    let facing = Dir8((seed % 8) as u8);
    let band = w.debug_band_fleet(kinds, sea, facing).expect("a fleet");
    let ids: Vec<u32> = w.band(band).unwrap().members.iter().map(|m| m.ship).collect();
    let flag = ids[0];
    let hull0: f32 = ids.iter().map(|&i| w.ship(i).unwrap().hull_hp).sum();
    let spec_of: Vec<(f32, f32)> = ids.iter().map(|&i| (w.ship(i).unwrap().spec().hull, w.ship(i).unwrap().spec().crew)).collect();
    let crew0: f32 = ids.iter().map(|&i| w.ship(i).unwrap().crew).sum();
    // a few ticks under way first so they're sailing in company
    for _ in 0..5 {
        w.step();
    }
    let hold = |w: &mut World| match m {
        Monster::Kraken => {
            w.storm.pos = sea;
            w.storm.r = 40.0;
            w.storm.vel = v2(0.0, 0.0);
            w.sea.set_weather(9.5, Dir8::W);
        }
        Monster::Serpent => w.sea.set_weather(1.5, Dir8::W),
    };
    match m {
        Monster::Kraken => {
            hold(&mut w);
            assert!(w.raise_kraken(flag), "kraken rises");
        }
        Monster::Serpent => {
            w.clear_storm();
            w.skip_to_hour(23.0);
            hold(&mut w);
            assert!(w.raise_serpent(flag), "serpent rises");
        }
    }
    let mut t = Tally { trials: 1, ..Default::default() };
    let mut fired = vec![false; ids.len()];
    let mut log = Vec::new();
    for k in 0..1500u64 {
        hold(&mut w);
        let hp_before = w.serpent.as_ref().map(|x| x.hp);
        let hold0 = w.kraken.as_ref().map(|x| x.hold);
        w.step();
        if let (Some(h0), Some(x)) = (hold0, &w.kraken) {
            use saltgrave::kraken::{Hold, SECOND_TICKS};
            match (h0, x.hold) {
                (Hold::Reaching(_), Hold::One(n)) if n == SECOND_TICKS => t.repels += 1,
                (Hold::Both(0), _) => t.heaves += 1,
                _ => {}
            }
        }
        if let Some(x) = &w.serpent {
            if x.buck == saltgrave::monsters::serpent::BUCK_TICKS {
                t.bucks += 1;
            }
        }
        if std::env::var("TRACE").is_ok() && m == Monster::Serpent {
            if let Some(x) = &w.serpent {
                let ships: Vec<String> = ids
                    .iter()
                    .filter_map(|&i| w.ship(i))
                    .map(|s| {
                        format!(
                            "{:.1}/{:.1},{:.1} f{} sail{} spd{:.2} {}{}",
                            s.center().dist(x.pos),
                            s.center().x,
                            s.center().y,
                            s.facing.0,
                            s.sail,
                            s.speed_now,
                            if s.reload[0] > 0 { "P" } else { "" },
                            if s.reload[1] > 0 { "S" } else { "" }
                        )
                    })
                    .collect();
                println!("{k:4} {:?} hp {:.0}->{:.0} side {} {:?}", x.phase, hp_before.unwrap_or(0.0), x.hp, x.side, ships);
            }
        }
        for (j, &id) in ids.iter().enumerate() {
            if let Some(s) = w.ship(id) {
                fired[j] |= s.reload.iter().any(|&r| r > 0);
            }
        }
        let (gone, dead, fled, hp) = match m {
            Monster::Kraken => match &w.kraken {
                None => (true, false, false, 0.0),
                Some(x) => (false, x.dead(), !x.active() && !x.dead(), x.hp),
            },
            Monster::Serpent => match &w.serpent {
                None => (true, false, false, 0.0),
                Some(x) => (false, x.dead(), !x.active() && !x.dead(), x.hp),
            },
        };
        if dead {
            t.slain = 1;
        } else if fled && m == Monster::Kraken {
            t.fled = 1;
        } else if fled {
            if hp < 0.31 * if m == Monster::Kraken { saltgrave::kraken::KRAKEN_HP } else { 120.0 } {
                t.fled = 1;
            } else {
                t.gave_up = 1;
            }
        }
        if dead || fled || gone {
            t.ticks = k;
            break;
        }
    }
    for _ in 0..40 {
        w.step();
    }
    for (j, &id) in ids.iter().enumerate() {
        match w.ship(id).filter(|s| s.alive) {
            Some(s) if s.alive && s.sinking.is_none() && s.band == band => {
                t.hull_lost += s.spec().hull - s.hull_hp;
                t.crew_lost += s.spec().crew - s.crew;
            }
            Some(s) => {
                t.sunk += 1;
                t.hull_lost += s.spec().hull;
                t.crew_lost += s.spec().crew;
            }
            None => {
                t.sunk += 1;
                t.hull_lost += spec_of[j].0;
                t.crew_lost += spec_of[j].1;
            }
        }
    }
    t.hull_lost /= hull0.max(1.0);
    t.crew_lost /= crew0.max(1.0);
    t.fired = fired.iter().filter(|&&f| f).count() as f32 / ids.len() as f32;
    if t.sunk > 0 {
        log.push(format!("seed {seed}: {} of {} lost", t.sunk, ids.len()));
    }
    (t, log)
}

fn main() {
    if let Ok(t) = std::env::var("TRACE") {
        let v: Vec<u64> = t.split(',').map(|x| x.parse().unwrap()).collect();
        let (tt, _) = trial(v[0], &LINEUP[..v[1] as usize], Monster::Serpent);
        println!("slain {} fled {}", tt.slain, tt.fled);
        return;
    }
    let trials: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(12);
    for m in [Monster::Kraken, Monster::Serpent] {
        println!("\n== {} ==", if m == Monster::Kraken { "Kraken (storm, force 9.5)" } else { "Sea serpent (calm night)" });
        let (a, b) = if m == Monster::Kraken { ("took one", "-") } else { ("drove off", "gave up") };
        let extra = if m == Monster::Kraken { "heaves  beat back" } else { "keels bucked" };
        println!(
            "{:<9} {:>6} {:>9} {:>8} {:>6} {:>9} {:>10} {:>10} {:>10}  {}",
            "ships", "slain", a, b, "secs", "sunk/run", "hull lost", "crew lost", "in action", extra
        );
        let rows: Vec<(String, Vec<HullKind>)> =
            std::iter::once(("1 cutter".to_string(), vec![HullKind::Cutter])).chain((1..=5).map(|n| (n.to_string(), LINEUP[..n].to_vec()))).collect();
        for (label, kinds) in rows {
            let mut sum = Tally::default();
            for s in 0..trials {
                let (t, _log) = trial(1000 + s, &kinds, m);
                sum.trials += 1;
                sum.slain += t.slain;
                sum.fled += t.fled;
                sum.gave_up += t.gave_up;
                sum.ticks += t.ticks;
                sum.sunk += t.sunk;
                sum.hull_lost += t.hull_lost;
                sum.crew_lost += t.crew_lost;
                sum.fired += t.fired;
                sum.heaves += t.heaves;
                sum.repels += t.repels;
                sum.bucks += t.bucks;
            }
            let k = sum.trials as f32;
            println!(
                "{:<9} {:>5.0}% {:>8.0}% {:>7.0}% {:>6.0} {:>9.2} {:>9.0}% {:>9.0}% {:>9.0}%  {}",
                label,
                sum.slain as f32 / k * 100.0,
                sum.fled as f32 / k * 100.0,
                sum.gave_up as f32 / k * 100.0,
                sum.ticks as f32 / k * 0.6,
                sum.sunk as f32 / k,
                sum.hull_lost / k * 100.0,
                sum.crew_lost / k * 100.0,
                sum.fired / k * 100.0,
                if m == Monster::Kraken {
                    format!("{:>6.2} {:>10.2}", sum.heaves as f32 / k, sum.repels as f32 / k)
                } else {
                    format!("{:>12.2}", sum.bucks as f32 / k)
                }
            );
        }
    }
}
