//! Records a short gameplay reel as numbered PNG frames.
use saltgrave::render::{RENDER_H, RENDER_W};
use saltgrave::ship::{Faction, HullKind};
use saltgrave::Game;
use sg_engine::{App, Canvas, Input, Key};
use std::fs;

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("reel".into());
    fs::create_dir_all(&dir).unwrap();
    let mut g = Game::new(7);
    g.walk_demo = false;
    let mut cv = Canvas::new(RENDER_W, RENDER_H);
    let mut inp = Input::default();
    let mut n = 0;
    let fps = 30.0;
    let run = |g: &mut Game, inp: &mut Input, secs: f32, press: &[(f32, Key)], hold: &[(f32, f32, Key)], cv: &mut Canvas, n: &mut i32| {
        let frames = (secs * fps) as i32;
        for f in 0..frames {
            let t = f as f32 / fps;
            for (at, k) in press {
                if (t - at).abs() < 0.5 / fps {
                    inp.set(*k, true);
                }
            }
            for (a, b, k) in hold {
                if t >= *a && t < *b {
                    inp.set(*k, true);
                }
            }
            g.frame(inp, 1.0 / fps, cv);
            inp.end_frame();
            for (_, k) in press {
                inp.set(*k, false);
            }
            for (_, _, k) in hold {
                inp.set(*k, false);
            }
            fs::write(format!("{}/f{:04}.png", dir, n), sg_engine::png::encode_rgb(RENDER_W as u32, RENDER_H as u32, &cv.px)).unwrap();
            *n += 1;
        }
    };
    // title, then set sail out of Vell harbor
    run(&mut g, &mut inp, 1.5, &[(1.2, Key::Enter)], &[], &mut cv, &mut n);
    run(&mut g, &mut inp, 3.5, &[(0.2, Key::W), (0.5, Key::W)], &[(1.0, 1.7, Key::D)], &mut cv, &mut n);
    // courier out into the Deep
    let _ = g.world.courier_out();
    for id in g.world.ships.iter().filter(|s| s.faction == Faction::Pirate).map(|s| s.id).collect::<Vec<_>>() {
        g.world.ship_mut(id).unwrap().alive = false;
    }
    g.world.spawn_cd = u32::MAX;
    let pid = g.world.player;
    let (pp, pf) = {
        let s = g.world.player_ship().unwrap();
        (s.pos, s.facing)
    };
    let side = pf.rot(2).delta();
    let spot = g.world.find_spot((pp.0 + side.0 * 5, pp.1 + side.1 * 5), HullKind::Brigantine, pf).unwrap();
    let foe = g.world.spawn_ship(HullKind::Brigantine, Faction::Merchant, "Lady Ashgrove", "Bess", spot, pf);
    {
        let s = g.world.ship_mut(foe).unwrap();
        s.sail = 0;
        s.hull_hp = 24.0;
        s.hold = saltgrave::items::Inv::with(&[(saltgrave::items::Item::Rum, 60), (saltgrave::items::Item::Iron, 40), (saltgrave::items::Item::Cannon, 2)]);
    }
    {
        let s = g.world.ship_mut(pid).unwrap();
        s.cover = 0;
        s.sail = 0;
        s.hold = saltgrave::items::Inv::with(&[
            (saltgrave::items::Item::RoundShot, 20),
            (saltgrave::items::Item::ChainShot, 8),
            (saltgrave::items::Item::Powder, 24),
        ]);
    }
    run(&mut g, &mut inp, 13.0, &[(0.5, Key::E), (4.2, Key::E), (7.9, Key::E), (11.6, Key::E)], &[], &mut cv, &mut n);
    // bear away through the wreckage
    run(&mut g, &mut inp, 5.0, &[(0.2, Key::W)], &[(0.4, 1.0, Key::D)], &mut cv, &mut n);
    println!("frames {}", n);
}
