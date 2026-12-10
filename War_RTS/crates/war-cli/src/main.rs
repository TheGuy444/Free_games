//! `war` — headless runner.
//!
//!   war run   [--seed N] [--turns N] [--countries N] [--width N] [--height N] [--threads N] [--every N] [--map]
//!   war bench [--battles N] [--threads N]
//!   war map   [--seed N] [--countries N] [--width N] [--height N]

use std::time::Instant;

mod png;

use war_core::battle::{resolve_all, BattleInput, BattleParams};
use war_core::ids::{CountryId, SubId};
use war_core::ledger::Cause;
use war_core::map::{Resource, Terrain, NO_SUB};
use war_core::render;
use war_core::rng::Rng;
use war_core::world::{Force, Rules, World};
use war_core::worldgen::{generate, GenParams};
use war_core::{ai, turn, Troops, UnitType, TYPES};

struct Args(Vec<String>);

impl Args {
    fn get<T: std::str::FromStr>(&self, name: &str, default: T) -> T {
        let flag = format!("--{name}");
        self.0
            .iter()
            .position(|a| *a == flag)
            .and_then(|i| self.0.get(i + 1))
            .and_then(|v| v.replace('_', "").parse().ok())
            .unwrap_or(default)
    }
    fn has(&self, name: &str) -> bool {
        self.0.iter().any(|a| *a == format!("--{name}"))
    }
}

fn main() {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let cmd = raw.first().cloned().unwrap_or_default();
    let args = Args(raw);
    match cmd.as_str() {
        "run" => run(&args),
        "bench" => bench(&args),
        "map" => {
            let w = make_world(&args);
            describe(&w);
            match args
                .0
                .iter()
                .position(|a| a == "--png")
                .and_then(|i| args.0.get(i + 1))
            {
                Some(path) => write_png(&w, path),
                None => print_map(&w),
            }
        }
        _ => {
            eprintln!("usage: war <run|bench|map> [options]");
            eprintln!("  run   --seed N --turns N --countries N --width N --height N --threads N --every N --map");
            eprintln!("        tuning: --rounds N --break PCT --lethality PCT --frontage PCT --exhaustion PERMILLE --manpower MILLI --army MILLI");
            eprintln!("  bench --battles N --threads N");
            eprintln!("  map   --seed N --countries N --width N --height N [--png FILE]");
            std::process::exit(2);
        }
    }
}

fn make_world(args: &Args) -> World {
    let d = GenParams::default();
    let p = GenParams {
        width: args.get("width", d.width),
        height: args.get("height", d.height),
        countries: args.get("countries", d.countries),
        ..d
    };
    let d = Rules::default();
    let rules = Rules {
        threads: args.get("threads", 0usize),
        max_rounds: args.get("rounds", d.max_rounds),
        break_pct: args.get("break", d.break_pct),
        lethality_pct: args.get("lethality", d.lethality_pct),
        frontage_pct: args.get("frontage", d.frontage_pct),
        exhaustion_permille: args.get("exhaustion", d.exhaustion_permille),
        manpower_per_kpop_milli: args.get("manpower", d.manpower_per_kpop_milli),
        initial_troops_per_kpop_milli: args.get("army", d.initial_troops_per_kpop_milli),
        ..d
    };
    generate(args.get("seed", 1u64), &p, rules)
}

fn m(x: u64) -> String {
    if x >= 1_000_000 {
        format!("{:.2}M", x as f64 / 1e6)
    } else if x >= 1_000 {
        format!("{:.1}k", x as f64 / 1e3)
    } else {
        x.to_string()
    }
}

fn describe(w: &World) {
    let pop: u64 = w.map.subs.iter().map(|s| s.population_k as u64).sum();
    let ind: u64 = w.map.subs.iter().map(|s| s.industry as u64).sum();
    let troops = w.alliance_troops();
    println!(
        "world seed {}: {} countries, {} regions, {} sub-regions, population {}",
        w.seed,
        w.map.countries.len(),
        w.map.regions.len(),
        w.map.subs.len(),
        m(pop * 1000)
    );
    println!(
        "industry {}/turn | armies at start: alliance A {} vs alliance B {}",
        m(ind),
        m(troops[0].total()),
        m(troops[1].total())
    );
}

