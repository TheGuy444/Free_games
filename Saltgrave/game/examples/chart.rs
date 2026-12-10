//! Sea charts of the generated world. `cargo run --release --example chart -- out_dir [seed]`
//! Writes the full server world (and each opening wave) and the demo world as PNGs.
use saltgrave::atlas::{Atlas, WorldSpec};
use saltgrave::render::chart::{self, ChartOpts};
use sg_engine::Canvas;
use std::fs;

fn save(cv: &Canvas, path: &str) {
    fs::write(path, sg_engine::png::encode_rgb(cv.w as u32, cv.h as u32, &cv.px)).unwrap();
    println!("wrote {}", path);
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("charts".into());
    let seed: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(7);
    fs::create_dir_all(&dir).unwrap();
    let full = Atlas::generate(WorldSpec::full(), seed);
    for w in 0..full.spec.waves {
        let px = 900;
        let mut cv = Canvas::new(px, px);
        chart::draw(&mut cv, &full, 0, 0, px, &ChartOpts { open_wave: w, coastlines: false, labels: true, currents: true, you: None });
        let (a, b, c) = full.claimable_by_wave(w);
        cv.text_sh(
            10,
            10,
            &format!("{} · wave {} of {} · claimable open: {} islets, {} isles, {} strongholds", full.spec.name, w + 1, full.spec.waves, a, b, c),
            0xffffff,
        );
        let r = full.spec.wall_r - full.spec.crown_r;
        cv.text_sh(10, 22, &format!("Reef Line to Storm Wall: {:.0} tiles, ~{:.0} min sail", r, full.sail_minutes(r)), 0xc8d8e8);
        chart::legend(&mut cv, 10, px - 112);
        save(&cv, &format!("{}/server_wave{}.png", dir, w + 1));
    }
    let demo = Atlas::generate(WorldSpec::demo(), seed);
    let px = 960;
    let mut cv = Canvas::new(px, px);
    chart::draw(&mut cv, &demo, 0, 0, px, &ChartOpts { open_wave: 1, coastlines: true, labels: true, currents: true, you: None });
    cv.text_sh(10, 10, &format!("{} · waves 1-2 open", demo.spec.name), 0xffffff);
    chart::legend(&mut cv, 10, px - 112);
    save(&cv, &format!("{}/demo.png", dir));
}
