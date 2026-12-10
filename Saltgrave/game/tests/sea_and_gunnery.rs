//! The sea state and 3D gunnery, checked against the simulation.

use saltgrave::gunnery::ImpactKind;
use saltgrave::items::{Inv, Item};
use saltgrave::ship::{Ammo, Faction, HullKind, Side};
use saltgrave::world::{Event, World};
use sg_engine::math::{v2, Dir8};

fn quiet(w: &mut World) {
    let pid = w.player;
    w.ships.retain(|s| s.id == pid);
    w.ais.clear();
    w.spawn_cd = u32::MAX;
    w.hauler_cd = u32::MAX;
    w.storm.pos = v2(-500.0, -500.0);
    w.sea.storm = (w.storm.pos, 1.0);
    w.fog.clear();
}

fn deep_spot(w: &World) -> (i32, i32) {
    // out in the Reaches, a third of the way to the Storm Wall
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.3;
    let c = w.terrain.center();
    let pts = (0..256).flat_map(|k| {
        let ang = k as f32 / 256.0 * std::f32::consts::TAU;
        (0..6).map(move |j| c + sg_engine::math::angle_vec(ang) * (r + j as f32 * 9.0))
    });
    for p in pts {
        let (x, y) = (p.x as i32, p.y as i32);
        {
            let ok = (-9..=9).all(|dy| (-9..=9).all(|dx| w.terrain.passable(x + dx, y + dy, true) && w.terrain.current_at(x + dx, y + dy).is_none()));
            if ok && w.terrain.sd_at(v2(x as f32, y as f32)) > 12.0 {
                return w.tile_at(v2(x as f32 + 0.5, y as f32 + 0.5));
            }
        }
    }
    panic!("no deep spot");
}

/// Tiles for a distance in world units (~10 m each).
fn tiles(world_units: i32) -> i32 {
    (world_units as f32 / saltgrave::ship::TILE).round() as i32
}

/// Player Sloop heading north at `p`, an enemy Brigantine `range` world units (~10 m) to starboard.
fn duel(w: &mut World, p: (i32, i32), range: i32, ammo: Ammo) -> u32 {
    let t = w.spawn_ship(HullKind::Brigantine, Faction::Pirate, "Target", "T", (p.0 + tiles(range), p.1), Dir8::N);
    place(w, p, range, ammo, t);
    t
}

/// (Re)place both ships: nobody drifts out of range between volleys.
fn place(w: &mut World, p: (i32, i32), range: i32, ammo: Ammo, t: u32) {
    let pid = w.player;
    if let Some(s) = w.ship_mut(t) {
        let tp = (p.0 + tiles(range), p.1);
        s.pos = tp;
        s.prev_pos = tp;
        s.facing = Dir8::N;
        s.prev_facing = Dir8::N;
        s.sail = 0;
        s.speed_now = 0.0;
        s.hull_hp = s.hull_hp.max(1000.0);
    }
    {
        let s = w.ship_mut(pid).unwrap();
        s.kind = HullKind::Sloop;
        s.pos = p;
        s.prev_pos = p;
        s.facing = Dir8::N;
        s.prev_facing = Dir8::N;
        s.sail = 0;
        s.crew = 12.0;
        s.ammo = ammo;
        s.hold = Inv::with(&[(ammo.item(), 500), (Item::Powder, 500)]);
    }
}

/// Fire one starboard broadside and run until every ball is down. Returns the impact kinds.
fn volley(w: &mut World) -> Vec<ImpactKind> {
    let pid = w.player;
    w.ship_mut(pid).unwrap().reload = [0, 0];
    w.intent.fire = [false, true];
    let mut kinds = Vec::new();
    for _ in 0..12 {
        w.step();
        for e in w.events.drain(..) {
            if let Event::Impact { kind, .. } = e {
                kinds.push(kind);
            }
        }
        if w.balls.iter().all(|b| b.dead.is_some()) && w.tick > 0 {
            break;
        }
    }
    kinds
}

