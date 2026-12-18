//! Independent review of PR #18 (no block goes on a spawn).
//! Reviewer session_01DUMY7sL2vupEsEggbrfSYy. Each test passes on the PR
//! head and fails under a sabotage of `cell_on_spawn` that no PR test
//! caught: the refusal is now the only thing keeping a returning fighter
//! out of a block, so every cell it guards needs a test.

use std::path::Path;

use driftlight::{Arena, Event, Input, Outcome, Tile, Tuning, Vec2, World, load_data};

fn data() -> (Tuning, Arena) {
    load_data(Path::new(env!("CARGO_MANIFEST_DIR"))).expect("data/ must load")
}

/// Same flat arena as tests/rules.rs: stone floor on row 6.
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

fn place() -> Input {
    Input {
        place: true,
        ..Input::default()
    }
}

fn placed(w: &World) -> bool {
    w.events.iter().any(|e| matches!(e, Event::Placed(..)))
}

/// Fighter `away` is knocked out of the arena; fighter `who` is put at
/// `pos` facing right and tries to place with `input`. Returns whether a
/// block was placed and the aimed cell.
fn try_place(who: usize, away: usize, offset: Vec2, input: Input) -> (World, bool, (i32, i32)) {
    let mut w = flat();
    settle(&mut w);
    w.fighters[away].pos = Vec2::new(-100.0, 3.0);
    w.step(idle());
    assert!(!w.in_play(away));
    let spawn = w.arena.spawns[away];
    w.fighters[who].pos = Vec2::new(spawn.x + offset.x, spawn.y + offset.y);
    w.fighters[who].facing = 1;
    let aimed = w.aim(who, input);
    let mut inputs = idle();
    inputs[who] = input;
    w.step(inputs);
    let p = placed(&w);
    (w, p, aimed)
}

#[test]
fn review18_fighter_ones_spawn_is_refused_too() {
    // Sabotage: cell_on_spawn checks only spawns[1] (`.skip(1)`). The PR
    // test only aims at fighter 2's spawn.
    let (w, p, aimed) = try_place(1, 0, Vec2::new(-1.0, 0.0), place());
    let spawn = w.arena.spawns[0];
    assert_eq!(
        aimed.0,
        spawn.x.floor() as i32,
        "test aims at the spawn column"
    );
    assert!(!p, "a block went onto fighter 1's spawn at {aimed:?}");
}

#[test]
fn review18_head_row_of_a_spawn_is_refused() {
    // Sabotage: cell_on_spawn covers only the feet row. The PR test aims
    // beside at ground level, which only reaches the feet row; a fighter
    // one tile up reaches the head row.
    let (w, p, aimed) = try_place(0, 1, Vec2::new(-1.0, -1.0), place());
    let spawn = w.arena.spawns[1];
    assert_eq!(
        aimed,
        (spawn.x.floor() as i32, spawn.y as i32 - 2),
        "test aims at the head row of the spawn"
    );
    assert!(!p, "a block went into the head row of a spawn");
}

#[test]
fn review18_cells_beside_and_above_a_spawn_can_still_take_a_block() {
    // Sabotage: the refused area grows by one column or one row. No PR
    // test or replay notices; play would lose building room silently.
    let (w, p, aimed) = try_place(0, 1, Vec2::new(-2.0, 0.0), place());
    let spawn = w.arena.spawns[1];
    assert_eq!(
        aimed.0,
        spawn.x.floor() as i32 - 1,
        "aims one column left of the spawn"
    );
    assert!(p, "a block next to a spawn was refused at {aimed:?}");
    let up = Input {
        up: true,
        ..place()
    };
    let (w, p, aimed) = try_place(0, 1, Vec2::new(0.0, 0.0), up);
    assert_eq!(
        aimed,
        (spawn.x.floor() as i32, spawn.y as i32 - 3),
        "aims one row above the spawn's head"
    );
    assert!(p, "a block above a spawn's head was refused");
    drop(w);
}

/// A seeded random-input probe on the real arena: dirt plus carried
/// blocks never changes, and no fighter in play is ever inside a block.
#[test]
fn review18_random_inputs_never_lose_a_block_or_trap_a_fighter() {
    let mut seed: u64 = 0x5eed_0018;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let total = |w: &World| {
        let mut n = 0u32;
        for y in 0..w.arena.height() as i32 {
            for x in 0..w.arena.width() as i32 {
                n += u32::from(w.arena.get(x, y) == Tile::Dirt);
            }
        }
        n + w.fighters[0].blocks + w.fighters[1].blocks
    };
    for m in 0..150 {
        let (t, a) = data();
        let mut w = World::new(t, a);
        let start = total(&w);
        for tick in 0..2400 {
            let mut inputs = idle();
            for inp in &mut inputs {
                let r = next();
                inp.x = [-1, 0, 1][(r % 3) as usize];
                inp.up = r & 8 != 0 && r & 16 != 0;
                inp.down = r & 32 != 0 && r & 64 != 0;
                inp.jump = r & 128 != 0 && r & 256 != 0;
                inp.light = r & 512 != 0 && r & 1024 != 0 && r & 2048 != 0;
                inp.heavy = r & 4096 != 0 && r & 8192 != 0 && r & 16384 != 0;
                inp.dodge = (r >> 15) % 40 == 0;
                inp.dig = (r >> 21) % 6 == 0;
                inp.place = (r >> 25) % 4 == 0;
            }
            w.step(inputs);
            assert_eq!(
                total(&w),
                start,
                "match {m} tick {tick}: a block was lost or made"
            );
            for i in 0..2 {
                if w.in_play(i) {
                    let (min, max) = w.body(i);
                    assert!(
                        !w.arena.solid_in(min, max),
                        "match {m} tick {tick}: fighter {i} inside a block at {:?}",
                        w.fighters[i].pos
                    );
                }
            }
            if w.outcome != Outcome::Playing {
                break;
            }
        }
    }
}
