//! Visual tour of features: teleports the player to points of interest and captures frames.
use saltgrave::items::{Inv, Item};
use saltgrave::render::{RENDER_H, RENDER_W};
use saltgrave::ship::{Faction, HullKind};
use saltgrave::terrain::{IslandKind, Owner};
use saltgrave::Game;
use sg_engine::math::{v2, Dir8};
use sg_engine::{App, Canvas, Input};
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
    fn shot(&mut self, name: &str) {
        self.g.frame(&self.inp, 1.0 / 60.0, &mut self.cv);
        fs::write(format!("{}/{}.png", self.dir, name), sg_engine::png::encode_rgb(RENDER_W as u32, RENDER_H as u32, &self.cv.px)).unwrap();
        println!("wrote {}", name);
    }
    fn tp(&mut self, near: (i32, i32), f: Dir8) {
        let w = &mut self.g.world;
        let kind = w.player_ship().unwrap().kind;
        let p = w.find_spot(near, kind, f).unwrap_or(near);
        let id = w.player;
        let s = w.ship_mut(id).unwrap();
        s.pos = p;
        s.prev_pos = p;
        s.facing = f;
        s.prev_facing = f;
        s.sail = 0;
        s.cover = 0;
    }
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("shots".into());
    fs::create_dir_all(&dir).unwrap();
    let mut h = H { g: Game::new(7), cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    // scripted through the dock menus: start aboard rather than ashore
    h.g.walk_demo = false;
    h.g.start_playing();
    // keep pirates away so the tour frames stay readable
    let pirates: Vec<u32> = h.g.world.ships.iter().filter(|s| s.faction == Faction::Pirate).map(|s| s.id).collect();
    for id in pirates {
        h.g.world.ship_mut(id).unwrap().alive = false;
    }
    h.g.world.spawn_cd = u32::MAX;
    // galleon convoy in the lane
    h.g.world.hauler_cd = 0;
    for _ in 0..220 {
        h.g.step_world();
    }
    let gal = h.g.world.ships.iter().find(|s| s.kind == HullKind::Galleon).map(|s| (s.pos, s.facing));
    if let Some((gp, gf)) = gal {
        println!("galleon at {:?}", gp);
        h.tp((gp.0 + 4, gp.1 - 3), gf);
        h.idle(1.0);
        h.shot("20_galleon_convoy");
    }
    // NPC fort battery opens fire
    let fort = h.g.world.terrain.islands.iter().find(|i| matches!(i.owner, Owner::Npc(_))).map(|i| i.center).unwrap();
    let fp = (fort.x as i32 - 7, fort.y as i32 - 3);
    h.tp(fp, Dir8::SE);
    for _ in 0..3 {
        h.g.step_world();
    }
    h.idle(0.6);
    h.shot("21_npc_fort_battery");
    // storm
    let st = h.g.world.storm.pos;
    h.tp((st.x as i32, st.y as i32), Dir8::S);
    for _ in 0..3 {
        h.g.step_world();
    }
    h.idle(0.5);
    h.shot("22_storm");
    // current
    let c = h.g.world.terrain.currents[0].clone();
    let mid = c.a.lerp(c.b, 0.4);
    h.tp((mid.x as i32 + 2, mid.y as i32 + 2), Dir8::N);
    h.idle(0.8);
    h.shot("23_current");
    // sinking + boarding
    let base = (100, 80);
    h.tp(base, Dir8::N);
    let pid = h.g.world.player;
    let ppos = h.g.world.player_ship().unwrap().pos;
    let w = &mut h.g.world;
    w.ship_mut(pid).unwrap().crew = 6.0;
    let a = w.find_spot((ppos.0 + 4, ppos.1 + 1), HullKind::Sloop, Dir8::N).unwrap();
    let victim = w.spawn_ship(HullKind::Sloop, Faction::Merchant, "Whelk", "Odo", a, Dir8::N);
    w.ship_mut(victim).unwrap().hold = Inv::with(&[(Item::Rum, 40), (Item::Iron, 30)]);
    w.ship_mut(victim).unwrap().hull_hp = 1.0;
    w.ship_mut(victim).unwrap().last_hit_by = Some(pid);
    w.ship_mut(victim).unwrap().sinking = Some(4);
    h.idle(1.4);
    h.shot("24_sinking");
    for _ in 0..6 {
        h.g.step_world();
    }
    h.idle(0.6);
    h.shot("25_wreck_and_wreckage");
    let ppos = h.g.world.player_ship().unwrap().pos;
    let w = &mut h.g.world;
    let b = w.find_spot((ppos.0 - 1, ppos.1 + 2), HullKind::Brigantine, Dir8::N).unwrap();
    let foe = w.spawn_ship(HullKind::Brigantine, Faction::Merchant, "Lady Ashgrove", "Bess", b, Dir8::N);
    w.ship_mut(foe).unwrap().sail = 0;
    w.ship_mut(foe).unwrap().crew = 12.0;
    w.start_boarding(pid, foe);
    for _ in 0..2 {
        h.g.step_world();
    }
    h.idle(0.3);
    h.shot("26_boarding");
    // claim a cove
    let (ii, dock) =
        h.g.world
            .terrain
            .islands
            .iter()
            .enumerate()
            .find(|(_, i)| i.kind == IslandKind::Islet && i.owner == Owner::Unclaimed && i.wave <= h.g.world.open_wave)
            .map(|(k, i)| (k, i.dock))
            .unwrap();
    h.g.world.boardings.clear();
    for s in h.g.world.ships.iter_mut() {
        s.boarding = None;
    }
    h.tp(dock, Dir8::SE);
    h.g.world.ship_mut(pid).map(|s| s.hold = Inv::with(&[(Item::Pine, 15), (Item::Hemp, 10)]));
    h.g.world.intent.plant = true;
    h.g.step_world();
    let c = h.g.world.terrain.islands[ii].center;
    let _ = v2(c.x, c.y);
    h.idle(0.8);
    h.shot("27_your_cove");
    println!("coves {}", h.g.world.coves.len());
}
