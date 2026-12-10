//! Calling a Crown escort from the pause menu: out of Crown waters to the Deep, or home from
//! the Fringe (`world/courier.rs`).

use saltgrave::atlas::Band;
use saltgrave::ship::{tile_of, HullKind};
use saltgrave::voyage::Station;
use saltgrave::world::{DockSite, EscortRun, PlayerState, World, ESCORT_FIGHT_GRACE, ESCORT_WAIT};
use sg_engine::math::{angle_vec, Dir8, Vec2};

fn quiet(w: &mut World) {
    let pid = w.player;
    w.ships.retain(|s| s.id == pid);
    w.ais.clear();
    w.spawn_cd = u32::MAX;
    w.hauler_cd = u32::MAX;
    w.band_cd = u32::MAX;
    w.monsters.kraken = false;
    w.monsters.serpent = false;
    w.fishery.enabled = false;
}

fn put(w: &mut World, p: Vec2) {
    let pid = w.player;
    let s = w.ship_mut(pid).unwrap();
    s.pos = tile_of(p);
    s.prev_pos = s.pos;
    s.facing = Dir8::N;
    s.prev_facing = Dir8::N;
    s.sail = 0;
    s.move_acc = 0.0;
}

fn clear_at(w: &World, p: Vec2) -> bool {
    let (x, y) = (p.x as i32, p.y as i32);
    (-6..=6).all(|dy| (-6..=6).all(|dx| w.terrain.passable(x + dx, y + dy, true) && w.terrain.current_at(x + dx, y + dy).is_none()))
        && w.terrain.island_near(p, 8.0).is_none()
        && w.fits(HullKind::Cutter, tile_of(p), Dir8::N)
}

/// At sea in Crown waters, just out of the home harbor.
fn in_crown_waters() -> World {
    let mut w = World::new(5);
    quiet(&mut w);
    w.undock();
    assert_eq!(w.pstate, PlayerState::Sailing);
    assert!(w.terrain.sd_at(w.player_ship().unwrap().center()) < 0.0, "the harbor's in Crown waters");
    w
}

/// At sea in the Fringe (`u` of the way from the Reef Line to the Storm Wall), or out further.
fn out_at(u: f32) -> World {
    let mut w = in_crown_waters();
    let a = &w.terrain.atlas;
    let c = a.center;
    let p = (0..720)
        .map(|k| {
            let ang = k as f32 / 720.0 * std::f32::consts::TAU;
            let rr = a.reef_r(ang);
            c + angle_vec(ang) * (rr + u * (a.spec.wall_r - rr))
        })
        .find(|&p| clear_at(&w, p))
        .expect("open water");
    put(&mut w, p);
    w
}

fn run(w: &mut World, ticks: u32) {
    for _ in 0..ticks {
        w.step();
    }
}

#[test]
fn an_escort_takes_you_out_of_crown_waters_to_the_deep() {
    let mut w = in_crown_waters();
    assert_eq!(w.escort_offer(), Some(EscortRun::Out));
    assert_eq!(w.escort_check(), Ok(EscortRun::Out));
    assert!(w.request_escort().is_ok());
    assert!(w.escort_wait.is_some());
    assert!(w.request_escort().is_err(), "one escort at a time");
    run(&mut w, ESCORT_WAIT + 2);
    let s = w.player_ship().unwrap();
    assert_eq!(w.pstate, PlayerState::Sailing);
    assert!(w.terrain.sd_at(s.center()) > 5.0, "dropped out past the Reef Line");
    assert!(s.cover > 0, "under cover while the escort leaves");
    assert!(w.courier_cooldown() > 0, "it costs the courier's trip");
    assert!(w.escort_wait.is_none());
    // and it's the same courier: no second trip until the cooldown's up
    assert!(w.escort_check().is_err());
}

