//! Test from the independent review of PR #22 (AgentEvals #182), re-committed
//! by the fix author. Fails if the left check reaches one column further
//! (l - 2), which no other test catches.

use std::path::Path;

use driftlight::{Bot, Event, Input, TICKS_PER_SECOND, Tile, Vec2, World, load_data};

#[test]
fn review22_a_left_gap_with_the_right_walled_still_gets_out_left() {
    // Wall at column 5 (one past the gap at column 6) and the right way
    // out walled at column 11. Only the left gap leads out; counting
    // column 5 would call both sides walled, and the bot jumps into the
    // roof all match.
    let (t, a) = load_data(Path::new(env!("CARGO_MANIFEST_DIR"))).expect("data/ must load");
    let mut w = World::new(t, a);
    for (x, y) in [(5, 7), (5, 8), (11, 7), (11, 8)] {
        w.arena.set(x, y, Tile::Dirt);
    }
    w.fighters[0].pos = Vec2::new(8.5, 9.0);
    w.fighters[1].pos = Vec2::new(8.5, 5.0);
    let mut bot = Bot::new(0, 7);
    let mut hit = false;
    while !hit && w.tick < 30 * u64::from(TICKS_PER_SECOND) {
        let input = bot.think(&w);
        w.step([input, Input::default()]);
        hit = w
            .events
            .iter()
            .any(|e| matches!(e, Event::Hit { attacker: 0, .. }));
    }
    assert!(hit, "bot never got out through the left gap");
}
