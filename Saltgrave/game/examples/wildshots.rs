//! Headless captures of the wild: the Crown shipwright, rowing ashore on a big island,
//! animals, a farm plot, the new hulls (the kraken has its own: `krakenshots`). `cargo run --release --example wildshots -- out_dir`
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
    use saltgrave::render::CamMode;
    use saltgrave::ship::{tile_of, Faction, HullKind};
    use sg_engine::math::Dir8;
    let dir = std::env::args().nth(1).unwrap_or("wildshots".into());
    fs::create_dir_all(&dir).unwrap();
    let g = Game::new(7);
    let mut h = H { g, cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    h.idle(0.3);
    h.tap(Key::Enter);
    h.idle(0.5);
    // the Crown shipwright builds only starter hulls now
    let hub = h.g.walker.as_ref().unwrap().hub;
    let hb = h.g.world.terrain.harbors[hub].clone();
    let sea = h.g.world.sea.frame_at_tick(h.g.world.tick, 0.0);
    let (a, b) = walk::gangplank(&h.g.world, hub, &sea).unwrap();
    h.walk_to(&[a.xy(), b.xy(), hb.wright + (hb.door - hb.wright).norm() * 0.2], true, 60.0);
    h.tap(Key::E);
    h.idle(0.2);
    h.shot("w01_crown_shipwright");
    h.tap(Key::Escape);
    // out to sea, lying off a big island
    h.g.world.undock();
    h.idle(0.2);
    for s in h.g.world.ships.iter_mut() {
        if s.faction == Faction::Pirate {
            s.alive = false;
        }
    }
    let big = (0..h.g.world.terrain.islands.len())
        .filter(|&i| h.g.world.terrain.islands[i].radius >= 16.0 && h.g.world.terrain.islands[i].kind != saltgrave::terrain::IslandKind::Hub)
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
    let c = h.g.world.terrain.islands[big].center;
    h.g.renderer.set_mode(CamMode::Deck);
    let toward = c - p;
    h.g.renderer.yaw_offset = toward.x.atan2(-toward.y) - h.g.world.player_ship().unwrap().facing.angle();
    h.idle(1.0);
    h.shot("w02_lying_off_a_big_island");
    if !h.g.row_ashore() {
        let pc = h.g.world.player_ship().unwrap().center();
        panic!(
            "row ashore failed at {:?}: near {:?}, spot {:?}, shore_dist {}",
            pc,
            h.g.world.terrain.island_near(pc, 4.0),
            h.g.world.landing_spot(),
            h.g.world.terrain.islands[big].shore_dist(pc)
        );
    }
    h.idle(1.0);
    h.shot("w03_ashore");
    // walk inland and find an animal
    let here = h.here();
    let isl = h.g.walker.as_ref().unwrap().island;
    let beast =
        h.g.world
            .land
            .animals
            .iter()
            .filter(|x| x.island == isl)
            .min_by(|x, y| x.pos.dist(here).partial_cmp(&y.pos.dist(here)).unwrap())
            .map(|x| x.pos)
            .unwrap();
    h.walk_to(&[here + (beast - here) * 0.8], true, 60.0);
    let d = beast - h.here();
    h.g.renderer.walk_yaw = d.x.atan2(-d.y);
    h.idle(0.4);
    h.shot("w04_wildlife");
    // a farm plot: the makings, laid out, sown, and (later) ripe
    for (t, n) in [(Thing::Branch, 4), (Thing::Stone, 2), (Thing::Grass, 5), (Thing::Berries, 2)] {
        for _ in 0..n {
            h.g.world.captain.pack.add(t);
        }
    }
    h.tap(Key::K);
    h.frame(&[Key::S], 1.0 / 30.0);
    h.frame(&[], 1.0 / 30.0);
    h.shot("w05_craft_plot");
    h.tap(Key::Enter);
    h.idle(4.0);
    h.g.renderer.deck_pitch = 0.5;
    h.idle(0.3);
    h.tap(Key::E);
    h.idle(0.5);
    h.shot("w06_plot_sown");
    let now = h.g.world.tick;
    if let Some(p) = h.g.world.land.plots.last_mut() {
        p.sown = Some((now.saturating_sub(300), now));
    }
    h.idle(0.4);
    h.shot("w07_plot_ripe");
    // back aboard; then a storm and something under the keel
    let land = h.g.walker.as_ref().unwrap().landing.unwrap();
    h.walk_to(&[land], true, 60.0);
    h.tap(Key::E);
    h.idle(0.3);
    h.g.renderer.deck_pitch = saltgrave::render::DECK_PITCH;
    // the new hulls passing: a Lugger and a Schooner
    let pc = h.g.world.player_ship().unwrap().center();
    let away = (pc - c).norm();
    let spot = |g: &Game, k: HullKind, off: Vec2| {
        let mut q = pc + off;
        for _ in 0..80 {
            if g.world.fits_at(k, q, Dir8::E) {
                break;
            }
            q = q + away * 0.3;
        }
        tile_of(q)
    };
    let l = spot(&h.g, HullKind::Lugger, away * 3.0 + away.perp() * 1.6);
    h.g.world.spawn_ship(HullKind::Lugger, Faction::Merchant, "Brown Hen", "Trader", l, Dir8::E);
    let sc = spot(&h.g, HullKind::Schooner, away * 5.0 - away.perp() * 2.0);
    h.g.world.spawn_ship(HullKind::Schooner, Faction::Pirate, "Wren", "Pirate", sc, Dir8::E);
    h.g.renderer.set_mode(CamMode::Follow);
    h.idle(1.2);
    h.shot("w08_lugger_and_schooner");
}
