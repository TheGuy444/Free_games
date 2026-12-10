//! Headless captures of the pirate bands: the crew mustering on a Crown pier, a hull growing on
//! their island, hands rowing out to the new ship, and a dead band's build swept out to sea.
//! `cargo run --release --example pirateshots -- out_dir`
use saltgrave::render::{CamMode, RENDER_H, RENDER_W};
use saltgrave::ship::{tile_of, Faction, HullKind};
use saltgrave::Game;
use sg_engine::math::{Dir8, Vec2};
use sg_engine::{App, Canvas, Input, Key};
use std::fs;

struct H {
    g: Game,
    cv: Canvas,
    inp: Input,
    dir: String,
}
impl H {
    fn idle(&mut self, secs: f32) {
        for _ in 0..(secs * 30.0) as i32 {
            self.g.frame(&self.inp, 1.0 / 30.0, &mut self.cv);
            self.inp.end_frame();
        }
    }
    fn tap(&mut self, k: Key) {
        self.inp.set(k, true);
        self.g.frame(&self.inp, 1.0 / 30.0, &mut self.cv);
        self.inp.end_frame();
        self.inp.set(k, false);
        self.g.frame(&self.inp, 1.0 / 30.0, &mut self.cv);
        self.inp.end_frame();
    }
    fn shot(&mut self, name: &str) {
        self.g.frame(&self.inp, 1.0 / 60.0, &mut self.cv);
        let png = sg_engine::png::encode_rgb(RENDER_W as u32, RENDER_H as u32, &self.cv.px);
        fs::write(format!("{}/{}.png", self.dir, name), png).unwrap();
        println!("wrote {}", name);
    }
    /// Put your ship at `p` and look toward `at`.
    fn lie_at(&mut self, p: Vec2, at: Vec2, skew: f32) {
        let pid = self.g.world.player;
        let s = self.g.world.ship_mut(pid).unwrap();
        s.pos = tile_of(p);
        s.prev_pos = s.pos;
        s.sail = 0;
        s.cover = 999;
        let f = s.facing.angle();
        self.g.renderer.set_mode(CamMode::Follow);
        let d = at - p;
        self.g.renderer.yaw_offset = d.x.atan2(-d.y) - f + skew;
        self.g.renderer.zoom_target = 2.6;
        self.g.renderer.zoom = 2.6;
    }
}

fn water_near(g: &Game, at: Vec2, from: Vec2, min: f32) -> Vec2 {
    let w = &g.world;
    let dir = (from - at).norm();
    for k in 0..400 {
        let p = at + dir * (min + k as f32 * 0.1);
        if w.fits_at(HullKind::Cutter, p, Dir8::N) && w.fits_at(HullKind::Cutter, p, Dir8::E) {
            return p;
        }
    }
    at + dir * min
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("pirateshots".into());
    fs::create_dir_all(&dir).unwrap();
    let g = Game::new(7);
    let mut h = H { g, cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    for s in h.g.world.ships.iter_mut() {
        if s.faction == Faction::Pirate {
            s.alive = false;
        }
    }
    h.g.world.band_cd = u32::MAX;
    h.g.world.spawn_cd = u32::MAX;
    h.idle(0.3);
    h.tap(Key::Enter);
    h.idle(0.5);
    h.g.world.undock();
    h.g.walker = None;
    h.idle(0.3);
    // 1. three of them walk down the pier at the Crown hub to the cutter
    let hub = h.g.world.captain.home;
    let id = h.g.world.spawn_band(Some(hub)).unwrap();
    let hb = h.g.world.terrain.harbors[hub].clone();
    let bship = h.g.world.band(id).unwrap().flagship();
    let bc = h.g.world.ship(bship).unwrap().center();
    let side = sg_engine::math::v2(-(bc - hb.pier.0).y, (bc - hb.pier.0).x).norm();
    let me = water_near(&h.g, (hb.pier.0 + bc) * 0.5, (hb.pier.0 + bc) * 0.5 + side * 10.0, 3.0);
    h.lie_at(me, (hb.pier.0 + bc) * 0.5, 0.5);
    h.idle(1.6);
    h.shot("p01_muster_on_the_pier");
    // 2. their hull on the beach at home, ~60% built
    let b = h.g.world.bands.iter().position(|x| x.id == id).unwrap();
    h.g.world.bands[b].members[0].stage = saltgrave::pirates::Stage::Patrol;
    h.g.world.bands[b].settled = true;
    let home = h.g.world.bands[b].home;
    let (site, angle, out) = h.g.world.build_site(home);
    let now = h.g.world.tick;
    h.g.world.bands[b].build = Some(saltgrave::pirates::Build {
        for_ship: bship,
        kind: HullKind::Brigantine,
        name: "Old Grudge".into(),
        site,
        angle,
        out,
        started: now - 1800,
        ticks: 3000,
    });
    let sd = sg_engine::math::v2(-out.y, out.x);
    let me = water_near(&h.g, site, site + out * 8.0 + sd * 6.0, 3.0);
    h.lie_at(me, site, 0.55);
    h.idle(1.0);
    h.shot("p02_building_on_their_island");
    // 3. done: they swap boats and hands row out from the island
    let dock = h.g.world.terrain.islands[home].dock;
    let dt = h.g.world.dock_tile(dock);
    let spot = h.g.world.find_spot(dt, HullKind::Cutter, Dir8::N).unwrap();
    {
        let s = h.g.world.ship_mut(bship).unwrap();
        s.pos = spot;
        s.prev_pos = spot;
        s.crew = 3.0;
    }
    h.g.world.musters.clear();
    h.g.world.bands[b].build.as_mut().unwrap().started = 0;
    h.g.world.bands[b].members[0].stage = saltgrave::pirates::Stage::Swapping;
    h.idle(4.5);
    h.shot("p03_crew_rows_out");
    h.idle(9.0);
    // 4. the band is sunk: their next hull (the galleon, a third built) is swept away
    let b = h.g.world.bands.iter().position(|x| x.id == id).unwrap();
    let nb = h.g.world.bands[b].flagship();
    println!("tier {} stage {:?} build {:?}", h.g.world.ship_tier(nb), h.g.world.bands[b].stage(), h.g.world.bands[b].build.as_ref().map(|x| x.kind));
    if let Some(bd) = h.g.world.bands[b].build.as_mut() {
        bd.started = h.g.world.tick.saturating_sub(bd.ticks / 3);
    }
    h.idle(0.5);
    h.shot("p04_galleon_on_the_slip");
    h.g.world.ship_mut(nb).unwrap().sinking = Some(0);
    for (k, secs) in [(5, 1.2), (6, 2.0), (7, 2.0), (8, 2.4)] {
        h.idle(secs);
        h.shot(&format!("p0{}_swept_away", k));
    }
}
