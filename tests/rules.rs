//! Headless rule tests. They load the real data files, so a tuning or map
//! change that breaks a rule fails here.

use std::path::Path;

use driftlight::{
    Action, Arena, Bot, Event, Input, Outcome, TICKS_PER_SECOND, Tile, Tuning, Vec2, World,
    load_data,
};

fn data() -> (Tuning, Arena) {
    load_data(Path::new(env!("CARGO_MANIFEST_DIR"))).expect("data/ must load")
}

fn world() -> World {
    let (t, a) = data();
    World::new(t, a)
}

/// A flat test arena: stone floor on row 6, a dirt tile at (3, 5).
fn flat() -> World {
    let (t, _) = data();
    let map = "\
................
................
................
................
................
...#.1......2...
================
";
    World::new(t, Arena::parse(map).expect("test map"))
}

fn idle() -> [Input; 2] {
    [Input::default(); 2]
}

fn settle(w: &mut World) {
    for _ in 0..120 {
        w.step(idle());
    }
}

fn play(seed: u64, ticks: u64) -> World {
    let mut w = world();
    let mut bots = [Bot::new(0, seed), Bot::new(1, seed + 1)];
    for _ in 0..ticks {
        let inputs = [bots[0].think(&w), bots[1].think(&w)];
        w.step(inputs);
    }
    w
}

#[test]
fn data_files_load() {
    let (t, a) = data();
    assert_eq!(a.spawns.len(), 2);
    assert!(t.max_knockback < 1.0 && t.max_fall < 1.0);
}

#[test]
fn same_inputs_replay_exactly() {
    let a = play(7, 4_000);
    let b = play(7, 4_000);
    assert_eq!(a, b);
    assert_eq!(a.fingerprint(), b.fingerprint());
    assert_ne!(play(8, 4_000).fingerprint(), a.fingerprint());
}

#[test]
fn fighters_land_on_the_floor_and_stay_there() {
    let mut w = flat();
    settle(&mut w);
    for f in &w.fighters {
        assert!(f.on_ground);
        assert_eq!(f.pos.y, 6.0, "feet rest exactly on the floor's top");
    }
    let before = w.clone();
    w.step(idle());
    assert_eq!(w.fighters, before.fighters, "standing still is stable");
}

#[test]
fn jumps_are_limited_until_landing() {
    let mut w = flat();
    settle(&mut w);
    let jumps = w.tuning().jumps as u32;
    let press = Input {
        jump: true,
        ..Input::default()
    };
    for n in 1..=jumps + 1 {
        w.step([press, Input::default()]);
        let expected = n.min(jumps);
        assert_eq!(w.fighters[0].jumps_used, expected);
        w.step(idle()); // release
    }
    for _ in 0..240 {
        w.step(idle());
    }
    assert!(w.fighters[0].on_ground);
    assert_eq!(w.fighters[0].jumps_used, 0);
}

#[test]
fn walls_stop_movement() {
    let mut w = flat();
    settle(&mut w);
    let right = Input {
        x: 1,
        ..Input::default()
    };
    let left = Input {
        x: -1,
        ..Input::default()
    };
    // Fighter 1 walks left into the dirt tile at column 3.
    for _ in 0..200 {
        w.step([left, Input::default()]);
    }
    let half = w.tuning().fighter_width / 2.0;
    assert_eq!(w.fighters[0].pos.x, 4.0 + half);
    // Fighter 2 walks right off the edge and falls.
    for _ in 0..200 {
        w.step([Input::default(), right]);
    }
    assert!(!w.in_play(1) || w.fighters[1].pos.y > 6.0);
}

/// Puts the fighters `gap` tiles apart on the flat arena, 1 facing 2.
fn face_off(gap: f32, damage: f32) -> World {
    let mut w = flat();
    settle(&mut w);
    let width = w.tuning().fighter_width;
    w.fighters[0].pos = Vec2::new(6.0, 6.0);
    w.fighters[0].facing = 1;
    w.fighters[1].pos = Vec2::new(6.0 + width + gap, 6.0);
    w.fighters[1].damage = damage;
    w
}

fn swing(w: &mut World, light: bool) -> Option<f32> {
    let press = Input {
        light,
        heavy: !light,
        ..Input::default()
    };
    w.step([press, Input::default()]);
    for _ in 0..60 {
        if let Some(Event::Hit { speed, .. }) = w.events.first() {
            return Some(*speed);
        }
        w.step(idle());
    }
    None
}

