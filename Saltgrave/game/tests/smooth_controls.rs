//! Controls that flow: walking freely between the tiles (ashore and on deck), and your own
//! ship sailing on any heading with a rudder that builds and eases, drawn on a smooth track.

use saltgrave::deck::DeckWalker;
use saltgrave::ship::{wrap, HullKind};
use saltgrave::walk::{self, glide_grid, Walker, STEP, WALK_SPEED};
use saltgrave::world::{DockSite, World, TICK_SECS};
use sg_engine::math::{angle_vec, v2, Dir8, Vec2};

const FRAME: f32 = 1.0 / 60.0;

fn quiet(w: &mut World) {
    let pid = w.player;
    w.ships.retain(|s| s.id == pid);
    w.ais.clear();
    w.spawn_cd = u32::MAX;
    w.hauler_cd = u32::MAX;
}

/// Open Deep water with room all round, your ship lying in it with no way on, heading north.
fn at_sea(seed: u64) -> World {
    let mut w = World::new(seed);
    quiet(&mut w);
    w.clear_storm();
    w.sea.set_weather(4.0, Dir8::W);
    let pid = w.player;
    let kind = w.player_ship().unwrap().kind;
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.3;
    let c = w.terrain.center();
    let mut spot = None;
    'find: for k in 0..256 {
        for j in 0..6 {
            let p = c + angle_vec(k as f32 / 256.0 * std::f32::consts::TAU) * (r + j as f32 * 9.0);
            let (x, y) = (p.x as i32, p.y as i32);
            let ok = (-8..=8).all(|dy| (-8..=8).all(|dx| w.terrain.passable(x + dx, y + dy, true) && w.terrain.current_at(x + dx, y + dy).is_none()));
            let t = w.tile_at(v2(x as f32 + 0.5, y as f32 + 0.5));
            if ok && w.fits(kind, t, Dir8::N) && w.terrain.sd_at(v2(x as f32, y as f32)) > 12.0 && !w.in_storm(v2(x as f32, y as f32)) {
                spot = Some(t);
                break 'find;
            }
        }
    }
    let spot = spot.expect("open water");
    let s = w.ship_mut(pid).unwrap();
    s.pos = spot;
    s.set_facing(Dir8::N);
    s.sail = 0;
    s.way = 0.0;
    s.move_acc = 0.0;
    s.settle();
    w.step();
    w
}

// ------------------------------------------------------------------------------- on foot

fn at_hub(seed: u64) -> (World, usize) {
    let mut w = World::new(seed);
    let hub = w.captain.home;
    w.dock(DockSite::Hub(hub));
    assert!(w.berth(hub));
    (w, hub)
}

/// Walk for `secs` with `want` held, a frame at a time.
fn walk_for(wk: &mut Walker, w: &World, want: Option<Vec2>, run: bool, secs: f32) {
    let sea = w.sea.frame_at_tick(w.tick, 0.0);
    let mut t = 0.0;
    while t < secs {
        wk.glide(w, &sea, want, run, FRAME);
        t += FRAME;
    }
}

/// Somewhere ashore at the hub with open, level ground for a few tiles in every direction.
fn open_ground(w: &World, hub: usize) -> Walker {
    let sea = w.sea.frame_at_tick(w.tick, 0.0);
    let h = &w.terrain.harbors[hub];
    let probe = Walker::new(w, hub, h.door);
    let base = walk::tile_of(h.door);
    for r in 2..60 {
        for dy in -r..=r {
            for dx in -r..=r {
                let t = (base.0 + dx, base.1 + dy);
                let Some((z0, _)) = probe.surface(w, &sea, walk::tile_center(t)) else { continue };
                let all = (-4..=4).all(|j| {
                    (-4..=4).all(|i| {
                        probe
                            .surface(w, &sea, walk::tile_center((t.0 + i, t.1 + j)))
                            .map(|(z, g)| g == walk::Ground::Land && (z - z0).abs() < 0.02)
                            .unwrap_or(false)
                    })
                });
                if all {
                    return Walker::new(w, hub, walk::tile_center(t));
                }
            }
        }
    }
    panic!("no open ground");
}

