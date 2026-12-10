//! Saltgrave engine.
//!
//! A deliberately small, dependency-free engine:
//! - `gfx`: a software framebuffer with triangles, polygons, lines, blending and text
//! - `font`: a built-in 5x7 bitmap font
//! - `math`: vectors, 8-way directions, isometric projection, value noise
//! - `rng`: a deterministic SplitMix64 generator (the sim must be reproducible)
//! - `input`: platform-agnostic key and mouse state
//! - `clock`: a fixed-step tick accumulator (the game runs on 0.6s ticks)
//! - `png`: an uncompressed PNG writer for headless screenshots
//! - `audio`: a software synth and mixer (oscillators, filtered noise, echo) for every sound
//!
//! The platform layer (window + keyboard) lives outside this crate and only has to
//! feed `Input`, present `Canvas::px`, and (if it has a sound device) pull samples from an
//! `audio::Mixer`.

pub mod audio;
pub mod clock;
pub mod font;
pub mod gfx;
pub mod input;
pub mod math;
pub mod png;
pub mod rng;

pub use clock::TickClock;
pub use gfx::Canvas;
pub use input::{Input, Key, MouseButton};
pub use math::{Camera, Dir8, Vec2, Vec3};
pub use rng::Rng;

/// Anything the platform layer can run.
pub trait App {
    /// Called once per rendered frame. `dt` is real seconds since the last frame.
    fn frame(&mut self, input: &Input, dt: f32, canvas: &mut Canvas);
    /// Return true to close the window.
    fn wants_quit(&self) -> bool {
        false
    }
}
