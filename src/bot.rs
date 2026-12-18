//! A simple bot that plays one fighter. It drives the headless match, the
//! smoke tests and, later, solo play. It sees only what a player sees.

use crate::math::Rng;
use crate::world::{Action, FIGHTERS, Input, World};

/// A bot for one fighter, with its own seeded random choices.
#[derive(Debug, Clone, PartialEq)]
pub struct Bot {
    me: usize,
    rng: Rng,
    last: Input,
}

impl Bot {
    /// A bot playing fighter `me`.
    pub fn new(me: usize, seed: u64) -> Self {
        Self {
            me,
            rng: Rng::new(seed),
            last: Input::default(),
        }
    }

    /// Chooses this tick's buttons.
    pub fn think(&mut self, world: &World) -> Input {
        let mut input = Input::default();
        let them = (self.me + 1) % FIGHTERS;
        if !world.in_play(self.me) {
            self.last = input;
            return input;
        }
        let t = world.tuning();
        let me = &world.fighters[self.me];
        let width = world.arena.width() as f32;
        let height = world.arena.height() as f32;

        // Off the stage or falling below it: head for the middle and jump.
        let off_stage = me.pos.x < 1.0 || me.pos.x > width - 1.0 || me.pos.y > height - 1.0;
        if off_stage {
            input.x = if me.pos.x < width / 2.0 { 1 } else { -1 };
            input.jump = me.vel.y > 0.0 && !self.last.jump;
            self.last = input;
            return input;
        }

        if world.in_play(them) {
            let other = &world.fighters[them];
            let dx = other.pos.x - me.pos.x;
            let dy = other.pos.y - me.pos.y;
            let facing_them = (dx > 0.0) == (me.facing > 0);
            let reach = t.fighter_width + t.light_reach;
            let busy = me.action != Action::Idle;

            if dx.abs() > 0.3 {
                input.x = if dx > 0.0 { 1 } else { -1 };
            } else if !facing_them && dx != 0.0 {
                // Almost on top of them and facing away: turn round.
                input.x = if dx > 0.0 { 1 } else { -1 };
            }
            if dx.abs() < reach && dy.abs() < t.fighter_height && facing_them && !busy {
                input.x = 0;
                let heavy = self.rng.below(3) == 0;
                input.light = !heavy && !self.last.light;
                input.heavy = heavy && !self.last.heavy;
            }
            let them_attacking = matches!(other.action, Action::Attacking { .. });
            if them_attacking && dx.abs() < reach + 1.0 && self.rng.below(8) == 0 {
                input.dodge = !self.last.dodge;
            }
            // Blocked by a wall: dig through dirt, or jump over.
            let ahead = world.aim(self.me, Input::default());
            if input.x != 0 && world.arena.get(ahead.0, ahead.1).solid() {
                if self.rng.below(2) == 0 {
                    input.dig = !self.last.dig;
                } else {
                    input.jump = !self.last.jump;
                }
            }
            if dy < -t.fighter_height && me.on_ground {
                // They are above. Under a roof a jump only hits it, so walk
                // out to the nearer open side first.
                match self.way_out(world) {
                    Some(side) => input.x = side,
                    None => input.jump = !self.last.jump,
                }
            }
        }
        self.last = input;
        input
    }

    /// If a solid tile is just above this fighter's head, the direction
    /// (-1 or 1) of the nearer side of that roof whose way is not walled,
    /// or `None` when both are.
    fn way_out(&self, world: &World) -> Option<i8> {
        let t = world.tuning();
        let me = &world.fighters[self.me];
        let half = t.fighter_width / 2.0;
        let (left, right) = (
            (me.pos.x - half).floor() as i32,
            (me.pos.x + half).ceil() as i32 - 1,
        );
        let head = (me.pos.y - t.fighter_height).floor() as i32;
        let solid = |x: i32, y: i32| world.arena.get(x, y).solid();
        let (x, roof) = (head - ROOF_LOOK..head)
            .rev()
            .find_map(|y| (left..=right).find(|&x| solid(x, y)).map(|x| (x, y)))?;
        // The roof's ends on that row, and how far to walk past each.
        let (mut l, mut r) = (x, x);
        while solid(l - 1, roof) && x - l < ROOF_SPAN {
            l -= 1;
        }
        while solid(r + 1, roof) && r - x < ROOF_SPAN {
            r += 1;
        }
        let go_left = me.pos.x + half - l as f32;
        let go_right = (r + 1) as f32 - (me.pos.x - half);
        // A side is walled when a solid tile stands in the body's rows on
        // the walk to the column just past that end; a placed block can do
        // that. An empty range means the body already stands in that column.
        let feet = (me.pos.y - 0.01).floor() as i32;
        let walled = |xs: std::ops::RangeInclusive<i32>| {
            xs.into_iter().any(|x| (head..=feet).any(|y| solid(x, y)))
        };
        let left_open = !walled(l - 1..=left - 1);
        let right_open = !walled(right + 1..=r + 1);
        match (left_open, right_open) {
            (true, true) => Some(if go_left <= go_right { -1 } else { 1 }),
            (true, false) => Some(-1),
            (false, true) => Some(1),
            (false, false) => None,
        }
    }
}

/// How many tiles above its head a bot looks for a roof.
const ROOF_LOOK: i32 = 3;
/// How far along a roof a bot looks for its end.
const ROOF_SPAN: i32 = 12;
