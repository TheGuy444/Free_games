//! Headless captures of charting a course, leaving the wheel to the mate, walking the deck,
//! dropping anchor and going over the side. `cargo run --release --example voyageshots -- out_dir`
use saltgrave::render::{CamMode, RENDER_H, RENDER_W};
use saltgrave::voyage::Station;
use saltgrave::Game;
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
    fn hold(&mut self, keys: &[Key], secs: f32) {
        for k in keys {
            self.inp.set(*k, true);
        }
        for _ in 0..(secs * 30.0) as i32 {
            self.g.frame(&self.inp, 1.0 / 30.0, &mut self.cv);
            self.inp.end_frame();
        }
        for k in keys {
            self.inp.set(*k, false);
        }
        self.frame(&[], 1.0 / 30.0);
    }
    fn shot(&mut self, name: &str) {
        self.g.frame(&self.inp, 1.0 / 60.0, &mut self.cv);
        let png = sg_engine::png::encode_rgb(RENDER_W as u32, RENDER_H as u32, &self.cv.px);
        fs::write(format!("{}/{}.png", self.dir, name), png).unwrap();
        println!("wrote {}", name);
    }
}

fn main() {
    use saltgrave::ship::Faction;
    let dir = std::env::args().nth(1).unwrap_or("voyageshots".into());
    fs::create_dir_all(&dir).unwrap();
    let g = Game::new(7);
    let mut h = H { g, cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    h.idle(0.3);
    h.tap(Key::Enter);
    h.idle(0.5);
    h.g.world.undock();
    h.g.renderer.set_mode(CamMode::Deck);
    h.idle(0.5);
    for s in h.g.world.ships.iter_mut() {
        if s.faction == Faction::Pirate {
            s.alive = false;
        }
    }
    h.g.world.monsters.kraken = false;
    h.g.world.monsters.serpent = false;
    // the chart: step to the nearest island and set course for it
    h.tap(Key::N);
    h.idle(0.2);
    h.tap(Key::E);
    h.tap(Key::E);
    h.idle(0.2);
    h.shot("v01_chart_a_course");
    h.tap(Key::Enter);
    h.idle(1.0);
    println!("course: {:?}", h.g.world.voyage.course.as_ref().map(|c| c.dest.name.clone()));
    h.idle(6.0);
    h.shot("v02_mate_takes_the_course");
    // leave the wheel and walk forward along the deck
    h.tap(Key::Y);
    h.idle(0.3);
    assert_eq!(h.g.world.voyage.station, Station::Deck);
    h.g.renderer.walk_yaw = h.g.world.player_ship().map(|s| s.pose(1.0).1).unwrap_or(0.0) + std::f32::consts::PI;
    h.g.renderer.deck_pitch = 0.3;
    h.idle(0.3);
    h.shot("v03_mate_at_the_wheel");
    h.g.renderer.walk_yaw += std::f32::consts::PI;
    h.hold(&[Key::W], 2.5);
    h.shot("v04_walking_the_deck");
    // sail on until she arrives and anchors (or a minute and a half goes by)
    for _ in 0..90 {
        if h.g.world.voyage.course.is_none() {
            break;
        }
        h.idle(1.0);
    }
    println!("anchored: {}", h.g.world.at_anchor(h.g.world.player));
    if !h.g.world.at_anchor(h.g.world.player) {
        h.tap(Key::K);
        h.idle(1.0);
    }
    h.g.renderer.walk_yaw = h.g.world.player_ship().map(|s| s.pose(1.0).1).unwrap_or(0.0);
    h.idle(0.5);
    h.shot("v05_at_anchor");
    // to the starboard rail and over the side
    let yaw = h.g.world.player_ship().map(|s| s.pose(1.0).1).unwrap_or(0.0);
    h.g.renderer.walk_yaw = yaw;
    h.hold(&[Key::D], 1.2);
    h.tap(Key::E);
    h.idle(1.5);
    println!("station: {:?}", h.g.world.voyage.station);
    h.g.renderer.walk_yaw = yaw - std::f32::consts::FRAC_PI_2;
    h.g.renderer.deck_pitch = 0.1;
    h.idle(0.5);
    h.shot("v06_over_the_side");
    h.tap(Key::Space);
    h.idle(2.0);
    h.shot("v07_dive_off_her");
    h.tap(Key::Space);
    h.idle(1.5);
    h.tap(Key::E);
    h.idle(0.8);
    println!("station: {:?}", h.g.world.voyage.station);
    h.shot("v08_back_aboard");
}
