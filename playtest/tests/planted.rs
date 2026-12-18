//! Each check is proven against a planted bug: the harness must catch it,
//! say what it was and where, and pass the real rules.

use std::path::Path;

use driftlight::{Arena, Input, Outcome, Tile, Tuning, Vec2, World, load_data};
use playtest::matches::{MatchSpec, Policy, play, play_with};
use playtest::report::{Matchup, Report, wilson};
use playtest::{Config, Kind, checks, replay};

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
}

fn data() -> (Tuning, Arena) {
    load_data(root()).expect("data/ must load")
}

fn spec(seed: u64) -> MatchSpec {
    MatchSpec {
        seed,
        policies: [Policy::Mixed; 2],
        max_ticks: 3_000,
    }
}

/// A world a few ticks in, and the tick after it.
fn pair() -> (World, World, u64) {
    let (t, a) = data();
    let mut w = World::new(t, a);
    for _ in 0..90 {
        w.step([Input::default(); 2]);
    }
    let m = checks::material(&w);
    let mut next = w.clone();
    next.step([Input::default(); 2]);
    (w, next, m)
}

#[test]
fn the_real_rules_pass_every_check() {
    let (t, a) = data();
    for seed in 1..=6 {
        let r = play(&t, &a, &spec(seed));
        assert!(r.issues.is_empty(), "seed {seed}: {:?}", r.issues);
        assert!(r.ticks > 0);
    }
}

#[test]
fn a_sound_tick_passes() {
    let (prev, now, m) = pair();
    assert_eq!(checks::check(&prev, &now, m), Vec::<String>::new());
}

#[test]
fn not_a_number_is_caught() {
    let (prev, mut now, m) = pair();
    now.fighters[0].pos.x = f32::NAN;
    let found = checks::check(&prev, &now, m);
    assert!(
        found
            .iter()
            .any(|s| s.contains("player 1") && s.contains("finite")),
        "{found:?}"
    );
}

#[test]
fn tunnelling_speed_is_caught() {
    let (prev, mut now, m) = pair();
    now.fighters[1].vel = Vec2::new(0.0, 1.2);
    let found = checks::check(&prev, &now, m);
    assert!(
        found
            .iter()
            .any(|s| s.contains("player 2") && s.contains("pass through")),
        "{found:?}"
    );
}

#[test]
fn a_body_inside_a_wall_is_caught() {
    let (prev, mut now, m) = pair();
    // Sink player 1 half a tile into the floor it stands on.
    now.fighters[0].pos.y += 0.5;
    let found = checks::check(&prev, &now, m);
    assert!(
        found.iter().any(|s| s.contains("inside a solid tile")),
        "{found:?}"
    );
}

#[test]
fn standing_on_the_floor_is_not_inside_it() {
    let (prev, now, m) = pair();
    assert!(
        now.fighters[0].on_ground,
        "the setup must stand on the floor"
    );
    assert!(checks::check(&prev, &now, m).is_empty());
}

#[test]
fn made_or_lost_blocks_are_caught() {
    let (prev, mut now, m) = pair();
    now.fighters[0].blocks += 1;
    let found = checks::check(&prev, &now, m);
    assert!(
        found.iter().any(|s| s.contains("made or lost")),
        "{found:?}"
    );
    let (prev, mut now, m) = pair();
    let (x, y) = (0..now.arena.width() as i32)
        .flat_map(|x| (0..now.arena.height() as i32).map(move |y| (x, y)))
        .find(|&(x, y)| now.arena.get(x, y) == Tile::Dirt)
        .expect("the arena has dirt");
    now.arena.set(x, y, Tile::Empty);
    assert!(
        checks::check(&prev, &now, m)
            .iter()
            .any(|s| s.contains("made or lost"))
    );
}

#[test]
fn bookkeeping_errors_are_caught() {
    let (prev, mut now, m) = pair();
    now.fighters[1].stocks = prev.fighters[1].stocks + 1;
    now.fighters[0].damage = -3.0;
    now.tick += 1;
    let found = checks::check(&prev, &now, m);
    for want in ["lives went up", "below zero", "tick went from"] {
        assert!(found.iter().any(|s| s.contains(want)), "{want}: {found:?}");
    }
    let (prev, mut now, m) = pair();
    now.fighters[0].out = true;
    now.fighters[0].stocks = 0;
    let found = checks::check(&prev, &now, m);
    assert!(
        found.iter().any(|s| s.contains("match goes on")),
        "{found:?}"
    );
}

