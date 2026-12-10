//! Tuning tool for how hulls ride the water on screen: sails a ship through a gale, sets
//! sail, puts the helm over and strikes, printing her speed and turn rate against the waves'
//! raw push and the hull's own (spring) heave, pitch and roll, and dropping a few frames.
//! `cargo run --release --example hullfeel -- [out_dir] [Cutter|Sloop|Brigantine|Frigate|Galleon]`
use saltgrave::render::{CamMode, RENDER_H, RENDER_W, WAVE_VIS};
use saltgrave::ship::{Faction, HullKind};
use saltgrave::Game;
use sg_engine::math::{angle_vec, Dir8};
use sg_engine::{App, Canvas, Input, Key};
use std::fs;

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("hullfeel".into());
    let kind = match std::env::args().nth(2).as_deref() {
        Some("Cutter") => HullKind::Cutter,
        Some("Brigantine") => HullKind::Brigantine,
        Some("Frigate") => HullKind::Frigate,
        Some("Galleon") => HullKind::Galleon,
        _ => HullKind::Sloop,
    };
    fs::create_dir_all(&dir).unwrap();
    let mut g = Game::new(7);
    let mut cv = Canvas::new(RENDER_W, RENDER_H);
    let mut inp = Input::default();
    let tap = |g: &mut Game, inp: &mut Input, cv: &mut Canvas, keys: &[Key]| {
        for k in keys {
            inp.set(*k, true);
        }
        g.frame(inp, 1.0 / 30.0, cv);
        inp.end_frame();
        for k in keys {
            inp.set(*k, false);
        }
    };
    // aboard and out of the harbor (as deckshots does)
    g.walk_demo = false;
    for keys in [&[][..], &[Key::Enter], &[], &[Key::Enter], &[Key::K5], &[Key::Enter]] {
        for _ in 0..10 {
            tap(&mut g, &mut inp, &mut cv, &[]);
        }
        tap(&mut g, &mut inp, &mut cv, keys);
    }
    for s in g.world.ships.iter_mut() {
        if s.faction == Faction::Pirate {
            s.alive = false;
        }
    }
    g.world.sea.set_weather(6.0, Dir8::W);
    let pid = g.world.player;
    if let Some(s) = g.world.ship_mut(pid) {
        s.kind = kind;
        s.crew = kind.spec().crew;
        s.cover = 100_000;
        s.sail = 0;
    }
    while g.renderer.mode != CamMode::Follow {
        g.renderer.cycle_mode();
    }
    println!("{:?} in a force-6 westerly", kind);
    println!("  t   phase    way  spd/s  yaw/s |  raw roll  hull roll | raw pitch hull pitch");
    let mut t = 0.0;
    let phases: [(&str, f32, &[Key]); 5] =
        [("still", 3.0, &[]), ("set sail", 6.0, &[Key::W, Key::W]), ("helm over", 4.0, &[]), ("steady", 3.0, &[]), ("strike", 5.0, &[Key::S, Key::S])];
    let mut last: Option<(sg_engine::math::Vec2, f32)> = None;
    let mut shot = 0;
    for (name, secs, keys) in phases {
        for k in keys {
            tap(&mut g, &mut inp, &mut cv, &[*k]);
        }
        let n = (secs * 30.0) as i32;
        for i in 0..n {
            if name == "helm over" {
                inp.set(Key::D, true);
            }
            g.frame(&inp, 1.0 / 30.0, &mut cv);
            inp.end_frame();
            inp.set(Key::D, false);
            t += 1.0 / 30.0;
            if i % 18 == 0 {
                // once a tick (0.6 s): the sim's own pose, against the hull as drawn
                let s = g.world.player_ship().unwrap();
                let (pos, ang) = s.pose(0.5);
                let sea = g.world.sea.frame_at_tick(g.world.tick, 0.5);
                let mo = sea.motion(s.kind, pos, angle_vec(ang), s.sail);
                let sw = g.renderer.sea_frame(&g.world, 0.5).sway(pid).unwrap_or_default();
                let (spd, yaw) = match last {
                    Some((p, a)) => (pos.dist(p) / 0.6, ((ang - a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI) / 0.6),
                    None => (0.0, 0.0),
                };
                last = Some((pos, ang));
                println!(
                    "{:4.1} {:9} {:5.2} {:5.2} {:6.2} | {:8.3} {:10.3} | {:8.3} {:10.3}",
                    t,
                    name,
                    s.way,
                    spd,
                    yaw,
                    mo.roll * WAVE_VIS,
                    sw.roll,
                    mo.pitch * WAVE_VIS,
                    sw.pitch
                );
            }
            if i == n / 2 {
                let png = sg_engine::png::encode_rgb(RENDER_W as u32, RENDER_H as u32, &cv.px);
                fs::write(format!("{}/{}_{}.png", dir, shot, name.replace(' ', "_")), png).unwrap();
                shot += 1;
            }
        }
    }
}
