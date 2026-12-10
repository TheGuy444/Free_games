//! Headless captures of your holdings: the fields on your cove, its Fields, Refits and Defences
//! tabs, your fleet sailing in company, and a raid on the cove.
//! `cargo run --release --example holdingshots -- out_dir`
use saltgrave::atlas::Tier;
use saltgrave::items::{Inv, Item};
use saltgrave::render::{RENDER_H, RENDER_W};
use saltgrave::ship::{Faction, HullKind};
use saltgrave::terrain::Owner;
use saltgrave::world::{Cove, DockSite, PlayerState};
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
    fn sail_to(&mut self, p: Vec2, f: Dir8) {
        let w = &mut self.g.world;
        let pid = w.player;
        let kind = w.player_ship().unwrap().kind;
        let t = w.tile_at(p);
        let spot = w.find_spot(t, kind, f).unwrap_or(t);
        let s = w.ship_mut(pid).unwrap();
        s.pos = spot;
        s.prev_pos = spot;
        s.facing = f;
        s.prev_facing = f;
        s.sail = 0;
        s.cover = 0;
        w.pstate = PlayerState::Sailing;
    }
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("holdingshots".into());
    fs::create_dir_all(&dir).unwrap();
    let mut h = H { g: Game::new(7), cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    h.g.walk_demo = false;
    h.g.renderer.set_mode(saltgrave::render::CamMode::Follow);
    h.g.start_playing();
    h.idle(0.3);
    let pid = h.g.world.player;
    h.g.world.ships.retain(|s| s.id == pid);
    h.g.world.ais.clear();
    h.g.world.spawn_cd = u32::MAX;
    h.g.world.hauler_cd = u32::MAX;
    h.g.world.band_cd = u32::MAX;
    h.g.world.estate.raid_cd = u32::MAX;
    h.g.world.storm.pos = v2(-500.0, -500.0);
    h.g.world.sea.set_weather(3.0, Dir8::SE);
    let w = &h.g.world;
    let k = (0..w.terrain.islands.len())
        .find(|&k| w.terrain.islands[k].kind == Tier::Isle && w.charted(k) && w.terrain.islands[k].owner == Owner::Unclaimed)
        .expect("an Isle to claim");
    // a brigantine of your own
    {
        let w = &mut h.g.world;
        let s = w.ship_mut(pid).unwrap();
        s.kind = HullKind::Brigantine;
        s.hull_hp = HullKind::Brigantine.spec().hull;
        s.crew = HullKind::Brigantine.spec().crew;
        s.hold = Inv::with(&[(Item::Rations, 20), (Item::Powder, 30)]);
    }
    let dock = h.g.world.terrain.islands[k].dock;
    let dockp = v2(dock.0 as f32 + 0.5, dock.1 as f32 + 0.5);
    h.sail_to(dockp, Dir8::N);
    {
        let w = &mut h.g.world;
        w.terrain.islands[k].owner = Owner::Player;
        w.coves.push(Cove {
            island: k,
            warehouse: Inv::with(&[
                (Item::Grain, 10),
                (Item::Hemp, 6),
                (Item::Sugar, 6),
                (Item::Hardwood, 40),
                (Item::Tar, 8),
                (Item::Iron, 10),
                (Item::Pine, 30),
                (Item::Rope, 12),
                (Item::Canvas, 6),
            ]),
        });
        w.ensure_holdings();
        let now = w.tick;
        let n = w.holding(k).unwrap().fields.len();
        for f in 0..n {
            let crop = saltgrave::holdings::ALL_CROPS[f % 4];
            w.set_crop(k, f, crop).unwrap();
            // ripe, half grown, just sprouting
            let span = [1, now * 2, now * 6, now * 20][f % 4].max(1);
            w.holding_mut(k).unwrap().fields[f].sown = Some((0, span));
        }
    }
    // the fields from above
    let c = h.g.world.terrain.islands[k].center;
    let field0 = h.g.world.holding(k).unwrap().fields[0].pos;
    h.sail_to(dockp, Dir8::from_vec(c - dockp));
    h.g.renderer.set_mode(saltgrave::render::CamMode::Overhead);
    h.g.set_zoom(2.2);
    let _ = field0;
    h.idle(0.4);
    h.shot("h01_fields_on_your_isle");
    h.g.renderer.set_mode(saltgrave::render::CamMode::Follow);
    h.g.set_zoom(1.2);
    // the cove's tabs
    h.g.world.dock(DockSite::Cove(k));
    h.idle(0.2);
    for (key, name) in [(Key::K3, "h02_fields_tab"), (Key::K4, "h03_refits_tab"), (Key::K5, "h04_defences_tab")] {
        h.frame(&[key], 1.0 / 30.0);
        h.idle(0.2);
        h.shot(name);
    }
    h.frame(&[Key::Escape], 1.0 / 30.0);
    // two consorts in company
    {
        let w = &mut h.g.world;
        for (kind, name) in [(HullKind::Sloop, "Kestrel"), (HullKind::Cutter, "Tern")] {
            let p = w.player_ship().unwrap().clone();
            let at = w.find_spot((p.pos.0 + 30, p.pos.1 + 20), kind, p.facing).unwrap();
            let id = w.spawn_ship(kind, Faction::Player, name, "mate", at, p.facing);
            let s = w.ship_mut(id).unwrap();
            s.hold = Inv::with(&[(Item::Rations, 10)]);
            s.derelict = true;
            // bring her alongside to join
            let pp = w.player_ship().unwrap().clone();
            'find: for r in 2..60 {
                for (dx, dy) in [(r, 0), (-r, 0), (0, r), (0, -r), (r, r), (-r, r), (r, -r), (-r, -r)] {
                    let at = (pp.pos.0 + dx, pp.pos.1 + dy);
                    if w.find_spot(at, kind, pp.facing) != Some(at) {
                        continue;
                    }
                    let s = w.ship_mut(id).unwrap();
                    s.pos = at;
                    s.prev_pos = at;
                    if saltgrave::world::World::adjacent(w.player_ship().unwrap(), w.ship(id).unwrap()) {
                        break 'find;
                    }
                }
            }
            println!("join: {:?}", w.join_fleet());
        }
    }
    let out = c + (dockp - c).norm() * 30.0;
    h.sail_to(out, Dir8::E);
    h.g.world.ship_mut(pid).unwrap().sail = 2;
    h.idle(6.0);
    h.shot("h05_sailing_in_company");
    // a raid on the cove
    {
        let w = &mut h.g.world;
        w.pirate_cfg.max_bands = 1;
        if let Some(band) = w.spawn_band(Some(0)) {
            w.musters.clear();
            let sid = w.band(band).unwrap().flagship();
            if let Some(b) = w.bands.iter_mut().find(|b| b.id == band) {
                b.settled = true;
                b.members[0].stage = saltgrave::pirates::Stage::Patrol;
            }
            let t = w.dock_tile(dock);
            let spot = w.find_spot(t, HullKind::Brigantine, Dir8::S).unwrap();
            let s = w.ship_mut(sid).unwrap();
            s.kind = HullKind::Brigantine;
            s.crew = 24.0;
            s.hull_hp = 170.0;
            s.pos = spot;
            s.prev_pos = spot;
            w.estate.cfg.grace = 0;
            w.estate.cfg.raid_chance = 1.0;
            w.holding_mut(k).unwrap().claimed = 0;
            w.estate.raid_cd = 0;
        }
    }
    h.sail_to(c + (dockp - c).norm() * 14.0, Dir8::from_vec(c - dockp));
    h.idle(4.0);
    h.shot("h06_raiders_ashore");
}