#[test]
fn limits_and_out_flags_are_caught() {
    // Each remaining check of `checks::check` must catch its own planted bug.
    type Plant = fn(&mut World);
    let cases: [(Plant, &str); 4] = [
        (
            |w| w.fighters[0].stocks = w.tuning().stocks as u32 + 1,
            "more than the",
        ),
        (
            |w| w.fighters[1].blocks = w.tuning().max_blocks as u32 + 1,
            "the limit is",
        ),
        (|w| w.fighters[0].out = true, "out is true with"),
        (|w| w.outcome = Outcome::Over(Some(0)), "nobody is out"),
    ];
    for (plant, want) in cases {
        let (mut prev, mut now, m) = pair();
        // Raise the tick before's lives too, so only the planted check fires.
        plant(&mut now);
        prev.fighters[0].stocks = prev.fighters[0].stocks.max(now.fighters[0].stocks);
        let found = checks::check(&prev, &now, m);
        assert!(found.iter().any(|s| s.contains(want)), "{want}: {found:?}");
    }
}

#[test]
fn physics_failures_stop_the_match_and_name_the_tick() {
    let (t, a) = data();
    let r = play_with(&t, &a, &spec(1), |w, i| {
        w.step(i);
        if w.tick == 200 {
            w.fighters[0].vel.y = 2.0;
        }
    });
    assert_eq!(r.issues.len(), 1, "{:?}", r.issues);
    assert_eq!(r.issues[0].kind, Kind::Physics);
    assert_eq!(r.issues[0].tick, 200);
    assert!(r.issues[0].source.contains("seed 1"));
    assert_eq!(r.ticks, 200, "a broken match stops at the broken tick");
}

#[test]
fn a_panic_is_reported_as_a_crash() {
    let (t, a) = data();
    let r = play_with(&t, &a, &spec(2), |w, i| {
        if w.tick == 150 {
            panic!("planted panic");
        }
        w.step(i);
    });
    assert_eq!(r.issues.len(), 1, "{:?}", r.issues);
    assert_eq!(r.issues[0].kind, Kind::Crash);
    assert_eq!(r.issues[0].tick, 150);
    assert!(r.issues[0].detail.contains("planted panic"));
}

#[test]
fn hidden_state_that_drifts_is_a_desync() {
    // A step that quietly changes a cooldown, which moves nothing at once:
    // the match's own inputs, replayed, no longer give the same match.
    let (t, a) = data();
    let r = play_with(&t, &a, &spec(3), |w, i| {
        w.step(i);
        if w.tick == 77 {
            w.fighters[1].dodge_cooldown += 1;
        }
    });
    assert_eq!(r.issues.len(), 1, "{:?}", r.issues);
    assert_eq!(r.issues[0].kind, Kind::Desync);
    assert_eq!(r.issues[0].tick, 77, "found on the tick it drifted");
}

#[test]
fn policies_only_use_their_move() {
    let (t, a) = data();
    for (p, light, heavy) in [
        (Policy::LightOnly, true, false),
        (Policy::HeavyOnly, false, true),
    ] {
        let r = play(
            &t,
            &a,
            &MatchSpec {
                seed: 4,
                policies: [p, Policy::Mixed],
                max_ticks: 3_000,
            },
        );
        let s = r.sides[0];
        assert_eq!(s.light_swings > 0, light, "{p:?}: {s:?}");
        assert_eq!(s.heavy_swings > 0, heavy, "{p:?}: {s:?}");
        assert!(r.issues.is_empty());
    }
}

#[test]
fn wilson_interval_matches_known_values() {
    let (lo, hi) = wilson(8, 10);
    assert!(
        (lo - 0.490).abs() < 0.002 && (hi - 0.943).abs() < 0.002,
        "{lo} {hi}"
    );
    assert_eq!(wilson(0, 0), (0.0, 1.0));
}

#[test]
fn dominance_needs_a_big_and_sure_margin() {
    let m = |wins, losses| Matchup {
        policy: Policy::LightOnly,
        against: Policy::Mixed,
        matches: wins + losses,
        wins,
        losses,
        undecided: 0,
    };
    assert!(m(150, 50).dominant(), "75% of 200 is sure");
    assert!(!m(8, 2).dominant(), "80% of 10 is not sure");
    assert!(!m(110, 90).dominant(), "55% is too small a margin");
    assert!(!m(0, 0).dominant());
}

#[test]
fn a_run_is_deterministic() {
    let (t, a) = data();
    let config = Config {
        matches: 3,
        seed: 9,
        seconds: 40,
    };
    let one = playtest::run(&t, &a, 0, &[], &config);
    let two = playtest::run(&t, &a, 0, &[], &config);
    assert_eq!(one.matches, two.matches);
    assert_eq!(
        one.matches.len(),
        15,
        "3 baseline + 3 mash + 3 per single-move policy"
    );
}

