//! Driftlight: ROMA's first game, a small prototype.
//!
//! The simulation (`sim`) holds every rule and runs headless. Rendering,
//! input and audio will sit behind a thin layer the game owns, so the engine
//! underneath can change without touching the rules.

#![forbid(unsafe_code)]

pub mod sim;
pub mod tuning;

pub use sim::{Input, Phase, Rng, TICKS_PER_SECOND, Vec2, World, seek_nearest};
pub use tuning::{Tuning, TuningError};
