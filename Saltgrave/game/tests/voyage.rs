//! Charting a course, leaving the wheel, the anchor, and going over the side (`voyage.rs`).

use saltgrave::ship::{tile_of, HullKind};
use saltgrave::voyage::{Station, ARRIVE_R};
use saltgrave::world::{PlayerState, World};
use sg_engine::math::{angle_vec, v2, Dir8, Vec2};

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

fn clear_at(w: &World, p: Vec2) -> bool {
    let (x, y) = (p.x as i32, p.y as i32);
    (-6..=6).all(|dy| (-6..=6).all(|dx| w.terrain.passable(x + dx, y + dy, true) && w.terrain.current_at(x + dx, y + dy).is_none()))
        && w.terrain.island_near(p, 8.0).is_none()
        && !w.in_storm(p)
        && w.fits(HullKind::Cutter, tile_of(p), Dir8::N)
}

/// Open water out in the Reaches, clear of land, and another open spot `far` units off it.
fn open_water(w: &World, far: f32) -> (Vec2, Vec2) {
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.3;
    let c = w.terrain.center();
    for k in 0..720 {
        let p = c + angle_vec(k as f32 / 720.0 * std::f32::consts::TAU) * r;
        if !clear_at(w, p) {
            continue;
        }
        for j in 0..16 {
            let q = p + angle_vec(j as f32 / 16.0 * std::f32::consts::TAU) * far;
            if clear_at(w, q) {
                return (p, q);
            }
        }
    }
    panic!("no open water");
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

fn at_sea(far: f32) -> (World, Vec2) {
    let mut w = World::new(5);
    quiet(&mut w);
    let (p, q) = open_water(&w, far);
    put(&mut w, p);
    w.pstate = PlayerState::Sailing;
    let wind = w.sea.wind;
    w.sea.set_weather(4.0, wind);
    (w, q)
}

#[test]
fn the_mate_sails_a_charted_course_and_anchors_on_arrival() {
    let (mut w, there) = at_sea(18.0);
    let dest = w.destination_at(there).expect("open water is a destination");
    let msg = w.set_course(dest.clone()).expect("course set");
    assert!(msg.contains("Course set"), "{msg}");
    let pid = w.player;
    assert!(w.player_ship().unwrap().sail > 0, "the mate makes sail");
    // you can leave the wheel and the mate sails on
    w.leave_helm().unwrap();
    assert_eq!(w.voyage.station, Station::Deck);
    let goal = v2(dest.goal.0 as f32 + 0.5, dest.goal.1 as f32 + 0.5);
    let start = w.player_ship().unwrap().center().dist(goal);
    let mut arrived = false;
    for _ in 0..3000 {
        w.step();
        if w.voyage.course.is_none() {
            arrived = true;
            break;
        }
    }
    assert!(arrived, "she never got there");
    let s = w.player_ship().unwrap();
    assert!(s.center().dist(goal) < ARRIVE_R + 0.5, "arrived {} from the goal (started {})", s.center().dist(goal), start);
    assert_eq!(s.sail, 0, "sails furled on arrival");
    assert!(w.at_anchor(pid), "anchor let go on arrival");
}

#[test]
fn steering_at_the_wheel_takes_her_back_from_the_mate() {
    let (mut w, there) = at_sea(18.0);
    let dest = w.destination_at(there).unwrap();
    w.set_course(dest).unwrap();
    w.step();
    assert!(w.voyage.course.is_some());
    w.intent.turn = 1;
    w.step();
    assert!(w.voyage.course.is_none(), "a hand on the wheel calls off the course");
}

#[test]
fn the_anchor_holds_her_against_wind_and_drift() {
    let (mut w, _) = at_sea(18.0);
    let wind = w.sea.wind;
    w.sea.set_weather(8.0, wind);
    let pid = w.player;
    w.toggle_anchor().unwrap();
    assert!(w.at_anchor(pid));
    let at = w.player_ship().unwrap().pos;
    for _ in 0..300 {
        w.step();
    }
    assert_eq!(w.player_ship().unwrap().pos, at, "she dragged her anchor");
    // making sail weighs it
    w.intent.sail = 2;
    w.step();
    assert!(!w.at_anchor(pid), "setting sail weighs anchor");
}

#[test]
fn charting_a_course_weighs_anchor() {
    let (mut w, there) = at_sea(18.0);
    let pid = w.player;
    w.toggle_anchor().unwrap();
    let dest = w.destination_at(there).unwrap();
    w.set_course(dest).unwrap();
    assert!(!w.at_anchor(pid));
}

#[test]
fn over_the_side_only_at_anchor_and_back_up_her_side() {
    let (mut w, _) = at_sea(18.0);
    let pid = w.player;
    let c = w.player_ship().unwrap().center();
    let beside = c + v2(0.6, 0.0);
    // not from the wheel, and not under way
    assert!(w.go_overboard(beside).is_err());
    w.leave_helm().unwrap();
    assert!(w.go_overboard(beside).is_err(), "she'd sail off without you");
    w.toggle_anchor().unwrap();
    w.go_overboard(beside).expect("over the side at anchor");
    assert_eq!(w.voyage.station, Station::Overboard);
    assert!(w.diver.swimming);
    for _ in 0..20 {
        w.step();
    }
    assert!(w.diver.swimming, "still swimming");
    // dive off her, where the bottom's in reach
    let depth = w.water_depth(w.diver.pos);
    assert_eq!(w.dive().is_ok(), depth <= saltgrave::diving::SWIM_MAX_DEPTH, "depth {depth}");
    w.come_up();
    // can't weigh anchor from the water
    assert!(w.toggle_anchor().is_err());
    assert!(w.at_anchor(pid));
    assert!(w.by_ship_side(c + v2(0.3, 0.0)));
    w.climb_aboard();
    assert_eq!(w.voyage.station, Station::Deck);
    assert!(!w.diver.swimming);
    w.take_helm();
    assert!(w.at_helm());
}

#[test]
fn ports_and_islands_are_on_the_chart_nearest_first() {
    let (w, _) = at_sea(18.0);
    let list = w.destinations();
    assert!(list.len() >= w.terrain.hubs.len());
    let here = w.player_ship().unwrap().center();
    for pair in list.windows(2) {
        assert!(pair[0].at.dist(here) <= pair[1].at.dist(here));
    }
    for d in &list {
        let g = v2(d.goal.0 as f32 + 0.5, d.goal.1 as f32 + 0.5);
        assert!(w.terrain.height_at(g) < 0.03, "{} sails for dry land", d.name);
    }
}

#[test]
fn docking_or_going_ashore_ends_the_voyage() {
    let (mut w, there) = at_sea(18.0);
    let dest = w.destination_at(there).unwrap();
    w.set_course(dest).unwrap();
    w.leave_helm().unwrap();
    w.pstate = PlayerState::Docked(saltgrave::world::DockSite::Hub(0));
    w.step();
    assert!(w.voyage.course.is_none());
    assert_eq!(w.voyage.station, Station::Helm);
}

#[test]
fn sharks_come_for_a_swimmer_off_the_ship() {
    use saltgrave::sealife::{Kind, SHARK_STRIKE};
    let (mut w, _) = at_sea(18.0);
    w.leave_helm().unwrap();
    w.toggle_anchor().unwrap();
    let c = w.player_ship().unwrap().center();
    w.go_overboard(c + v2(0.6, 0.0)).unwrap();
    w.step();
    let full = w.diver.breath;
    let you = w.diver.pos;
    w.add_life(Kind::Shark, you + v2(2.0, 0.0), 0.0, 0.0);
    let mut struck_at = None;
    for t in 0..40 {
        w.step();
        if w.diver.breath < full {
            struck_at = Some(t);
            break;
        }
    }
    assert!(struck_at.is_some(), "the shark makes a pass at you");
    assert!(w.diver.breath <= full - SHARK_STRIKE + 5);
    // with it round you, you don't get your breath back at the surface
    let b = w.diver.breath;
    for _ in 0..5 {
        w.step();
    }
    assert!(w.diver.breath <= b, "no breath back with a shark about");
    // back aboard, it can't touch you
    w.climb_aboard();
    for _ in 0..80 {
        w.step();
    }
    assert!(!w.diver.swimming);
    assert_eq!(w.voyage.station, Station::Deck);
}

#[test]
fn clicking_the_chart_sets_a_course() {
    use saltgrave::render::{SCREEN_H, SCREEN_W};
    use saltgrave::terrain::MAP;
    use saltgrave::Game;
    use sg_engine::{App, Canvas, Input, Key, MouseButton};
    fn frame(g: &mut Game, cv: &mut Canvas, inp: &mut Input) {
        g.frame(inp, 1.0 / 30.0, cv);
        inp.end_frame();
    }
    // where a spot on the sea is on screen, as a fraction of it (the chart's square is
    // `Game::chart_rect`)
    let on_screen = |p: Vec2| {
        let (x, y, size) = saltgrave::game::Game::chart_rect();
        let size = size as f32;
        ((x as f32 + p.x * size / MAP as f32) / SCREEN_W as f32, (y as f32 + p.y * size / MAP as f32) / SCREEN_H as f32)
    };
    for open_with in [Key::N, Key::M] {
        let mut g = Game::new(5);
        g.walk_demo = false;
        let mut cv = Canvas::new(640, 360);
        let mut inp = Input::default();
        inp.set(Key::Enter, true); // start
        frame(&mut g, &mut cv, &mut inp);
        inp.set(Key::Enter, false);
        frame(&mut g, &mut cv, &mut inp);
        quiet(&mut g.world);
        let (p, _) = open_water(&g.world, 10.0);
        put(&mut g.world, p);
        g.world.pstate = PlayerState::Sailing;
        // the farthest Crown port: a click on it sets the course there
        let dest = g.world.destinations().into_iter().last().unwrap();
        inp.set(open_with, true);
        frame(&mut g, &mut cv, &mut inp);
        inp.set(open_with, false);
        frame(&mut g, &mut cv, &mut inp);
        inp.set_mouse(Some((0.5, 0.3)));
        inp.set_pointer(Some(on_screen(dest.at)));
        inp.set_button(MouseButton::Left, true);
        frame(&mut g, &mut cv, &mut inp);
        inp.set_button(MouseButton::Left, false);
        frame(&mut g, &mut cv, &mut inp);
        let c = g.world.voyage.course.as_ref().unwrap_or_else(|| panic!("a click on the {:?} chart sets a course", open_with));
        assert_eq!(c.dest.name, dest.name);
    }
}
