//! Close-ups of the people's heads from four sides, the captain on top and a hand below:
//! checks hair, hat and bandana sit on the head with nothing poking through.
//! `cargo run --release --example headshots -- out_dir`
use saltgrave::render::models::{draw_walker, PERSON_H};
use saltgrave::render::r3::R3;
use sg_engine::math::{v3, Camera};
use sg_engine::Canvas;
use std::fs;

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "shots".into());
    fs::create_dir_all(&dir).unwrap();
    let (cw, ch) = (240, 240);
    let yaws = [0.0f32, 1.5708, 3.1416, 4.7124];
    let mut cv = Canvas::new(cw * yaws.len() as i32, ch * 2);
    cv.clear(0x8fb0c8);
    for (row, captain) in [true, false].into_iter().enumerate() {
        for (col, &yaw) in yaws.iter().enumerate() {
            let mut cell = Canvas::new(cw, ch);
            cell.clear(0x8fb0c8);
            cell.clear_depth();
            let target = v3(0.0, 0.0, PERSON_H * 0.82);
            let cam = Camera::look(target, yaw, 0.25, 1.4, 0.16, cw as f32, ch as f32);
            {
                let mut r = R3::new(&mut cell, &cam, (0x8fb0c8, 50.0, 100.0));
                let (coat, sash) = if captain { (0x24508f, 0x2f6fd0) } else { (0xb8b4a8, 0x2f6fd0) };
                draw_walker(&mut r, v3(0.0, 0.0, 0.0), 0.0, coat, sash, captain, 0.0, 0.0, 0.0);
            }
            for y in 0..ch {
                for x in 0..cw {
                    cv.put(col as i32 * cw + x, row as i32 * ch + y, cell.get(x, y));
                }
            }
        }
    }
    let png = sg_engine::png::encode_rgb(cv.w as u32, cv.h as u32, &cv.px);
    fs::write(format!("{}/heads.png", dir), png).unwrap();
    println!("wrote heads");
}
