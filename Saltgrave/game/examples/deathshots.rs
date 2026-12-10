//! Headless captures of what dying leaves behind: your cove's colours struck white while it's
//! contested, a band's ship standing in to take it, and the chart and captain's log showing the
//! countdown and your lost ship. `cargo run --release --example deathshots -- out_dir`
use saltgrave::atlas::Tier;
use saltgrave::items::{Inv, Item};
use saltgrave::render::{RENDER_H, RENDER_W};
use saltgrave::ship::{Faction, HullKind};
use saltgrave::terrain::Owner;
use saltgrave::world::{Cove, PlayerState};
use saltgrave::Game;
use sg_engine::math::{v2, Dir8, Vec2};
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
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("deathshots".into());
    fs::create_dir_all(&dir).unwrap();
    let mut h = H { g: Game::new(7), cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    h.g.walk_demo = false;
    h.g.renderer.set_mode(saltgrave::render::CamMode::Follow);
    h.g.start_playing();
    h.idle(0.3);
    let w = &mut h.g.world;
    let pid = w.player;
    w.ships.retain(|s| s.id == pid);
    w.ais.clear();
    w.spawn_cd = u32::MAX;
    w.hauler_cd = u32::MAX;
    w.band_cd = u32::MAX;
    w.estate.raid_cd = u32::MAX;
    w.storm.pos = v2(-500.0, -500.0);
    w.sea.set_weather(3.0, Dir8::SE);
    let k = (0..w.terrain.islands.len())
        .find(|&k| w.terrain.islands[k].kind == Tier::Isle && w.charted(k) && w.terrain.islands[k].owner == Owner::Unclaimed)
        .expect("an Isle to claim");
    w.terrain.islands[k].owner = Owner::Player;
    w.coves.push(Cove { island: k, warehouse: Inv::with(&[(Item::Grain, 10), (Item::Iron, 10)]) });
    w.ensure_holdings();
    let dock = w.terrain.islands[k].dock;
    let dockp = v2(dock.0 as f32 + 0.5, dock.1 as f32 + 0.5);
    // your ship, taken by a band
    w.undock();
    w.ship_mut(pid).unwrap().hold = Inv::with(&[(Item::Rum, 20)]);
    let at = w.player_ship().unwrap().center();
    let band = (1..30).find_map(|r| w.debug_band_fleet(&[HullKind::Brigantine, HullKind::Cutter], at + v2(20.0 + r as f32 * 4.0, 0.0), Dir8::N)).unwrap();
    let flag = w.band(band).unwrap().flagship();
    w.capture(flag, pid);
    // dead: back at the hub, the cove contested
    w.walk_the_plank();
    // fitted out again and off to the cove
    let t = w.tile_at(dockp + v2(0.0, 0.0) - (w.terrain.islands[k].center - dockp).norm() * 9.0);
    let spot = w.find_spot(t, HullKind::Brigantine, Dir8::N).unwrap();
    let me = w.spawn_ship(HullKind::Brigantine, Faction::Player, "Second Chance", "You", spot, Dir8::from_vec(dockp - saltgrave::ship::tile_center(spot)));
    w.player = me;
    w.pstate = PlayerState::Sailing;
    let at_cove: Vec2 = w.terrain.islands[k].center;
    let _ = at_cove;
    h.idle(0.5);
    h.g.renderer.set_mode(saltgrave::render::CamMode::Overhead);
    h.g.set_zoom(1.0);
    h.idle(0.3);
    h.shot("contested_cove");
    h.frame(&[Key::M], 1.0 / 30.0);
    h.idle(0.2);
    h.shot("contested_chart");
    h.frame(&[Key::M], 1.0 / 30.0);
    h.frame(&[Key::Tab], 1.0 / 30.0);
    h.idle(0.2);
    h.shot("captain_log_taken");
}
