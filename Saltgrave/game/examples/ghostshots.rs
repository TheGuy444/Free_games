//! Headless captures of the ghost ship: her horns in the dark, taking shape out of the mist,
//! a volley of ghost rounds and iron at you and a pirate lying near, and fading away.
//! `cargo run --release --example ghostshots -- out_dir`
use saltgrave::render::{RENDER_H, RENDER_W};
use saltgrave::Game;
use sg_engine::math::Vec2;
use sg_engine::{App, Canvas, Input, Key};
use std::fs;

struct H {
    g: Game,
    cv: Canvas,
    inp: Input,
    dir: String,
}
impl H {
    fn frame(&mut self, keys: &[Key], dt: f32) {
        for k in keys {
            self.inp.set(*k, true);
        }
        self.g.frame(&self.inp, dt, &mut self.cv);
        self.inp.end_frame();
        for k in keys {
            self.inp.set(*k, false);
        }
    }
    fn tap(&mut self, k: Key) {
        self.frame(&[k], 1.0 / 30.0);
        self.frame(&[], 1.0 / 30.0);
    }
    fn idle(&mut self, secs: f32) {
        for _ in 0..(secs * 30.0) as i32 {
            self.frame(&[], 1.0 / 30.0);
        }
    }
    fn shot(&mut self, name: &str) {
        self.g.frame(&self.inp, 1.0 / 60.0, &mut self.cv);
        let png = sg_engine::png::encode_rgb(RENDER_W as u32, RENDER_H as u32, &self.cv.px);
        fs::write(format!("{}/{}.png", self.dir, name), png).unwrap();
        println!("wrote {}", name);
    }
}

fn open_sea(g: &Game, skip: usize) -> Vec2 {
    let w = &g.world;
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.35;
    let c = w.terrain.center();
    (0..720)
        .map(|k| c + sg_engine::math::angle_vec(k as f32 / 720.0 * 6.283) * r)
        .filter(|&p| w.open_deep(p))
        .collect::<Vec<_>>()
        .get(0..)
        .map(|v| {
            assert!(!v.is_empty(), "open deep water");
            v[skip % v.len()]
        })
        .unwrap()
}

fn put(g: &mut Game, id: u32, p: Vec2, f: sg_engine::math::Dir8) {
    let s = g.world.ship_mut(id).unwrap();
    s.pos = saltgrave::ship::tile_of(p);
    s.prev_pos = s.pos;
    s.facing = f;
    s.prev_facing = f;
    s.sail = 0;
}

fn arm(g: &mut Game, id: u32) {
    let s = g.world.ship_mut(id).unwrap();
    s.hold.add(saltgrave::items::Item::RoundShot, 300);
    s.hold.add(saltgrave::items::Item::Powder, 300);
    s.crew = s.spec().crew;
}

fn main() {
    use saltgrave::monsters::ghost_ship::Phase;
    use saltgrave::render::CamMode;
    use saltgrave::ship::{Faction, HullKind};
    use sg_engine::math::Dir8;
    let dir = std::env::args().nth(1).unwrap_or("ghostshots".into());
    fs::create_dir_all(&dir).unwrap();
    let mut g = Game::new(7);
    g.walk_demo = false;
    let mut h = H { g, cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    h.idle(0.3);
    h.tap(Key::Enter);
    h.idle(0.3);
    h.g.world.undock();
    let pid = h.g.world.player;
    for s in h.g.world.ships.iter_mut() {
        if s.id != pid {
            s.alive = false;
        }
    }
    h.g.world.spawn_cd = u32::MAX;
    h.g.world.hauler_cd = u32::MAX;
    h.g.world.band_cd = u32::MAX;
    h.g.world.monsters.serpent = false;
    h.g.world.monsters.kraken = false;
    h.g.world.monsters.ghost_ship = false;
    h.g.world.sea.freaks.on = false;
    arm(&mut h.g, pid);
    let sea = open_sea(&h.g, 3);
    put(&mut h.g, pid, sea, Dir8::NE);
    h.g.world.clear_storm();
    h.g.world.sea.set_weather(2.0, Dir8::W);
    h.g.world.skip_to_hour(0.0);
    h.g.renderer.set_mode(CamMode::Follow);
    h.g.renderer.zoom_target = 0.8;
    h.idle(1.0);
    // 0: the horns, far off in the dark
    assert!(h.g.world.raise_ghost_ship(), "out at sea at midnight");
    // a pirate lying near you, inside her reach too
    let (gp, c) = (h.g.world.ghost.ship.as_ref().unwrap().pos, h.g.world.player_ship().unwrap().center());
    let at = c + (c - gp).norm() * 2.5 + (c - gp).norm().perp() * 4.0;
    let pirate = h.g.world.spawn_ship(HullKind::Brigantine, Faction::Pirate, "Black Gull", "Cap", saltgrave::ship::tile_of(at), Dir8::N);
    arm(&mut h.g, pirate);
    for _ in 0..200 {
        h.frame(&[], 1.0 / 30.0);
        if h.g.world.ghost.ship.as_ref().map(|g| g.horn() > 0.8).unwrap_or(false) {
            break;
        }
    }
    h.shot("g00_horns_in_the_dark");
    // 1: she takes shape out of the mist
    for _ in 0..400 {
        h.frame(&[], 1.0 / 30.0);
        if matches!(h.g.world.ghost.ship.as_ref().map(|g| g.phase), Some(Phase::Rising(t)) if t <= 4) {
            break;
        }
    }
    h.shot("g01_out_of_the_mist");
    // 2: her first volley in the air
    for _ in 0..400 {
        h.frame(&[], 1.0 / 30.0);
        if h.g.world.balls.len() > 4 {
            break;
        }
    }
    h.idle(0.5);
    h.shot("g02_volley_follow");
    // 3: from your deck, looking out at her
    h.g.renderer.set_mode(CamMode::Deck);
    {
        let w = &h.g.world;
        let s = w.player_ship().unwrap();
        let (c, f) = (s.center(), s.facing.vec());
        let to = w.ghost.ship.as_ref().unwrap().pos - c;
        h.g.renderer.yaw_offset = sg_engine::math::v2(-f.y, f.x).dot(to).atan2(f.dot(to));
    }
    for _ in 0..400 {
        h.frame(&[], 1.0 / 30.0);
        let w = &h.g.world;
        if w.balls.iter().any(|b| b.shooter == saltgrave::monsters::ghost_ship::GHOST_ID && b.age > 0.6) {
            break;
        }
    }
    h.shot("g03_broadside_deck");
    h.idle(0.6);
    h.shot("g04_rounds_land_deck");
    h.g.renderer.yaw_offset = 0.0;
    // 4: overhead, the whole scene
    h.g.renderer.set_mode(CamMode::Overhead);
    h.idle(0.3);
    h.shot("g05_overhead");
    // 5: she fades
    h.g.renderer.set_mode(CamMode::Follow);
    for _ in 0..1200 {
        h.frame(&[], 1.0 / 30.0);
        if matches!(h.g.world.ghost.ship.as_ref().map(|g| g.phase), Some(Phase::Fading(t)) if t <= 7) {
            break;
        }
    }
    h.shot("g06_fading");
    let s = h.g.world.player_ship().unwrap();
    println!("your hull {:.0}/{:.0}", s.hull_hp, s.spec().hull);
    if let Some(p) = h.g.world.ship(pirate) {
        println!("pirate hull {:.0}/{:.0}", p.hull_hp, p.spec().hull);
    }
}
