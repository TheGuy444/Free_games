use saltgrave::terrain::*;
use saltgrave::world::*;
fn main() {
    let mut w = World::new(7);
    let t = &w.terrain;
    // ASCII map at 1/2 scale
    for y in (0..MAP).step_by(3) {
        let mut line = String::new();
        for x in (0..MAP).step_by(2) {
            let h = t.h_tile(x, y);
            let c = if t.islands.iter().any(|i| (i.dock.0 - x).abs() <= 1 && (i.dock.1 - y).abs() <= 1) {
                'D'
            } else if h > 0.0 {
                '#'
            } else if t.in_lane(x, y) {
                '='
            } else if t.current[idx(x, y)] != 0 {
                '~'
            } else if h > H_SMALL_HULL {
                ':'
            } else if t.in_crown(x, y) {
                '.'
            } else if h < H_DEEP_HULL {
                ' '
            } else {
                ','
            };
            line.push(c);
        }
        println!("{}", line);
    }
    for i in &t.islands {
        println!("{:?} {:20} c=({:.0},{:.0}) dock={:?} res={:?} owner={:?}", i.kind, i.name, i.center.x, i.center.y, i.dock, i.deposits, i.owner);
    }
    println!("player ship {:?}", w.player_ship().map(|s| (s.pos, s.kind)));
    let path = w.find_path(w.terrain.hub_dock(w.captain.home), (90, 90), saltgrave::ship::HullKind::Galleon);
    println!("galleon path hub->deep len {}", path.len());
    let t0 = std::time::Instant::now();
    for k in 0..3000 {
        if k % 7 == 0 {
            w.intent.turn = if k % 21 == 0 { 1 } else { 0 };
            w.intent.sail = 1;
        }
        if k % 13 == 0 {
            w.intent.fire_auto = true;
        }
        if k == 5 {
            let _ = w.courier_out();
        }
        w.step();
        if matches!(w.pstate, PlayerState::Captive { .. }) {
            w.pay_ransom();
            if matches!(w.pstate, PlayerState::Captive { .. }) {
                w.walk_the_plank();
            }
        }
        if matches!(w.pstate, PlayerState::Captor { .. }) {
            w.resolve_prisoner(true);
        }
        if matches!(w.pstate, PlayerState::Docked(_)) {
            if w.player == 0 {
                let _ = w.claim_free_cutter();
            }
            w.undock();
        }
    }
    let mut msgs = 0;
    for e in &w.events {
        if let Event::Msg(m, _) = e {
            msgs += 1;
            if msgs < 60 {
                println!("  msg: {}", m);
            }
        }
    }
    println!("3000 ticks in {:?}; ships {} ais {} wrecks {} crates {} msgs {}", t0.elapsed(), w.ships.len(), w.ais.len(), w.wrecks.len(), w.crates.len(), msgs);
    for s in &w.ships {
        println!("  {:?} {:?} {} pos={:?} hull={:.0} crew={:.1} sail={}", s.faction, s.kind, s.name, s.pos, s.hull_hp, s.crew, s.sail);
    }
    println!("sunk {} lost {} objectives {:?}", w.captain.ships_sunk, w.captain.ships_lost, w.captain.objectives);
}
