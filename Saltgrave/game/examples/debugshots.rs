//! Headless captures of the debug panel: the panel at sea, a kraken called up on you out in
//! the Deep, pirates sent at you, and the chart showing everything.
//! `cargo run --release --example debugshots -- out_dir`
use saltgrave::render::{RENDER_H, RENDER_W, SCREEN_H, SCREEN_W};
use saltgrave::terrain::MAP;
use saltgrave::Game;
use sg_engine::math::angle_vec;
use sg_engine::{App, Canvas, Input, Key, MouseButton};
use std::fs;

struct H {
    g: Game,
    cv: Canvas,
    inp: Input,
    dir: String,
}

impl H {
    fn frame(&mut self) {
        self.g.frame(&self.inp, 1.0 / 30.0, &mut self.cv);
        self.inp.end_frame();
    }
    fn tap(&mut self, k: Key) {
        self.inp.set(k, true);
        self.frame();
        self.inp.set(k, false);
        self.frame();
    }
    fn idle(&mut self, secs: f32) {
        for _ in 0..(secs * 30.0) as i32 {
            self.frame();
        }
    }
    fn point(&mut self, (x, y): (i32, i32)) {
        let p = ((x as f32 + 0.5) / SCREEN_W as f32, (y as f32 + 0.5) / SCREEN_H as f32);
        self.inp.set_mouse(Some(p));
        self.inp.set_pointer(Some(p));
        self.frame();
    }
    fn click(&mut self, at: (i32, i32)) {
        self.point(at);
        self.inp.set_button(MouseButton::Left, true);
        self.frame();
        self.inp.set_button(MouseButton::Left, false);
        self.frame();
    }
    fn button(&mut self, label: &str) {
        let at = self.g.debug_button_at(label).unwrap_or_else(|| panic!("no button {label}"));
        self.click(at);
    }
    fn shot(&mut self, name: &str) {
        self.g.frame(&self.inp, 1.0 / 60.0, &mut self.cv);
        let png = sg_engine::png::encode_rgb(RENDER_W as u32, RENDER_H as u32, &self.cv.px);
        fs::write(format!("{}/{}.png", self.dir, name), png).unwrap();
        println!("wrote {}", name);
    }
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "shots".into());
    fs::create_dir_all(&dir).unwrap();
    // on foot at the hub, where you start
    let mut h = H { g: Game::new(7), cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir: dir.clone() };
    h.tap(Key::Enter);
    h.g.settings.debug_menu = true;
    h.idle(1.0);
    h.shot("d00_panel_ashore");

    let mut g = Game::new(7);
    g.walk_demo = false;
    let mut h = H { g, cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    h.tap(Key::Enter);
    h.g.world.undock();
    h.g.settings.debug_menu = true;
    h.g.apply_settings();
    h.idle(1.0);

    // teleport out to the Deep by the chart
    h.button("Teleport: click the chart");
    let w = &h.g.world;
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.4;
    let c = w.terrain.center();
    let to = (0..720).map(|k| c + angle_vec(k as f32 / 720.0 * 6.283) * r).find(|&p| w.open_deep(p)).unwrap();
    let (x, y, size) = saltgrave::game::Game::chart_rect();
    let size = size as f32;
    let at = ((x as f32 + to.x * size / MAP as f32) as i32, (y as f32 + to.y * size / MAP as f32) as i32);
    h.point(at);
    h.shot("d01_teleport_chart");
    h.click(at);
    h.idle(1.5);
    h.point(h.g.debug_button_at("Call").unwrap());
    h.shot("d02_panel_at_sea");

    // the kraken, called up
    h.button("Call");
    h.idle(4.0);
    h.shot("d03_kraken_called");
    h.button("Away");
    h.idle(3.0);

    // pirates sent at you, and the Megalodon, then the chart shows them all
    h.button("Pirates near me");
    h.button("Privateer hunting me");
    let meg = h.g.debug_button_at("Call").map(|(x, y)| (x, y + 22)).unwrap();
    h.click(meg);
    h.idle(3.0);
    h.shot("d04_pirates_coming");
    h.tap(Key::M);
    h.inp.set_pointer(None);
    h.shot("d05_chart_shows_everything");
    h.tap(Key::M);
    h.tap(Key::F3);
    h.shot("d06_panel_folded");
}
