//! Gunnery lab: fires thousands of broadsides at a target abeam and reports how they fall,
//! by sea state, range, Gunnery level and timing. `cargo run --release --example gunlab`
use saltgrave::ship::{Ammo, Faction, HullKind, Side};
use saltgrave::skills::Skill;
use saltgrave::world::World;
use sg_engine::math::Dir8;

/// Open deep water out in the Reaches, a third of the way to the Storm Wall, clear of
/// currents and the storm (as `tests/sea_and_gunnery.rs` finds it).
fn deep_spot(w: &World) -> (i32, i32) {
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.3;
    let c = w.terrain.center();
    for k in 0..256 {
        let ang = k as f32 / 256.0 * std::f32::consts::TAU;
        for j in 0..6 {
            let p = c + sg_engine::math::angle_vec(ang) * (r + j as f32 * 9.0);
            let (x, y) = (p.x as i32, p.y as i32);
            let ok = (-9..=9).all(|dy| (-9..=9).all(|dx| w.terrain.passable(x + dx, y + dy, true) && w.terrain.current_at(x + dx, y + dy).is_none()));
            let at = sg_engine::math::v2(x as f32, y as f32);
            if ok && w.terrain.sd_at(at) > 12.0 && !w.in_storm(at) {
                return w.tile_at(sg_engine::math::v2(x as f32 + 0.5, y as f32 + 0.5));
            }
        }
    }
    panic!("no spot")
}

/// World units (the ranges in the tables) as ship tiles.
fn tiles(world_units: i32) -> i32 {
    (world_units as f32 / saltgrave::ship::TILE).round() as i32
}

struct Res {
    fired: u32,
    hit: u32,
    short: u32,
    over: u32,
    wide: u32,
    dmg: f32,
}

fn trial(force: f32, range: i32, gunnery: u32, timed: bool, moving: bool, ammo: Ammo, volleys: u32, seed: u64) -> Res {
    let mut w = World::new(seed);
    let pid = w.player;
    w.ships.retain(|s| s.id == pid);
    w.ais.clear();
    w.spawn_cd = u32::MAX;
    w.hauler_cd = u32::MAX;
    w.storm.pos = sg_engine::math::v2(-500.0, -500.0);
    w.fog.clear();
    // beam seas for the shooter: wind (and swell) across the line of fire
    w.sea.set_weather(force, Dir8::E);
    let xp = saltgrave::skills::xp_for_level(gunnery);
    let p = deep_spot(&w);
    let tid = w.spawn_ship(HullKind::Brigantine, Faction::Merchant, "Target", "T", (p.0 + tiles(range), p.1), Dir8::N);
    let mut dmg = 0.0;
    let mut fired_volleys = 0;
    let mut guard = 0;
    while fired_volleys < volleys && guard < volleys * 40 {
        guard += 1;
        // reset positions each volley; shooter sails north, target abeam to starboard
        {
            let s = w.ship_mut(pid).unwrap();
            s.kind = HullKind::Sloop;
            s.pos = p;
            s.prev_pos = p;
            s.facing = Dir8::N;
            s.prev_facing = Dir8::N;
            s.sail = 0;
            s.hold = saltgrave::items::Inv::with(&[(ammo.item(), 999), (saltgrave::items::Item::Powder, 999)]);
            s.ammo = ammo;
            s.hull_hp = 999.0;
            s.reload = [0, 0];
        }
        {
            let t = w.ship_mut(tid).unwrap();
            let tp = (p.0 + tiles(range), p.1);
            t.pos = tp;
            t.prev_pos = tp;
            t.facing = Dir8::N;
            t.prev_facing = Dir8::N;
            t.sail = if moving { 2 } else { 1 };
            t.speed_now = if moving { 1.0 } else { 0.0 };
            t.kind = if moving { HullKind::Cutter } else { HullKind::Brigantine };
            t.hull_hp = 10_000.0;
            t.sails_hp = 10_000.0;
            t.crew = 24.0;
        }
        w.captain.skills.xp[Skill::Gunnery as usize] = xp; // hold the level steady
        let s = w.ship(pid).unwrap().clone();
        let ok = !timed || w.next_lay_error(&s, Side::Starboard).abs() < 1f32.to_radians();
        if ok {
            w.intent.fire = [false, true];
            fired_volleys += 1;
        }
        let before = w.ship(tid).unwrap().hull_hp + w.ship(tid).unwrap().sails_hp;
        for _ in 0..4 {
            w.step();
        }
        dmg += before - (w.ship(tid).unwrap().hull_hp + w.ship(tid).unwrap().sails_hp);
        // let everything land before the next reset
        for _ in 0..40 {
            if w.balls.iter().all(|b| b.dead.is_some()) {
                break;
            }
            w.step();
        }
    }
    let g = w.gun_stats;
    Res { fired: g[0], hit: g[1], short: g[2], over: g[3], wide: g[4], dmg: dmg / volleys as f32 }
}

