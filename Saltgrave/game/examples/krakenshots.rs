//! Headless captures of the kraken: rising under you in open deep water, and a pirate fleet
//! fighting and killing it. `cargo run --release --example krakenshots -- out_dir`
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
    use saltgrave::pirates::Stage;
    use saltgrave::render::CamMode;
    use sg_engine::math::{v2, Dir8};
    let dir = std::env::args().nth(1).unwrap_or("krakenshots".into());
    fs::create_dir_all(&dir).unwrap();
    let mut g = Game::new(7);
    g.walk_demo = false;
    let mut h = H { g, cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    h.idle(0.3);
    h.tap(Key::Enter);
    h.idle(0.3);
    h.g.world.undock();
    // grow a pirate band to a Brigantine and give it a prize Cutter: a fleet of two
    {
        let w = &mut h.g.world;
        w.band_cd = u32::MAX;
        w.pirate_cfg.max_bands = 2;
        w.pirate_cfg.medium_build_ticks = 40;
        w.pirate_cfg.large_build_ticks = u64::MAX / 4;
        let a = w.spawn_band(Some(0)).unwrap();
        for _ in 0..20_000 {
            w.step();
            let x = w.band(a).unwrap();
            if w.ship_tier(x.flagship()) == 1 && x.stage() == Stage::Patrol {
                break;
            }
        }
        let b = w.spawn_band(Some(1)).unwrap();
        for _ in 0..20 {
            w.step();
        }
        let (brig, prize) = (w.band(a).unwrap().flagship(), w.band(b).unwrap().flagship());
        w.capture(brig, prize);
        w.step();
    }
    let band = h.g.world.bands[0].clone();
    let (brig, cutter) = (band.members[0].ship, band.members[1].ship);
    let pid = h.g.world.player;
    // keep other bands and merchants away from the picture
    let keep = [pid, brig, cutter];
    for s in h.g.world.ships.iter_mut() {
        if !keep.contains(&s.id) {
            s.alive = false;
        }
    }
    // 1: it rises under you, out in open deep water in a storm (no land in sight)
    let sea = open_sea(&h.g, 0);
    put(&mut h.g, pid, sea, Dir8::N);
    let far = open_sea(&h.g, 40);
    put(&mut h.g, brig, far, Dir8::N);
    put(&mut h.g, cutter, far + v2(3.0, 0.0), Dir8::N);
    h.g.world.storm.pos = sea;
    h.g.world.storm.r = 30.0;
    h.g.world.storm.vel = v2(0.0, 0.0);
    h.g.world.sea.set_weather(10.0, Dir8::W);
    h.g.renderer.set_mode(CamMode::Deck);
    h.idle(1.5);
    assert!(h.g.world.raise_kraken(pid), "open deep water");
    h.idle(2.6);
    h.shot("k01_rising_in_deep_water");
    h.idle(2.6);
    h.shot("k02_grips_you");
    h.g.renderer.set_mode(CamMode::Follow);
    h.g.renderer.zoom_target = 0.7;
    h.idle(1.5);
    h.shot("k03_open_sea_all_round");
    h.g.world.kraken = None;
    // 2: it rises under a pirate fleet's brigantine; her consort and you look on
    let sea2 = open_sea(&h.g, 6);
    put(&mut h.g, brig, sea2, Dir8::N);
    put(&mut h.g, cutter, sea2 + v2(4.5, 3.0), Dir8::W);
    put(&mut h.g, pid, sea2 + v2(-3.0, 5.0), Dir8::NE);
    arm(&mut h.g, brig);
    arm(&mut h.g, cutter);
    {
        let s = h.g.world.ship_mut(pid).unwrap();
        s.hull_hp = s.spec().hull;
    }
    h.g.world.storm.pos = sea2;
    h.g.renderer.set_mode(CamMode::Follow);
    h.g.renderer.zoom_target = 1.0;
    h.idle(0.8);
    put(&mut h.g, brig, sea2, Dir8::N);
    assert!(h.g.world.raise_kraken(brig), "open deep water under the brigantine");
    h.idle(4.0);
    h.shot("k04_kraken_on_the_pirates");
    for _ in 0..40 {
        h.idle(0.6);
        if h.g.world.kraken.as_ref().map(|k| k.hp < 90.0).unwrap_or(true) {
            break;
        }
    }
    h.shot("k05_pirate_fleet_fights_it");
    for _ in 0..80 {
        h.idle(0.3);
        if h.g.world.kraken.as_ref().map(|k| k.dead()).unwrap_or(true) {
            break;
        }
    }
    h.idle(0.6);
    h.shot("k06_slain");
    println!("slain {}", h.g.world.krakens_slain);
}