fn run(args: &Args) {
    let mut w = make_world(args);
    let turns: u32 = args.get("turns", 260);
    let every: u32 = args.get("every", 26);
    describe(&w);
    if args.has("map") {
        print_map(&w);
    }
    println!();
    println!(
        "{:>5} {:>7} {:>9} {:>9} {:>9} {:>8} {:>8} {:>9} {:>9}  biggest battle",
        "turn", "battles", "in battle", "dead", "dead tot", "subs A", "subs B", "army A", "army B"
    );
    let t0 = Instant::now();
    let mut battle_us = 0u64;
    let mut ai_us = 0u64;
    let mut ended = None;
    for _ in 0..turns {
        let ta = Instant::now();
        let orders = ai::plan_all(&w);
        ai_us += ta.elapsed().as_micros() as u64;
        let r = turn::step(&mut w, &orders);
        battle_us += r.battle_micros;
        if (r.turn + 1).is_multiple_of(every.max(1)) || r.turn == 0 {
            let t = w.alliance_troops();
            let big = r
                .biggest
                .first()
                .map(|b| {
                    format!(
                        "{} ({} units, {} dead)",
                        w.map.subs[b.sub.idx()].name,
                        m(b.participants),
                        m(b.dead)
                    )
                })
                .unwrap_or_default();
            println!(
                "{:>5} {:>7} {:>9} {:>9} {:>9} {:>8} {:>8} {:>9} {:>9}  {}",
                r.turn + 1,
                r.battles,
                m(r.participants),
                m(r.dead),
                m(w.ledger.total_dead()),
                w.subs_controlled_by(war_core::Alliance(0)),
                w.subs_controlled_by(war_core::Alliance(1)),
                m(t[0].total()),
                m(t[1].total()),
                big
            );
        }
        if let Some(a) = w.winner() {
            ended = Some((a, w.turn));
            break;
        }
    }
    let wall = t0.elapsed();
    let l = &w.ledger;
    println!();
    match ended {
        Some((a, t)) => println!(
            "WAR OVER on turn {t}: alliance {} wins",
            if a.0 == 0 { "A" } else { "B" }
        ),
        None => println!("after {} turns the war goes on", w.turn),
    }
    println!(
        "dead: {}  (battle {}, encircled {}, cut off {}, starved {})",
        m(l.total_dead()),
        m(l.dead_by_cause(Cause::Battle)),
        m(l.dead_by_cause(Cause::Encircled)),
        m(l.dead_by_cause(Cause::Isolation)),
        m(l.dead_by_cause(Cause::Starvation))
    );
    let recruited: u64 = l.recruited.iter().sum();
    println!(
        "armies at the end: {} ({} field armies on the move)",
        w.armies.len(),
        w.armies.iter().filter(|a| a.goal.is_some()).count()
    );
    println!(
        "battles: {}  avg size {}  largest {}  | recruited {} | sub-regions taken {} | regions taken {}",
        l.battles,
        m(l.battle_participants / l.battles.max(1)),
        m(l.largest_battle),
        m(recruited),
        l.subs_captured,
        l.regions_captured
    );
    println!(
        "time: {:.2}s total, {:.2}s battles, {:.2}s AI, {:.1} ms/turn",
        wall.as_secs_f64(),
        battle_us as f64 / 1e6,
        ai_us as f64 / 1e6,
        wall.as_secs_f64() * 1000.0 / w.turn.max(1) as f64
    );

    // Country table: the war machine.
    println!();
    println!(
        "{:<16} {:>2} {:>8} {:>9} {:>9} {:>8} {:>7} {:>7} {:>6}",
        "country", "al", "regions", "army", "dead", "factory", "steel", "oil", "food"
    );
    let troops = w.troops_by_country();
    let mut idx: Vec<usize> = (0..w.countries.len()).collect();
    idx.sort_by_key(|&c| std::cmp::Reverse(troops[c].total()));
    for c in idx {
        let cs = &w.countries[c];
        let regions = w.region_owner.iter().filter(|o| o.idx() == c).count();
        let e = &cs.econ;
        println!(
            "{:<16} {:>2} {:>8} {:>9} {:>9} {:>8} {:>7} {:>7} {:>6}{}",
            w.map.countries[c].name,
            if w.map.countries[c].alliance.0 == 0 {
                "A"
            } else {
                "B"
            },
            regions,
            m(troops[c].total()),
            m(l.dead_of(CountryId(c as u16))),
            m(e.factory),
            m(e.income[Resource::Steel as usize]),
            m(e.income[Resource::Oil as usize]),
            m(e.income[Resource::Food as usize]),
            if !cs.alive {
                "  (fallen)"
            } else if e.food_short {
                "  (starving)"
            } else {
                ""
            }
        );
    }
    if args.has("map") {
        println!();
        print_map(&w);
    }
    println!("checksum {:016x}", w.checksum());
}