#[test]
fn light_attack_hits_once_and_adds_damage() {
    let mut w = face_off(0.3, 0.0);
    let t = w.tuning().clone();
    assert!(swing(&mut w, true).is_some());
    assert_eq!(w.fighters[1].damage, t.light_damage);
    assert!(w.fighters[1].hitstun > 0);
    for _ in 0..60 {
        w.step(idle());
    }
    assert_eq!(w.fighters[1].damage, t.light_damage, "one attack hits once");
}

#[test]
fn out_of_reach_misses() {
    let reach = world().tuning().light_reach;
    let mut w = face_off(reach + 0.2, 0.0);
    assert_eq!(swing(&mut w, true), None);
    assert_eq!(w.fighters[1].damage, 0.0);
}

#[test]
fn knockback_grows_with_damage() {
    let low = swing(&mut face_off(0.3, 0.0), false).expect("hit at 0%");
    let high = swing(&mut face_off(0.3, 80.0), false).expect("hit at 80%");
    assert!(
        high > low * 2.0,
        "80% should launch much further: {low} vs {high}"
    );
}

#[test]
fn dodging_avoids_hits() {
    let mut w = face_off(0.3, 0.0);
    let dodge = Input {
        dodge: true,
        ..Input::default()
    };
    let light = Input {
        light: true,
        ..Input::default()
    };
    w.step([light, dodge]);
    for _ in 0..20 {
        w.step(idle());
    }
    assert_eq!(w.fighters[1].damage, 0.0);
    assert!(matches!(
        w.fighters[0].action,
        Action::Attacking { .. } | Action::Idle
    ));
}

#[test]
fn knock_out_costs_a_life_and_respawns() {
    let mut w = flat();
    settle(&mut w);
    let stocks = w.fighters[1].stocks;
    w.fighters[1].pos = Vec2::new(-100.0, 3.0);
    w.step(idle());
    assert!(w.events.contains(&Event::KnockedOut(1)));
    assert_eq!(w.fighters[1].stocks, stocks - 1);
    assert!(!w.in_play(1));
    for _ in 0..(w.tuning().respawn_ticks as u32 + 1) {
        w.step(idle());
    }
    assert!(w.in_play(1));
    assert_eq!(w.fighters[1].pos, w.arena.spawns[1]);
    assert_eq!(w.fighters[1].damage, 0.0);
}

#[test]
fn last_life_lost_ends_the_match() {
    let mut w = flat();
    settle(&mut w);
    w.fighters[0].stocks = 1;
    w.fighters[0].pos = Vec2::new(5.0, 500.0);
    w.step(idle());
    assert_eq!(w.outcome, Outcome::Over(Some(1)));
    let before = w.clone();
    w.step(idle());
    assert_eq!(w.fighters, before.fighters, "nothing moves after the end");
}

#[test]
fn dig_takes_dirt_and_place_puts_it_back() {
    let mut w = flat();
    settle(&mut w);
    let half = w.tuning().fighter_width / 2.0;
    w.fighters[0].pos = Vec2::new(4.0 + half, 6.0);
    w.fighters[0].facing = -1;
    let blocks = w.fighters[0].blocks;
    let dig = Input {
        dig: true,
        ..Input::default()
    };
    w.step([dig, Input::default()]);
    assert_eq!(w.arena.get(3, 5), Tile::Empty);
    assert_eq!(w.fighters[0].blocks, blocks + 1);

    // Stone can't be dug.
    let dig_down = Input {
        dig: true,
        down: true,
        ..Input::default()
    };
    for _ in 0..20 {
        w.step(idle());
    }
    w.step([dig_down, Input::default()]);
    assert_eq!(w.arena.get(4, 6), Tile::Stone);

    for _ in 0..20 {
        w.step(idle());
    }
    let place = Input {
        place: true,
        ..Input::default()
    };
    w.step([place, Input::default()]);
    assert_eq!(w.arena.get(3, 5), Tile::Dirt);
    assert_eq!(w.fighters[0].blocks, blocks);
}

