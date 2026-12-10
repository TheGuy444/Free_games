//! How a ship handles: she has weight (gathers and carries way), needs way on to steer, comes
//! round smoothly through a turn, and the camera can look about without touching the helm.

use saltgrave::render::{CamMode, Renderer};
use saltgrave::ship::{HullKind, Ship};
use saltgrave::world::{gather_way, World};
use sg_engine::math::{v2, Dir8};

/// Remove NPCs so tests are isolated.
fn quiet(w: &mut World) {
    let pid = w.player;
    w.ships.retain(|s| s.id == pid);
    w.ais.clear();
    w.spawn_cd = u32::MAX;
    w.hauler_cd = u32::MAX;
}

/// Open Deep water with room all round.
fn deep_spot(w: &World, kind: HullKind) -> (i32, i32) {
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.3;
    let c = w.terrain.center();
    for k in 0..256 {
        for j in 0..6 {
            let p = c + sg_engine::math::angle_vec(k as f32 / 256.0 * std::f32::consts::TAU) * (r + j as f32 * 9.0);
            let (x, y) = (p.x as i32, p.y as i32);
            let ok = (-6..=6).all(|dy| (-6..=6).all(|dx| w.terrain.passable(x + dx, y + dy, true) && w.terrain.current_at(x + dx, y + dy).is_none()));
            let t = w.tile_at(v2(x as f32 + 0.5, y as f32 + 0.5));
            if ok && w.fits(kind, t, Dir8::N) && w.terrain.sd_at(v2(x as f32, y as f32)) > 12.0 && !w.in_storm(v2(x as f32, y as f32)) {
                return t;
            }
        }
    }
    panic!("no deep spot");
}

fn at_sea(seed: u64) -> World {
    let mut w = World::new(seed);
    quiet(&mut w);
    w.clear_storm();
    w.sea.set_weather(4.0, Dir8::W);
    let pid = w.player;
    let kind = w.player_ship().unwrap().kind;
    let spot = deep_spot(&w, kind);
    let s = w.ship_mut(pid).unwrap();
    s.pos = spot;
    s.prev_pos = spot;
    s.set_facing(Dir8::N);
    s.prev_facing = Dir8::N;
    s.sail = 0;
    s.way = 0.0;
    s.move_acc = 0.0;
    w.step();
    w
}

#[test]
fn a_hull_gathers_way_slowly_and_carries_it_longer() {
    for kind in [HullKind::Cutter, HullKind::Brigantine, HullKind::Galleon] {
        let full = kind.spec().speed;
        let mut v = 0.0;
        v = gather_way(v, full, kind);
        assert!(v > 0.0 && v < full * 0.7, "{:?} doesn't leap to full speed ({v:.2} of {full})", kind);
        let mut up = 1;
        while v < full * 0.95 {
            v = gather_way(v, full, kind);
            up += 1;
        }
        let mut down = 0;
        while v > full * 0.05 {
            v = gather_way(v, 0.0, kind);
            down += 1;
        }
        assert!(down > up, "{:?} carries her way longer than she takes to gather it ({down} vs {up})", kind);
    }
    // heavier hulls are slower to answer
    let first = |k: HullKind| gather_way(0.0, k.spec().speed, k) / k.spec().speed;
    assert!(first(HullKind::Cutter) > first(HullKind::Galleon));
    // a longboat under oars is at speed at once
    assert_eq!(gather_way(0.0, 0.62, HullKind::Longboat), 0.62);
}

#[test]
fn setting_sail_builds_speed_and_striking_coasts() {
    let mut w = at_sea(21);
    let pid = w.player;
    w.ship_mut(pid).unwrap().sail = 2;
    let mut ways = Vec::new();
    for _ in 0..8 {
        w.step();
        ways.push(w.ship(pid).unwrap().way);
    }
    assert!(ways[0] > 0.0, "she starts to move");
    assert!(ways[..4].windows(2).all(|p| p[1] > p[0]), "speed builds: {ways:?}");
    assert!(ways[7] > ways[0] * 1.5, "and keeps building: {ways:?}");
    // strike everything: she carries her way and slows over several ticks
    w.ship_mut(pid).unwrap().sail = 0;
    let before = w.ship(pid).unwrap().pos;
    w.step();
    let s = w.ship(pid).unwrap();
    assert!(s.way > ways[7] * 0.4, "still moving after the canvas comes in ({:.2})", s.way);
    assert!(s.pos != before, "she coasts on");
    for _ in 0..30 {
        w.step();
    }
    assert!(w.ship(pid).unwrap().way < 0.05, "and comes to rest");
}

