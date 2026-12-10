//! Headless captures of foraging: gather branches and stones, make a stone axe, fell a tree,
//! hand the timber in at the store. `cargo run --release --example forageshots -- out_dir`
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
    let dir = std::env::args().nth(1).unwrap_or("forageshots".into());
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
    // gather: the nearest two branches and a stone
    for (k, t) in [Thing::Branch, Thing::Branch, Thing::Stone, Thing::Grass, Thing::Grass].into_iter().enumerate() {
        let here = h.here();
        let f =
            h.g.world
                .land
                .forage
                .iter()
                .filter(|f| f.thing == t && f.gone_until.is_none())
                .min_by(|x, y| x.pos.dist(here).partial_cmp(&y.pos.dist(here)).unwrap())
                .unwrap()
                .pos;
        h.walk_to(&[f], true, 60.0);
        h.idle(0.2);
        if k == 0 {
            h.shot("f01_branch_at_your_feet");
        }
        if k == 3 {
            h.shot("f01b_tall_grass");
        }
        h.tap(Key::E);
        h.idle(0.2);
    }
    h.shot("f02_gathered");
    h.tap(Key::K);
    h.idle(0.2);
    h.shot("f03_craft_menu");
    h.tap(Key::Enter);
    h.idle(2.5);
    h.shot("f04_made_an_axe");
    // fell the nearest tree
    let here = h.here();
    let t = h
        .g
        .world
        .terrain
        .props
        .iter()
        .enumerate()
        .filter(|(i, p)| {
            saltgrave::forage::timber(p.kind).is_some() && !h.g.world.land.felled(*i) && h.g.world.terrain.island_at(p.pos) == Some(h.g.world.terrain.hubs[hub])
        })
        .min_by(|x, y| x.1.pos.dist(here).partial_cmp(&y.1.pos.dist(here)).unwrap())
        .map(|(i, p)| (i, p.pos))
        .unwrap();
    let stand = t.1 + (here - t.1).norm() * 0.2;
    h.walk_to(&[stand], true, 60.0);
    // face it with the camera a little off to the side
    let d = t.1 - h.here();
    h.g.renderer.walk_yaw = d.x.atan2(-d.y) + 0.9;
    h.tap(Key::E);
    h.idle(2.0);
    h.shot("f05_chopping");
    for _ in 0..60 {
        if h.g.chopping.is_none() {
            break;
        }
        h.idle(1.0);
    }
    h.idle(0.5);
    h.shot("f06_felled");
    h.walk_to(&[hb.door], true, 60.0);
    h.tap(Key::E);
    h.idle(0.4);
    h.shot("f07_timber_handed_in");
    // the shipwright: lay a keel, then watch her go up as materials come in
    h.tap(Key::Escape);
    h.idle(0.3);
    h.walk_to(&[hb.wright + (hb.door - hb.wright).norm() * 0.2], true, 60.0);
    let d = hb.slip - h.here();
    h.g.renderer.walk_yaw = d.x.atan2(-d.y) - 0.5;
    h.idle(0.3);
    h.tap(Key::E);
    h.idle(0.2);
    h.shot("s01_shipwright");
    h.frame(&[Key::S], 1.0 / 30.0);
    h.frame(&[], 1.0 / 30.0);
    h.tap(Key::Enter);
    h.tap(Key::Escape);
    h.g.renderer.deck_pitch = 0.32;
    h.g.renderer.zoom_target = 0.7;
    for (k, frac) in [0.08f32, 0.35, 0.7, 0.96].into_iter().enumerate() {
        if let Some(p) = h.g.world.projects.iter_mut().find(|p| p.hub == hub) {
            let bill = p.bill();
            p.delivered = bill.iter().map(|(i, n, _)| (*i, (*n as f32 * frac).round() as u32)).collect();
        }
        h.idle(0.6);
        h.shot(&format!("s0{}_slip_{}", k + 2, (frac * 100.0) as i32));
    }
}
