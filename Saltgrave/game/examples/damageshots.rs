//! Headless captures of ship damage: shot holes and torn canvas from a broadside, a serpent's
//! breach, a kraken's sucker marks, a ramming, and a hull on fire and settling.
//! `cargo run --release --example damageshots -- out_dir`
use saltgrave::damage::{DamageSource, Hit};
use saltgrave::gunnery::HitPart;
use saltgrave::render::{CamMode, RENDER_H, RENDER_W};
use saltgrave::ship::{Ammo, Faction, HullKind};
use saltgrave::Game;
use sg_engine::math::{v2, v3, Dir8, Vec2};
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
    fn hit(&mut self, id: u32, hit: Hit) {
        let i = self.g.world.ship_idx(id).unwrap();
        self.g.world.damage_ship(i, hit);
    }
}

fn open_sea(g: &Game, skip: usize) -> Vec2 {
    let w = &g.world;
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.35;
    let c = w.terrain.center();
    let v: Vec<Vec2> = (0..720).map(|k| c + sg_engine::math::angle_vec(k as f32 / 720.0 * 6.283) * r).filter(|&p| w.open_deep(p)).collect();
    assert!(!v.is_empty(), "open deep water");
    v[skip % v.len()]
}

fn put(g: &mut Game, id: u32, p: Vec2, f: Dir8, sail: u8) {
    let s = g.world.ship_mut(id).unwrap();
    s.pos = saltgrave::ship::tile_of(p);
    s.prev_pos = s.pos;
    s.facing = f;
    s.prev_facing = f;
    s.sail = sail;
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("damageshots".into());
    fs::create_dir_all(&dir).unwrap();
    let mut g = Game::new(7);
    g.walk_demo = false;
    let mut h = H { g, cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    h.idle(0.3);
    h.tap(Key::Enter);
    h.idle(0.3);
    h.g.world.undock();
    h.g.world.band_cd = u32::MAX;
    let pid = h.g.world.player;
    for s in h.g.world.ships.iter_mut() {
        if s.id != pid {
            s.alive = false;
        }
    }
    h.g.world.ships.retain(|s| s.alive);
    h.g.world.ais.clear();
    h.g.world.sea.set_weather(3.0, Dir8::W);
    let sea = open_sea(&h.g, 0);
    put(&mut h.g, pid, sea, Dir8::N, 0);
    // a pirate brigantine hove to off your starboard bow, to be shot up
    let brig = h.g.world.spawn_ship(HullKind::Brigantine, Faction::Pirate, "Black Gull", "Rook", saltgrave::ship::tile_of(sea + v2(1.9, -1.4)), Dir8::N);
    put(&mut h.g, brig, sea + v2(1.9, -1.4), Dir8::N, 2);
    h.g.renderer.set_mode(CamMode::Follow);
    h.g.renderer.zoom_target = 2.4;
    h.g.renderer.yaw_offset = 0.5;
    h.idle(1.0);
    h.shot("d00_brig_unhurt");

    // 1: a broadside of round shot along her port side, chain through her rig
    let (len, fb) = (HullKind::Brigantine.spec().length, HullKind::Brigantine.spec().freeboard);
    for k in 0..9 {
        let u = -len * 0.4 + len * 0.8 * k as f32 / 8.0;
        let part = if k % 3 == 0 { HitPart::Waterline } else { HitPart::Hull };
        let z = if part == HitPart::Waterline { fb * 0.15 } else { fb * (0.45 + 0.1 * (k % 2) as f32) };
        h.hit(brig, Hit::new(DamageSource::Cannon(Ammo::Round, part)).hull(7.0).at(v3(u, -0.6, z)).by(pid));
    }
    h.hit(brig, Hit::new(DamageSource::Cannon(Ammo::Round, HitPart::Deck)).hull(3.0).sails(1.0).at(v3(0.3, -0.55, fb)).by(pid));
    for _ in 0..6 {
        h.hit(brig, Hit::new(DamageSource::Cannon(Ammo::Chain, HitPart::Rig)).sails(8.0).by(pid));
    }
    h.idle(0.5);
    h.shot("d01_broadside_holes_and_torn_sails");

    // 1b: up at her canvas
    h.g.renderer.zoom_target = 3.0;
    h.g.renderer.yaw_offset = 0.45;
    h.g.renderer.pitch = 0.2;
    h.idle(1.0);
    h.shot("d01b_torn_canvas");
    h.g.renderer.pitch = 0.5;

    // 2: closer in on her side
    h.g.renderer.zoom_target = 4.0;
    h.g.renderer.yaw_offset = 0.75;
    h.idle(1.0);
    h.shot("d02_shot_holes_close");

    // 3: shot to pieces, on fire and settling by the head
    for k in 0..10 {
        let u = -len * 0.35 + len * 0.7 * k as f32 / 9.0;
        h.hit(brig, Hit::new(DamageSource::Cannon(Ammo::Round, HitPart::Waterline)).hull(9.0).at(v3(u, -0.6, fb * 0.12)).by(pid));
    }
    {
        let s = h.g.world.ship_mut(brig).unwrap();
        s.hull_hp = s.spec().hull * 0.12;
        s.damage.fire = 30.0;
    }
    h.g.renderer.zoom_target = 2.4;
    h.g.renderer.yaw_offset = 0.5;
    h.idle(2.0);
    h.shot("d03_burning_and_listing");

    // 4: a serpent strike and the kraken's grip on your own ship
    {
        let w = &mut h.g.world;
        if let Some(b) = w.ship_mut(brig) {
            b.alive = false;
        }
        w.ships.retain(|s| s.alive);
    }
    let pk = h.g.world.player_ship().unwrap().kind;
    let (plen, pfb) = (pk.spec().length, pk.spec().freeboard);
    h.hit(pid, Hit::new(DamageSource::Serpent).hull(12.0).at(v3(plen * 0.15, 0.5, pfb * 0.8)));
    for _ in 0..12 {
        h.hit(pid, Hit::new(DamageSource::Kraken).hull(2.2));
        h.idle(0.2);
    }
    h.g.renderer.set_mode(CamMode::Follow);
    h.g.renderer.yaw_offset = 1.75;
    h.g.renderer.zoom_target = 4.5;
    h.idle(3.0);
    h.shot("d04_serpent_breach_and_sucker_marks");
    h.g.renderer.set_mode(CamMode::Deck);
    h.g.renderer.yaw_offset = 1.2;
    h.idle(1.0);
    h.shot("d05_from_the_deck");

    // 5: a ramming, for real: run her at full sail into a merchant's side
    {
        let s = h.g.world.ship_mut(pid).unwrap();
        s.hull_hp = s.spec().hull;
        s.damage = Default::default();
    }
    let sea2 = open_sea(&h.g, 30);
    put(&mut h.g, pid, sea2, Dir8::E, 2);
    h.g.world.sea.set_weather(5.0, Dir8::S);
    let mer = h.g.world.spawn_ship(HullKind::Lugger, Faction::Merchant, "Fair Ann", "Hobb", saltgrave::ship::tile_of(sea2 + v2(3.6, 0.0)), Dir8::N);
    put(&mut h.g, mer, sea2 + v2(3.6, 0.0), Dir8::N, 0);
    h.g.renderer.set_mode(CamMode::Follow);
    h.g.renderer.yaw_offset = 0.9;
    h.g.renderer.zoom_target = 2.0;
    let hp0 = h.g.world.ship(mer).unwrap().hull_hp;
    for _ in 0..40 {
        h.idle(0.3);
        if h.g.world.ship(mer).map(|s| s.hull_hp < hp0).unwrap_or(true) {
            break;
        }
    }
    h.idle(0.4);
    h.shot("d06_ramming");
    let m = h.g.world.ship(mer).unwrap();
    let p = h.g.world.player_ship().unwrap();
    println!("ram: merchant {:.0}/{:.0}, you {:.0}/{:.0}", m.hull_hp, m.spec().hull, p.hull_hp, p.spec().hull);
}
