//! Keyboard state. Keys are physical positions (a US layout's names), so
//! controls sit in the same place on every keyboard layout.

/// The keys the engine reports. Add a key here when a game needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub enum Key {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
    Left,
    Right,
    Up,
    Down,
    Space,
    Enter,
    Escape,
    Tab,
    LeftShift,
    RightShift,
    Semicolon,
    Slash,
    Period,
    Comma,
}

/// Number of keys in `Key`.
pub const KEY_COUNT: usize = Key::Comma as usize + 1;

/// Which keys are held. A key pressed and released between two steps
/// still counts as held for the next step, so a quick tap is never lost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keys {
    down: [bool; KEY_COUNT],
    tapped: [bool; KEY_COUNT],
}

impl Default for Keys {
    fn default() -> Self {
        Self {
            down: [false; KEY_COUNT],
            tapped: [false; KEY_COUNT],
        }
    }
}

impl Keys {
    /// Whether `key` is held.
    pub fn held(&self, key: Key) -> bool {
        self.down[key as usize] || self.tapped[key as usize]
    }

    /// Marks `key` pressed or released. The window calls this; tests can too.
    pub fn set(&mut self, key: Key, down: bool) {
        self.down[key as usize] = down;
        if down {
            self.tapped[key as usize] = true;
        }
    }

    /// Called after each step: taps already seen stop counting.
    pub fn end_step(&mut self) {
        self.tapped = [false; KEY_COUNT];
    }

    /// Releases every key, for example when the window loses focus.
    pub fn release_all(&mut self) {
        self.down = [false; KEY_COUNT];
        self.tapped = [false; KEY_COUNT];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tap_between_steps_is_seen_once() {
        let mut keys = Keys::default();
        keys.set(Key::F, true);
        keys.set(Key::F, false);
        assert!(keys.held(Key::F), "seen by the next step");
        keys.end_step();
        assert!(!keys.held(Key::F), "and only that one");
    }

    #[test]
    fn a_held_key_stays_held_across_steps() {
        let mut keys = Keys::default();
        keys.set(Key::A, true);
        keys.end_step();
        assert!(keys.held(Key::A));
        keys.set(Key::A, false);
        keys.end_step();
        assert!(!keys.held(Key::A));
    }
}
