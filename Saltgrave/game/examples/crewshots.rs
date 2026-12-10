//! Headless captures of your shipmates: aboard, a mutiny at the helm, and at work ashore
//! knapping shot. `cargo run --release --example crewshots -- out_dir`
use saltgrave::forage::Thing;
use saltgrave::render::{CamMode, RENDER_H, RENDER_W};
use saltgrave::ship::{tile_of, Faction, HullKind};
use saltgrave::terrain::IslandKind;
use saltgrave::Game;
use sg_engine::math::Dir8;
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
    fn quiet(&mut self) {
        for s in self.g.world.ships.iter_mut() {
            if s.faction != Faction::Player {
                s.alive = false;
            }
        }
        self.g.world.band_cd = u32::MAX;
        self.g.world.spawn_cd = u32::MAX;
    }
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("crewshots".into());
    fs::create_dir_all(&dir).unwrap();
    let mut h = H { g: Game::new(7), cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    h.g.walk_demo = false;
    h.idle(0.3);
    h.frame(&[Key::Enter], 1.0 / 30.0);
    h.idle(0.5);
    // you've built her: the dock sends two hands as you cast off
    h.g.world.crew.earned = true;
    let home = h.g.world.captain.home;
    h.g.world.dock(saltgrave::world::DockSite::Hub(home));
    h.g.world.undock();
    h.idle(0.5);
    h.quiet();
    println!("mates: {}", h.g.world.crew.mates.len());
    let pid = h.g.world.player;
    if let Some(s) = h.g.world.ship_mut(pid) {
        s.kind = HullKind::Sloop;
        s.crew = HullKind::Sloop.spec().crew;
        s.sail = 1;
        s.cover = 100000;
    }
    while h.g.renderer.mode != CamMode::Deck {
        h.g.renderer.cycle_mode();
    }
    h.idle(1.5);
    h.shot("c01_shipmates_aboard");
    // hunger sets in
    for m in &mut h.g.world.crew.mates {
        m.satiety = 8.0;
    }
    h.g.world.crew.discontent = 80.0;
    let s = h.g.world.ship_mut(pid).unwrap();
    for it in [saltgrave::items::Item::Rations, saltgrave::items::Item::Fish] {
        let n = s.hold.get(it);
        s.hold.take(it, n);
    }
    h.idle(1.0);
    h.shot("c02_hungry_and_grumbling");
    // mutiny
    h.g.world.start_mutiny();
    h.idle(2.2);
    h.shot("c03_mutiny_coming_aft");
    let mut k = 0;
    while k < 200 && !h.g.world.crew.mutiny.as_ref().map(|m| m.men.iter().any(|x| x.windup)).unwrap_or(true) {
        h.idle(0.1);
        k += 1;
    }
    h.shot("c04_mutiny_blade_up");
    // fight it out well
    let mut t = 0;
    while h.g.world.crew.mutiny.is_some() && t < 3000 {
        let raised = h.g.world.crew.mutiny.as_ref().unwrap().men.iter().any(|m| m.up() && m.windup);
        if raised {
            h.frame(&[Key::Shift], 1.0 / 30.0);
        } else {
            h.frame(&[Key::Space], 1.0 / 30.0);
            h.frame(&[], 1.0 / 30.0);
        }
        t += 1;
        if t == 60 {
            h.g.renderer.yaw_offset = 0.0;
            h.shot("c05_mutiny_fight");
        }
    }
    h.idle(0.5);
    h.shot("c06_mutiny_put_down");
    // ashore: anchor off a stony island and send the hands to make shot
    let w = &h.g.world;
    let stones = |i: usize| w.land.forage.iter().filter(|f| f.thing == Thing::Stone && w.terrain.island_at(f.pos) == Some(i)).count();
    let mut isles: Vec<usize> = (0..w.terrain.islands.len()).filter(|&i| matches!(w.terrain.islands[i].kind, IslandKind::Islet | IslandKind::Isle)).collect();
    isles.sort_by_key(|&i| std::cmp::Reverse(stones(i)));
    let mut found = None;
    'o: for isl in isles {
        let c = h.g.world.terrain.islands[isl].center;
        let r = h.g.world.terrain.islands[isl].radius;
        for k in 0..64 {
            for j in 0..40 {
                let p = c + sg_engine::math::angle_vec(k as f32 / 64.0 * 6.283) * (r * 0.5 + j as f32 * 0.15);
                if !h.g.world.fits_at(HullKind::Sloop, p, Dir8::N) {
                    continue;
                }
                let t = tile_of(p);
                let s = h.g.world.ship_mut(pid).unwrap();
                s.pos = t;
                s.prev_pos = t;
                s.sail = 0;
                if h.g.world.landing_spot().map(|l| l.0) == Some(isl) {
                    found = Some(isl);
                    break 'o;
                }
                break;
            }
        }
    }
    println!("island {:?}", found);
    for m in &mut h.g.world.crew.mates {
        m.satiety = 100.0;
    }
    h.g.walk_demo = true;
    h.g.row_ashore();
    h.idle(0.5);
    h.frame(&[Key::O], 1.0 / 30.0);
    h.idle(4.0);
    h.shot("c07_hands_ashore_gathering");
    let mut t = 0;
    while t < 3000 && !h.g.world.crew.mates.iter().any(|m| m.ashore.as_ref().map(|a| a.knap > 0).unwrap_or(false)) {
        h.frame(&[], 1.0 / 30.0);
        t += 1;
    }
    // walk over to the one knapping and watch
    if let Some(at) = h.g.world.crew.mates.iter().find_map(|m| m.ashore.as_ref().filter(|a| a.knap > 0).map(|a| a.pos)) {
        let me = saltgrave::walk::tile_center(h.g.walker.as_ref().unwrap().tile);
        let d = at - me;
        h.g.renderer.walk_yaw = d.x.atan2(-d.y);
        h.g.walk_to(me + d * (1.0 - 0.35 / d.len().max(0.36)), true);
        let mut k = 0;
        while h.g.walking() && k < 900 {
            h.frame(&[], 1.0 / 30.0);
            k += 1;
        }
        let me = saltgrave::walk::tile_center(h.g.walker.as_ref().unwrap().tile);
        let d = at - me;
        h.g.renderer.walk_yaw = d.x.atan2(-d.y);
    }
    h.shot("c08_hands_knapping_shot");
    println!("haul {}", h.g.world.crew.haul);
}
