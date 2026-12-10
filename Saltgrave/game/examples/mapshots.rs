//! Headless captures of the world map: hubs, biomes, a Stronghold, fog over an uncharted
//! archipelago, the Storm Wall, an Isle's shipyard and the chart.
//! `cargo run --release --example mapshots -- out_dir`
use saltgrave::atlas::{Biome, Tier};
use saltgrave::render::{RENDER_H, RENDER_W};
use saltgrave::terrain::Owner;
use saltgrave::world::{Cove, DockSite};
use saltgrave::Game;
use sg_engine::math::{angle_vec, v2, Dir8, Vec2};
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
    /// Put the player's ship on open water near `p`, facing `f`.
    fn sail_to(&mut self, p: Vec2, f: Dir8) {
        let w = &mut self.g.world;
        let pid = w.player;
        let kind = w.player_ship().unwrap().kind;
        let t = (p.x as i32, p.y as i32);
        let spot = w.find_spot(t, kind, f).unwrap_or(t);
        let s = w.ship_mut(pid).unwrap();
        s.pos = spot;
        s.prev_pos = spot;
        s.facing = f;
        s.prev_facing = f;
        s.sail = 0;
        s.cover = 0;
        s.hull_hp = 9999.0;
        w.pstate = saltgrave::world::PlayerState::Sailing;
    }
    /// Open water `off` tiles from an island's shore, on the side facing the Crown.
    fn off_island(&self, k: usize, off: f32) -> Vec2 {
        let w = &self.g.world;
        let isl = &w.terrain.islands[k];
        let dir = (w.terrain.center() - isl.center).norm();
        isl.center + dir * (isl.radius + off)
    }
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("mapshots".into());
    fs::create_dir_all(&dir).unwrap();
    let mut h = H { g: Game::new(7), cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    // scripted through the dock menus: start aboard rather than ashore
    h.g.walk_demo = false;
    // these document the sea, the gunnery and the map: the chase camera shows more of it
    h.g.renderer.set_mode(saltgrave::render::CamMode::Follow);
    h.g.start_playing();
    h.idle(0.3);
    // keep the scenery quiet
    let pid = h.g.world.player;
    h.g.world.ships.retain(|s| s.id == pid);
    h.g.world.ais.clear();
    h.g.world.spawn_cd = u32::MAX;
    h.g.world.hauler_cd = u32::MAX;
    h.g.world.storm.pos = v2(-500.0, -500.0);
    h.g.world.sea.set_weather(4.0, Dir8::SE);

    // the other Crown hubs: each its own biome and colors
    for (k, name) in [(0usize, "m01_hub_aldmere"), (3, "m02_hub_cindermark"), (2, "m03_hub_castavara")] {
        let c = h.g.world.terrain.atlas.crowns[k].clone();
        let p = c.bay + angle_vec(c.angle) * 4.0;
        h.sail_to(p, Dir8::from_vec(c.hub - p));
        h.g.set_zoom(1.1);
        h.idle(1.0);
        h.shot(name);
    }
    // a Stronghold held by an NPC crew
    let w = &h.g.world;
    if let Some(k) =
        (0..w.terrain.islands.len()).find(|&k| w.terrain.islands[k].kind == Tier::Stronghold && matches!(w.terrain.islands[k].owner, Owner::Npc(_)))
    {
        let p = h.off_island(k, 9.0);
        h.sail_to(p, Dir8::N);
        h.g.set_zoom(0.9);
        h.idle(1.0);
        h.shot("m04_npc_stronghold");
    }
    // volcanic and arid islands
    for (biome, name) in [(Biome::Volcanic, "m05_volcanic_isle"), (Biome::Arid, "m06_guano_keys"), (Biome::Boreal, "m07_iron_coast")] {
        let w = &h.g.world;
        if let Some(k) = (0..w.terrain.islands.len()).find(|&k| {
            let i = &w.terrain.islands[k];
            i.biome == biome && matches!(i.kind, Tier::Isle | Tier::Islet) && w.charted(k) && i.owner == Owner::Unclaimed
        }) {
            let p = h.off_island(k, 4.0);
            h.sail_to(p, Dir8::N);
            h.g.set_zoom(1.4);
            h.idle(0.8);
            h.shot(name);
        }
    }
    // fog over an uncharted archipelago
    let w = &h.g.world;
    if let Some(ar) = w.terrain.atlas.archipelagos.iter().find(|a| a.wave > w.open_wave).cloned() {
        let toward = (w.terrain.center() - ar.center).norm();
        let p = ar.center + toward * (ar.radius + 6.0);
        h.sail_to(p, Dir8::from_vec(-toward));
        h.g.set_zoom(0.9);
        h.idle(0.8);
        h.shot("m08_uncharted_fog");
    }
    // the Storm Wall at the edge of the world
    let c = h.g.world.terrain.center();
    let r = h.g.world.terrain.atlas.spec.wall_r - 9.0;
    for a in 0..32 {
        let p = c + angle_vec(a as f32 / 32.0 * std::f32::consts::TAU) * r;
        let t = (p.x as i32, p.y as i32);
        if h.g.world.fits(saltgrave::ship::HullKind::Cutter, t, Dir8::N) {
            h.sail_to(p, Dir8::from_vec(c - p));
            h.g.world.sea.set_weather(5.0, Dir8::from_vec(p - c));
            h.g.set_zoom(0.9);
            h.idle(1.2);
            h.shot("m09_storm_wall");
            break;
        }
    }
    h.g.world.sea.set_weather(4.0, Dir8::SE);
    // claim an Isle and open its shipyard: Frigates come from Isles
    let w = &h.g.world;
    if let Some(k) =
        (0..w.terrain.islands.len()).find(|&k| w.terrain.islands[k].kind == Tier::Isle && w.charted(k) && w.terrain.islands[k].owner == Owner::Unclaimed)
    {
        let dock = h.g.world.terrain.islands[k].dock;
        h.sail_to(v2(dock.0 as f32 + 0.5, dock.1 as f32 + 0.5), Dir8::N);
        h.g.world.terrain.islands[k].owner = Owner::Player;
        h.g.world.coves.push(Cove {
            island: k,
            warehouse: saltgrave::items::Inv::with(&[
                (saltgrave::items::Item::Hardwood, 80),
                (saltgrave::items::Item::Iron, 30),
                (saltgrave::items::Item::Rope, 40),
                (saltgrave::items::Item::Canvas, 30),
                (saltgrave::items::Item::Tar, 12),
                (saltgrave::items::Item::Cannon, 6),
            ]),
        });
        h.g.set_zoom(1.25);
        h.idle(0.5);
        h.shot("m10_your_isle");
        h.g.world.dock(DockSite::Cove(k));
        h.frame(&[Key::K2], 1.0 / 30.0);
        h.idle(0.2);
        h.shot("m11_isle_shipyard");
        h.frame(&[Key::Escape], 1.0 / 30.0);
        h.idle(0.2);
    }
    // the chart
    h.frame(&[Key::M], 1.0 / 30.0);
    h.shot("m12_chart");
    h.frame(&[Key::M], 1.0 / 30.0);
    // and the fog lifting
    h.g.world.open_next_wave();
    h.idle(0.3);
    h.frame(&[Key::M], 1.0 / 30.0);
    h.shot("m13_chart_after_wave");
}
