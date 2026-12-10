//! Headless captures of the monsters' big attacks: the kraken's second set of arms coming up,
//! heaving and rolling a ship over, and the sea serpent running under a row of ships and
//! bucking up under each keel. `cargo run --release --example monstershots -- out_dir`
use saltgrave::kraken::{Hold, Phase as KPhase};
use saltgrave::monsters::serpent::{Phase as SPhase, BUCK_TICKS};
use saltgrave::render::{CamMode, RENDER_H, RENDER_W};
use saltgrave::ship::{tile_of, Faction, HullKind};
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
    fn frame(&mut self) {
        self.g.frame(&self.inp, 1.0 / 30.0, &mut self.cv);
        self.inp.end_frame();
    }
    fn tap(&mut self, k: Key) {
        self.inp.set(k, true);
        self.frame();
        self.inp.set(k, false);
        self.frame();
    }
    fn idle(&mut self, secs: f32) {
        for _ in 0..(secs * 30.0) as i32 {
            self.frame();
        }
    }
    /// Run frames until `f` holds (or give up after `secs`).
    fn until(&mut self, secs: f32, f: impl Fn(&Game) -> bool) -> bool {
        for _ in 0..(secs * 30.0) as i32 {
            self.frame();
            if f(&self.g) {
                return true;
            }
        }
        false
    }
    fn shot(&mut self, name: &str) {
        self.g.frame(&self.inp, 1.0 / 60.0, &mut self.cv);
        let png = sg_engine::png::encode_rgb(RENDER_W as u32, RENDER_H as u32, &self.cv.px);
        fs::write(format!("{}/{}.png", self.dir, name), png).unwrap();
        println!("wrote {}", name);
    }
}

fn open_sea(g: &Game, skip: usize) -> Vec2 {
    let w = &g.world;
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.35;
    let c = w.terrain.center();
    let v: Vec<Vec2> = (0..720).map(|k| c + sg_engine::math::angle_vec(k as f32 / 720.0 * 6.283) * r).filter(|&p| w.open_deep(p)).collect();
    v[skip % v.len()]
}

fn put(g: &mut Game, id: u32, p: Vec2, f: Dir8) {
    let s = g.world.ship_mut(id).unwrap();
    s.pos = tile_of(p);
    s.prev_pos = s.pos;
    s.facing = f;
    s.prev_facing = f;
    s.sail = 0;
}