#[test]
fn cannot_place_inside_a_fighter_or_without_blocks() {
    let mut w = flat();
    settle(&mut w);
    let width = w.tuning().fighter_width;
    w.fighters[0].pos = Vec2::new(8.0, 6.0);
    w.fighters[0].facing = 1;
    w.fighters[1].pos = Vec2::new(8.0 + width + 0.1, 6.0);
    let place = Input {
        place: true,
        ..Input::default()
    };
    let (x, y) = w.aim(0, Input::default());
    w.step([place, Input::default()]);
    assert_eq!(w.arena.get(x, y), Tile::Empty, "a fighter stands there");

    let mut w = flat();
    settle(&mut w);
    w.fighters[0].blocks = 0;
    let (x, y) = w.aim(0, Input::default());
    w.step([place, Input::default()]);
    assert_eq!(w.arena.get(x, y), Tile::Empty, "no blocks to place");
}

#[test]
fn holding_a_button_acts_once() {
    let mut w = face_off(0.3, 0.0);
    let hold = Input {
        light: true,
        ..Input::default()
    };
    let mut hits = 0;
    for _ in 0..120 {
        w.step([hold, Input::default()]);
        hits += w
            .events
            .iter()
            .filter(|e| matches!(e, Event::Hit { .. }))
            .count();
    }
    assert_eq!(hits, 1);
}

#[test]
fn placing_with_dig_still_held_places_and_never_digs() {
    let mut w = flat();
    settle(&mut w);
    let half = w.tuning().fighter_width / 2.0;
    w.fighters[0].pos = Vec2::new(4.0 + half, 6.0);
    w.fighters[0].facing = -1;
    let hold = Input {
        dig: true,
        ..Input::default()
    };
    w.step([hold, Input::default()]);
    assert_eq!(w.events, [Event::Dug(0, 3, 5)]);
    // Dig stays down long past the cooldown, then place is pressed too.
    for _ in 0..60 {
        w.step([hold, Input::default()]);
        assert!(w.events.is_empty(), "{:?}", w.events);
    }
    let blocks = w.fighters[0].blocks;
    w.step([
        Input {
            place: true,
            ..hold
        },
        Input::default(),
    ]);
    assert_eq!(w.events, [Event::Placed(0, 3, 5)]);
    assert_eq!(w.fighters[0].blocks, blocks - 1);
    // The other way round: place stays down, a new press of dig digs.
    let hold = Input {
        place: true,
        ..Input::default()
    };
    for _ in 0..60 {
        w.step([hold, Input::default()]);
        assert!(w.events.is_empty(), "{:?}", w.events);
    }
    w.step([Input { dig: true, ..hold }, Input::default()]);
    assert_eq!(w.events, [Event::Dug(0, 3, 5)]);
}

#[test]
fn dig_wins_when_both_build_buttons_go_down_together() {
    let mut w = flat();
    settle(&mut w);
    let half = w.tuning().fighter_width / 2.0;
    w.fighters[0].pos = Vec2::new(4.0 + half, 6.0);
    w.fighters[0].facing = -1;
    let both = Input {
        dig: true,
        place: true,
        ..Input::default()
    };
    w.step([both, Input::default()]);
    assert_eq!(w.events, [Event::Dug(0, 3, 5)]);
    // Held on, neither repeats, though there is room to place now.
    for _ in 0..60 {
        w.step([both, Input::default()]);
        assert!(w.events.is_empty(), "{:?}", w.events);
    }
}

#[test]
fn bots_finish_a_match() {
    // Core-loop smoke test: bots fight to a result on the real arena,
    // hitting and digging on the way. Several matches, so the test does
    // not hang on one seed happening to dig.
    let limit = 300 * u64::from(TICKS_PER_SECOND);
    let (mut hits, mut digs) = (0, 0);
    for seed in [1, 3, 5, 7] {
        let mut w = world();
        let mut bots = [Bot::new(0, seed), Bot::new(1, seed + 1)];
        while w.outcome == Outcome::Playing && w.tick < limit {
            let inputs = [bots[0].think(&w), bots[1].think(&w)];
            w.step(inputs);
            hits += w
                .events
                .iter()
                .filter(|e| matches!(e, Event::Hit { .. }))
                .count();
            digs += w
                .events
                .iter()
                .filter(|e| matches!(e, Event::Dug(..)))
                .count();
        }
        assert!(
            matches!(w.outcome, Outcome::Over(Some(_))),
            "seed {seed}: {:?}",
            w.outcome
        );
    }
    assert!(hits > 40 && digs > 0, "{hits} hits, {digs} digs");
}

