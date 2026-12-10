//! Headless captures of the bow and the spear: a spear thrown at a beast and lying where it
//! fell, an arrow in flight, and both in a fight on deck.
//! `cargo run --release --example spearshots -- out_dir`
use saltgrave::forage::Thing;
use saltgrave::render::{CamMode, RENDER_H, RENDER_W};
use saltgrave::ship::Faction;
use saltgrave::walk;
use saltgrave::Game;
use sg_engine::math::{v2, Vec2};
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

/// Bring a beast to stand `off` from you, facing away, and look at it.
fn beast_at(h: &mut H, off: Vec2) -> usize {
    let here = h.here();
    let w = &mut h.g.world;
    let i = w.land.animals.iter().position(|a| a.dead_until.is_none() && a.kind.hp() > 3).unwrap();
    let a = &mut w.land.animals[i];
    a.pos = here + off;
    a.prev = a.pos;
    a.home = a.pos;
    a.hp = 20;
    h.g.renderer.walk_yaw = off.x.atan2(-off.y) - 0.35;
    h.g.renderer.deck_pitch = 0.12;
    i
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("spearshots".into());
    fs::create_dir_all(&dir).unwrap();
    let mut h = H { g: Game::new(7), cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    h.idle(0.3);
    h.tap(Key::Enter);
    h.idle(0.5);
    let hub = h.g.walker.as_ref().unwrap().hub;
    let hb = h.g.world.terrain.harbors[hub].clone();
    let sea = h.g.world.sea.frame_at_tick(h.g.world.tick, 0.0);
    let (a, b) = walk::gangplank(&h.g.world, hub, &sea).unwrap();
    h.walk_to(&[a.xy(), b.xy(), hb.door], true, 40.0);
    let w = &mut h.g.world;
    for t in [Thing::Spear, Thing::Spear, Thing::Bow] {
        w.captain.pack.slots.push(t);
    }
    w.captain.pack.quiver = 20;
    // a spear thrown: in the air, then standing in the ground
    let i = beast_at(&mut h, v2(0.45, -0.75));
    h.idle(0.1);
    h.shot("s01_beast_in_a_throw");
    h.frame(&[Key::R], 1.0 / 30.0);
    h.g.world.land.animals[i].pos = h.g.world.land.animals[i].prev;
    h.frame(&[], 1.0 / 30.0);
    h.frame(&[], 1.0 / 30.0);
    h.frame(&[], 1.0 / 30.0);
    h.frame(&[], 1.0 / 30.0);
    h.shot("s02_spear_in_flight");
    h.idle(0.8);
    for a in h.g.world.land.animals.iter_mut() {
        a.dead_until = Some(u64::MAX);
    }
    h.idle(0.5);
    h.shot("s03_spear_lies_where_it_fell");
    // an arrow loosed
    for a in h.g.world.land.animals.iter_mut() {
        a.dead_until = None;
    }
    let i = beast_at(&mut h, v2(0.4, -1.3));
    h.idle(0.1);
    let here = h.here();
    h.g.world.hunt(i, here).ok();
    h.frame(&[], 1.0 / 30.0);
    h.frame(&[], 1.0 / 30.0);
    h.frame(&[], 1.0 / 30.0);
    h.shot("s04_arrow_in_flight");
    // a mutiny fought with the bow and the spear
    h.g.world.crew.earned = true;
    let home = h.g.world.captain.home;
    h.g.walker = None;
    h.g.world.dock(saltgrave::world::DockSite::Hub(home));
    h.g.world.undock();
    for s in h.g.world.ships.iter_mut() {
        if s.faction != Faction::Player {
            s.alive = false;
        }
    }
    h.g.world.band_cd = u32::MAX;
    h.g.world.spawn_cd = u32::MAX;
    while h.g.renderer.mode != CamMode::Deck {
        h.g.renderer.cycle_mode();
    }
    h.idle(0.5);
    println!("mates: {}", h.g.world.crew.mates.len());
    h.g.world.start_mutiny();
    h.idle(0.7);
    for _ in 0..3 {
        h.tap(Key::F);
        h.idle(0.6);
    }
    h.shot("s05_mutiny_arrows");
    h.tap(Key::R);
    h.idle(0.7);
    h.shot("s06_mutiny_spear_thrown");
}
