//! Headless captures of the night and its creatures: dusk, a moonlit calm, the sea serpent
//! circling, rearing and striking, and by day whales, dolphins and sharks round a wreck.
//! `cargo run --release --example serpentshots -- out_dir`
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
    use saltgrave::monsters::serpent::Phase;
    use saltgrave::render::CamMode;
    use saltgrave::sealife::Kind;
    use sg_engine::math::{v2, Dir8};
    let dir = std::env::args().nth(1).unwrap_or("serpentshots".into());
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
    arm(&mut h.g, pid);
    let sea = open_sea(&h.g, 3);
    put(&mut h.g, pid, sea, Dir8::NE);
    h.g.world.clear_storm();
    h.g.world.sea.set_weather(1.5, Dir8::W);
    // 0: dusk, then the dead of night on a flat calm
    h.g.world.skip_to_hour(19.8);
    h.g.renderer.set_mode(CamMode::Deck);
    h.idle(1.0);
    h.shot("s00_dusk");
    h.g.world.skip_to_hour(23.0);
    h.g.world.sea.set_weather(1.5, Dir8::W);
    h.idle(1.0);
    h.shot("s01_night_deck");
    h.g.renderer.yaw_offset = 2.4;
    h.idle(0.8);
    h.shot("s02_night_moon");
    h.g.renderer.yaw_offset = 0.0;
    // 1: it comes: humps circling in the black water
    assert!(h.g.world.raise_serpent(pid), "calm night water");
    h.g.renderer.set_mode(CamMode::Follow);
    h.g.renderer.zoom_target = 1.2;
    for _ in 0..400 {
        h.frame(&[], 1.0 / 30.0);
        if matches!(h.g.world.serpent.as_ref().map(|s| s.phase), Some(Phase::Stalking(t)) if t < 18) {
            break;
        }
    }
    h.shot("s03_circling");
    // 2: it rears up off the beam
    for _ in 0..600 {
        h.frame(&[], 1.0 / 30.0);
        if matches!(h.g.world.serpent.as_ref().map(|s| s.phase), Some(Phase::Rearing(t)) if t <= 2) {
            break;
        }
    }
    h.g.renderer.zoom_target = 2.2;
    h.idle(0.05);
    h.shot("s04_rears_follow");
    h.g.renderer.set_mode(CamMode::Deck);
    {
        let sp = h.g.world.serpent.as_ref().unwrap();
        h.g.renderer.yaw_offset = sp.side * 1.1;
    }
    h.idle(0.05);
    h.shot("s05_rears_deck");
    for _ in 0..200 {
        h.frame(&[], 1.0 / 30.0);
        if matches!(h.g.world.serpent.as_ref().map(|s| s.phase), Some(Phase::Striking(_))) {
            break;
        }
    }
    h.shot("s06_strikes");
    h.g.renderer.yaw_offset = 0.0;
    // 3: shot dead, floating pale
    {
        let sp = h.g.world.serpent.as_mut().unwrap();
        sp.hp = 1.0;
    }
    h.g.world.banish_serpent();
    h.g.world.serpent = None;
    assert!(h.g.world.raise_serpent(pid));
    {
        let w = &mut h.g.world;
        let sp = w.serpent.as_mut().unwrap();
        sp.phase = Phase::Dying(30);
        let c = w.ships.iter().find(|s| s.id == pid).unwrap().center();
        sp.pos = c + v2(3.5, 0.5);
        sp.prev = sp.pos;
    }
    h.g.renderer.set_mode(CamMode::Follow);
    h.g.renderer.zoom_target = 0.9;
    h.idle(0.5);
    h.shot("s07_slain");
    h.g.world.serpent = None;
    // 4: by day: whales and dolphins
    h.g.world.skip_to_hour(10.0);
    h.g.world.sea.set_weather(3.5, Dir8::W);
    let c = h.g.world.player_ship().unwrap().center();
    let wh = h.g.world.ships.iter().find(|s| s.id == pid).unwrap().facing.vec();
    for k in 0..3 {
        let at = c + wh * (9.0 + k as f32 * 2.0) + wh.perp() * (k as f32 * 2.0 - 2.0);
        h.g.world.add_life(Kind::Whale, at, 1.2, 0.02 + k as f32 * 0.04);
    }
    for k in 0..5 {
        h.g.world.add_life(Kind::Dolphin, c + wh * 2.5 + wh.perp() * (k as f32 - 2.0), 0.0, k as f32 * 0.2);
    }
    h.g.renderer.set_mode(CamMode::Follow);
    h.g.renderer.zoom_target = 0.6;
    {
        let s = h.g.world.ship_mut(pid).unwrap();
        s.sail = 2;
    }
    h.idle(1.6);
    h.shot("s08_whales_dolphins");
    h.g.renderer.set_mode(CamMode::Deck);
    h.idle(0.5);
    h.shot("s09_whales_deck");
    // 5: sharks round a wreck
    let c = h.g.world.player_ship().unwrap().center();
    let wr = c + v2(2.5, 2.5);
    h.g.world.wrecks.push(saltgrave::world::Wreck { pos: wr, stash: saltgrave::items::Inv::new(), ttl: 2000, name: "Gull".into() });
    for k in 0..3 {
        h.g.world.add_life(Kind::Shark, wr, 0.0, 0.0);
        let l = h.g.world.sealife.last_mut().unwrap();
        l.around = Some(wr);
        l.ring = 1.4 + k as f32 * 0.5;
        l.phase = k as f32 * 2.0;
    }
    {
        let s = h.g.world.ship_mut(pid).unwrap();
        s.sail = 0;
    }
    h.g.renderer.set_mode(CamMode::Follow);
    h.g.renderer.zoom_target = 1.2;
    h.idle(1.0);
    h.shot("s10_sharks");
}