#[test]
fn an_escort_brings_you_home_from_the_fringe() {
    let mut w = out_at(0.08);
    let c = w.player_ship().unwrap().center();
    assert_eq!(w.terrain.atlas.band_at(c), Band::Fringe);
    assert_eq!(w.escort_offer(), Some(EscortRun::In));
    assert!(w.request_escort().is_ok());
    assert!(w.flare_wait.is_some());
    run(&mut w, ESCORT_WAIT + 2);
    assert!(matches!(w.pstate, PlayerState::Docked(DockSite::Hub(_))), "brought into harbor: {:?}", w.pstate);
    assert!(w.courier_cooldown() > 0);
}

#[test]
fn no_escort_past_the_fringe_or_in_harbor() {
    let mut w = out_at(0.4);
    assert_ne!(w.terrain.atlas.band_at(w.player_ship().unwrap().center()), Band::Fringe);
    assert_eq!(w.escort_offer(), None);
    assert!(w.request_escort().is_err());
    let mut w = World::new(5);
    quiet(&mut w);
    w.pstate = PlayerState::Docked(DockSite::Hub(w.captain.home));
    assert_eq!(w.escort_offer(), None, "docked: the harbor's courier desk does it");
    assert!(w.request_escort().is_err());
}

#[test]
fn no_escort_in_a_fight_and_a_fight_calls_it_off() {
    let mut w = out_at(0.08);
    let (pid, tick) = (w.player, w.tick);
    {
        let s = w.ship_mut(pid).unwrap();
        s.last_hit_by = Some(999);
        s.last_hit_tick = tick;
    }
    assert!(w.request_escort().is_err(), "hit just now");
    run(&mut w, ESCORT_FIGHT_GRACE as u32 + 1);
    assert!(w.request_escort().is_ok(), "fine once the fight's well behind you");
    // hit while it's on its way: it turns back, and the trip isn't spent
    let tick = w.tick;
    {
        let s = w.ship_mut(pid).unwrap();
        s.last_hit_tick = tick;
    }
    run(&mut w, ESCORT_WAIT + 2);
    assert_eq!(w.pstate, PlayerState::Sailing);
    assert!(w.flare_wait.is_none());
    assert_eq!(w.courier_cooldown(), 0);
}

#[test]
fn no_escort_from_the_water_or_in_a_big_hull() {
    let mut w = in_crown_waters();
    w.voyage.station = Station::Overboard;
    assert!(w.request_escort().is_err());
    w.voyage.station = Station::Helm;
    let pid = w.player;
    w.ship_mut(pid).unwrap().kind = HullKind::Galleon;
    assert!(w.request_escort().is_err(), "the courier never carries a galleon");
}

#[test]
fn a_called_escort_survives_a_save() {
    let mut w = in_crown_waters();
    assert!(w.request_escort().is_ok());
    run(&mut w, 2);
    let mut l = World::load_bytes(&w.save_bytes()).expect("the save loads");
    assert_eq!(l.escort_wait, w.escort_wait);
    run(&mut l, ESCORT_WAIT);
    assert!(l.terrain.sd_at(l.player_ship().unwrap().center()) > 5.0, "the loaded game's escort still comes");
}

#[test]
fn the_pause_menu_calls_the_escort() {
    use saltgrave::Game;
    use sg_engine::{App, Canvas, Input, Key};
    fn press(g: &mut Game, cv: &mut Canvas, inp: &mut Input, k: Key) {
        inp.set(k, true);
        g.frame(inp, 1.0 / 30.0, cv);
        inp.end_frame();
        inp.set(k, false);
        g.frame(inp, 1.0 / 30.0, cv);
        inp.end_frame();
    }
    let mut g = Game::new(5);
    g.walk_demo = false;
    let mut cv = Canvas::new(640, 360);
    let mut inp = Input::default();
    press(&mut g, &mut cv, &mut inp, Key::Enter); // start
    quiet(&mut g.world);
    g.world.undock();
    assert_eq!(g.world.escort_offer(), Some(EscortRun::Out));
    // Esc: Resume, Settings, then the escort
    press(&mut g, &mut cv, &mut inp, Key::Escape);
    press(&mut g, &mut cv, &mut inp, Key::Down);
    press(&mut g, &mut cv, &mut inp, Key::Down);
    press(&mut g, &mut cv, &mut inp, Key::Enter);
    assert!(g.world.escort_wait.is_some(), "the escort's called");
}
