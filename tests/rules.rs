//! Headless rule tests. They load the real tuning file, so a tuning change
//! that breaks a rule fails here.

use std::path::Path;

use driftlight::{Input, Phase, TICKS_PER_SECOND, Tuning, Vec2, World, seek_nearest};

fn tuning() -> Tuning {
    Tuning::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("data/tuning.toml"))
        .expect("data/tuning.toml must load")
}

fn play(seed: u64, ticks: u64) -> World {
    let mut world = World::new(tuning(), seed);
    for _ in 0..ticks {
        let input = seek_nearest(&world);
        world.step(input);
    }
    world
}

#[test]
fn real_tuning_file_loads() {
    let t = tuning();
    assert!(t.light_start > 0.0 && t.light_start <= t.light_max);
}

#[test]
fn same_seed_and_inputs_replay_exactly() {
    let a = play(7, 5_000);
    let b = play(7, 5_000);
    assert_eq!(a, b);
    assert_eq!(a.fingerprint(), b.fingerprint());
}

#[test]
fn different_seeds_give_different_fields() {
    let a = World::new(tuning(), 1);
    let b = World::new(tuning(), 2);
    assert_ne!(a.sparks, b.sparks);
}

#[test]
fn doing_nothing_runs_out_of_light_on_time() {
    let t = tuning();
    let expected_ticks = (t.light_start / t.light_decay * TICKS_PER_SECOND as f32).ceil() as u64;
    let mut world = World::new(t, 3);
    world.sparks.clear();
    while world.phase == Phase::Running {
        world.step(Input::default());
        assert!(world.tick <= expected_ticks + 1, "light lasted too long");
    }
    assert_eq!(world.light, 0.0);
    assert!(world.tick + 1 >= expected_ticks, "light ran out too early");
    let before = world.clone();
    world.step(Input {
        nudge: Vec2::new(1.0, 0.0),
    });
    assert_eq!(world, before, "nothing moves after the run ends");
}

#[test]
fn touching_a_spark_collects_it_and_adds_light() {
    let t = tuning();
    let mut world = World::new(t.clone(), 4);
    world.sparks[0] = world.pos;
    let light_before = world.light;
    world.step(Input::default());
    assert_eq!(world.collected, 1);
    let expected =
        (light_before + t.spark_light).min(t.light_max) - t.light_decay / TICKS_PER_SECOND as f32;
    assert!((world.light - expected).abs() < 1e-4);
    assert_eq!(
        world.sparks.len(),
        t.spark_count as usize,
        "a new spark replaces it"
    );
}

#[test]
fn speed_never_exceeds_max_and_player_stays_inside() {
    let t = tuning();
    let mut world = World::new(t.clone(), 5);
    let edge = t.arena_half_size - t.player_radius;
    for _ in 0..2_000 {
        world.light = t.light_max; // keep the run going
        world.step(Input {
            nudge: Vec2::new(3.0, 1.0),
        });
        assert!(world.vel.length() <= t.max_speed + 1e-3);
        assert!(world.pos.x.abs() <= edge && world.pos.y.abs() <= edge);
    }
}

#[test]
fn seeking_bot_beats_standing_still() {
    // Smoke test of the core loop: chasing sparks must keep you alive
    // longer than ignoring them, or the loop has no point.
    let still_ticks = {
        let mut w = World::new(tuning(), 6);
        while w.phase == Phase::Running {
            w.step(Input::default());
        }
        w.tick
    };
    let bot = play(6, still_ticks * 3);
    assert!(bot.collected > 0, "bot collected nothing");
    assert!(bot.tick > still_ticks, "bot did not outlast standing still");
}

#[test]
fn bad_tuning_is_rejected_with_a_reason() {
    let good =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("data/tuning.toml"))
            .unwrap();
    let cases = [
        (
            good.replace("thrust = 18.0", "thrust = fast"),
            "not a number",
        ),
        (good.replace("drag = 0.6", ""), "missing `drag`"),
        (format!("{good}\nwobble = 1.0\n"), "unknown key `wobble`"),
        (format!("{good}\ndrag = 1.0\n"), "set twice"),
        (
            good.replace("light_start = 10.0", "light_start = 99.0"),
            "light_start",
        ),
        (
            good.replace("spark_count = 12", "spark_count = 1.5"),
            "whole number",
        ),
        (
            good.replace("max_speed = 22.0", "max_speed = inf"),
            "finite",
        ),
    ];
    for (text, want) in cases {
        let err = Tuning::parse(&text).expect_err(want).to_string();
        assert!(err.contains(want), "expected `{want}` in `{err}`");
    }
}
