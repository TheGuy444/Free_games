//! Headless captures of the sea state and 3D gunnery: calm, breeze, gale, and broadsides in
//! flight. `cargo run --release --example seashots -- out_dir`
use saltgrave::render::{RENDER_H, RENDER_W};
use saltgrave::ship::{Faction, HullKind};
use saltgrave::Game;
use sg_engine::math::{v2, Dir8};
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
    fn ready(&mut self) {
        let pid = self.g.world.player;
        if let Some(s) = self.g.world.ship_mut(pid) {
            s.reload = [0, 0];
        }
    }
    /// Record `secs` of frames at 20 fps into dir/seq_<name>_NNN.png.
    fn record(&mut self, name: &str, secs: f32) {
        let n = (secs * 20.0) as i32;
        for i in 0..n {
            self.g.frame(&self.inp, 1.0 / 20.0, &mut self.cv);
            let png = sg_engine::png::encode_rgb(RENDER_W as u32, RENDER_H as u32, &self.cv.px);
            fs::write(format!("{}/seq_{}_{:03}.png", self.dir, name, i), png).unwrap();
        }
        println!("recorded {} ({} frames)", name, n);
    }
    fn shot(&mut self, name: &str) {
        self.g.frame(&self.inp, 1.0 / 60.0, &mut self.cv);
        let png = sg_engine::png::encode_rgb(RENDER_W as u32, RENDER_H as u32, &self.cv.px);
        fs::write(format!("{}/{}.png", self.dir, name), png).unwrap();
        println!("wrote {}", name);
    }
    /// Stage the player in open water with an enemy Brigantine abeam to starboard.
    fn stage(&mut self, force: f32, wind: Dir8, range: i32) -> u32 {
        let w = &mut self.g.world;
        let pid = w.player;
        w.ships.retain(|s| s.id == pid);
        w.ais.clear();
        w.spawn_cd = u32::MAX;
        w.hauler_cd = u32::MAX;
        w.storm.pos = v2(-500.0, -500.0);
        w.fog.clear();
        w.sea.set_weather(force, wind);
        let p = (104, 92);
        {
            let s = w.ship_mut(pid).unwrap();
            s.kind = HullKind::Sloop;
            s.pos = p;
            s.prev_pos = p;
            s.facing = Dir8::N;
            s.prev_facing = Dir8::N;
            s.sail = 1;
            s.cover = 0;
            s.hull_hp = 95.0;
            s.crew = 12.0;
            s.fed = true;
            s.reload = [0, 0];
            s.hold = saltgrave::items::Inv::with(&[
                (saltgrave::items::Item::RoundShot, 60),
                (saltgrave::items::Item::ChainShot, 30),
                (saltgrave::items::Item::Grape, 30),
                (saltgrave::items::Item::Powder, 120),
            ]);
        }
        let t = w.spawn_ship(HullKind::Brigantine, Faction::Pirate, "Black Wake", "Mordecai", (p.0 + range, p.1 - 1), Dir8::N);
        w.ship_mut(t).unwrap().sail = 1;
        t
    }
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("seashots".into());
    fs::create_dir_all(&dir).unwrap();
    let mut h = H { g: Game::new(7), cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    // scripted through the dock menus: start aboard rather than ashore
    h.g.walk_demo = false;
    // these document the sea, the gunnery and the map: the chase camera shows more of it
    h.g.renderer.set_mode(saltgrave::render::CamMode::Follow);
    h.g.start_playing();
    h.idle(0.3);

    // calm
    h.stage(1.5, Dir8::SE, 5);
    h.idle(2.0);
    h.shot("s01_calm");
    // fresh breeze, beam seas
    h.stage(5.0, Dir8::E, 5);
    h.idle(2.0);
    h.shot("s02_fresh_breeze");
    // a broadside in flight, then landing
    h.ready();
    h.frame(&[Key::E], 1.0 / 30.0);
    h.idle(0.5);
    h.shot("s03_broadside_flight");
    h.idle(0.45);
    h.shot("s04_broadside_lands");
    h.idle(1.6);
    // long range in a rough sea: shots fall short and over
    h.stage(6.5, Dir8::E, 7);
    h.idle(1.0);
    h.ready();
    h.frame(&[Key::E], 1.0 / 30.0);
    h.idle(1.0);
    h.shot("s05_long_range_splashes");
    // a sequence for an animation: two broadsides at long range in rough water
    h.stage(6.5, Dir8::E, 7);
    h.g.set_zoom(1.5);
    h.idle(1.0);
    h.ready();
    h.frame(&[Key::E], 1.0 / 30.0);
    h.record("rough", 2.4);
    h.ready();
    h.frame(&[Key::E], 1.0 / 30.0);
    h.record("rough2", 2.4);
    h.g.set_zoom(1.25);
    // near gale, close up on the roll
    h.stage(7.0, Dir8::E, 5);
    h.g.set_zoom(1.9);
    h.idle(2.0);
    h.shot("s06_near_gale_close");
    h.g.set_zoom(1.25);
    h.frame(&[Key::K2], 1.0 / 30.0);
    h.idle(0.2);
    h.ready();
    h.frame(&[Key::E], 1.0 / 30.0);
    h.idle(0.7);
    h.shot("s07_chain_in_a_gale");
    // gale, zoomed out
    h.stage(9.0, Dir8::E, 5);
    h.g.set_zoom(0.8);
    h.idle(2.0);
    h.shot("s08_strong_gale_wide");
    h.g.set_zoom(1.25);
}
