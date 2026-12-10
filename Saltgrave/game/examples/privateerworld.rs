//! The Crown stores and the privateer companies left to run on their own: the hubs use their
//! stock, the Crown posts orders for what runs short, the companies send ships for it, build new
//! ships out of the stores, and go to war with the pirate bands (and they with them).
//!
//! `cargo run --release --example privateerworld -- [minutes] [seed]`

use saltgrave::privateers::Task;
use saltgrave::world::{DockSite, Event, PlayerState, World};

fn main() {
    let mins: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(120);
    let seed: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(7);
    let mut w = World::new(seed);
    // you stay in port: this is the Crown's world
    let home = w.captain.home;
    w.pstate = PlayerState::Docked(DockSite::Hub(home));
    let ticks = saltgrave::pirates::secs(mins * 60);
    let t0 = std::time::Instant::now();
    let (mut low_ticks, mut samples) = (0u64, 0u64);
    for k in 1..=ticks {
        w.step();
        for e in w.events.drain(..) {
            if let Event::Msg(m, _) = e {
                if m.contains("declare war") || m.contains("launch the") {
                    println!("{:>6.1} min: {}", k as f32 * 0.6 / 60.0, m);
                }
            }
        }
        if k % 100 == 0 {
            for h in 0..w.terrain.hubs.len() {
                for (_, have, par) in w.store_stock(h) {
                    samples += 1;
                    if (have as f32) < par as f32 * w.crown.cfg.low {
                        low_ticks += 1;
                    }
                }
            }
        }
        if k % saltgrave::pirates::secs(20 * 60) == 0 {
            let at_sea: usize = w.crown.companies.iter().map(|c| c.afloat()).sum();
            let runs = w.crown.companies.iter().flat_map(|c| &c.fleet).filter(|s| matches!(s.task, Task::Supply { .. })).count();
            let hunts = w.crown.companies.iter().flat_map(|c| &c.fleet).filter(|s| matches!(s.task, Task::Hunt { .. })).count();
            println!(
                "{:>6.1} min: {} open orders, {} company ships at sea ({} on supply runs, {} hunting), {} bands",
                k as f32 * 0.6 / 60.0,
                w.crown.orders.len(),
                at_sea,
                runs,
                hunts,
                w.bands.len()
            );
            for c in &w.crown.companies {
                let build = c
                    .build
                    .as_ref()
                    .map(|b| format!("{} {:.0}%", b.kind.spec().name, 100.0 * b.progress(w.crown.cfg.slip_ticks(b.kind))))
                    .unwrap_or("-".into());
                println!(
                    "          {}: {} ships, building {}, credit {:.0}, wars on {:?}",
                    c.name,
                    c.fleet.len(),
                    build,
                    c.credit,
                    c.wars.iter().map(|x| x.band).collect::<Vec<_>>()
                );
            }
        }
    }
    let l = &w.crown.log;
    println!(
        "\n{} min in {:.1}s: {} orders posted, {} supply runs, {} goods delivered, {} ships launched, {} lost, {} wars declared by companies, {} by bands, {} lapsed; stock under the order line {:.0}% of the time",
        mins,
        t0.elapsed().as_secs_f32(),
        l.orders,
        l.runs,
        l.delivered,
        l.launched,
        l.lost,
        l.wars_declared,
        l.wars_by_bands,
        l.lapsed,
        100.0 * low_ticks as f32 / samples.max(1) as f32
    );
}
