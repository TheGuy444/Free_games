//! The debug panel (Settings > Debug > Debug menu): teleporting, monsters called up anywhere,
//! god mode, goods and pirates on demand, and clicking it in play.

use saltgrave::ai::Role;
use saltgrave::items::Item;
use saltgrave::render::{SCREEN_H, SCREEN_W};
use saltgrave::ship::{tile_center, Faction};
use saltgrave::terrain::MAP;
use saltgrave::world::{DockSite, PlayerState, World, Zone};
use saltgrave::Game;
use sg_engine::math::{angle_vec, Vec2};
use sg_engine::{App, Canvas, Input, Key, MouseButton};

fn at_sea(seed: u64) -> World {
    let mut w = World::new(seed);
    w.undock();
    w
}

/// Deep open water out in the Reaches.
fn deep_water(w: &World) -> Vec2 {
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.4;
    let c = w.terrain.center();
    (0..720).map(|k| c + angle_vec(k as f32 / 720.0 * 6.283) * r).find(|&p| w.open_deep(p)).expect("open deep water")
}

fn me(w: &World) -> Vec2 {
    w.player_ship().unwrap().center()
}

#[test]
fn teleport_puts_your_ship_where_you_point() {
    let mut w = at_sea(5);
    let to = deep_water(&w);
    assert!(me(&w).dist(to) > 50.0);
    w.debug_teleport(to).unwrap();
    assert!(me(&w).dist(to) < 4.0, "she's at {:?}, wanted {:?}", me(&w), to);
    let s = w.player_ship().unwrap();
    assert!(w.fits(s.kind, s.pos, s.facing));
    assert_eq!(s.sail, 0);
    // and she sails on from there
    for _ in 0..5 {
        w.step();
    }
    assert!(me(&w).dist(to) < 6.0);
}

#[test]
fn teleport_onto_an_island_finds_the_water_off_it() {
    let mut w = at_sea(5);
    let isl = w.terrain.islands.iter().max_by(|a, b| a.radius.total_cmp(&b.radius)).unwrap().clone();
    w.debug_teleport(isl.center).unwrap();
    let s = w.player_ship().unwrap();
    assert!(w.fits(s.kind, s.pos, s.facing), "she floats");
    assert!(me(&w).dist(isl.center) < isl.radius + 40.0, "and it's off that island");
}

#[test]
fn teleport_from_the_dock_or_ashore_takes_you_aboard() {
    let mut w = World::new(5);
    let home = w.captain.home;
    w.dock(DockSite::Hub(home));
    let to = deep_water(&w);
    w.debug_teleport(to).unwrap();
    assert_eq!(w.pstate, PlayerState::Sailing);
    assert!(me(&w).dist(to) < 4.0);
    w.voyage.course = None;
    w.pstate = PlayerState::Ashore(0);
    w.debug_teleport(tile_center((10, 10))).unwrap();
    assert_eq!(w.pstate, PlayerState::Sailing);
}

#[test]
fn monsters_come_when_called_whatever_the_hour_or_the_water() {
    // in Crown waters, at noon, at the start: none of them would come on their own
    let mut w = at_sea(5);
    w.skip_to_hour(12.0);
    let pid = w.player;
    assert_ne!(w.zone_at(me(&w)), Zone::Deep);
    assert!(!w.raise_kraken(pid), "the kraken won't rise here by the rules");
    assert!(w.force_kraken(pid));
    assert_eq!(w.kraken.as_ref().unwrap().target, pid);
    assert!(!w.force_kraken(pid), "only one at a time");

    let mut w = at_sea(5);
    w.skip_to_hour(12.0);
    assert!(!w.raise_serpent(pid));
    assert!(w.force_serpent(pid));
    assert_eq!(w.serpent.as_ref().unwrap().target, pid);

    let mut w = at_sea(5);
    w.skip_to_hour(12.0);
    assert!(!w.raise_ghost_ship());
    assert!(w.force_ghost_ship());
    assert!(w.ghost.ship.as_ref().unwrap().pos.dist(me(&w)) < 60.0);

    let mut w = at_sea(5);
    assert!(w.force_megalodon());
    assert!(w.megs.beast.as_ref().unwrap().pos.dist(me(&w)) < 80.0);
}

