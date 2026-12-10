//! How the monsters look. One module per monster (the simulation side is `crate::monsters`).

pub mod cyclops;
pub mod ghost_ship;
pub mod kraken;
pub mod megalodon;
pub mod serpent;

pub use cyclops::*;
pub use ghost_ship::*;
pub use kraken::*;
pub use megalodon::*;
pub use serpent::*;
