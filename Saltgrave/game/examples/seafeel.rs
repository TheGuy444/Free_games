//! How the sea feels and the world looks from the deck: the harbor, a fair day into the sun,
//! a beam sea rolling her (a few frames apart), the chase view, a storm. Used for before and
//! after comparisons of the look and the ship's motion.
//! `cargo run --release --example seafeel -- out_dir`
use saltgrave::render::{CamMode, RENDER_H, RENDER_W};
use saltgrave::Game;
use sg_engine::math::{Dir8, Vec2};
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
    let v: Vec<Vec2> = (0..720).map(|k| c + sg_engine::math::angle_vec(k as f32 / 720.0 * 6.283) * r).filter(|&p| w.open_deep(p)).collect();
    v[skip % v.len()]
}

fn place(h: &mut H, at: Vec2, f: Dir8) {
    let pid = h.g.world.player;
    let s = h.g.world.ship_mut(pid).unwrap();
    s.pos = saltgrave::ship::tile_of(at);
    s.prev_pos = s.pos;
    s.facing = f;
    s.prev_facing = f;
    s.sail = 0;
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("seafeel".into());
    fs::create_dir_all(&dir).unwrap();
    let mut g = Game::new(7);
    g.walk_demo = false;
    let mut h = H { g, cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    h.idle(0.3);
    h.tap(Key::Enter);
    h.idle(0.3);
    h.g.renderer.set_mode(CamMode::Deck);
    h.idle(1.0);
    h.shot("f01_harbor");
    h.g.world.undock();
    let pid = h.g.world.player;
    for s in h.g.world.ships.iter_mut() {
        if s.id != pid {
            s.alive = false;
        }
    }
    h.g.world.band_cd = u32::MAX;
    h.g.world.monsters.kraken = false;
    let sea = open_sea(&h.g, 0);
    h.g.world.clear_storm();
    h.g.world.sea.set_weather(4.0, Dir8::E);
    place(&mut h, sea, Dir8::SW);
    h.idle(1.5);
    h.shot("f02_fair_into_sun");
    // a stiff breeze on the beam: she should roll and pitch
    h.g.world.sea.set_weather(7.0, Dir8::E);
    place(&mut h, sea, Dir8::N);
    h.idle(2.0);
    for i in 0..4 {
        h.shot(&format!("f03_beam_sea_{i}"));
        h.idle(0.6);
    }
    h.g.renderer.set_mode(CamMode::Follow);
    h.idle(1.0);
    for i in 0..2 {
        h.shot(&format!("f04_chase_{i}"));
        h.idle(0.8);
    }
    h.g.renderer.set_mode(CamMode::Deck);
    // a storm
    h.g.world.bring_storm_to(sea);
    h.g.world.storm.r = 30.0;
    h.g.world.sea.set_weather(10.0, Dir8::W);
    place(&mut h, sea, Dir8::NW);
    h.idle(2.0);
    for i in 0..2 {
        h.shot(&format!("f05_storm_{i}"));
        h.idle(0.7);
    }
}
