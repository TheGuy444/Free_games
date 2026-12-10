use saltgrave::render::{RENDER_H, RENDER_W};
use saltgrave::Game;
use sg_engine::{App, Canvas, Input};
fn main() {
    let mut g = Game::new(7);
    g.walk_demo = false;
    g.start_playing();
    let _ = g.world.courier_out();
    let mut cv = Canvas::new(RENDER_W, RENDER_H);
    let mut inp = Input::default();
    for _ in 0..30 {
        g.frame(&inp, 1.0 / 60.0, &mut cv);
        inp.end_frame();
    }
    let t = std::time::Instant::now();
    let n = 300;
    for _ in 0..n {
        g.frame(&inp, 1.0 / 60.0, &mut cv);
        inp.end_frame();
    }
    let ms = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
    println!("avg frame {:.2} ms ({:.0} fps headroom) at {}x{}", ms, 1000.0 / ms, RENDER_W, RENDER_H);
}