#[test]
fn bad_data_is_rejected_with_a_reason() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let good = std::fs::read_to_string(root.join("data/tuning.toml")).unwrap();
    let cases = [
        (
            good.replace("gravity = 0.018", "gravity = heavy"),
            "not a number",
        ),
        (good.replace("jumps = 2\n", ""), "missing `jumps`"),
        (format!("{good}\nwobble = 1\n"), "unknown key `wobble`"),
        (format!("{good}\njumps = 3\n"), "set twice"),
        (
            good.replace("max_fall = 0.45", "max_fall = 2"),
            "must be from",
        ),
        (good.replace("stocks = 3", "stocks = inf"), "finite"),
        (
            good.replace("start_blocks = 4", "start_blocks = 21"),
            "more than `max_blocks`",
        ),
    ];
    let full = good.replace("start_blocks = 4", "start_blocks = 20");
    assert_eq!(Tuning::parse(&full).unwrap().start_blocks, 20.0);
    for (text, want) in cases {
        let err = Tuning::parse(&text).expect_err(want).to_string();
        assert!(err.contains(want), "expected `{want}` in `{err}`");
    }
    let maps = [
        ("", "empty"),
        ("..1\n.2\n", "wide"),
        ("1.x2\n", "unknown tile"),
        ("1..\n...\n", "no spawn `2`"),
        ("1.1.2\n", "twice"),
    ];
    for (map, want) in maps {
        let err = Arena::parse(map).expect_err(want).to_string();
        assert!(err.contains(want), "expected `{want}` in `{err}`");
    }
}

#[test]
fn fingerprint_covers_hidden_state() {
    // Replays compare fingerprints, so state that moves nothing yet must
    // still change it, or two runs can drift apart unseen.
    let mut w = world();
    settle(&mut w);
    let base = w.fingerprint();
    let changes: [fn(&mut World); 9] = [
        |w| w.fighters[0].facing = -w.fighters[0].facing,
        |w| w.fighters[0].invulnerable += 1,
        |w| w.fighters[1].dodge_cooldown += 1,
        |w| w.fighters[1].build_cooldown += 1,
        |w| w.fighters[0].on_ground = !w.fighters[0].on_ground,
        |w| w.fighters[0].action = Action::Dodging { tick: 3 },
        |w| w.fighters[1].last_input.dig = true,
        |w| w.fighters[1].out = true,
        |w| w.outcome = Outcome::Over(Some(0)),
    ];
    for (n, change) in changes.iter().enumerate() {
        let mut c = w.clone();
        change(&mut c);
        assert_ne!(c.fingerprint(), base, "change {n} must show");
    }
}

#[test]
fn a_fighter_pushed_against_a_wall_still_falls() {
    // Stone walls at columns 7 and 20, floor on row 9. Each fighter starts
    // in the air beside a wall, walks into it, then lets go. Snapping to a
    // wall must leave the body touching it, not overlapping it by a
    // rounding error, or every later fall "hits" the wall and stops.
    let (t, _) = data();
    let map = "\
..1.....................2...
.......=............=.......
.......=............=.......
.......=............=.......
.......=............=.......
.......=............=.......
.......=............=.......
.......=............=.......
.......=............=.......
============================
";
    let mut w = World::new(t, Arena::parse(map).expect("test map"));
    w.fighters[0].pos = Vec2::new(9.5, 3.0);
    w.fighters[1].pos = Vec2::new(18.5, 3.0);
    let toward = [
        Input {
            x: -1,
            ..Input::default()
        },
        Input {
            x: 1,
            ..Input::default()
        },
    ];
    for _ in 0..30 {
        w.step(toward);
    }
    for _ in 0..120 {
        w.step(idle());
    }
    for i in 0..2 {
        let (min, max) = w.body(i);
        assert!(
            !w.arena.solid_in(min, max),
            "fighter {} overlaps a wall at {:?}",
            i + 1,
            w.fighters[i].pos
        );
        assert_eq!(
            w.fighters[i].pos.y,
            9.0,
            "fighter {} hangs on the wall at {:?}",
            i + 1,
            w.fighters[i].pos
        );
    }
}

