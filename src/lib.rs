//! Driftlight: ROMA's first game, a 2D skill-based fighter where the arena
//! is made of blocks you can dig and build mid-fight.
//!
//! This crate is the rules: headless and deterministic, so they run in
//! tests and CI. The window, drawing, input and sound come from the game's
//! own small engine, which only reads the rules' state.

#![forbid(unsafe_code)]

pub mod arena;
pub mod bot;
pub mod math;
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
