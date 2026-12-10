//! Headless captures of the walk demo: step off your ship, down the gangplank, along the pier
//! to the store, buy, and back aboard. `cargo run --release --example walkshots -- out_dir`
use saltgrave::render::{RENDER_H, RENDER_W};
use saltgrave::walk;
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
    fn here(&self) -> Vec2 {
        walk::tile_center(self.g.walker.as_ref().unwrap().tile)
    }
    /// Walk to each waypoint in turn by planned route; the camera swings to face the way.
    fn walk_to(&mut self, pts: &[Vec2], run: bool, max_secs: f32) {
        for &p in pts {
            if !self.g.walk_to(p, run) {
                println!("no route to {:?}", p);
                continue;
            }
            let mut t = 0.0;
            while self.g.walking() && t < max_secs {
                let d = p - self.here();
                if d.len() > 0.3 {
                    let want = d.x.atan2(-d.y);
                    let cur = self.g.renderer.walk_yaw;
                    let mut dy = (want - cur).rem_euclid(std::f32::consts::TAU);
                    if dy > std::f32::consts::PI {
                        dy -= std::f32::consts::TAU;
                    }
                    self.g.renderer.walk_yaw = cur + dy * 0.08;
                }
                self.frame(&[], 1.0 / 30.0);
                t += 1.0 / 30.0;
            }
        }
    }
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("walkshots".into());
    fs::create_dir_all(&dir).unwrap();
    let mut g = Game::new(7);
    g.walk_demo = true;
    let mut h = H { g, cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    h.idle(0.3);
    h.tap(Key::Enter);
    h.idle(1.0);
    h.shot("w01_on_deck");
    let hub = h.g.walker.as_ref().unwrap().hub;
    let hb = h.g.world.terrain.harbors[hub].clone();
    let sea = h.g.world.sea.frame_at_tick(h.g.world.tick, 0.0);
    let (a, b) = walk::gangplank(&h.g.world, hub, &sea).expect("moored at the berth");
    h.walk_to(&[a.xy(), b.xy()], false, 12.0);
    h.shot("w02_gangplank");
    let along = (hb.pier.0 - hb.pier.1).norm();
    h.walk_to(&[hb.pier.0 - along * 0.2], false, 30.0);
    h.shot("w03_pier");
    h.walk_to(&[hb.door], false, 20.0);
    h.g.renderer.walk_yaw += 0.0;
    h.idle(0.4);
    h.shot("w04_store_door");
    h.tap(Key::E);
    h.idle(0.2);
    h.shot("w05_store_counter");
    // buy supplies: restock loads straight into the hold
    h.tap(Key::R);
    h.idle(0.2);
    h.shot("w06_restocked");
    if h.g.store_open {
        h.tap(Key::Escape);
    }
    h.idle(0.2);
    // a look up the street
    h.g.renderer.walk_yaw += std::f32::consts::PI;
    h.idle(0.5);
    h.shot("w07_town");
    let square = h.g.world.terrain.islands[h.g.world.terrain.hubs[hub]].center;
    let toward = hb.door + (square - hb.door).norm() * 4.0;
    h.walk_to(&[toward], true, 25.0);
    h.idle(0.3);
    h.shot("w08_street");
    // back aboard to the helm
    h.walk_to(&[hb.door, hb.pier.0 - along * 0.2, b.xy(), a.xy()], true, 40.0);
    let sea = h.g.world.sea.frame_at_tick(h.g.world.tick, 0.0);
    if let Some(helm) = walk::helm_spot(&h.g.world, hub, &sea) {
        h.walk_to(&[helm.xy()], false, 15.0);
    }
    h.idle(0.4);
    h.shot("w09_at_the_helm");
    h.tap(Key::E);
    h.idle(1.5);
    h.shot("w10_cast_off");
}