fn refit(g: &mut Game, id: u32, kind: HullKind) {
    let s = g.world.ship_mut(id).unwrap();
    s.kind = kind;
    s.hull_hp = s.spec().hull;
    s.sails_hp = s.spec().sails;
    s.crew = s.spec().crew;
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("monstershots".into());
    fs::create_dir_all(&dir).unwrap();
    let mut g = Game::new(7);
    g.walk_demo = false;
    let mut h = H { g, cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    h.idle(0.3);
    h.tap(Key::Enter);
    h.idle(0.3);
    h.g.world.undock();
    let pid = h.g.world.player;
    for s in h.g.world.ships.iter_mut() {
        if s.id != pid {
            s.alive = false;
        }
    }
    h.g.world.spawn_cd = u32::MAX;
    h.g.world.hauler_cd = u32::MAX;
    h.g.world.band_cd = u32::MAX;
    h.g.world.monsters.kraken = false;
    h.g.world.monsters.serpent = false;
    refit(&mut h.g, pid, HullKind::Brigantine);

    // ---- the kraken: one set of arms, then the second, then the heave
    let sea = open_sea(&h.g, 0);
    put(&mut h.g, pid, sea, Dir8::N);
    h.g.world.storm.pos = sea;
    h.g.world.storm.r = 30.0;
    h.g.world.storm.vel = v2(0.0, 0.0);
    h.g.world.sea.set_weather(9.5, Dir8::W);
    h.g.renderer.set_mode(CamMode::Follow);
    h.g.renderer.zoom_target = 1.1;
    h.idle(1.0);
    assert!(h.g.world.raise_kraken(pid), "open deep water");
    h.g.world.kraken.as_mut().unwrap().hp = 5000.0;
    h.until(10.0, |g| matches!(g.world.kraken.as_ref().map(|k| k.phase), Some(KPhase::Gripping(_))));
    h.idle(1.5);
    h.shot("k1_first_set_of_arms");
    let mut toppled = false;
    for _ in 0..12 {
        {
            let s = h.g.world.ship_mut(pid).unwrap();
            s.hull_hp = s.spec().hull;
        }
        h.g.world.kraken.as_mut().unwrap().hold = Hold::One(0);
        h.until(5.0, |g| matches!(g.world.kraken.as_ref().map(|k| k.hold), Some(Hold::Reaching(3))));
        h.shot("k2_second_set_reaching");
        h.until(6.0, |g| matches!(g.world.kraken.as_ref().map(|k| k.hold), Some(Hold::Both(1))));
        h.idle(0.4);
        h.shot("k3_both_sets_heaving");
        h.until(3.0, |g| {
            !matches!(g.world.kraken.as_ref().map(|k| k.hold), Some(Hold::Both(_))) || g.world.kraken.as_ref().map(|k| !k.active()).unwrap_or(true)
        });
        if h.g.world.player_ship().map(|s| s.sinking.is_some()).unwrap_or(true) {
            toppled = true;
            break;
        }
    }
    assert!(toppled, "it rolled her over");
    h.idle(0.7);
    h.shot("k4_rolled_over");
    h.idle(1.0);
    h.shot("k5_going_down");
    h.g.world.kraken = None;

    // ---- the sea serpent: a run under three ships lying abreast
    let pid = {
        // a fresh ship for you
        let p = open_sea(&h.g, 20);
        let id = h.g.world.spawn_ship(HullKind::Brigantine, Faction::Player, "Driftwood II", "You", tile_of(p), Dir8::N);
        h.g.world.player = id;
        id
    };
    let sea2 = h.g.world.ship(pid).unwrap().center();
    put(&mut h.g, pid, sea2, Dir8::N);
    let a = h.g.world.spawn_ship(HullKind::Brigantine, Faction::Pirate, "Black Gull", "Rook", tile_of(sea2 + v2(-4.2, 0.0)), Dir8::N);
    let b = h.g.world.spawn_ship(HullKind::Brigantine, Faction::Pirate, "Red Wake", "Hale", tile_of(sea2 + v2(4.2, 0.0)), Dir8::N);
    put(&mut h.g, a, sea2 + v2(-4.2, 0.0), Dir8::N);
    put(&mut h.g, b, sea2 + v2(4.2, 0.0), Dir8::N);
    h.g.world.clear_storm();
    h.g.world.sea.set_weather(1.5, Dir8::W);
    h.g.world.skip_to_hour(23.0);
    h.g.renderer.set_mode(CamMode::Follow);
    h.g.renderer.zoom_target = 0.75;
    h.idle(1.0);
    assert!(h.g.world.raise_serpent(pid), "calm night water");
    h.g.world.serpent.as_mut().unwrap().hp = 5000.0;
    h.idle(1.5);
    assert!(h.g.world.serpent_run_now(), "a run");
    println!("row {:?}", h.g.world.serpent.as_ref().unwrap().run);
    h.idle(1.0);
    h.shot("s1_wake_racing_in");
    for n in 0..3 {
        let ok = h.until(8.0, |g| g.world.serpent.as_ref().map(|s| s.buck == BUCK_TICKS - 1).unwrap_or(false));
        if !ok {
            break;
        }
        h.idle(0.2);
        h.shot(&format!("s{}_bucks_under_keel_{}", n + 2, n + 1));
        h.until(4.0, |g| g.world.serpent.as_ref().map(|s| s.buck == 0).unwrap_or(true));
    }
    h.until(6.0, |g| !matches!(g.world.serpent.as_ref().map(|s| s.phase), Some(SPhase::Running(_))));
    for id in [a, pid, b] {
        let s = h.g.world.ship(id).unwrap();
        println!("{}: hull {:.0}/{:.0}", s.name, s.hull_hp, s.spec().hull);
    }
}