/// The scale gate: a war's worth of battles, 10k-15k units each, individually simulated.
fn bench(args: &Args) {
    let n: u32 = args.get("battles", 2000);
    let threads: usize = args.get("threads", 0);
    let mut rng = Rng::new(0xC0FFEE);
    let inputs: Vec<BattleInput> = (0..n)
        .map(|i| {
            let total = rng.range(10_000, 15_000);
            let att = total * rng.range(40, 60) / 100;
            let side = |r: &mut Rng, n: u32, c: u16| {
                let arm = n * r.range(10, 25) / 100;
                let at = n * r.range(15, 25) / 100;
                vec![Force {
                    country: CountryId(c),
                    troops: Troops::new(n - arm - at, arm, at),
                }]
            };
            BattleInput {
                sub: SubId(i),
                seed: rng.next_u64(),
                defender: 1,
                terrain: [
                    Terrain::Plains,
                    Terrain::Forest,
                    Terrain::Hills,
                    Terrain::Urban,
                ][i as usize % 4],
                defense_pct: rng.range(0, 40),
                sides: [side(&mut rng, att, 0), side(&mut rng, total - att, 1)],
            }
        })
        .collect();
    let units: u64 = inputs
        .iter()
        .flat_map(|i| i.sides.iter().flatten())
        .map(|f| f.troops.total())
        .sum();
    // Fight to a decision so the gate measures full-length battles.
    let p = BattleParams {
        max_rounds: 60,
        break_pct: 35,
        lethality_pct: 100,
    };
    let t = Instant::now();
    let serial = resolve_all(&inputs, p, 1);
    let st = t.elapsed();
    let t = Instant::now();
    let par = resolve_all(&inputs, p, threads);
    let pt = t.elapsed();
    let dead: u64 = serial.iter().map(|o| o.dead()).sum();
    let same = serial
        .iter()
        .zip(&par)
        .all(|(a, b)| a.losses == b.losses && a.winner == b.winner);
    let by_type: Vec<String> = (0..TYPES)
        .map(|t| {
            let d: u64 = serial
                .iter()
                .flat_map(|o| o.losses.iter().flatten())
                .map(|l| l.0[t] as u64)
                .sum();
            format!("{} {}", UnitType::ALL[t].name(), m(d))
        })
        .collect();
    println!(
        "{n} battles, {} units, {} dead ({})",
        m(units),
        m(dead),
        by_type.join(", ")
    );
    println!("1 thread : {:.2}s", st.as_secs_f64());
    println!("parallel : {:.2}s", pt.as_secs_f64());
    println!("same result serial vs parallel: {same}");
    if !same {
        std::process::exit(1);
    }
}

fn write_png(w: &World, path: &str) {
    let rgb = render::render_rgb(w);
    let bytes = png::encode(w.map.width as u32, w.map.height as u32, &rgb);
    match std::fs::write(path, bytes) {
        Ok(()) => println!("wrote {path} ({}x{})", w.map.width, w.map.height),
        Err(e) => {
            eprintln!("can't write {path}: {e}");
            std::process::exit(1);
        }
    }
}

fn print_map(w: &World) {
    // ~160 columns: letter = controlling country (upper = alliance A, lower = B),
    // '*' = battle this turn, '.' = sea.
    let (wd, ht) = (w.map.width as usize, w.map.height as usize);
    let step = (wd / 160).max(1);
    for y in (0..ht).step_by(step * 2) {
        let mut line = String::with_capacity(wd / step);
        for x in (0..wd).step_by(step) {
            let c = w.map.pixels[y * wd + x];
            if c == NO_SUB {
                line.push('.');
                continue;
            }
            let s = &w.subs[c as usize];
            if s.fought {
                line.push('*');
                continue;
            }
            let ci = s.controller.idx();
            let ch = (b'A' + (ci % 26) as u8) as char;
            line.push(if w.map.countries[ci].alliance.0 == 0 {
                ch
            } else {
                ch.to_ascii_lowercase()
            });
        }
        println!("{line}");
    }
}
