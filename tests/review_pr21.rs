//! Tests from the independent review of PR #21 (AgentEvals #179), re-committed
//! by the fix author. The first two failed on #21's head (b85cf67); the first
//! passed before #21, so #21 had made that case worse.

use std::path::Path;

use driftlight::{Bot, Event, Input, TICKS_PER_SECOND, Tile, Vec2, World, load_data};

fn world() -> World {
    let (t, a) = load_data(Path::new(env!("CARGO_MANIFEST_DIR"))).expect("data/ must load");
    World::new(t, a)
}

/// Fighter 0 (the bot) starts under the platform at columns 7-10, row 5;
/// fighter 1 stands still on top of it. Blocks go in the body's rows 7-8.
fn bot_hits(blocks: &[(i32, i32)], x: f32) -> Option<u64> {
    let mut w = world();
    for &(bx, by) in blocks {
        w.arena.set(bx, by, Tile::Dirt);
    }
    w.fighters[0].pos = Vec2::new(x, 9.0);
    w.fighters[1].pos = Vec2::new(8.5, 5.0);
    let mut bot = Bot::new(0, 7);
    while w.tick < 30 * u64::from(TICKS_PER_SECOND) {
        let input = bot.think(&w);
        w.step([input, Input::default()]);
        if w.events
            .iter()
            .any(|e| matches!(e, Event::Hit { attacker: 0, .. }))
        {
            return Some(w.tick);
        }
    }
    None
}

#[test]
fn review21_a_wall_one_tile_past_the_roof_end_does_not_wall_that_side() {
    // Column 6, just past the roof's left end, is open and the 0.8-wide
    // body fits in it; the wall is at column 5. Once the body's left edge
    // enters column 6, `way_out` checks column 5 instead, calls the left
    // walled, turns right, and turns back: 30 s of turning, no hit.
    // main walks out and hits in under a second.
    for x in [8.5, 7.45] {
        assert!(
            bot_hits(&[(5, 7), (5, 8)], x).is_some(),
            "bot at {x} turned back and forth under the roof"
        );
    }
}

#[test]
fn review21_the_far_side_counts_only_up_to_just_past_its_end() {
    // Left walled at column 6; on the right the wall is at column 12, one
    // past column 11, where the body fits. The bot should walk right.
    assert!(
        bot_hits(&[(6, 7), (6, 8), (12, 7), (12, 8)], 8.5).is_some(),
        "bot turned back and forth instead of walking out right"
    );
}

#[test]
fn review21_a_head_high_block_walls_that_side() {
    // A block at head height only (row 7) still stops the body. Guards the
    // check of every body row: checking the feet row alone misses it.
    assert!(
        bot_hits(&[(6, 7)], 8.5).is_some(),
        "bot pinned under a head-high block"
    );
}

/// The bot's walking direction on each of its first `ticks` ticks after
/// the first, when it has landed.
fn first_steps(blocks: &[(i32, i32)], x: f32, ticks: u32) -> Vec<i8> {
    let mut w = world();
    for &(bx, by) in blocks {
        w.arena.set(bx, by, Tile::Dirt);
    }
    w.fighters[0].pos = Vec2::new(x, 9.0);
    w.fighters[1].pos = Vec2::new(8.5, 5.0);
    let mut bot = Bot::new(0, 7);
    (0..=ticks)
        .map(|_| {
            let input = bot.think(&w);
            w.step([input, Input::default()]);
            input.x
        })
        .skip(1)
        .collect()
}

#[test]
fn review21_a_walled_near_right_side_sends_the_bot_left() {
    // Mirror of the #20 review test: at x 9.6 the right end is nearer, and
    // a block at column 11 walls it. Guards the (left open, right walled)
    // arm, which no test covered: swapping it to walk right failed nothing.
    let steps = first_steps(&[(11, 7), (11, 8)], 9.6, 10);
    assert!(steps.iter().all(|&s| s == -1), "walked {steps:?}");
}

#[test]
fn review21_a_foot_high_block_walls_that_side() {
    // A block in the feet row only (row 8) walls the left side, so the bot
    // walks right at once. Guards the check of every body row: checking
    // the head row alone missed it.
    let steps = first_steps(&[(6, 8)], 8.5, 10);
    assert!(steps.iter().all(|&s| s == 1), "walked {steps:?}");
}