#[test]
fn a_kraken_called_in_the_deep_takes_hold() {
    let mut w = at_sea(5);
    let to = deep_water(&w);
    w.debug_teleport(to).unwrap();
    let pid = w.player;
    assert!(w.force_kraken(pid));
    // up out of the sea, and its arms over her rail
    for _ in 0..12 {
        w.step();
    }
    let k = w.kraken.as_ref().expect("it's up");
    assert!(matches!(k.phase, saltgrave::kraken::Phase::Gripping(_)), "it has hold of her: {:?}", k.phase);
}

#[test]
fn god_mode_keeps_you_and_your_ship_whole() {
    let mut w = at_sea(5);
    let pid = w.player;
    w.god_mode = true;
    w.ship_mut(pid).unwrap().hull_hp = 1.0;
    w.step();
    let s = w.player_ship().unwrap();
    assert_eq!(s.hull_hp, s.spec().hull);
    // she can't be sent down at all: a ship already going under comes back up
    w.ship_mut(pid).unwrap().sinking = Some(3);
    for _ in 0..6 {
        w.step();
    }
    assert!(w.player_ship().is_some_and(|s| s.alive && s.sinking.is_none()));
    // and the Cyclops's blows don't land
    w.giants.you_hp = 10.0;
    w.step();
    assert_eq!(w.giants.you_hp, saltgrave::monsters::cyclops::YOU_HP);
}

#[test]
fn goods_and_gear_on_demand() {
    let mut w = at_sea(5);
    let before = w.player_ship().unwrap().hold.get(Item::Rum);
    w.debug_give(Item::Rum, 20).unwrap();
    assert_eq!(w.player_ship().unwrap().hold.get(Item::Rum), before + 20);
    let n = w.captain.pack.slots.len();
    w.debug_give_pack(saltgrave::forage::Thing::Sword).unwrap();
    assert_eq!(w.captain.pack.slots.len(), n + 1);
    w.debug_resupply().unwrap();
    let s = w.player_ship().unwrap();
    assert_eq!(s.hull_hp, s.spec().hull);
    assert!(s.hold.get(Item::Powder) > 0);
}

#[test]
fn pirates_put_to_sea_round_you() {
    let mut w = at_sea(5);
    let to = deep_water(&w);
    w.debug_teleport(to).unwrap();
    let bands = w.bands.len();
    w.debug_pirates_near_you().unwrap();
    assert_eq!(w.bands.len(), bands + 1);
    let b = w.bands.last().unwrap();
    assert_eq!(b.members.len(), 2);
    for m in &b.members {
        let s = w.ship(m.ship).unwrap();
        assert_eq!(s.faction, Faction::Pirate);
        assert!(s.center().dist(me(&w)) < 60.0);
        assert!(w.ais.iter().any(|a| a.ship == s.id && a.role == Role::Rover));
    }
}

// ---------------------------------------------------------------- the panel in play

fn frame(g: &mut Game, cv: &mut Canvas, inp: &mut Input) {
    g.frame(inp, 1.0 / 30.0, cv);
    inp.end_frame();
}

fn click(g: &mut Game, cv: &mut Canvas, inp: &mut Input, (x, y): (i32, i32)) {
    inp.set_mouse(Some((x as f32 / SCREEN_W as f32, y as f32 / SCREEN_H as f32)));
    inp.set_pointer(Some(((x as f32 + 0.5) / SCREEN_W as f32, (y as f32 + 0.5) / SCREEN_H as f32)));
    frame(g, cv, inp);
    inp.set_button(MouseButton::Left, true);
    frame(g, cv, inp);
    inp.set_button(MouseButton::Left, false);
    frame(g, cv, inp);
}