#[test]
fn shots_are_real_projectiles_that_can_miss_into_the_sea() {
    let mut w = World::new(21);
    quiet(&mut w);
    w.sea.set_weather(7.0, Dir8::E);
    let p = deep_spot(&w);
    let t = duel(&mut w, p, 7, Ammo::Round);
    let mut water = 0;
    let mut hits = 0;
    for _ in 0..12 {
        place(&mut w, p, 7, Ammo::Round, t);
        for k in volley(&mut w) {
            match k {
                ImpactKind::Water => water += 1,
                ImpactKind::Hit(_) => hits += 1,
                _ => {}
            }
        }
    }
    assert!(water >= 4, "rough sea at long range: some balls must plunge into the water (got {})", water);
    assert!(hits >= 4, "but some still hit (got {})", hits);
    assert!(w.gun_stats[2] + w.gun_stats[3] > 0, "misses are booked as short or over");
}

#[test]
fn calm_close_broadsides_hit() {
    let mut w = World::new(22);
    quiet(&mut w);
    w.sea.set_weather(1.5, Dir8::E);
    let p = deep_spot(&w);
    let t = duel(&mut w, p, 3, Ammo::Round);
    let hp0 = w.ship(t).unwrap().hull_hp;
    for _ in 0..5 {
        place(&mut w, p, 3, Ammo::Round, t);
        volley(&mut w);
    }
    let g = w.gun_stats;
    assert!(g[0] >= 15, "fired {}", g[0]);
    assert!(g[1] as f32 >= g[0] as f32 * 0.8, "calm water, point blank: hit {} of {}", g[1], g[0]);
    assert!(w.ship(t).map(|s| s.hull_hp).unwrap_or(-1.0) < hp0, "and the hull took it");
}

#[test]
fn the_roll_lays_the_guns() {
    // Starboard down means starboard guns point low (short) and port guns high (long).
    let mut w = World::new(23);
    quiet(&mut w);
    w.sea.set_weather(7.0, Dir8::E);
    let p = deep_spot(&w);
    duel(&mut w, p, 5, Ammo::Round);
    let s = w.player_ship().unwrap().clone();
    let mut seen = false;
    for tick in 0..200u64 {
        let m = w.sea.frame_at_tick(tick, 0.0).motion(s.kind, s.center(), s.facing.vec(), s.sail);
        let wave = m.roll - m.heel;
        if wave.abs() > 4f32.to_radians() && m.heel.abs() < 1e-3 {
            let st = w.lay_error_at(&s, Side::Starboard, tick, s.center(), s.facing.angle());
            let po = w.lay_error_at(&s, Side::Port, tick, s.center(), s.facing.angle());
            assert_eq!(st.signum(), -wave.signum(), "starboard guns follow the starboard side");
            assert!((st + po).abs() < 1e-5, "port gets the opposite");
            seen = true;
        }
    }
    assert!(seen, "a near gale should roll a sloop more than 4 degrees");
}

#[test]
fn firing_on_the_roll_beats_firing_blind() {
    let run = |timed: bool| {
        let mut w = World::new(24);
        quiet(&mut w);
        w.sea.set_weather(6.5, Dir8::E);
        let p = deep_spot(&w);
        let t = duel(&mut w, p, 7, Ammo::Round);
        let mut volleys = 0;
        while volleys < 20 {
            place(&mut w, p, 7, Ammo::Round, t);
            let s = w.player_ship().unwrap().clone();
            let e = w.next_lay_error(&s, Side::Starboard).abs().to_degrees();
            let go = if timed { e < 1.0 } else { e > 5.0 };
            if go {
                volley(&mut w);
                volleys += 1;
            } else {
                w.step();
            }
            if w.tick > 20_000 {
                break;
            }
        }
        w.gun_stats[1] as f32 / w.gun_stats[0].max(1) as f32
    };
    let (good, bad) = (run(true), run(false));
    assert!(good > bad + 0.2, "timed {:.2} vs badly timed {:.2}", good, bad);
}

#[test]
fn sea_state_is_deterministic() {
    let a = World::new(31);
    let mut a = a;
    let mut b = World::new(31);
    for _ in 0..600 {
        a.step();
        b.step();
    }
    assert_eq!(a.sea.wind, b.sea.wind);
    assert_eq!(a.sea.force.to_bits(), b.sea.force.to_bits());
    let p = v2(100.3, 77.7);
    let ha = a.sea.frame_at_tick(a.tick, 0.5).height(p);
    let hb = b.sea.frame_at_tick(b.tick, 0.5).height(p);
    assert_eq!(ha.to_bits(), hb.to_bits());
}

