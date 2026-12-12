//! Driftlight's own small 2D engine: a window showing a software pixel
//! canvas, a fixed-step loop and keyboard input. Kept small and free of game
//! rules so it can move into ROMA's real engine later.
//!
//! The game implements [`Game`]; [`run`] opens the window and calls
//! `update` exactly [`STEPS_PER_SECOND`] times a second, whatever the
//! display's refresh rate, and `draw` once per shown frame.

#![forbid(unsafe_code)]

mod canvas;
pub mod font;
mod input;
mod window;

pub use canvas::{Canvas, Rgb, rgb};
pub use input::{KEY_COUNT, Key, Keys};
pub use window::{RunError, Settings, run};

/// Fixed updates per second.
pub const STEPS_PER_SECOND: u32 = 60;

/// What the engine asks of a game.
pub trait Game {
    /// Advances one fixed step with the keys held now. Return `false` to
    /// close the window.
    fn update(&mut self, keys: &Keys) -> bool;
    /// Draws the current state.
    fn draw(&self, canvas: &mut Canvas);
}
