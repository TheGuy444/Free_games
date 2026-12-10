//! Headless captures of fruit trees, bags, weapons and the Crown general store.
//! `cargo run --release --example gearshots -- out_dir`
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
    use saltgrave::forage::Thing;
    use saltgrave::items::Item;
    let dir = std::env::args().nth(1).unwrap_or("gearshots".into());
    fs::create_dir_all(&dir).unwrap();
    let g = Game::new(7);
    let mut h = H { g, cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    h.idle(0.3);
    h.tap(Key::Enter);
    h.idle(0.5);
    let hub = h.g.walker.as_ref().unwrap().hub;
    let hb = h.g.world.terrain.harbors[hub].clone();
    let sea = h.g.world.sea.frame_at_tick(h.g.world.tick, 0.0);
    let (a, b) = walk::gangplank(&h.g.world, hub, &sea).unwrap();
    h.walk_to(&[a.xy(), b.xy(), hb.door], true, 40.0);
    // the nearest apple tree on the hub
    let here = h.here();
    let isl = h.g.world.terrain.hubs[hub];
    let tree =
        h.g.world
            .land
            .fruit
            .iter()
            .filter(|(&i, f)| f.fruit == Thing::Apple && h.g.world.terrain.props[i].island == Some(isl))
            .map(|(&i, _)| (i, h.g.world.terrain.props[i].pos))
            .min_by(|x, y| x.1.dist(here).partial_cmp(&y.1.dist(here)).unwrap());
    if let Some((_, at)) = tree {
        let stand = at + (here - at).norm() * 0.22;
        h.walk_to(&[stand], true, 60.0);
        let d = at - h.here();
        h.g.renderer.walk_yaw = d.x.atan2(-d.y) + 0.5;
        h.g.renderer.deck_pitch = 0.05;
        h.idle(0.3);
        h.shot("g01_apple_tree");
        h.tap(Key::E);
        h.tap(Key::E);
        h.idle(0.3);
        h.shot("g02_picked_apples");
    } else {
        println!("no apple tree on the hub");
    }
    // a well-stocked captain: a satchel, a bow and arrows, meat, hides and salt
    let w = &mut h.g.world;
    w.captain.exp = saltgrave::skills::xp_for_level(6);
    w.captain.pack.bag = Some(saltgrave::gear::Bag::GrassSatchel);
    w.captain.pack.quiver = 14;
    for t in [
        Thing::Bow,
        Thing::StoneAxe,
        Thing::Meat,
        Thing::Meat,
        Thing::Meat,
        Thing::Hide,
        Thing::Hide,
        Thing::Hide,
        Thing::Hide,
        Thing::Goods(Item::Salt),
        Thing::Grass,
        Thing::Grass,
        Thing::Grass,
        Thing::Grass,
    ] {
        w.captain.pack.slots.push(t);
    }
    h.tap(Key::K);
    for _ in 0..7 {
        h.tap(Key::S);
    }
    h.idle(0.2);
    h.shot("g03_craft_bags");
    for _ in 0..6 {
        h.tap(Key::S);
    }
    h.idle(0.2);
    h.shot("g04_craft_weapons_salt");
    h.tap(Key::K);
    h.walk_to(&[hb.door], true, 60.0);
    h.tap(Key::E);
    h.idle(0.3);
    h.tap(Key::K6);
    h.idle(0.2);
    h.shot("g05_general_store");
}