fn playing() -> (Game, Canvas, Input) {
    let mut g = Game::new(5);
    g.walk_demo = false;
    let mut cv = Canvas::new(640, 360);
    let mut inp = Input::default();
    inp.set(Key::Enter, true);
    frame(&mut g, &mut cv, &mut inp);
    inp.set(Key::Enter, false);
    frame(&mut g, &mut cv, &mut inp);
    g.world.undock();
    frame(&mut g, &mut cv, &mut inp);
    (g, cv, inp)
}

#[test]
fn the_panel_shows_only_with_the_debug_menu_on() {
    let (mut g, mut cv, mut inp) = playing();
    assert!(g.debug_button_at("God mode").is_none());
    g.settings.debug_menu = true;
    frame(&mut g, &mut cv, &mut inp);
    let at = g.debug_button_at("God mode").expect("the panel shows");
    click(&mut g, &mut cv, &mut inp, at);
    assert!(g.world.god_mode);
    // F3 folds it down to its title
    inp.set(Key::F3, true);
    frame(&mut g, &mut cv, &mut inp);
    inp.set(Key::F3, false);
    frame(&mut g, &mut cv, &mut inp);
    assert!(g.debug_button_at("God mode").is_none());
}

#[test]
fn clicking_call_brings_the_monster_and_night_with_it() {
    let (mut g, mut cv, mut inp) = playing();
    g.settings.debug_menu = true;
    g.world.skip_to_hour(12.0);
    frame(&mut g, &mut cv, &mut inp);
    // the serpent's row is the second "Call"; find it by walking down from the first
    let first = g.debug_button_at("Call").unwrap();
    click(&mut g, &mut cv, &mut inp, (first.0, first.1 + 11));
    assert!(g.world.serpent.is_some(), "the serpent came");
    assert!(g.world.is_night(), "and it's night");
}

#[test]
fn teleport_by_clicking_the_chart() {
    let (mut g, mut cv, mut inp) = playing();
    g.settings.debug_menu = true;
    frame(&mut g, &mut cv, &mut inp);
    let at = g.debug_button_at("Teleport: click the chart").unwrap();
    click(&mut g, &mut cv, &mut inp, at);
    // the chart is open; click a spot out in the Deep on it
    let to = deep_water(&g.world);
    let (x, y, size) = saltgrave::game::Game::chart_rect();
    let size = size as f32;
    let px = (x as f32 + to.x * size / MAP as f32) as i32;
    let py = (y as f32 + to.y * size / MAP as f32) as i32;
    click(&mut g, &mut cv, &mut inp, (px, py));
    let c = g.world.player_ship().unwrap().center();
    // one chart pixel is a few tiles of sea
    assert!(c.dist(to) < MAP as f32 / size * 2.0 + 4.0, "she's at {:?}, clicked {:?}", c, to);
    assert!(g.world.voyage.course.is_none(), "teleporting doesn't chart a course");
}

#[test]
fn a_privateer_puts_to_sea_round_you_and_hunts_you_if_asked() {
    let mut w = at_sea(5);
    let to = deep_water(&w);
    w.debug_teleport(to).unwrap();
    assert!(w.crown.companies.iter().all(|c| !c.at_war_with_you));
    w.debug_privateer_near_you(false).unwrap();
    let mine = me(&w);
    let near = |w: &World| w.ships.iter().filter(|s| s.alive && s.faction == Faction::Hunter && s.company != 0 && s.center().dist(mine) < 60.0).count();
    assert_eq!(near(&w), 1);
    assert!(w.crown.companies.iter().all(|c| !c.at_war_with_you), "at peace by default");
    w.debug_privateer_near_you(true).unwrap();
    assert_eq!(near(&w), 2);
    assert!(w.crown.companies.iter().any(|c| c.at_war_with_you), "and one company is at war with you");
}
