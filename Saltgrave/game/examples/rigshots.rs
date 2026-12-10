//! Headless captures of the view from the helm with the wind all round the compass: where the
//! boom and the masts sit in your eye line, at the near and far deck camera, and a close look at
//! the captain at the wheel. `cargo run --release --example rigshots -- out_dir`
use saltgrave::render::{CamMode, RENDER_H, RENDER_W};
use saltgrave::ship::{Faction, HullKind};
use saltgrave::Game;
use sg_engine::math::Dir8;
use sg_engine::{App, Canvas, Input, Key};
use std::fs;

struct H {
    g: Game,
    cv: Canvas,
    inp: Input,
    dir: String,
    wind: Dir8,
}
impl H {
    fn frame(&mut self, keys: &[Key], dt: f32) {
        for k in keys {
            self.inp.set(*k, true);
        }
        self.g.world.sea.wind = self.wind;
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
        self.g.world.sea.wind = self.wind;
        self.g.frame(&self.inp, 1.0 / 60.0, &mut self.cv);
        let png = sg_engine::png::encode_rgb(RENDER_W as u32, RENDER_H as u32, &self.cv.px);
        fs::write(format!("{}/{}.png", self.dir, name), png).unwrap();
        println!("wrote {}", name);
    }
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("rigshots".into());
    fs::create_dir_all(&dir).unwrap();
    let mut h = H { g: Game::new(7), cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir, wind: Dir8(0) };
    h.g.walk_demo = false;
    h.idle(0.3);
    h.frame(&[Key::Enter], 1.0 / 30.0);
    h.idle(0.5);
    h.frame(&[Key::Enter], 1.0 / 30.0);
    h.frame(&[Key::K5], 1.0 / 30.0);
    h.frame(&[Key::Enter], 1.0 / 30.0);
    h.idle(1.0);
    for s in h.g.world.ships.iter_mut() {
        if s.faction == Faction::Pirate {
            s.alive = false;
        }
    }
    while h.g.renderer.mode != CamMode::Deck {
        h.g.renderer.cycle_mode();
    }
    let pid = h.g.world.player;
    for kind in [HullKind::Cutter, HullKind::Sloop, HullKind::Schooner, HullKind::Frigate] {
        if let Some(s) = h.g.world.ship_mut(pid) {
            s.kind = kind;
            s.sail = 2;
            s.crew = kind.spec().crew;
            s.cover = 1000;
        }
        let heading = h.g.world.ship(pid).map(|s| s.heading).unwrap_or(0.0);
        // wind from dead astern, on the quarter, abeam and forward of the beam
        for (tag, off) in [("run", 0.0f32), ("quarter", 0.8), ("beam", 1.6), ("close", 2.4)] {
            let a = heading + off;
            h.wind = Dir8(((a / std::f32::consts::FRAC_PI_4).round().rem_euclid(8.0)) as u8);
            for (dtag, d) in [("near", 0.0f32), ("far", 1.0)] {
                h.g.settings.deck_dist = d;
                h.g.renderer.settings.deck_dist = d;
                h.g.renderer.yaw_offset = 0.0;
                h.g.renderer.deck_pitch = saltgrave::render::DECK_PITCH;
                h.idle(0.4);
                h.shot(&format!("{:?}_{}_{}", kind, tag, dtag));
            }
        }
    }
}