#[test]
fn a_failed_run_fails_and_the_annotation_says_so() {
    let (t, a) = data();
    let mut report = Report::default();
    report.matches.push(play_with(&t, &a, &spec(1), |w, i| {
        w.step(i);
        if w.tick == 10 {
            w.fighters[0].pos.x = f32::INFINITY;
        }
    }));
    assert_eq!(report.result(), "fail");
    let line = report.annotation();
    assert!(
        line.starts_with("::error title=roma.playtest/1::{"),
        "{line}"
    );
    assert!(line.contains("\"physics\":1"), "{line}");
    assert!(
        !line.contains('\n') && !line.contains('%'),
        "one annotation line"
    );
    assert!(report.to_json().contains("\"result\": \"fail\""));
}

// ---------- replays ----------

fn record(seed: u64) -> replay::Replay {
    let (t, a) = data();
    let inputs = playtest::matches::bot_inputs(&t, &a, seed, 2_000);
    let expect = replay::simulate(World::new(t, a), &inputs);
    replay::Replay {
        notes: vec!["test".into()],
        data: 7,
        inputs,
        expect,
    }
}

fn fresh() -> World {
    let (t, a) = data();
    World::new(t, a)
}

#[test]
fn replays_round_trip_through_text() {
    let r = record(11);
    let text = replay::write(&r);
    assert_eq!(replay::parse(&text).expect("parses"), r);
    assert!(replay::verify("x", &r, fresh(), 7).is_none());
}

#[test]
fn every_button_encodes_and_decodes() {
    let all = Input {
        x: -1,
        up: true,
        down: true,
        jump: true,
        light: true,
        heavy: true,
        dodge: true,
        dig: true,
        place: true,
    };
    for i in [
        Input::default(),
        all,
        Input {
            x: 1,
            ..Input::default()
        },
    ] {
        assert_eq!(replay::decode(&replay::encode(i)), Ok(i));
    }
    assert!(replay::decode("LR").is_err());
    assert!(replay::decode("aa").is_err());
    assert!(replay::decode("x").is_err());
}

#[test]
fn a_changed_input_is_found_near_its_tick() {
    // Player 1 holds left for a second from tick 500 instead of what the
    // bot did. (A one-tick change can vanish: a busy fighter ignores it.)
    let mut r = record(12);
    for tick in &mut r.inputs[500..560] {
        tick[0] = Input {
            x: -1,
            ..Input::default()
        };
    }
    let issue = replay::verify("x.replay", &r, fresh(), 7).expect("diverges");
    assert_eq!(issue.kind, Kind::Replay);
    assert_eq!(issue.tick, 540, "first checkpoint after tick 500");
    assert!(
        issue.detail.contains("between tick 480 and 540"),
        "{}",
        issue.detail
    );
    assert!(
        issue.detail.contains("the rules changed"),
        "{}",
        issue.detail
    );
}

#[test]
fn changed_tuning_is_named_as_the_likely_cause() {
    let r = record(13);
    let (mut t, a) = data();
    t.gravity *= 1.5;
    let issue = replay::verify("x.replay", &r, World::new(t, a), 8).expect("diverges");
    assert!(
        issue
            .detail
            .contains("data/tuning.toml or data/arena.txt changed")
    );
    assert!(issue.detail.contains("rerecord playtest/replays/x.replay"));
}

#[test]
fn bad_replay_files_name_the_line() {
    for (text, want) in [
        ("nope", "line 1"),
        ("driftlight-replay 1\nin 0 - -\n", "line 2: tick count"),
        (
            "driftlight-replay 1\nin 1 - -\nwat\n",
            "line 3: unknown line",
        ),
        ("driftlight-replay 1\nin 1 - -\n", "no `end`"),
        (
            "driftlight-replay 1\nin 1 Q -\nend 1 p1 0 hits=0 kos=0 dug=0 placed=0\n",
            "unknown button",
        ),
        (
            "driftlight-replay 1\ncheck 60 0\ncheck 60 0\n",
            "tick order",
        ),
    ] {
        let e = replay::parse(text).expect_err(text);
        assert!(e.contains(want), "{text:?}: {e}");
    }
}

#[test]
fn the_shipped_replays_pass() {
    let files = playtest::read_replays(&root().join("playtest/replays")).expect("readable");
    assert!(files.len() >= 3, "replays are shipped");
    let (t, a) = data();
    let tuning = std::fs::read(root().join("data/tuning.toml")).unwrap();
    let arena = std::fs::read(root().join("data/arena.txt")).unwrap();
    let hash = replay::data_hash(&tuning, &arena);
    let report = playtest::run(
        &t,
        &a,
        hash,
        &files,
        &Config {
            matches: 0,
            ..Config::default()
        },
    );
    assert!(
        report.replay_issues.is_empty(),
        "{:?}",
        report.replay_issues
    );
    let dig = files
        .iter()
        .find(|(n, _)| n == "dig-and-place.replay")
        .expect("present");
    let r = replay::parse(&dig.1).unwrap();
    assert!(
        r.expect.counts[2] > 0 && r.expect.counts[3] > 0,
        "it digs and places"
    );
}

