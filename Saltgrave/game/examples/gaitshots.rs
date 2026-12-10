//! Headless captures of the stride: you walk, then run, down the pier, seen from the side, a
//! frame every tenth of a second. `cargo run --release --example gaitshots -- out_dir`
use saltgrave::render::{RENDER_H, RENDER_W};
use saltgrave::walk;
use saltgrave::Game;
use sg_engine::{App, Canvas, Input, Key};
use std::fs;

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("gaitshots".into());
    fs::create_dir_all(&dir).unwrap();
    let mut g = Game::new(7);
    g.walk_demo = true;
    let mut cv = Canvas::new(RENDER_W, RENDER_H);
    let mut inp = Input::default();
    let step = |g: &mut Game, keys: &[Key], inp: &mut Input, cv: &mut Canvas| {
        for k in keys {
            inp.set(*k, true);
        }
        g.frame(inp, 1.0 / 30.0, cv);
        inp.end_frame();
        for k in keys {
            inp.set(*k, false);
        }
    };
    for _ in 0..10 {
        step(&mut g, &[], &mut inp, &mut cv);
    }
    step(&mut g, &[Key::Enter], &mut inp, &mut cv);
    for _ in 0..30 {
        step(&mut g, &[], &mut inp, &mut cv);
    }
    let hub = g.walker.as_ref().unwrap().hub;
    let hb = g.world.terrain.harbors[hub].clone();
    let sea = g.world.sea.frame_at_tick(g.world.tick, 0.0);
    let (a, b) = walk::gangplank(&g.world, hub, &sea).expect("moored at the berth");
    for p in [a.xy(), b.xy()] {
        g.walk_to(p, false);
        for _ in 0..200 {
            step(&mut g, &[], &mut inp, &mut cv);
            if g.walker.as_ref().unwrap().pos.dist(p) < 0.05 {
                break;
            }
        }
    }
    let along = (hb.pier.0 - hb.pier.1).norm();
    for (name, run) in [("walk", false), ("run", true)] {
        let target = if run { hb.pier.1 + along * 0.1 } else { hb.pier.0 - along * 0.2 };
        g.walk_to(target, run);
        for i in 0..36 {
            if let Some(wk) = g.walker.as_ref() {
                // watch from the side
                g.renderer.walk_yaw = wk.face + std::f32::consts::FRAC_PI_2;
            }
            step(&mut g, &[], &mut inp, &mut cv);
            if i >= 12 && i % 3 == 0 {
                let png = sg_engine::png::encode_rgb(RENDER_W as u32, RENDER_H as u32, &cv.px);
                fs::write(format!("{}/{}_{:02}.png", dir, name, i), png).unwrap();
            }
        }
    }
    println!("done");
}