#[test]
fn she_comes_round_smoothly_through_a_turn() {
    let mut s = Ship::new(1, HullKind::Galleon, saltgrave::ship::Faction::Player, "Test", "Me", (100, 100), Dir8::N);
    // as the sim does it: a galleon's 45 degrees takes three ticks
    let from = s.pose(1.0).1;
    s.prev_facing = s.facing;
    s.facing = Dir8::NE;
    s.swing_from = from;
    s.swing_len = 3;
    s.swing_age = 0;
    let mut last = from;
    let mut angles = Vec::new();
    for tick in 0..3u8 {
        if tick > 0 {
            s.prev_facing = s.facing;
            s.swing_age = tick;
        }
        for k in 1..=4 {
            let a = s.pose(k as f32 / 4.0).1;
            assert!(a >= last - 1e-5, "always swinging the same way");
            angles.push(a);
            last = a;
        }
    }
    let quarter = std::f32::consts::FRAC_PI_4;
    // a third of the way round after the first tick, not snapped there
    assert!((angles[3] - quarter / 3.0).abs() < 0.02, "{:.3}", angles[3]);
    assert!((angles.last().unwrap() - quarter).abs() < 1e-4);
    // between ticks too: no jumps bigger than the steady rate
    assert!(angles.windows(2).all(|p| p[1] - p[0] < quarter / 12.0 + 1e-3));
}

#[test]
fn turning_with_no_way_on_is_sluggish() {
    let mut w = at_sea(22);
    let pid = w.player;
    // dead in the water: put the helm hard over for a tick
    let h0 = w.ship(pid).unwrap().heading;
    w.intent.turn = 1;
    w.step();
    let still = saltgrave::ship::wrap(w.ship(pid).unwrap().heading - h0);
    // now under way, helm amidships until she's settled
    w.ship_mut(pid).unwrap().sail = 2;
    for _ in 0..12 {
        w.step();
    }
    let h1 = w.ship(pid).unwrap().heading;
    w.intent.turn = 1;
    w.step();
    let moving = saltgrave::ship::wrap(w.ship(pid).unwrap().heading - h1);
    assert!(still > 0.0, "she still comes round a little ({still:.3})");
    assert!(moving > still * 2.0, "under way the rudder bites far harder ({moving:.3} vs {still:.3})");
}

#[test]
fn right_mouse_looks_about_and_the_view_holds_where_you_leave_it() {
    let mut w = at_sea(23);
    let mut r = Renderer::new(&w);
    r.set_mode(CamMode::Deck);
    let sea = w.sea.frame_at_tick(w.tick, 0.0);
    r.update_camera(&w, &sea, 0.0, 1.0 / 60.0);
    let heading = w.player_ship().unwrap().facing;
    let (yaw0, pitch0) = (r.yaw_offset, r.deck_pitch);
    r.look_begin();
    r.look_drag(0.3, 0.1);
    r.look_drag(0.3, 0.1);
    assert!(r.looking());
    assert!((r.yaw_offset - yaw0 - 0.6).abs() < 1e-4, "looking off the bow");
    assert!(r.deck_pitch < pitch0, "and up at the sails");
    // the ship doesn't care where you look
    w.step();
    assert_eq!(w.player_ship().unwrap().facing, heading);
    // let go after a drag: the view stays put, however long you leave it
    r.look_end();
    let sea = w.sea.frame_at_tick(w.tick, 0.0);
    for _ in 0..240 {
        r.update_camera(&w, &sea, 0.0, 1.0 / 60.0);
    }
    assert!(!r.looking());
    assert!((r.yaw_offset - yaw0 - 0.6).abs() < 1e-4, "still looking where you left it");
    // look about some more: it carries on from there
    r.look_begin();
    r.look_drag(0.2, 0.0);
    r.look_end();
    assert!((r.yaw_offset - yaw0 - 0.8).abs() < 1e-4);
    // a tap of the button eases it back to where you first looked from: not in one frame
    r.look_begin();
    r.look_end();
    r.update_camera(&w, &sea, 0.0, 1.0 / 60.0);
    let one = r.yaw_offset - yaw0;
    assert!(one > 0.6, "no snap: one frame in it's only begun to come round ({one:.3})");
    for _ in 0..120 {
        r.update_camera(&w, &sea, 0.0, 1.0 / 60.0);
    }
    assert!((r.yaw_offset - yaw0).abs() < 1e-3 && (r.deck_pitch - pitch0).abs() < 1e-3, "back to looking ahead");
}

#[test]
fn a_jump_of_the_pointer_cant_throw_the_view_round() {
    let w = at_sea(23);
    let mut r = Renderer::new(&w);
    r.set_mode(CamMode::Deck);
    let yaw0 = r.yaw_offset;
    r.look_begin();
    // the pointer leaves the window and comes back on the far side in one frame
    r.look_drag(3.4, 0.0);
    assert!(r.yaw_offset - yaw0 < 0.5, "one frame swings it a little, not half round");
}

#[test]
fn the_arrows_make_the_held_view_the_new_home() {
    let w = at_sea(23);
    let mut r = Renderer::new(&w);
    r.set_mode(CamMode::Deck);
    let sea = w.sea.frame_at_tick(w.tick, 0.0);
    let yaw0 = r.yaw_offset;
    r.look_begin();
    r.look_drag(0.3, 0.0);
    r.look_end();
    r.look_keep();
    r.orbit(0.1, 0.0);
    // a tap now has nowhere older to go back to than here
    r.look_begin();
    r.look_end();
    for _ in 0..120 {
        r.update_camera(&w, &sea, 0.0, 1.0 / 60.0);
    }
    assert!((r.yaw_offset - yaw0 - 0.4).abs() < 1e-3);
}
