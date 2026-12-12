//! Keyboard controls: which keys drive which fighter. Two players share
//! one keyboard, one on each side.

use engine::{Key, Keys};

use crate::world::Input;

/// One player's keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    /// Move left.
    pub left: Key,
    /// Move right.
    pub right: Key,
    /// Jump.
    pub jump: Key,
    /// Aim dig and place down.
    pub down: Key,
    /// Aim dig and place up.
    pub up: Key,
    /// Light attack.
    pub light: Key,
    /// Heavy attack.
    pub heavy: Key,
    /// Dodge.
    pub dodge: Key,
    /// Dig.
    pub dig: Key,
    /// Place a block.
    pub place: Key,
}

/// Player 1, left hand: A D move, W jump, S aim down, Q aim up, F light,
/// G heavy, Left Shift dodge, E dig, R place.
pub const PLAYER_1: Layout = Layout {
    left: Key::A,
    right: Key::D,
    jump: Key::W,
    down: Key::S,
    up: Key::Q,
    light: Key::F,
    heavy: Key::G,
    dodge: Key::LeftShift,
    dig: Key::E,
    place: Key::R,
};

/// Player 2, right hand: arrows move, jump and aim down, K light, L heavy,
/// Right Shift dodge, O dig, P place, I aim up.
pub const PLAYER_2: Layout = Layout {
    left: Key::Left,
    right: Key::Right,
    jump: Key::Up,
    down: Key::Down,
    up: Key::I,
    light: Key::K,
    heavy: Key::L,
    dodge: Key::RightShift,
    dig: Key::O,
    place: Key::P,
};

impl Layout {
    /// This player's buttons from the keys held.
    pub fn read(&self, keys: &Keys) -> Input {
        let x = i8::from(keys.held(self.right)) - i8::from(keys.held(self.left));
        Input {
            x,
            up: keys.held(self.up),
            down: keys.held(self.down),
            jump: keys.held(self.jump),
            light: keys.held(self.light),
            heavy: keys.held(self.heavy),
            dodge: keys.held(self.dodge),
            dig: keys.held(self.dig),
            place: keys.held(self.place),
        }
    }
}
