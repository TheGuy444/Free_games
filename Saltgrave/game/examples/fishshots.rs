//! Headless captures of fishing: gulls over a shoal, the crew's lines over the side at anchor,
//! and the captain with a rod. `cargo run --release --example fishshots -- out_dir`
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

fn main() {
    use saltgrave::fishing::{Rod, Shoal};
    use saltgrave::render::CamMode;
    use sg_engine::math::{v2, Dir8};
    let dir = std::env::args().nth(1).unwrap_or("fishshots".into());
    fs::create_dir_all(&dir).unwrap();
    let mut g = Game::new(7);
    g.walk_demo = false;
    let mut h = H { g, cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    h.idle(0.3);
    h.tap(Key::Enter);
    h.idle(0.3);
    h.g.world.undock();
    let pid = h.g.world.player;
    {
        let w = &mut h.g.world;
        w.band_cd = u32::MAX;
        w.spawn_cd = u32::MAX;
        w.hauler_cd = u32::MAX;
        w.monsters.kraken = false;
        w.fishery.enabled = false;
        w.ships.retain(|s| s.id == pid);
        w.ais.clear();
        w.captain.skills.xp[saltgrave::skills::Skill::Fishing as usize] = saltgrave::skills::xp_for_level(6);
    }
    let sea = open_sea(&h.g, 3);
    h.g.world.storm.pos = sea + v2(200.0, 200.0);
    h.g.world.storm.vel = v2(0.0, 0.0);
    h.g.world.sea.set_weather(3.0, Dir8::W);
    // 1: gulls wheeling over a shoal off the bow as you sail up to it
    put(&mut h.g, pid, sea, Dir8::N);
    h.g.world.spawn_fishing_spot(sea + v2(0.0, -9.0), Shoal::Mackerel);
    h.g.world.spawn_fishing_spot(sea + v2(14.0, -20.0), Shoal::Tuna);
    h.g.renderer.set_mode(CamMode::Follow);
    h.g.renderer.zoom_target = 1.6;
    h.idle(8.0);
    h.shot("f01_gulls_over_a_shoal");
    h.g.renderer.set_mode(CamMode::Deck);
    h.idle(1.0);
    h.shot("f02_shoal_off_the_bow_from_the_deck");
    // 2: anchored on it, the crew's lines over the side
    let spot = h.g.world.fishery.spots[0].pos;
    put(&mut h.g, pid, spot, Dir8::NE);
    h.g.world.ship_mut(pid).unwrap().hold = saltgrave::items::Inv::with(&[(saltgrave::items::Item::Rations, 3)]);
    h.idle(0.5);
    h.tap(Key::G);
    h.g.renderer.set_mode(CamMode::Follow);
    h.g.renderer.zoom_target = 3.0;
    h.idle(4.0);
    for _ in 0..40 {
        if h.g.world.fishery.hauled.iter().any(|&t| t > 0 && h.g.world.tick == t) {
            break;
        }
        h.idle(0.1);
    }
    h.shot("f03_at_anchor_lines_over");
    // 3: the captain at the quarter rail with a rod, waiting on a bite
    h.tap(Key::R);
    h.g.renderer.set_mode(CamMode::Deck);
    h.idle(1.5);
    h.shot("f04_captain_casts");
    for _ in 0..200 {
        if matches!(h.g.world.fishery.rod, Rod::Bite(_)) {
            break;
        }
        h.idle(0.05);
    }
    h.shot("f05_bite");
    h.tap(Key::R);
    h.idle(0.2);
    h.shot("f06_landed");
    h.g.renderer.set_mode(CamMode::Free);
    h.idle(1.2);
    h.shot("f07_captain_fishing_free_cam");
    println!("fish aboard {}", h.g.world.player_ship().unwrap().hold.get(saltgrave::items::Item::Fish));
}
