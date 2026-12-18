//! Independent review of PR #20 (bots stop stalling under platforms).
//! Re-committed by the fix author from the review record (AgentEvals #169);
//! it failed on #20's head (7f0747f) and on main after #20.

use std::path::Path;

use driftlight::{Bot, Event, Input, TICKS_PER_SECOND, Tile, Vec2, World, load_data};

fn world() -> World {
    let (t, a) = load_data(Path::new(env!("CARGO_MANIFEST_DIR"))).expect("data/ must load");
    World::new(t, a)
}

/// Ticks until the bot playing fighter 0 hits a fighter that stands still.
fn bot_hits_a_still_target(place: impl Fn(&mut World), secs: u64) -> Option<u64> {
    let mut w = world();
    place(&mut w);
    let mut bot = Bot::new(0, 7);
    while w.tick < secs * u64::from(TICKS_PER_SECOND) {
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
fn review20_a_bot_whose_nearer_way_out_is_walled_tries_the_other_side() {
    // `way_out` always picks the nearer end of the roof. With a block at
    // floor level on that side (a player can place one), the bot pushes
    // into it for the whole match: 30 s, no hit. On main it jumped into
    // the roof instead, so this stall is old, but the new code still
    // leaves it. The far side is open.
    let hit = bot_hits_a_still_target(
        |w| {
            w.arena.set(6, 8, Tile::Dirt);
            w.arena.set(6, 7, Tile::Dirt);
            w.fighters[0].pos = Vec2::new(8.5, 9.0);
            w.fighters[1].pos = Vec2::new(8.5, 5.0);
        },
        30,
    );
    assert!(hit.is_some(), "the bot pinned itself against the wall");
}

#[test]
fn a_bot_walled_on_both_sides_jumps_instead_of_pushing_a_wall() {
    // Both ways out walled: walking either way only pushes into a block,
    // so the bot jumps, as it did before #20. It does not dig.
    let mut w = world();
    w.arena.set(6, 8, Tile::Dirt);
    w.arena.set(6, 7, Tile::Dirt);
    w.arena.set(11, 8, Tile::Dirt);
    w.arena.set(11, 7, Tile::Dirt);
    w.fighters[0].pos = Vec2::new(8.5, 9.0);
    w.fighters[1].pos = Vec2::new(8.5, 5.0);
    let mut bot = Bot::new(0, 7);
    let (mut walked, mut jumped) = (0, 0);
    for _ in 0..TICKS_PER_SECOND {
        let input = bot.think(&w);
        walked += i32::from(input.x != 0);
        jumped += i32::from(input.jump);
        w.step([input, Input::default()]);
    }
    assert!(jumped > 0, "never jumped (walked {walked} ticks)");
    assert!(walked < 10, "pushed into a wall for {walked} ticks");
}
