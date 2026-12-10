//! Headless captures of the deck camera: one hull of each size, looking about, plus the
//! other camera modes for comparison. `cargo run --release --example deckshots -- out_dir`
use saltgrave::render::{CamMode, RENDER_H, RENDER_W};
use saltgrave::ship::{Faction, HullKind};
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
        self.g.frame(&self.inp, 0.0001, &mut self.cv);
        self.inp.end_frame();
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
    fn mode(&mut self, m: CamMode) {
        while self.g.renderer.mode != m {
            self.g.renderer.cycle_mode();
        }
    }
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("deckshots".into());
    fs::create_dir_all(&dir).unwrap();
    let mut h = H { g: Game::new(7), cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    // scripted through the dock menus: start aboard rather than ashore
    h.g.walk_demo = false;
    h.idle(0.3);
    h.frame(&[Key::Enter], 1.0 / 30.0);
    h.idle(0.5);
    h.frame(&[Key::Enter], 1.0 / 30.0);
    h.frame(&[Key::K5], 1.0 / 30.0);
    h.frame(&[Key::Enter], 1.0 / 30.0);
    h.idle(1.0);
    // keep the pirates off for the portraits
    for s in h.g.world.ships.iter_mut() {
        if s.faction == Faction::Pirate {
            s.alive = false;
        }
    }
    let pid = h.g.world.player;
    for (k, kind) in [HullKind::Sloop, HullKind::Frigate, HullKind::Galleon].into_iter().enumerate() {
        if let Some(s) = h.g.world.ship_mut(pid) {
            s.kind = kind;
            s.sail = 2;
            s.crew = kind.spec().crew;
            s.cover = 1000;
        }
        h.mode(CamMode::Deck);
        h.g.renderer.yaw_offset = 0.0;
        h.g.renderer.deck_pitch = saltgrave::render::DECK_PITCH;
        h.idle(1.0);
        h.shot(&format!("{}a_{:?}_deck", k, kind));
        h.g.renderer.yaw_offset = 1.3;
        h.idle(0.1);
        h.shot(&format!("{}b_{:?}_abeam", k, kind));
        h.g.renderer.yaw_offset = 3.0;
        h.idle(0.1);
        h.shot(&format!("{}c_{:?}_astern", k, kind));
        h.g.renderer.yaw_offset = 0.4;
        h.g.renderer.deck_pitch = -0.28;
        h.idle(0.1);
        h.shot(&format!("{}d_{:?}_aloft", k, kind));
        h.g.renderer.deck_pitch = saltgrave::render::DECK_PITCH;
        h.mode(CamMode::Follow);
        h.idle(0.6);
        h.shot(&format!("{}e_{:?}_follow", k, kind));
    }
    h.mode(CamMode::Overhead);
    h.idle(0.6);
    h.shot("9_overhead");
}
