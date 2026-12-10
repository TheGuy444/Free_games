//! The look of the game in a few frames: a kraken on your deck in a storm, a calm deck, the
//! chase view. `cargo run --release --example lookshots -- out_dir`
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

fn deck_dist(h: &mut H, t: f32) {
    let mut s = h.g.settings.clone();
    s.deck_dist = t;
    h.g.set_settings(s);
}

fn main() {
    use saltgrave::render::CamMode;
    use saltgrave::settings::Quality;
    use sg_engine::math::{angle_vec, v2, Dir8};
    let dir = std::env::args().nth(1).unwrap_or("lookshots".into());
    let only = std::env::args().nth(2).unwrap_or_default();
    let want = |k: &str| only.is_empty() || only.split(',').any(|o| o == k);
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
    let sea = open_sea(&h.g, 0);
    h.g.renderer.set_mode(CamMode::Deck);
    // fair weather, sailing into the sun (low in the south-west)
    h.g.world.clear_storm();
    h.g.world.sea.set_weather(4.0, Dir8::E);
    if want("sun") {
        place(&mut h, sea, Dir8::SW);
        h.idle(1.5);
        h.shot("l01_sun_deck");
        place(&mut h, sea, Dir8::N);
        h.idle(1.2);
        h.shot("l02_fair_deck");
    }
    if want("front") {
        // a storm on the horizon, coming in (dead ahead, ~50 units = 500 m off)
        place(&mut h, sea, Dir8::E);
        h.g.world.sea.set_weather(6.0, Dir8::E);
        h.g.world.storm.pos = sea + angle_vec(std::f32::consts::FRAC_PI_2) * (h.g.world.storm.r + 34.0);
        h.g.world.storm.vel = v2(0.0, 0.0);
        h.idle(1.5);
        h.shot("l03_storm_coming");
        h.g.renderer.set_mode(CamMode::Follow);
        h.idle(1.0);
        h.shot("l04_storm_coming_follow");
        h.g.renderer.set_mode(CamMode::Deck);
    }
    if want("kraken") {
        place(&mut h, sea, Dir8::N);
        h.g.world.bring_storm_to(sea);
        h.g.world.storm.r = 30.0;
        h.g.world.sea.set_weather(10.0, Dir8::W);
        h.idle(1.5);
        place(&mut h, sea, Dir8::N);
        assert!(h.g.world.raise_kraken(pid), "open deep water");
        h.idle(3.2);
        deck_dist(&mut h, 0.0);
        h.idle(0.4);
        h.shot("l05_kraken_near_bound");
        deck_dist(&mut h, saltgrave::settings::DEFAULT_DECK_DIST);
        h.idle(0.4);
        h.shot("l06_kraken_default");
        deck_dist(&mut h, 1.0);
        h.idle(0.4);
        h.shot("l07_kraken_far_bound");
        deck_dist(&mut h, saltgrave::settings::DEFAULT_DECK_DIST);
        h.g.renderer.set_mode(CamMode::Overhead);
        h.idle(1.0);
        h.shot("l08_god_view");
        h.g.renderer.set_mode(CamMode::Deck);
        h.idle(0.5);
    }
    if want("quality") {
        shot_q(&mut h, "l09_quality_low", Quality::Low);
        shot_q(&mut h, "l10_quality_ultra", Quality::Ultra);
        shot_q(&mut h, "l11_quality_high", Quality::High);
    }
    if want("menu") {
        h.tap(Key::Escape);
        h.idle(0.2);
        h.shot("l12_pause");
        h.tap(Key::Down);
        h.tap(Key::Enter);
        h.idle(0.2);
        h.tap(Key::Down);
        h.tap(Key::Down);
        h.tap(Key::Down);
        h.idle(0.2);
        h.shot("l13_settings");
        h.tap(Key::Escape);
        h.tap(Key::Escape);
        h.idle(0.2);
    }
}