#[test]
fn you_walk_any_way_you_point_not_just_the_eight() {
    let (w, hub) = at_hub(7);
    let mut wk = open_ground(&w, hub);
    let start = wk.pos;
    // a shallow angle, halfway between east and east-north-east
    let dir = v2(1.0, -0.2).norm();
    walk_for(&mut wk, &w, Some(dir), false, 0.9);
    let went = wk.pos - start;
    let off = wrap(walk::heading_of(went) - walk::heading_of(dir)).abs();
    assert!(off < 0.03, "straight the way you pointed ({:.1} degrees off)", off.to_degrees());
    // at a walk: a tile a tick, give or take getting going
    let want = WALK_SPEED * 0.9;
    assert!(went.len() > want * 0.85 && went.len() < want * 1.02, "covered {:.3} of {:.3}", went.len(), want);
    // and `tile` is the tile under you
    assert_eq!(wk.tile, walk::tile_of(wk.pos));
}

#[test]
fn you_get_going_and_stop_at_once() {
    let (w, hub) = at_hub(7);
    let mut wk = open_ground(&w, hub);
    walk_for(&mut wk, &w, Some(v2(0.0, 1.0)), false, 0.12);
    assert!(wk.pace() > 0.75, "up to a walk in a tenth of a second ({:.2})", wk.pace());
    walk_for(&mut wk, &w, Some(v2(0.0, 1.0)), true, 0.25);
    assert!(wk.pace() > 1.8, "and a run ({:.2})", wk.pace());
    walk_for(&mut wk, &w, None, false, 0.12);
    assert!(wk.pace() < 0.15, "let go and you stop ({:.2})", wk.pace());
    let here = wk.pos;
    walk_for(&mut wk, &w, None, false, 1.0);
    assert!(wk.pos.dist(here) < 0.01, "where you stopped, not snapped to a tile's middle");
}

#[test]
fn you_turn_round_smoothly_to_face_where_you_go() {
    let (w, hub) = at_hub(7);
    let mut wk = open_ground(&w, hub);
    walk_for(&mut wk, &w, Some(v2(0.0, -1.0)), false, 0.3);
    assert!(wrap(wk.face).abs() < 0.05, "facing north");
    let sea = w.sea.frame_at_tick(w.tick, 0.0);
    // about face: you swing round over a few frames, not in one
    wk.glide(&w, &sea, Some(v2(0.0, 1.0)), false, FRAME);
    let one = wrap(wk.face).abs();
    assert!(one > 0.05 && one < 1.2, "a frame in: partway round ({one:.2})");
    walk_for(&mut wk, &w, Some(v2(0.0, 1.0)), false, 0.4);
    assert!((wrap(wk.face).abs() - std::f32::consts::PI).abs() < 0.05, "facing south after");
}

#[test]
fn walls_and_the_sea_stop_you_but_you_slide_along_them() {
    let (w, hub) = at_hub(7);
    let sea = w.sea.frame_at_tick(w.tick, 0.0);
    let h = w.terrain.harbors[hub].clone();
    // into the store at a slant from its door: never inside, but you keep moving along it
    let mut wk = Walker::new(&w, hub, h.door);
    let into = (h.store - h.door).norm();
    let slant = (into + into.perp() * 0.7).norm();
    let mut moved = 0.0;
    for _ in 0..90 {
        let p = wk.pos;
        wk.glide(&w, &sea, Some(slant), false, FRAME);
        moved += wk.pos.dist(p);
        assert!(!wk.in_building(walk::tile_center(wk.tile)), "never into the store's walls");
        assert!(wk.surface(&w, &sea, walk::tile_center(wk.tile)).is_some(), "always on something");
    }
    assert!(moved > STEP, "slid along rather than stuck ({moved:.3})");
    // off the end of the pier: you stop at the edge
    let mut wk = Walker::new(&w, hub, h.pier.1 - h.facing.vec() * 0.1);
    walk_for(&mut wk, &w, Some(h.facing.vec()), true, 3.0);
    assert!(wk.ground(&w, &sea).is_some(), "still on the pier");
}

