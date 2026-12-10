//! Headless captures: drives the real Game with synthetic input and writes PNGs.
use saltgrave::render::{RENDER_H, RENDER_W};
use saltgrave::ship::{Faction, HullKind};
use saltgrave::world::PlayerState;
use saltgrave::Game;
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
        self.g.frame(&self.inp, 0.0001, &mut self.cv);
        self.inp.end_frame();
    }
    fn idle(&mut self, secs: f32) {
        let n = (secs * 30.0) as i32;
        for _ in 0..n {
            self.frame(&[], 1.0 / 30.0);
        }
    }
    fn shot(&mut self, name: &str) {
        self.g.frame(&self.inp, 1.0 / 60.0, &mut self.cv);
        let png = sg_engine::png::encode_rgb(RENDER_W as u32, RENDER_H as u32, &self.cv.px);
        fs::write(format!("{}/{}.png", self.dir, name), png).unwrap();
        println!("wrote {}", name);
    }
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("shots".into());
    fs::create_dir_all(&dir).unwrap();
    let mut h = H { g: Game::new(7), cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    // scripted through the dock menus: start aboard rather than ashore
    h.g.walk_demo = false;
    h.idle(0.5);
    h.shot("01_title");
    h.frame(&[Key::Enter], 1.0 / 30.0);
    h.idle(1.0);
    h.shot("02_harbor");
    // dock & UI
    h.frame(&[Key::Enter], 1.0 / 30.0);
    h.idle(0.2);
    h.shot("03_dock_storage");
    h.frame(&[Key::K2], 1.0 / 30.0);
    h.frame(&[Key::S], 1.0 / 30.0);
    h.shot("04_dock_board");
    h.frame(&[Key::K3], 1.0 / 30.0);
    h.shot("05_dock_workbench");
    h.frame(&[Key::K5], 1.0 / 30.0);
    h.shot("06_dock_courier");
    h.frame(&[Key::Enter], 1.0 / 30.0); // depart
    h.idle(1.5);
    h.shot("07_courier_drop");
    // set up a fight: put a pirate sloop alongside
    let pid = h.g.world.player;
    let ppos = h.g.world.player_ship().unwrap().pos;
    let pf = h.g.world.player_ship().unwrap().facing;
    if let Some(i) = h.g.world.ships.iter().position(|s| s.faction == Faction::Pirate) {
        let side = pf.rot(2).delta();
        let np = (ppos.0 + side.0 * 4, ppos.1 + side.1 * 4);
        let s = &mut h.g.world.ships[i];
        s.pos = np;
        s.prev_pos = np;
        s.facing = pf;
        s.prev_facing = pf;
        s.kind = HullKind::Brigantine;
        s.hull_hp = 170.0;
        s.crew = 24.0;
    }
    if let Some(s) = h.g.world.ship_mut(pid) {
        s.cover = 0;
        s.sail = 1;
    }
    h.idle(1.2);
    h.frame(&[Key::E], 1.0 / 30.0);
    h.frame(&[Key::Q], 1.0 / 30.0);
    h.idle(0.75);
    h.shot("08_broadside");
    h.idle(3.0);
    h.shot("09_fight");
    h.g.set_zoom(1.8);
    h.idle(0.3);
    h.shot("10_zoom_close");
    h.g.set_zoom(0.7);
    h.idle(0.3);
    h.shot("11_zoom_fleet");
    h.g.set_zoom(1.25);
    h.frame(&[Key::M], 1.0 / 30.0);
    h.shot("12_map");
    h.frame(&[Key::M], 1.0 / 30.0);
    h.frame(&[Key::Tab], 1.0 / 30.0);
    h.shot("13_captain");
    h.frame(&[Key::Tab], 1.0 / 30.0);
    h.frame(&[Key::H], 1.0 / 30.0);
    h.shot("14_help");
    h.frame(&[Key::H], 1.0 / 30.0);
    // run until something dramatic: sink the player to see longboat
    for _ in 0..40 {
        h.g.step_world();
    }
    if let Some(s) = h.g.world.ship_mut(h.g.world.player) {
        if !s.is_longboat() {
            s.hull_hp = 0.5;
        }
    }
    let pid = h.g.world.player;
    // let the pirate finish it
    for _ in 0..200 {
        h.g.step_world();
        if h.g.world.player != pid {
            break;
        }
        if let Some(s) = h.g.world.ship_mut(pid) {
            s.hull_hp = s.hull_hp.min(0.5);
            if s.sinking.is_none() {
                s.hull_hp = 0.0;
            }
        }
        // force sink
        let w = &mut h.g.world;
        if let Some(i) = w.ship_idx(pid) {
            if w.ships[i].sinking.is_none() {
                w.ships[i].hull_hp = -1.0;
            }
        }
    }
    h.idle(0.8);
    h.shot("15_longboat");
    // wreckage
    for _ in 0..80 {
        h.g.step_world();
        if matches!(h.g.world.pstate, PlayerState::Captive { .. }) {
            break;
        }
    }
    h.idle(0.5);
    h.shot("16_after");
    println!("pstate {:?}", h.g.world.pstate);
    println!("wrecks {} crates {}", h.g.world.wrecks.len(), h.g.world.crates.len());
}
