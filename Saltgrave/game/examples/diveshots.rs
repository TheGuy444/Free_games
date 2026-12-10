//! Headless captures of swimming and diving: row ashore on an island, wade in, dive, meet the
//! reef, open an oyster and spear a fish. `cargo run --release --example diveshots -- out_dir`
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

/// Turn the camera to look along `dir` (and down by `pitch`).
fn look(h: &mut H, dir: Vec2, pitch: f32) {
    h.g.renderer.walk_yaw = dir.x.atan2(-dir.y);
    h.g.renderer.deck_pitch = pitch;
}

fn main() {
    use saltgrave::forage::Thing;
    use saltgrave::reef::Fauna;
    use saltgrave::render::CamMode;
    use saltgrave::ship::{tile_of, Faction, HullKind};
    use sg_engine::math::angle_vec;
    let dir = std::env::args().nth(1).unwrap_or("diveshots".into());
    fs::create_dir_all(&dir).unwrap();
    let g = Game::new(7);
    let mut h = H { g, cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    h.idle(0.3);
    h.tap(Key::Enter);
    h.idle(0.5);
    h.g.world.undock();
    h.idle(0.2);
    for s in h.g.world.ships.iter_mut() {
        if s.faction == Faction::Pirate {
            s.alive = false;
        }
    }
    // the nearest open island with shallows round it
    let home = h.g.world.player_ship().unwrap().center();
    let t = &h.g.world.terrain;
    let isl = std::env::var("DIVE_ISLAND").ok().and_then(|s| s.parse().ok()).unwrap_or_else(|| {
        (0..t.islands.len())
            .filter(|&i| t.islands[i].kind.claimable() && t.islands[i].wave <= saltgrave::terrain::DEMO_START_WAVE)
            .min_by(|&a, &b| t.islands[a].center.dist(home).total_cmp(&t.islands[b].center.dist(home)))
            .unwrap()
    });
    println!("island {} {}", isl, h.g.world.terrain.islands[isl].name);
    let p = anchorage(&h.g, isl, HullKind::Cutter);
    let pid = h.g.world.player;
    {
        let s = h.g.world.ship_mut(pid).unwrap();
        s.pos = tile_of(p);
        s.prev_pos = s.pos;
        s.sail = 0;
    }
    h.g.renderer.set_mode(CamMode::Deck);
    h.idle(0.5);
    assert!(h.g.row_ashore(), "couldn't row ashore");
    h.idle(1.0);
    // give the captain a spear and a little diving experience to show off with
    h.g.world.captain.pack.add(Thing::Spear);
    // the water a little way off the beach, deep enough to dive
    let here = h.here();
    let w = &h.g.world;
    let mut spot = None;
    'find: for r in 1..60 {
        for k in 0..32 {
            let q = here + angle_vec(k as f32 / 32.0 * 6.283) * (r as f32 * 0.1);
            let d = w.water_depth(q);
            let clear = w.ships.iter().all(|s| s.center().dist(q) > 2.0);
            if (0.3..0.6).contains(&d) && w.swimmable(q) && clear {
                spot = Some(q);
                break 'find;
            }
        }
    }
    let spot = spot.expect("no diving water near the landing");
    // first wade to the water's edge
    let mut edge = here;
    for k in 0..100 {
        let q = here + (spot - here) * (k as f32 / 100.0);
        if w.water_depth(q) > 0.0 {
            edge = here + (spot - here) * ((k as f32 - 2.0).max(0.0) / 100.0);
            break;
        }
    }
    h.walk_to(&[edge], false, 30.0);
    look(&mut h, spot - here, 0.12);
    h.idle(0.4);
    h.shot("d01_at_the_waters_edge");
    h.walk_to(&[spot], false, 60.0);
    // look back at the beach, so the camera is out over the water
    look(&mut h, here - spot, 0.15);
    h.idle(0.6);
    println!("swimming: {} at depth {:.2}", h.g.world.diver.swimming, h.g.world.water_depth(h.here()));
    h.shot("d02_swimming");
    h.tap(Key::Space);
    h.idle(1.5);
    println!("under: {}", h.g.world.diver.under);
    look(&mut h, spot - here, 0.25);
    h.shot("d03_under_the_surface");
    // bring the reef round
    let d = h.here();
    let fwd = (spot - here).norm();
    let side = fwd.perp();
    let w = &mut h.g.world;
    w.reef.life.clear();
    w.add_swimmer(Fauna::Turtle, d + fwd * 0.8 + side * 0.15, fwd.x.atan2(-fwd.y) + 1.2, 0.45);
    for k in 0..7 {
        w.add_swimmer(Fauna::ReefFish, d + fwd * (0.5 + 0.04 * k as f32) - side * (0.2 + 0.05 * (k % 3) as f32), 1.0, 0.35 + 0.03 * k as f32);
    }
    w.add_swimmer(Fauna::Ray, d + fwd * 0.9 - side * 0.3, 0.3, 0.02);
    w.add_swimmer(Fauna::Crab, d + fwd * 0.35 + side * 0.1, 2.0, 0.0);
    w.add_swimmer(Fauna::Octopus, d + fwd * 0.6 + side * 0.35, 0.0, 0.0);
    w.add_swimmer(Fauna::Jellyfish, d + fwd * 1.1 + side * 0.05, 0.0, 0.7);
    w.add_swimmer(Fauna::Grouper, d + fwd * 1.3 - side * 0.05, 4.0, 0.15);
    // stop them wandering off before the shot
    for c in w.reef.life.iter_mut() {
        c.home = c.pos;
    }
    w.diver.breath = w.breath_max();
    h.g.renderer.deck_pitch = 0.2;
    h.idle(0.4);
    h.shot("d04_the_reef");
    look(&mut h, side, 0.3);
    h.idle(0.2);
    h.shot("d05_looking_round");
    // an eel and a shark
    let d = h.here();
    let w = &mut h.g.world;
    w.add_swimmer(Fauna::Eel, d + fwd * 0.5, fwd.x.atan2(-fwd.y) + 3.1, 0.0);
    w.add_swimmer(Fauna::Shark, d + fwd * 1.4 + side * 0.4, -1.0, 0.4);
    look(&mut h, fwd, 0.2);
    h.idle(0.3);
    h.shot("d06_eel_and_shark");
    // an oyster bed
    let d = h.here();
    let oy = h.g.world.oysters_near(d, 3.0);
    if let Some(&t) = oy.first() {
        let p = walk::tile_center(t);
        h.walk_to(&[p], false, 20.0);
        look(&mut h, p - d, 0.6);
        h.idle(0.3);
        h.shot("d07_oyster");
        h.tap(Key::E);
        h.idle(0.2);
        h.shot("d08_oyster_opened");
    } else {
        println!("no oyster near");
    }
    // spear a fish
    let d = h.here();
    let face = angle_vec(h.g.renderer.walk_yaw);
    h.g.world.add_swimmer(Fauna::ReefFish, d + face * 0.3, 0.0, 0.3);
    h.g.world.reef.life.last_mut().unwrap().home = d + face * 0.3;
    h.idle(0.1);
    h.tap(Key::E);
    h.idle(0.2);
    h.shot("d09_spear");
    // low on breath
    h.g.world.diver.breath = 10;
    h.idle(0.4);
    h.shot("d10_out_of_breath");
    h.idle(6.5);
    h.shot("d11_came_to");
    println!("blackouts {}, pearls {}, pack {:?}", h.g.world.diver.blackouts, h.g.world.diver.pearls, h.g.world.captain.pack.slots);
}
