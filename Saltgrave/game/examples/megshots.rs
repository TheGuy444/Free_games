//! Headless captures of the Megalodon and blood in the water: its fin circling, breaching
//! alongside with its jaws open, a band of pirates going down round it, sharks at the blood,
//! and the kill. `cargo run --release --example megshots -- out_dir`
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
    use saltgrave::monsters::megalodon::Phase;
    use saltgrave::render::CamMode;
    use saltgrave::sealife::Kind;
    use sg_engine::math::{v2, Dir8};
    let dir = std::env::args().nth(1).unwrap_or("megshots".into());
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
    h.g.world.monsters.megalodon_rarity = 0.0;
    h.g.world.monsters.kraken = false;
    h.g.world.monsters.serpent = false;
    h.g.world.monsters.ghost_ship = false;
    arm(&mut h.g, pid);
    let sea = open_sea(&h.g, 3);
    put(&mut h.g, pid, sea, Dir8::NE);
    h.g.world.clear_storm();
    h.g.world.sea.set_weather(3.0, Dir8::W);
    h.g.world.skip_to_hour(10.0);
    // 0: blood in the water and the sharks at it
    let c = h.g.world.player_ship().unwrap().center();
    h.g.world.spill_blood(c + v2(5.0, -3.0), 25.0);
    for k in 0..4 {
        h.g.world.add_life(Kind::Shark, c + v2(9.0 + k as f32, -6.0), 0.0, 0.0);
    }
    h.g.renderer.set_mode(CamMode::Follow);
    h.g.renderer.zoom_target = 1.4;
    h.idle(4.0);
    h.shot("m00_blood_and_sharks");
    // 1: it comes up and circles you
    let at = c + v2(-9.0, 6.0);
    assert!(h.g.world.raise_megalodon_at(at), "deep water");
    {
        let m = h.g.world.megs.beast.as_mut().unwrap();
        m.prey = Some(saltgrave::monsters::megalodon::Prey::Ship(pid));
        m.phase = Phase::Stalking(30);
    }
    h.idle(8.0);
    h.shot("m01_fin_circling");
    h.g.renderer.set_mode(CamMode::Deck);
    h.idle(0.3);
    h.shot("m02_fin_from_deck");
    // 2: it breaches alongside
    h.g.renderer.set_mode(CamMode::Follow);
    for _ in 0..900 {
        h.frame(&[], 1.0 / 30.0);
        if matches!(h.g.world.megs.beast.as_ref().map(|m| m.phase), Some(Phase::Striking(t)) if t <= 3) {
            break;
        }
    }
    h.g.renderer.zoom_target = 2.0;
    h.idle(0.05);
    h.shot("m03_breach_follow");
    h.g.renderer.set_mode(CamMode::Overhead);
    h.idle(0.05);
    h.shot("m04_breach_overhead");
    // 3: kill it
    h.g.renderer.set_mode(CamMode::Follow);
    if let Some(m) = h.g.world.megs.beast.as_mut() {
        m.hp = 0.5;
    }
    for _ in 0..900 {
        h.frame(&[Key::Q, Key::E], 1.0 / 30.0);
        if h.g.world.megs.beast.as_ref().map(|m| m.dead()).unwrap_or(true) {
            break;
        }
    }
    h.idle(1.0);
    h.shot("m05_slain");
}