#[test]
fn a_tick_counts_the_steps_you_took() {
    let (w, hub) = at_hub(7);
    let mut wk = open_ground(&w, hub);
    walk_for(&mut wk, &w, Some(v2(1.0, 0.0)), false, 0.3);
    wk.tick_free();
    walk_for(&mut wk, &w, Some(v2(1.0, 0.0)), false, TICK_SECS);
    wk.tick_free();
    assert_eq!(wk.steps, 1, "a tile a tick at a walk");
    walk_for(&mut wk, &w, None, false, 0.5);
    wk.tick_free();
    walk_for(&mut wk, &w, None, false, TICK_SECS);
    wk.tick_free();
    assert_eq!(wk.steps, 0, "standing still");
}

#[test]
fn a_route_is_walked_smoothly_to_the_door() {
    let (w, hub) = at_hub(7);
    let sea = w.sea.frame_at_tick(w.tick, 0.0);
    let (deck, _) = walk::gangplank(&w, hub, &sea).unwrap();
    let mut wk = Walker::new(&w, hub, deck.xy());
    let door = w.terrain.harbors[hub].door;
    let mut route = wk.path_to(&w, &sea, walk::tile_of(door), 50_000);
    // the game's route walking: tile center to tile center, as `walk_glide` does it
    let mut t = 0.0;
    let mut worst_jump: f32 = 0.0;
    while !route.is_empty() && t < 120.0 {
        let n = route[0];
        let off = walk::tile_center(n) - wk.pos;
        let last = route.len() == 1;
        if wk.tile == n && off.len() < STEP * if last { 0.06 } else { 0.4 } {
            route.remove(0);
            continue;
        }
        let p = wk.pos;
        wk.glide(&w, &sea, Some(off * (1.0 / (STEP * if last { 0.25 } else { 0.3 }))), false, FRAME);
        worst_jump = worst_jump.max(wk.pos.dist(p));
        t += FRAME;
    }
    assert!(route.is_empty(), "got there");
    assert!(wk.pos.dist(door) < 0.2);
    assert!(worst_jump <= WALK_SPEED * FRAME * 1.2, "never a hop ({worst_jump:.4} a frame)");
}

#[test]
fn glide_grid_slides_along_a_wall() {
    // a wall along x = 1 (tile column 1 is solid)
    let ok = |_: (i32, i32), b: (i32, i32)| b.0 != 1;
    let (p, bx, by) = glide_grid(v2(0.5, 0.5), v2(2.0, 1.5), ok);
    assert!(bx && !by);
    assert!(p.x < 1.0 && p.x > 0.9, "flush to the wall ({:.3})", p.x);
    assert!((p.y - 2.0).abs() < 1e-4, "and slid the whole way along it ({:.3})", p.y);
}

#[test]
fn on_deck_you_walk_freely_and_stay_aboard() {
    let w = at_sea(31);
    let s = w.player_ship().unwrap().clone();
    let (u, v) = saltgrave::deck::helm_uv(s.kind);
    let mut dw = DeckWalker::at(&s, u + STEP, v, 0.0);
    let angle = s.pose(1.0).1;
    // walk forward along her deck, then hard to starboard into the rail
    let fwd = angle_vec(angle);
    let mut t = 0.0;
    while t < 1.5 {
        dw.glide(&s, angle, Some(fwd), false, FRAME);
        t += FRAME;
    }
    assert!(dw.pace() > 0.9, "walking ({:.2})", dw.pace());
    let (u1, _) = dw.uv(0.0);
    assert!(u1 > u + STEP * 2.0, "forward along her deck");
    let mut t = 0.0;
    while t < 2.0 {
        dw.glide(&s, angle, Some(angle_vec(angle + std::f32::consts::FRAC_PI_2)), true, FRAME);
        t += FRAME;
    }
    assert!(saltgrave::deck::deck_z(s.kind, dw.tile).is_some(), "still on her deck at the rail");
}