#[test]
fn the_sea_builds_with_the_wind_and_shelter_calms_it() {
    let mut w = World::new(32);
    quiet(&mut w);
    let p = deep_spot(&w);
    let deep = v2(p.0 as f32, p.1 as f32);
    w.sea.set_weather(2.0, Dir8::E);
    let calm = w.sea.heights_at(deep).0;
    w.sea.set_weather(7.0, Dir8::E);
    let rough = w.sea.heights_at(deep).0;
    assert!(rough > calm * 4.0, "swell grows with the wind: {} vs {}", rough, calm);
    // Vell harbor is sheltered
    let (hx, hy) = w.terrain.hub_dock(w.captain.home);
    let harbor = w.sea.heights_at(v2(hx as f32 + 0.5, hy as f32 + 0.5)).0;
    assert!(harbor < rough * 0.5, "the harbor is calmer: {} vs {}", harbor, rough);
}

#[test]
fn wind_against_a_current_kicks_up_chop() {
    let mut w = World::new(33);
    quiet(&mut w);
    // a tile that actually carries current
    let (mid, cur) = (0..saltgrave::terrain::MAP * saltgrave::terrain::MAP)
        .find_map(|i| {
            let (x, y) = (i % saltgrave::terrain::MAP, i / saltgrave::terrain::MAP);
            w.terrain.current_at(x, y).map(|c| (v2(x as f32 + 0.5, y as f32 + 0.5), c.clone()))
        })
        .expect("a current");
    w.sea.set_weather(5.0, cur.dir);
    let with = w.sea.local_scales(mid, 0.5).1;
    w.sea.set_weather(5.0, cur.dir.rot(4));
    let against = w.sea.local_scales(mid, 0.5).1;
    assert!(against > with * 1.5, "against {} with {}", against, with);
}

#[test]
fn head_seas_stop_small_hulls_more_than_big_ones() {
    let mut w = World::new(34);
    quiet(&mut w);
    w.sea.set_weather(7.0, Dir8::S); // swell rolls toward the south
    let p = deep_spot(&w);
    let pid = w.player;
    let mut factor = |kind: HullKind, facing: Dir8| {
        let s = w.ship_mut(pid).unwrap();
        s.kind = kind;
        s.pos = p;
        s.facing = facing;
        let s = s.clone();
        w.sea_speed_factor(&s)
    };
    let cutter_head = factor(HullKind::Cutter, Dir8::N);
    let galleon_head = factor(HullKind::Galleon, Dir8::N);
    let cutter_follow = factor(HullKind::Cutter, Dir8::S);
    assert!(galleon_head > cutter_head * 1.15, "galleon {} cutter {}", galleon_head, cutter_head);
    assert!(cutter_follow > cutter_head * 1.3, "following {} head {}", cutter_follow, cutter_head);
}

#[test]
fn leeway_sets_a_ship_downwind() {
    let mut w = World::new(35);
    quiet(&mut w);
    w.sea.set_weather(6.0, Dir8::E);
    let p = deep_spot(&w);
    let pid = w.player;
    {
        let s = w.ship_mut(pid).unwrap();
        s.pos = p;
        s.prev_pos = p;
        s.facing = Dir8::N;
        s.sail = 0; // hove to in open water: no way on, but the wind still pushes
    }
    for _ in 0..200 {
        w.step();
    }
    let q = w.player_ship().unwrap().pos;
    assert!(q.0 > p.0, "drifted east, downwind: {:?} -> {:?}", p, q);
}

#[test]
fn full_canvas_in_a_gale_tears() {
    let mut w = World::new(36);
    quiet(&mut w);
    w.sea.set_weather(9.0, Dir8::E);
    let p = deep_spot(&w);
    let pid = w.player;
    let s = w.ship_mut(pid).unwrap();
    s.pos = p;
    s.prev_pos = p;
    s.sail = 2;
    let before = s.sails_hp;
    for _ in 0..40 {
        if let Some(s) = w.ship_mut(pid) {
            s.sail = 2;
        }
        w.step();
    }
    assert!(w.player_ship().unwrap().sails_hp < before, "sails should tear");
}
