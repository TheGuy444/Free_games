//! Headless captures of tool wear and the metals: the use bars under worn tools in the pack,
//! and the Smith's and Forge's menus with bronze, mail and deep-iron plate.
//! `cargo run --release --example toolshots -- out_dir`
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
    use saltgrave::crafting::Station;
    use saltgrave::forage::Thing;
    use saltgrave::items::Item;
    use saltgrave::skills::{xp_for_level, Skill};
    let dir = std::env::args().nth(1).unwrap_or("toolshots".into());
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
    let w = &mut h.g.world;
    w.captain.exp = xp_for_level(16);
    for (s, l) in [(Skill::Smithing, 18), (Skill::Founding, 12)] {
        w.captain.skills.xp[s as usize] = xp_for_level(l);
    }
    w.captain.pack.armor = Some(saltgrave::crafting::Armor::Bronze);
    // a pack of tools in every state of wear, and a spare stone pick behind the worn one
    for t in [
        Thing::WoodAxe,
        Thing::WoodPick,
        Thing::StonePick,
        Thing::StonePick,
        Thing::IronAxe,
        Thing::IronPick,
        Thing::SteelPick,
        Thing::Sword,
        Thing::Spear,
        Thing::Bow,
        Thing::Branch,
        Thing::Stone,
    ] {
        w.captain.pack.slots.push(t);
    }
    for (t, n) in [
        (Thing::WoodAxe, 27),
        (Thing::WoodPick, 12),
        (Thing::StonePick, 55),
        (Thing::IronAxe, 20),
        (Thing::IronPick, 110),
        (Thing::Sword, 200),
        (Thing::Bow, 50),
    ] {
        for _ in 0..n {
            w.captain.pack.wear_out(t);
        }
    }
    for (i, n) in [
        (Item::CopperOre, 4),
        (Item::TinOre, 2),
        (Item::Charcoal, 8),
        (Item::Copper, 4),
        (Item::Tin, 2),
        (Item::Bronze, 6),
        (Item::Iron, 8),
        (Item::Steel, 6),
        (Item::DeepIron, 4),
    ] {
        w.captain.storage[hub].add(i, n);
    }
    h.idle(0.3);
    h.shot("t01_worn_tools");
    for (st, name, down) in [(Station::Smith, "t02_smith_menu", 6), (Station::Forge, "t03_forge_menu", 4)] {
        let Some(at) = h.g.world.crown_station(hub, st) else {
            println!("no {:?} at the hub", st);
            continue;
        };
        let p = at.pos.unwrap();
        let here = h.here();
        let stand = p + (here - p).norm() * 0.3;
        h.walk_to(&[stand], true, 60.0);
        let d = p - h.here();
        h.g.renderer.walk_yaw = d.x.atan2(-d.y) + 0.4;
        if let Some(wk) = h.g.walker.as_mut() {
            wk.facing = d.x.atan2(-d.y);
        }
        h.tap(Key::K);
        for _ in 0..down {
            h.tap(Key::S);
        }
        h.idle(0.2);
        h.shot(name);
        h.tap(Key::K);
    }
}