// --------------------------------------------------------------------------------- at sea

#[test]
fn a_tap_of_helm_is_a_touch_and_she_holds_any_heading() {
    let mut w = at_sea(41);
    let pid = w.player;
    w.ship_mut(pid).unwrap().sail = 2;
    for _ in 0..10 {
        w.step();
    }
    let h0 = w.ship(pid).unwrap().heading;
    // a tenth of a second on the wheel
    w.intent.turn = 1;
    w.intent.helm = 0.1 / TICK_SECS;
    w.step();
    for _ in 0..6 {
        w.step();
    }
    let s = w.ship(pid).unwrap();
    let turned = wrap(s.heading - h0);
    assert!(turned > 0.02 && turned < 0.25, "a few degrees, not 45 ({:.1})", turned.to_degrees());
    assert_eq!(s.rudder, 0.0, "the helm comes back amidships");
    // and she sails the heading she's on, between the eight
    let (h, c0) = (s.heading, s.exact());
    for _ in 0..8 {
        w.step();
    }
    let went = w.ship(pid).unwrap().exact() - c0;
    let off = wrap(walk::heading_of(went) - h).abs();
    assert!(went.len() > 1.0 && off < 0.03, "a straight line on her heading ({:.1} degrees off over {:.2})", off.to_degrees(), went.len());
}

#[test]
fn held_over_the_helm_builds_then_eases_off() {
    let mut w = at_sea(42);
    let pid = w.player;
    w.ship_mut(pid).unwrap().sail = 2;
    for _ in 0..10 {
        w.step();
    }
    let mut rates = Vec::new();
    for _ in 0..4 {
        let h = w.ship(pid).unwrap().heading;
        w.intent.turn = 1;
        w.step();
        rates.push(wrap(w.ship(pid).unwrap().heading - h));
    }
    assert!(rates[0] > 0.0 && rates[1] > rates[0] && rates[2] > rates[1], "the swing builds: {rates:?}");
    let full = saltgrave::world::turn_rate(w.ship(pid).unwrap().kind);
    assert!(rates[3] <= full + 1e-4, "never past her rate");
    // let go: she carries on round a little, then holds
    let mut after = Vec::new();
    for _ in 0..6 {
        let h = w.ship(pid).unwrap().heading;
        w.step();
        after.push(wrap(w.ship(pid).unwrap().heading - h));
    }
    assert!(after[0] > 0.0 && after[0] < rates[3], "eases off: {after:?}");
    assert!(after[5].abs() < 1e-4, "and holds her heading: {after:?}");
}

#[test]
fn she_is_drawn_on_a_smooth_track_through_a_turn() {
    let mut w = at_sea(43);
    let pid = w.player;
    w.ship_mut(pid).unwrap().sail = 2;
    for _ in 0..10 {
        w.step();
    }
    for _ in 0..6 {
        let before = w.ship(pid).unwrap().clone();
        let (p_end, a_end) = before.pose(1.0);
        let (p_pre, a_pre) = before.pose(0.95);
        w.intent.turn = 1;
        w.step();
        let s = w.ship(pid).unwrap();
        let (p_start, a_start) = s.pose(0.0);
        let (p_post, a_post) = s.pose(0.05);
        // where one tick ends the next begins, going the same way at the same speed
        assert!(p_end.dist(p_start) < 1e-3, "no jump at the tick ({:.4})", p_end.dist(p_start));
        assert!(wrap(a_end - a_start).abs() < 1e-3);
        let (v_in, v_out) = (p_end - p_pre, p_post - p_start);
        assert!((v_in - v_out).len() < 0.25 * v_in.len().max(0.01), "no kink: {v_in:?} then {v_out:?}");
        let (r_in, r_out) = (wrap(a_end - a_pre), wrap(a_post - a_start));
        assert!((r_in - r_out).abs() < 0.3 * r_in.abs().max(0.01) + 1e-3, "no jerk in the swing: {r_in:.4} then {r_out:.4}");
    }
}