fn row(label: &str, r: &Res) {
    let f = r.fired.max(1) as f32;
    println!(
        "{:<34} hit {:>5.1}%  short {:>5.1}%  over {:>5.1}%  wide {:>5.1}%   dmg/volley {:>5.1}   (n={})",
        label,
        100.0 * r.hit as f32 / f,
        100.0 * r.short as f32 / f,
        100.0 * r.over as f32 / f,
        100.0 * r.wide as f32 / f,
        r.dmg,
        r.fired
    );
}

fn roll_stats() {
    println!("-- roll amplitude (deg, 95th percentile |roll|), beam seas, sails half --");
    for force in [2.0f32, 4.0, 6.0, 8.0] {
        let mut w = World::new(5);
        w.storm.pos = sg_engine::math::v2(-500.0, -500.0);
        w.sea.storm = (w.storm.pos, 1.0);
        w.sea.set_weather(force, Dir8::E);
        let p = deep_spot(&w);
        let mut line = format!("F{:.0}: ", force);
        for kind in [HullKind::Cutter, HullKind::Sloop, HullKind::Brigantine, HullKind::Galleon] {
            let mut v: Vec<f32> = (0..400)
                .map(|t| {
                    let fr = w.sea.frame_at_tick(t, 0.0);
                    let c = saltgrave::ship::tile_center(p);
                    (fr.motion(kind, c, Dir8::N.vec(), 1).roll - fr.motion(kind, c, Dir8::N.vec(), 1).heel).to_degrees().abs()
                })
                .collect();
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            line += &format!("{:?} {:.1}  ", kind, v[(v.len() * 95) / 100]);
        }
        println!("{}", line);
    }
    println!();
}

fn main() {
    roll_stats();
    if std::env::args().any(|a| a == "--roll") {
        return;
    }
    let n = 120;
    println!("Sloop (3 guns) firing a starboard broadside at a Brigantine abeam, beam seas.\n");
    println!("-- round shot, Gunnery 1, random timing, by range and wind force --");
    for force in [2.0, 4.0, 6.0, 8.0] {
        for range in [3, 5, 7] {
            row(&format!("F{:.0}  range {}", force, range), &trial(force, range, 1, false, false, Ammo::Round, n, 11));
        }
    }
    println!("\n-- F6, range 5: skill and timing --");
    for g in [1, 40, 80] {
        row(&format!("Gunnery {:>2}, random timing", g), &trial(6.0, 5, g, false, false, Ammo::Round, n, 12));
        row(&format!("Gunnery {:>2}, fired on the roll", g), &trial(6.0, 5, g, true, false, Ammo::Round, n, 12));
    }
    println!("\n-- F4, range 5: a Cutter crossing at full sail, Gunnery 1 vs 80 --");
    row("crossing cutter, G1", &trial(4.0, 5, 1, false, true, Ammo::Round, n, 13));
    row("crossing cutter, G80", &trial(4.0, 5, 80, false, true, Ammo::Round, n, 13));
    println!("\n-- ammo at F4 --");
    for (a, r) in [(Ammo::Round, 5), (Ammo::Chain, 4), (Ammo::Grape, 3)] {
        row(&format!("{:?} range {}", a, r), &trial(4.0, r, 1, false, false, a, n, 14));
    }
}
