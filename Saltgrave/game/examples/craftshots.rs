//! Headless captures of crafting: the Crown's Smith, Tannery and Forge beside the store, and
//! the craft menu at each. `cargo run --release --example craftshots -- out_dir`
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
    let dir = std::env::args().nth(1).unwrap_or("craftshots".into());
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
    // a captain some way along: levels, skills, and the makings of things
    let w = &mut h.g.world;
    w.captain.exp = xp_for_level(8);
    for (s, l) in [(Skill::Smithing, 5), (Skill::Tanning, 4), (Skill::Founding, 3)] {
        w.captain.skills.xp[s as usize] = xp_for_level(l);
    }
    w.captain.pack.bag = Some(saltgrave::gear::Bag::GrassSatchel);
    w.captain.pack.armor = Some(saltgrave::crafting::Armor::Cloth);
    for t in [
        Thing::Branch,
        Thing::Branch,
        Thing::Stone,
        Thing::Stone,
        Thing::Stone,
        Thing::Hide,
        Thing::Hide,
        Thing::Hide,
        Thing::Hide,
        Thing::Hide,
        Thing::Fur,
        Thing::Fur,
        Thing::Grass,
        Thing::Grass,
        Thing::Grass,
        Thing::Grass,
    ] {
        w.captain.pack.slots.push(t);
    }
    w.captain.storage[hub].add(Item::Iron, 8);
    w.captain.storage[hub].add(Item::IronOre, 6);
    w.captain.storage[hub].add(Item::Pine, 6);
    for (st, name) in [(Station::Smith, "c01_smith"), (Station::Tannery, "c02_tannery"), (Station::Forge, "c03_forge")] {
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
        h.g.renderer.deck_pitch = 0.08;
        h.idle(0.4);
        h.shot(name);
        if let Some(wk) = h.g.walker.as_mut() {
            wk.facing = d.x.atan2(-d.y);
        }
        h.tap(Key::K);
        // it opens on the station's own tab, what you can make first; step down a couple
        h.tap(Key::S);
        h.tap(Key::S);
        h.idle(0.2);
        h.shot(&format!("{}_menu", name));
        h.tap(Key::K);
    }
    // the menu's other views, from the Forge: everything in reach, a search, ready only
    h.tap(Key::K);
    h.tap(Key::K1);
    h.idle(0.1);
    h.shot("c04_all_here");
    h.tap(Key::F);
    for c in "iron".chars() {
        h.inp.type_char(c);
        h.frame(&[], 1.0 / 30.0);
    }
    h.idle(0.1);
    h.shot("c05_search_iron");
    h.tap(Key::Escape);
    h.tap(Key::R);
    h.idle(0.1);
    h.shot("c06_ready_only");
    h.tap(Key::R);
    h.tap(Key::K2);
    h.idle(0.1);
    h.shot("c07_by_hand");
    h.tap(Key::K);
}
