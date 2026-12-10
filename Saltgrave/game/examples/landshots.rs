//! Headless captures of island landscapes: one island of each landform, from the deck, from above
//! and ashore. `cargo run --release --example landshots -- out_dir`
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
    use saltgrave::landscape::LANDFORMS;
    use saltgrave::render::CamMode;
    use saltgrave::ship::{tile_of, Faction, HullKind};
    let dir = std::env::args().nth(1).unwrap_or("landshots".into());
    fs::create_dir_all(&dir).unwrap();
    let g = Game::new(7);
    let mut h = H { g, cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    h.idle(0.3);
    h.tap(Key::Enter);
    h.idle(0.5);
    h.g.world.undock();
    h.idle(0.2);
    for (n, lf) in LANDFORMS.iter().enumerate() {
        for s in h.g.world.ships.iter_mut() {
            if s.faction == Faction::Pirate {
                s.alive = false;
            }
        }
        let t = &h.g.world.terrain;
        let Some(isl) = (0..t.islands.len())
            .filter(|&i| t.islands[i].landform == *lf && t.islands[i].kind.claimable() && t.islands[i].wave <= saltgrave::terrain::DEMO_START_WAVE)
            .max_by(|&a, &b| t.islands[a].radius.partial_cmp(&t.islands[b].radius).unwrap())
        else {
            println!("no open {:?} island", lf);
            continue;
        };
        println!("{:?}: {} — {}", lf, t.islands[isl].name, t.describe_land(isl));
        if h.g.walker.as_ref().map(|w| !w.at_hub).unwrap_or(false) {
            h.g.world.return_aboard();
            h.idle(0.5);
        }
        let p = anchorage(&h.g, isl, HullKind::Cutter);
        let pid = h.g.world.player;
        {
            let s = h.g.world.ship_mut(pid).unwrap();
            s.pos = tile_of(p);
            s.prev_pos = s.pos;
            s.sail = 0;
        }
        let c = h.g.world.terrain.islands[isl].center;
        h.g.renderer.set_mode(CamMode::Deck);
        let toward = c - p;
        h.g.renderer.yaw_offset = toward.x.atan2(-toward.y) - h.g.world.player_ship().unwrap().facing.angle();
        h.idle(1.0);
        let tag = format!("{:?}", lf).to_lowercase();
        h.shot(&format!("{}a_{}_from_the_deck", n, tag));
        h.g.renderer.set_mode(CamMode::Overhead);
        h.idle(1.0);
        h.shot(&format!("{}b_{}_from_above", n, tag));
        h.g.renderer.set_mode(CamMode::Deck);
        h.idle(0.3);
        if h.g.row_ashore() {
            h.idle(1.0);
            let here = h.here();
            h.walk_to(&[here + (c - here) * 0.6], true, 40.0);
            let d = c - h.here();
            h.g.renderer.walk_yaw = d.x.atan2(-d.y);
            h.g.renderer.deck_pitch = 0.1;
            h.idle(0.5);
            h.shot(&format!("{}c_{}_ashore", n, tag));
            h.g.world.return_aboard();
            h.idle(0.5);
        }
    }
}
