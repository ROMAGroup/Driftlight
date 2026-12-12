//! Driftlight: ROMA's first game, a 2D skill-based fighter where the arena
//! is made of blocks you can dig and build mid-fight.
//!
//! The rules (`world`, `arena`, `tuning`, `math`) are headless and
//! deterministic, so they run in tests and CI, and never import the engine.
//! `render` and `controls` connect them to the game's own small engine
//! (the `engine` crate), reading the rules' state and never changing it.

#![forbid(unsafe_code)]

pub mod arena;
pub mod bot;
pub mod controls;
pub mod math;
pub mod render;
pub mod tuning;
pub mod world;

pub use arena::{Arena, Tile};
pub use bot::Bot;
pub use math::{Rng, Vec2};
pub use tuning::{DataError, Tuning};
pub use world::{
    Action, Attack, Event, FIGHTERS, Fighter, Input, Outcome, TICKS_PER_SECOND, World,
};

/// Loads the tuning and arena shipped in `data/` under `root`.
pub fn load_data(root: &std::path::Path) -> Result<(Tuning, Arena), DataError> {
    let tuning = Tuning::load(&root.join("data/tuning.toml"))?;
    let arena = Arena::load(&root.join("data/arena.txt"))?;
    Ok((tuning, arena))
}
