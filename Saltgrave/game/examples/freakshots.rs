//! Freak weather in a few frames: a whirlpool, a rogue wave coming, a white squall.
//! `cargo run --release --example freakshots -- out_dir [whirlpool,rogue,squall]`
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

fn main() {
    use saltgrave::render::CamMode;
    use sg_engine::math::{v2, Dir8};
    let dir = std::env::args().nth(1).unwrap_or("freakshots".into());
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
    h.g.world.monsters.serpent = false;
    h.g.world.sea.freaks.on = false;
    let sea = open_sea(&h.g, 0);
    h.g.world.clear_storm();
    h.g.world.sea.set_weather(4.0, Dir8::E);
    if want("whirlpool") {
        place(&mut h, sea, Dir8::E);
        let c = sea + v2(9.0, 0.0);
        h.g.world.open_whirlpool(c, 9.0);
        // let it spin up (the simulation runs ahead; the frames below only draw it)
        for _ in 0..110 {
            h.g.world.step();
            place(&mut h, sea, Dir8::E);
        }
        h.g.renderer.set_mode(CamMode::Deck);
        h.idle(1.0);
        place(&mut h, sea, Dir8::E);
        h.idle(0.3);
        h.shot("f01_whirlpool_deck");
        h.g.renderer.set_mode(CamMode::Follow);
        h.idle(1.0);
        h.shot("f02_whirlpool_follow");
        h.g.renderer.set_mode(CamMode::Overhead);
        h.idle(1.0);
        h.shot("f03_whirlpool_overhead");
        h.g.world.clear_freaks();
    }
    if want("rogue") {
        h.g.world.sea.set_weather(6.0, Dir8::E);
        // bow-on, looking up the wind at it coming
        place(&mut h, sea, Dir8::W);
        h.g.world.spawn_rogue_toward(sea);
        for _ in 0..16 {
            h.g.world.step();
            place(&mut h, sea, Dir8::W);
        }
        h.g.renderer.set_mode(CamMode::Deck);
        h.idle(1.2);
        place(&mut h, sea, Dir8::W);
        h.shot("f04_rogue_coming_deck");
        h.g.renderer.set_mode(CamMode::Follow);
        h.idle(0.6);
        h.shot("f05_rogue_coming_follow");
        h.g.renderer.set_mode(CamMode::Overhead);
        h.idle(0.4);
        h.shot("f06_rogue_overhead");
        h.g.world.clear_freaks();
    }
    if want("rogueseq") {
        h.g.world.sea.set_weather(6.0, Dir8::E);
        place(&mut h, sea, Dir8::W);
        h.g.renderer.set_mode(CamMode::Follow);
        h.idle(1.0);
        h.shot("s00_base");
        h.g.world.spawn_rogue_toward(sea);
        for k in 0..4 {
            for _ in 0..7 {
                h.g.world.step();
                place(&mut h, sea, Dir8::W);
            }
            h.idle(0.2);
            place(&mut h, sea, Dir8::W);
            h.shot(&format!("s0{}_rogue", k + 1));
        }
        h.g.world.clear_freaks();
    }
    if want("squall") {
        h.g.world.sea.set_weather(4.0, Dir8::E);
        place(&mut h, sea, Dir8::W);
        h.g.world.spawn_squall_toward(sea);
        for _ in 0..3 {
            h.g.world.step();
            place(&mut h, sea, Dir8::W);
        }
        h.g.renderer.set_mode(CamMode::Deck);
        h.idle(1.0);
        h.shot("f07_squall_coming");
        // move it onto her
        for _ in 0..200 {
            if h.g.world.sea.freaks.squall_k(sea, h.g.world.tick as f32) > 0.8 {
                break;
            }
            h.g.world.step();
            place(&mut h, sea, Dir8::W);
        }
        h.idle(1.0);
        h.shot("f08_squall_hits");
        h.g.world.clear_freaks();
    }
}