#[test]
fn holding_a_button_never_repeats_it() {
    // With nobody in reach, a held attack button must start one swing,
    // and a held jump one jump: the action needs a new press to repeat.
    let mut w = flat();
    settle(&mut w);
    let hold = Input {
        light: true,
        jump: true,
        ..Input::default()
    };
    let mut swings = 0;
    let mut jumps = 0;
    for _ in 0..240 {
        let before = w.fighters[0].clone();
        w.step([hold, Input::default()]);
        let f = &w.fighters[0];
        if matches!(f.action, Action::Attacking { tick: 0, .. }) {
            swings += 1;
        }
        if f.jumps_used > before.jumps_used {
            jumps += 1;
        }
    }
    assert_eq!(swings, 1, "a held light attack swung {swings} times");
    assert_eq!(jumps, 1, "a held jump jumped {jumps} times");
}

#[test]
fn a_fighter_never_comes_back_inside_a_block() {
    // While fighter 2 waits to respawn, fighter 1 stands beside the empty
    // spawn and places a block where fighter 2's body will appear.
    let mut w = flat();
    settle(&mut w);
    w.fighters[1].pos = Vec2::new(-100.0, 3.0);
    w.step(idle());
    assert!(!w.in_play(1));
    let spawn = w.arena.spawns[1];
    w.fighters[0].pos = Vec2::new(spawn.x - 1.0, spawn.y);
    w.fighters[0].facing = 1;
    let place = Input {
        place: true,
        ..Input::default()
    };
    w.step([place, Input::default()]);
    for _ in 0..(w.tuning().respawn_ticks as u32 + 1) {
        w.step(idle());
    }
    assert!(w.in_play(1));
    let (min, max) = w.body(1);
    assert!(
        !w.arena.solid_in(min, max),
        "fighter 2 came back inside a block at {:?}",
        w.fighters[1].pos
    );
}

#[test]
fn a_block_placed_on_a_spawn_is_refused_and_never_lost() {
    // Same setup: fighter 2 is away, fighter 1 aims at fighter 2's spawn.
    // The placement must be refused outright: the block stays carried and
    // the dirt count does not change when fighter 2 comes back. (Clearing
    // the dirt on respawn instead destroyed a block: dirt plus carried
    // blocks must never change in a match.)
    let mut w = flat();
    settle(&mut w);
    let dirt = |w: &World| {
        let mut n = 0;
        for y in 0..w.arena.height() as i32 {
            for x in 0..w.arena.width() as i32 {
                n += u32::from(w.arena.get(x, y) == Tile::Dirt);
            }
        }
        n
    };
    let total = |w: &World| dirt(w) + w.fighters[0].blocks + w.fighters[1].blocks;
    let start = total(&w);
    w.fighters[1].pos = Vec2::new(-100.0, 3.0);
    w.step(idle());
    let spawn = w.arena.spawns[1];
    w.fighters[0].pos = Vec2::new(spawn.x - 1.0, spawn.y);
    w.fighters[0].facing = 1;
    let carried = w.fighters[0].blocks;
    let place = Input {
        place: true,
        ..Input::default()
    };
    w.step([place, Input::default()]);
    assert_eq!(w.fighters[0].blocks, carried, "a block went onto a spawn");
    assert!(
        !w.events.iter().any(|e| matches!(e, Event::Placed(..))),
        "{:?}",
        w.events
    );
    for _ in 0..(w.tuning().respawn_ticks as u32 + 1) {
        w.step(idle());
    }
    assert!(w.in_play(1));
    assert_eq!(total(&w), start, "dirt plus carried blocks changed");
}

/// Ticks until the bot playing fighter 0 lands a hit on a fighter that
/// stands still, starting from `place`; `None` if it never does in `secs`.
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
fn a_bot_under_a_platform_goes_round_it_to_reach_its_target() {
    // Playtest stalls: the bot stood under the left platform jumping into
    // its underside while the other fighter stood on top, for the whole match.
    let hit = bot_hits_a_still_target(
        |w| {
            w.fighters[0].pos = Vec2::new(8.5, 9.0);
            w.fighters[1].pos = Vec2::new(8.5, 5.0);
        },
        20,
    );
    assert!(hit.is_some(), "the bot never reached a fighter above it");
}

#[test]
fn a_bot_standing_on_its_target_turns_round_and_attacks() {
    // Playtest stalls: two bots stood almost on top of each other, both
    // facing away, and neither ever attacked.
    let hit = bot_hits_a_still_target(
        |w| {
            w.fighters[0].pos = Vec2::new(15.0, 9.0);
            w.fighters[0].facing = 1;
            w.fighters[1].pos = Vec2::new(14.9, 9.0);
            w.fighters[1].facing = -1;
        },
        5,
    );
    assert!(hit.is_some(), "the bot never turned to its target");
}