#[test]
fn ended_matches_stay_ended() {
    let (prev, _, m) = pair();
    let mut over = prev;
    over.outcome = Outcome::Over(Some(0));
    over.fighters[1].out = true;
    over.fighters[1].stocks = 0;
    let mut now = over.clone();
    now.outcome = Outcome::Over(Some(1));
    let found = checks::check(&over, &now, m);
    assert!(
        found
            .iter()
            .any(|s| s.contains("changed after the match ended")),
        "{found:?}"
    );
}

/// A bug only placing reaches: every placed block also deletes a dirt tile.
fn place_loses_a_block(w: &mut World, i: [Input; 2]) {
    w.step(i);
    if w.events
        .iter()
        .any(|e| matches!(e, driftlight::Event::Placed(..)))
    {
        'find: for y in 0..w.arena.height() as i32 {
            for x in 0..w.arena.width() as i32 {
                if w.arena.get(x, y) == Tile::Dirt {
                    w.arena.set(x, y, Tile::Empty);
                    break 'find;
                }
            }
        }
    }
}

#[test]
fn mash_matches_reach_what_the_bots_never_press() {
    // The bots never place, so a placing bug passes every bot match; the
    // random-button matches must catch it.
    let (t, a) = data();
    let mash = |seed| MatchSpec {
        seed,
        policies: [Policy::Mash; 2],
        max_ticks: 3_000,
    };
    for seed in 1..=3 {
        let r = play_with(&t, &a, &spec(seed), place_loses_a_block);
        assert!(r.issues.is_empty(), "bots placed after all: {:?}", r.issues);
    }
    let caught = (1..=6).any(|seed| {
        let r = play_with(&t, &a, &mash(seed), place_loses_a_block);
        r.issues
            .iter()
            .any(|i| i.kind == Kind::Physics && i.detail.contains("made or lost"))
    });
    assert!(caught, "mash matches missed a block lost on placing");
    for seed in 1..=3 {
        let r = play(&t, &a, &mash(seed));
        assert!(r.issues.is_empty(), "seed {seed}: {:?}", r.issues);
        let placed: u32 = r.sides.iter().map(|s| s.placed).sum();
        let dug: u32 = r.sides.iter().map(|s| s.dug).sum();
        assert!(
            placed > 0 && dug > 0,
            "seed {seed}: placed {placed}, dug {dug}"
        );
    }
}

#[test]
fn every_run_includes_mash_matches() {
    let specs = playtest::schedule(&Config {
        matches: 5,
        ..Config::default()
    });
    let n = specs
        .iter()
        .filter(|s| s.policies == [Policy::Mash; 2])
        .count();
    assert_eq!(n, 5);
}

// ---------- stalls ----------

/// A report of `n` full-bot matches, the first `stalled` of them cut off
/// before anyone could win.
fn stall_report(n: u64, stalled: u64) -> Report {
    let (t, a) = data();
    let mut report = Report::default();
    for seed in 0..n {
        let mut s = spec(seed);
        if seed < stalled {
            s.max_ticks = 10;
        } else {
            s.max_ticks = 300 * 60;
        }
        report.matches.push(play(&t, &a, &s));
    }
    report
}

#[test]
fn bots_that_surely_stall_fail_the_run() {
    // For 14 merges the bots stalled in a third of matches and it was only
    // a warning, so nobody fixed it. Bots that can't finish can't test.
    let report = stall_report(30, 30);
    assert_eq!(report.result(), "fail");
    assert_eq!(report.failure_counts()["stalls"], 1);
    assert!(report.annotation().starts_with("::error"));
    // A sure stall is a failure, not also a warning (review of #20).
    assert!(report.warnings().iter().all(|w| w.kind != "stalls"));
}

#[test]
fn a_stall_that_may_be_luck_only_warns() {
    let report = stall_report(4, 1);
    assert_eq!(report.failure_counts().get("stalls"), Some(&0));
    assert_ne!(report.result(), "fail");
}

#[test]
fn mash_matches_differ_by_seed() {
    // Review of #19: the world takes no seed, so only the mash buttons make
    // one mash match differ from the next. If they ignore the seed, a run's
    // N mash matches are one match played N times.
    let (t, a) = data();
    let prints: std::collections::BTreeSet<u64> = (1..=4)
        .map(|seed| {
            let spec = MatchSpec {
                seed,
                policies: [Policy::Mash; 2],
                max_ticks: 600,
            };
            play(&t, &a, &spec).fingerprint
        })
        .collect();
    assert_eq!(prints.len(), 4, "mash matches repeat across seeds");
}