#[test]
fn coming_round_through_the_wind_changes_speed_smoothly() {
    let w = at_sea(44);
    // the wind blows toward the west: running is west, in irons is east
    let west = Dir8::W.angle();
    assert!((w.wind_factor_at(west) - w.wind_factor(Dir8::W)).abs() < 1e-5);
    assert!((w.wind_factor_at(Dir8::E.angle()) - w.wind_factor(Dir8::E)).abs() < 1e-5);
    let mut last = w.wind_factor_at(west);
    let mut biggest: f32 = 0.0;
    for k in 1..=90 {
        let f = w.wind_factor_at(west + k as f32 * std::f32::consts::PI / 90.0);
        biggest = biggest.max((f - last).abs());
        last = f;
    }
    assert!(biggest < 0.05, "no steps between the eight ({biggest:.3})");
}

#[test]
fn the_ship_ai_still_sails_the_eight() {
    let mut w = World::new(45);
    for _ in 0..40 {
        w.step();
    }
    let pid = w.player;
    for s in w.ships.iter().filter(|s| s.id != pid && s.alive) {
        assert!(!s.free);
        assert!(wrap(s.heading - s.facing.angle()).abs() < 1e-5, "{} keeps to the eight", s.name);
    }
    let _ = HullKind::Cutter;
}

// ---------------------------------------------------------------------------------- jumping

#[test]
fn a_jump_ashore_lifts_you_and_lands_you_back_on_your_feet() {
    let (w, hub) = at_hub(7);
    let mut wk = open_ground(&w, hub);
    let sea = w.sea.frame_at_tick(w.tick, 0.0);
    let z0 = wk.pose(&w, &sea, 1.0).0.z;
    assert!(wk.jump(&w, &sea), "you can jump standing on the ground");
    assert!(!wk.jump(&w, &sea), "but not again in mid-air");
    let mut top: f32 = 0.0;
    let mut t = 0.0;
    while t < 2.0 && (t == 0.0 || wk.hop.airborne()) {
        wk.glide(&w, &sea, Some(v2(1.0, 0.0)), true, FRAME);
        top = top.max(wk.pose(&w, &sea, 1.0).0.z - z0);
        t += FRAME;
    }
    assert!(!wk.hop.airborne(), "you come back down");
    assert!(t > 0.3 && t < 0.7, "a brisk hop ({t:.2} s in the air)");
    assert!((top - walk::JUMP_HEIGHT).abs() < 0.01, "about a jump's height ({top:.3})");
    assert!((wk.pose(&w, &sea, 1.0).0.z - z0).abs() < 0.02, "back on the ground");
    assert!(wk.jump(&w, &sea), "and can jump again once you've landed");
}

#[test]
fn a_jump_on_deck_rides_her_deck_and_keeps_you_aboard() {
    let w = at_sea(31);
    let s = w.player_ship().unwrap().clone();
    let (u, v) = saltgrave::deck::helm_uv(s.kind);
    let mut dw = DeckWalker::at(&s, u + STEP, v, 0.0);
    let angle = s.pose(1.0).1;
    assert!(dw.jump());
    let mut t = 0.0;
    let mut top: f32 = 0.0;
    while t < 2.0 {
        // leaping hard to starboard, at the rail
        dw.glide(&s, angle, Some(angle_vec(angle + std::f32::consts::FRAC_PI_2)), true, FRAME);
        top = top.max(dw.hop.h);
        t += FRAME;
        if !dw.hop.airborne() && t > 0.1 {
            assert!(dw.jump(), "jump again as soon as you land");
        }
    }
    assert!(top > walk::JUMP_HEIGHT * 0.9, "off her deck ({top:.3})");
    assert!(saltgrave::deck::deck_z(s.kind, dw.tile).is_some(), "never over the rail by jumping");
}

#[test]
fn you_cant_jump_while_swimming() {
    let (mut w, hub) = at_hub(7);
    let mut wk = open_ground(&w, hub);
    w.diver.swimming = true;
    let sea = w.sea.frame_at_tick(w.tick, 0.0);
    assert!(!wk.jump(&w, &sea), "Space dives in the water, it doesn't jump");
}
