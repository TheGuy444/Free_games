//! The settings screen: each tab over the sea, and the brightness setting low, as designed and
//! high. `cargo run --release --example settingsshots -- out_dir`
use saltgrave::render::{RENDER_H, RENDER_W};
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
    fn shot(&mut self, name: &str) {
        self.g.frame(&self.inp, 1.0 / 60.0, &mut self.cv);
        let png = sg_engine::png::encode_rgb(RENDER_W as u32, RENDER_H as u32, &self.cv.px);
        fs::write(format!("{}/{}.png", self.dir, name), png).unwrap();
        println!("wrote {}", name);
    }
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "settings_shots".into());
    fs::create_dir_all(&dir).unwrap();
    let mut g = Game::new(7);
    g.walk_demo = false;
    let mut h = H { g, cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    h.tap(Key::Enter);
    h.g.world.undock();
    for _ in 0..60 {
        h.frame(&[], 1.0 / 30.0);
    }
    for (b, name) in [(0.6, "brightness_60"), (1.0, "brightness_100"), (1.4, "brightness_140")] {
        let mut s = h.g.settings.clone();
        s.brightness = b;
        h.g.set_settings(s);
        h.shot(name);
    }
    let mut s = h.g.settings.clone();
    s.brightness = 1.0;
    h.g.set_settings(s);
    h.tap(Key::Escape);
    h.shot("s0_pause");
    h.tap(Key::Down);
    h.tap(Key::Enter);
    for (k, name) in ["s1_display", "s2_audio", "s3_controls", "s4_camera", "s5_world", "s6_debug"].iter().enumerate() {
        if k > 0 {
            h.tap(Key::E);
        }
        h.tap(Key::Down);
        h.shot(name);
    }
}
