//! Headless captures of the Cyclops-eye headdress: worn ashore, and the beasts running from it.
//! `cargo run --release --example headdressshots -- out_dir`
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

fn anchorage(g: &Game, isl: usize, kind: saltgrave::ship::HullKind) -> Vec2 {
    let w = &g.world;
    let c = w.terrain.islands[isl].center;
    let r0 = w.terrain.islands[isl].radius;
    for j in 0..200 {
        for k in 0..64 {
            let p = c + sg_engine::math::angle_vec(k as f32 / 64.0 * 6.283) * (r0 * 0.6 + j as f32 * 0.15);
            if w.fits_at(kind, p, sg_engine::math::Dir8::N) && w.terrain.island_near(p, 3.0) == Some(isl) {
                return p;
            }
        }
    }
    panic!("no anchorage");
}

fn main() {
    use saltgrave::forage::Thing;
    use saltgrave::ship::{tile_of, Faction, HullKind};
    let dir = std::env::args().nth(1).unwrap_or("headdressshots".into());
    fs::create_dir_all(&dir).unwrap();
    let g = Game::new(7);
    let mut h = H { g, cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    h.idle(0.3);
    h.tap(Key::Enter);
    h.idle(0.5);
    h.g.world.monsters.cyclops = false;
    h.g.world.undock();
    h.idle(0.2);
    for s in h.g.world.ships.iter_mut() {
        if s.faction == Faction::Pirate {
            s.alive = false;
        }
    }
    // a big wooded Isle near the middle of the map
    let wooded = |g: &Game, i: usize| g.world.terrain.props.iter().filter(|p| p.island == Some(i) && saltgrave::forage::timber(p.kind).is_some()).count();
    let big = (0..h.g.world.terrain.islands.len())
        .filter(|&i| h.g.world.terrain.islands[i].kind == saltgrave::terrain::IslandKind::Isle && wooded(&h.g, i) >= 30)
        .min_by(|&x, &y| {
            let c = h.g.world.terrain.center();
            h.g.world.terrain.islands[x].center.dist(c).partial_cmp(&h.g.world.terrain.islands[y].center.dist(c)).unwrap()
        })
        .unwrap();
    let p = anchorage(&h.g, big, HullKind::Cutter);
    let pid = h.g.world.player;
    {
        let s = h.g.world.ship_mut(pid).unwrap();
        s.pos = tile_of(p);
        s.prev_pos = s.pos;
        s.sail = 0;
    }
    h.idle(0.5);
    assert!(h.g.row_ashore(), "row ashore");
    h.idle(1.0);
    // walk inland into open ground with trees about
    let c = h.g.world.terrain.islands[big].center;
    let here = h.here();
    let mut goal = here + (c - here).norm() * 3.0;
    for k in 0..60 {
        let q = here + (c - here).norm() * (3.0 + k as f32 * 0.2);
        let clear = h.g.world.terrain.props.iter().all(|p| p.pos.dist(q) > 1.1);
        if clear && (0..16).all(|j| h.g.world.giant_ground(big, q + sg_engine::math::angle_vec(j as f32 * 0.39) * 2.8)) {
            goal = q;
            break;
        }
    }
    h.walk_to(&[goal], true, 90.0);
    h.idle(0.3);
    for t in [Thing::Sword, Thing::IronPick, Thing::Wheelbarrow] {
        h.g.world.captain.pack.slots.push(t);
    }
    h.g.world.captain.pack.armor = Some(saltgrave::crafting::Armor::Hide);
    h.g.world.captain.pack.headdress = true;
    h.g.world.captain.pack.headdress_on = true;
    // the nearest beasts, brought in close round you
    let me = h.here();
    let near: Vec<usize> = {
        let w = &h.g.world;
        let mut v: Vec<usize> =
            (0..w.land.animals.len()).filter(|&i| w.land.animals[i].island == big && w.land.animals[i].kind.habitable(w.terrain.height_at(me))).collect();
        v.sort_by(|&a, &b| w.land.animals[a].pos.dist(me).total_cmp(&w.land.animals[b].pos.dist(me)));
        v.truncate(4);
        v
    };
    for (k, &i) in near.iter().enumerate() {
        let p = me + sg_engine::math::angle_vec(0.9 + k as f32 * 0.5) * 1.1;
        let a = &mut h.g.world.land.animals[i];
        a.pos = p;
        a.prev = p;
        a.home = p;
    }
    // look back at the captain's face from in front
    let fwd = 0.9f32;
    if let Some(wk) = h.g.walker.as_mut() {
        wk.facing = fwd;
        wk.prev_facing = fwd;
    }
    h.g.renderer.walk_yaw = fwd + std::f32::consts::PI;
    h.g.renderer.deck_pitch = 0.15;
    h.g.renderer.zoom_target = 2.2;
    h.g.renderer.zoom = 2.2;
    h.idle(0.4);
    h.shot("h01_headdress_close");
    h.g.renderer.zoom_target = 0.7;
    h.g.renderer.zoom = 0.7;
    h.g.renderer.walk_yaw = fwd + 0.4;
    h.idle(2.0);
    h.shot("h02_beasts_bolt");
}
