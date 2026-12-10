//! Headless captures of a Crown hub's town and shipyard: the waterfront from the harbor, the
//! yard round the slip with its stock bays full and run low, the street, the square, and the
//! town by night, its signs, and the harbor plan on the chart. `cargo run --release --example coveshots -- out_dir`
use saltgrave::render::{LAND_Z, RENDER_H, RENDER_W};
use saltgrave::Game;
use sg_engine::math::{Vec2, Vec3};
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
    /// Look along `dir` at `at` (on the ground, `lift` above it), tilted down `pitch`, from `dist` back.
    fn look(&mut self, at: Vec2, lift: f32, dir: Vec2, pitch: f32, dist: f32) {
        let z = self.g.world.terrain.height_at(at).max(0.0) * LAND_Z + lift;
        self.g.renderer.pinned = Some((Vec3::from2(at, z), dir.x.atan2(-dir.y), pitch, dist));
    }
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("coveshots".into());
    fs::create_dir_all(&dir).unwrap();
    let mut g = Game::new(7);
    g.walk_demo = false;
    g.start_playing();
    let mut h = H { g, cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    h.idle(0.5);
    let hub = std::env::var("COVE_HUB").ok().and_then(|v| v.parse().ok()).unwrap_or(h.g.world.captain.home);
    let hb = h.g.world.terrain.harbors[hub].clone();
    let isl = h.g.world.terrain.hubs[hub];
    let square = h.g.world.terrain.islands[isl].center;
    let inland = -hb.facing.vec();
    let along = hb.slip_facing.vec();
    let town_mid = (hb.store + square) * 0.5;
    if std::env::var("COVE_TOP").is_ok() {
        h.look(hb.slip + inland * 2.0, 0.0, inland, 1.45, 16.0);
        h.shot("top_yard");
        h.look(town_mid, 0.0, inland, 1.45, 16.0);
        h.shot("top_town");
    }
    // the chart, with the harbor plan in its corner
    h.tap(Key::M);
    h.shot("c00_chart_harbor_plan");
    h.tap(Key::M);
    // from the harbor, over the town
    h.look(town_mid, 0.2, inland, 0.5, 10.0);
    h.shot("c01_waterfront");
    // the yard round the slip, its bays as full as the Cove's stores: well stocked...
    for (item, _, target) in h.g.world.cove_stock(hub) {
        h.g.world.boards[hub].crown_tax.add(item, target);
    }
    let yard =
        h.g.world
            .terrain
            .towns
            .get(hub)
            .and_then(|t| t.pieces.iter().find(|p| p.kind == saltgrave::cove::PieceKind::YardGround))
            .map(|p| p.pos)
            .unwrap_or(hb.slip + inland * 1.8);
    let from = (inland + along * 0.3).norm();
    h.look(yard, 0.1, from, 0.6, 5.0);
    h.shot("c02_shipyard");
    // ...and run low
    let keep = h.g.world.boards[hub].offers.clone();
    let local = h.g.world.boards[hub].local.clone();
    h.g.world.boards[hub].offers.clear();
    h.g.world.boards[hub].local.clear();
    h.g.world.boards[hub].crown_tax = Default::default();
    h.shot("c03_shipyard_low");
    h.g.world.boards[hub].offers = keep;
    h.g.world.boards[hub].local = local;
    // up the street from the store
    let sdir = (square - hb.door).norm();
    h.look(hb.door + sdir * 1.2, 0.16, sdir, 0.18, 2.2);
    h.idle(0.3);
    h.shot("c04_street");
    // the square and its market
    h.look(square + (hb.door - square).norm() * 0.3, 0.12, sdir, 0.35, 3.4);
    h.shot("c05_square");
    // the yard from close by
    h.look(hb.slip + inland * 1.6, 0.1, -inland, 0.42, 2.6);
    h.shot("c06_yard_close");
    // by night
    h.g.world.clock_shift += saltgrave::clock::DAY_TICKS / 2;
    h.look(hb.door + sdir * 1.6, 0.16, sdir, 0.22, 2.6);
    h.idle(0.4);
    h.shot("c07_night");
}
