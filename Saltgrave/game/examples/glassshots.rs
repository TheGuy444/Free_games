//! The spyglass: the deck view, then the same bearing through the glass at 4x and 8x, with a
//! merchant out past plain sight. `cargo run --release --example glassshots -- out_dir`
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
    let v: Vec<Vec2> = (0..720).map(|k| c + sg_engine::math::angle_vec(k as f32 / 720.0 * 6.283) * r).filter(|&p| w.open_deep(p)).collect();
    v[skip % v.len()]
}

fn place(h: &mut H, at: Vec2, f: sg_engine::math::Dir8) {
    let pid = h.g.world.player;
    let s = h.g.world.ship_mut(pid).unwrap();
    s.pos = saltgrave::ship::tile_of(at);
    s.prev_pos = s.pos;
    s.facing = f;
    s.prev_facing = f;
    s.sail = 0;
}

#[allow(dead_code)]
/// Capture at a graphics preset (the frame is drawn at that preset's size).
fn shot_q(h: &mut H, name: &str, q: saltgrave::settings::Quality) {
    let mut s = h.g.settings.clone();
    s.quality = q;
    h.g.set_settings(s);
    let (w, hh) = q.size();
    let mut cv = Canvas::new(w, hh);
    for _ in 0..3 {
        h.g.frame(&h.inp, 1.0 / 30.0, &mut cv);
    }
    let png = sg_engine::png::encode_rgb(w as u32, hh as u32, &cv.px);
    fs::write(format!("{}/{}.png", h.dir, name), png).unwrap();
    println!("wrote {}", name);
}

#[allow(dead_code)]
fn deck_dist(h: &mut H, t: f32) {
    let mut s = h.g.settings.clone();
    s.deck_dist = t;
    h.g.set_settings(s);
}

fn main() {
    use saltgrave::forage::Thing;
    use saltgrave::render::CamMode;
    use saltgrave::ship::{Faction, HullKind};
    use sg_engine::math::{angle_vec, Dir8};
    let dir = std::env::args().nth(1).unwrap_or("glassshots".into());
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
    h.g.world.band_cd = u32::MAX;
    h.g.world.monsters.kraken = false;
    h.g.world.clear_storm();
    h.g.world.sea.set_weather(3.0, Dir8::E);
    h.g.world.captain.pack.slots.push(Thing::Spyglass);
    let sea = open_sea(&h.g, 0);
    h.g.renderer.set_mode(CamMode::Deck);
    place(&mut h, sea, Dir8::N);
    // a merchant dead ahead, twice as far as you can see by eye
    let far = h.g.world.vision() * 2.0;
    let at = saltgrave::ship::tile_of(h.g.world.player_ship().unwrap().center() + angle_vec(0.0) * far);
    h.g.world.spawn_ship(HullKind::Sloop, Faction::Merchant, "Far Hope", "Wells", at, Dir8::E);
    h.idle(1.2);
    h.shot("s01_by_eye");
    h.tap(Key::I);
    h.idle(1.0);
    h.shot("s02_glass_4x");
    for _ in 0..4 {
        h.inp.add_scroll(1.0);
        h.frame(&[], 1.0 / 30.0);
    }
    h.idle(1.0);
    h.shot("s03_glass_8x");
    h.tap(Key::I);
    h.idle(0.5);
    h.shot("s04_lowered");
}
