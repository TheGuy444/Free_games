//! How long building a world takes. `cargo run --release --example gentime`
fn main() {
    let t = std::time::Instant::now();
    let g = saltgrave::Game::new(7);
    println!("Game::new {:.2}s, {} islands, {} props", t.elapsed().as_secs_f32(), g.world.terrain.islands.len(), g.world.terrain.props.len());
}
