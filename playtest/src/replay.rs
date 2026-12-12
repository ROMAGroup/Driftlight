//! Recorded matches: the inputs of every tick, and what the match must look
//! like at checkpoints. Plain text, so a change to a replay reads in a diff.
//!
//! ```text
//! driftlight-replay 1
//! # comments start with #
//! data 5f0c6a1e9d3b2a47        # hash of data/tuning.toml and data/arena.txt
//! in 30 R -                    # 30 ticks: player 1 holds right, player 2 nothing
//! in 1 Ra L                    # player 1 right + light, player 2 left
//! check 60 ef228054234e09f3    # fingerprint after tick 60
//! end 2688 p2 ef228054234e09f3 hits=78 kos=4 dug=1 placed=0
//! ```
//!
//! Buttons: `L` `R` (left, right), `U` up, `D` down, `J` jump, `a` light,
//! `h` heavy, `s` dodge, `g` dig, `p` place; `-` for none.

use driftlight::{Event, FIGHTERS, Input, Outcome, World};

use crate::matches::{Issue, Kind};

/// First line of every replay file.
pub const HEADER: &str = "driftlight-replay 1";

/// Ticks between checkpoints when recording.
pub const CHECK_EVERY: u64 = 60;

/// A recorded match.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Replay {
    /// Comment lines, without the `#`, kept when re-recording.
    pub notes: Vec<String>,
    /// Hash of the data files it was recorded with ([`data_hash`]).
    pub data: u64,
    /// Both players' buttons, one entry per tick.
    pub inputs: Vec<[Input; FIGHTERS]>,
    /// What the match looked like when recorded.
    pub expect: Expected,
}

/// What a replay must produce.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Expected {
    /// (tick, fingerprint) checkpoints, in order.
    pub checks: Vec<(u64, u64)>,
    /// Ticks played.
    pub ticks: u64,
    /// `playing`, `p1`, `p2` or `draw`.
    pub outcome: String,
    /// Fingerprint at the end.
    pub fingerprint: u64,
    /// Hits, knock-outs, tiles dug and blocks placed, for readable diffs.
    pub counts: [u32; 4],
}

/// FNV-1a over the data files' bytes, so a replay knows when tuning or the
/// map changed since it was recorded.
pub fn data_hash(tuning_text: &[u8], arena_text: &[u8]) -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    for part in [tuning_text, &[0xFF][..], arena_text] {
        for b in part {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x0000_0100_0000_01B3);
        }
    }
    h
}

/// Plays `inputs` from the start and records what happened.
pub fn simulate(world: World, inputs: &[[Input; FIGHTERS]]) -> Expected {
    let mut world = world;
    let mut e = Expected::default();
    for input in inputs {
        world.step(*input);
        for ev in &world.events {
            let i = match ev {
                Event::Hit { .. } => 0,
                Event::KnockedOut(_) => 1,
                Event::Dug(..) => 2,
                Event::Placed(..) => 3,
            };
            e.counts[i] += 1;
        }
        if world.tick % CHECK_EVERY == 0 && world.tick > 0 {
            e.checks.push((world.tick, world.fingerprint()));
        }
    }
    e.ticks = world.tick;
    e.outcome = outcome_name(world.outcome).into();
    e.fingerprint = world.fingerprint();
    e
}

/// Checks a replay against the rules. `world` is a fresh match on the
/// current data; `data` is the current [`data_hash`].
pub fn verify(name: &str, replay: &Replay, world: World, data: u64) -> Option<Issue> {
    let got = simulate(world, &replay.inputs);
    let want = &replay.expect;
    if got == *want {
        return None;
    }
    let why = if replay.data != data {
        "data/tuning.toml or data/arena.txt changed since it was recorded"
    } else {
        "the rules changed since it was recorded"
    };
    let fix = format!(
        "{why}. If that change is meant to alter play, re-record with \
         `cargo run -p playtest -- rerecord playtest/replays/{name}` and say why in the PR"
    );
    let mut last_good = 0;
    for (g, w) in got.checks.iter().zip(&want.checks) {
        if g != w {
            return Some(Issue {
                kind: Kind::Replay,
                source: format!("replay {name}"),
                tick: g.0,
                detail: format!(
                    "diverged between tick {last_good} and {}: fingerprint {:016x}, recorded {:016x}. {fix}",
                    g.0, g.1, w.1
                ),
            });
        }
        last_good = g.0;
    }
    Some(Issue {
        kind: Kind::Replay,
        source: format!("replay {name}"),
        tick: got.ticks,
        detail: format!(
            "ended as {} after {} ticks ({}), recorded {} after {} ticks ({}). {fix}",
            got.outcome,
            got.ticks,
            counts_text(got.counts),
            want.outcome,
            want.ticks,
            counts_text(want.counts)
        ),
    })
}

fn outcome_name(o: Outcome) -> &'static str {
    match o {
        Outcome::Playing => "playing",
        Outcome::Over(Some(0)) => "p1",
        Outcome::Over(Some(_)) => "p2",
        Outcome::Over(None) => "draw",
    }
}

fn counts_text(c: [u32; 4]) -> String {
    format!("hits={} kos={} dug={} placed={}", c[0], c[1], c[2], c[3])
}

/// One player's buttons as text.
pub fn encode(i: Input) -> String {
    let mut s = String::new();
    match i.x {
        x if x < 0 => s.push('L'),
        x if x > 0 => s.push('R'),
        _ => {}
    }
    for (on, c) in [
        (i.up, 'U'),
        (i.down, 'D'),
        (i.jump, 'J'),
        (i.light, 'a'),
        (i.heavy, 'h'),
        (i.dodge, 's'),
        (i.dig, 'g'),
        (i.place, 'p'),
    ] {
        if on {
            s.push(c);
        }
    }
    if s.is_empty() {
        s.push('-');
    }
    s
}

/// Parses one player's buttons.
pub fn decode(s: &str) -> Result<Input, String> {
    let mut i = Input::default();
    if s == "-" {
        return Ok(i);
    }
    for c in s.chars() {
        let flag = match c {
            'L' | 'R' => {
                if i.x != 0 {
                    return Err(format!("`{s}` holds left or right twice"));
                }
                i.x = if c == 'L' { -1 } else { 1 };
                continue;
            }
            'U' => &mut i.up,
            'D' => &mut i.down,
            'J' => &mut i.jump,
            'a' => &mut i.light,
            'h' => &mut i.heavy,
            's' => &mut i.dodge,
            'g' => &mut i.dig,
            'p' => &mut i.place,
            other => {
                return Err(format!(
                    "unknown button `{other}` in `{s}` (use L R U D J a h s g p, or -)"
                ));
            }
        };
        if *flag {
            return Err(format!("button `{c}` appears twice in `{s}`"));
        }
        *flag = true;
    }
    Ok(i)
}

fn hex(s: &str, what: &str) -> Result<u64, String> {
    u64::from_str_radix(s, 16).map_err(|_| format!("{what} `{s}` is not a hex number"))
}

fn num(s: &str, what: &str) -> Result<u64, String> {
    s.parse()
        .map_err(|_| format!("{what} `{s}` is not a whole number"))
}

/// Parses a replay file. Errors name the line.
pub fn parse(text: &str) -> Result<Replay, String> {
    let mut lines = text.lines().enumerate();
    match lines.next() {
        Some((_, l)) if l.trim() == HEADER => {}
        _ => return Err(format!("line 1: must be `{HEADER}`")),
    }
    let mut r = Replay::default();
    let mut saw_end = false;
    for (n, raw) in lines {
        let at = |e: String| format!("line {}: {e}", n + 1);
        let (body, comment) = match raw.split_once('#') {
            Some((b, c)) => (b, Some(c)),
            None => (raw, None),
        };
        let words: Vec<&str> = body.split_whitespace().collect();
        if words.is_empty() {
            if let Some(c) = comment {
                r.notes.push(c.trim().to_string());
            }
            continue;
        }
        if saw_end {
            return Err(at("nothing may follow `end`".into()));
        }
        match words.as_slice() {
            ["data", h] => r.data = hex(h, "data hash").map_err(at)?,
            ["in", count, a, b] => {
                let count = num(count, "tick count").map_err(at)?;
                if count == 0 || count > 1_000_000 {
                    return Err(at("tick count must be from 1 to 1000000".into()));
                }
                let pair = [decode(a).map_err(at)?, decode(b).map_err(at)?];
                for _ in 0..count {
                    r.inputs.push(pair);
                }
            }
            ["check", tick, fp] => {
                let tick = num(tick, "tick").map_err(at)?;
                if r.expect.checks.last().is_some_and(|c| c.0 >= tick) {
                    return Err(at("checks must be in tick order".into()));
                }
                r.expect
                    .checks
                    .push((tick, hex(fp, "fingerprint").map_err(at)?));
            }
            ["end", ticks, outcome, fp, rest @ ..] => {
                r.expect.ticks = num(ticks, "tick").map_err(at)?;
                if !["playing", "p1", "p2", "draw"].contains(outcome) {
                    return Err(at(format!(
                        "outcome `{outcome}` must be playing, p1, p2 or draw"
                    )));
                }
                r.expect.outcome = (*outcome).to_string();
                r.expect.fingerprint = hex(fp, "fingerprint").map_err(at)?;
                let keys = ["hits", "kos", "dug", "placed"];
                if rest.len() != keys.len() {
                    return Err(at("end needs hits= kos= dug= placed=".into()));
                }
                for (k, (word, slot)) in keys.iter().zip(rest.iter().zip(&mut r.expect.counts)) {
                    let v = word
                        .strip_prefix(k)
                        .and_then(|v| v.strip_prefix('='))
                        .ok_or_else(|| at(format!("expected `{k}=N`, got `{word}`")))?;
                    *slot = num(v, k).map_err(at)? as u32;
                }
                saw_end = true;
            }
            _ => {
                return Err(at(format!(
                    "unknown line `{}` (use data, in, check or end)",
                    body.trim()
                )));
            }
        }
    }
    if !saw_end {
        return Err("no `end` line: re-record it with `rerecord`".into());
    }
    if r.inputs.is_empty() {
        return Err("no `in` lines".into());
    }
    Ok(r)
}

/// Writes a replay as text, inputs run-length encoded.
pub fn write(r: &Replay) -> String {
    let mut s = format!("{HEADER}\n");
    for n in &r.notes {
        s.push_str(&format!("# {n}\n"));
    }
    s.push_str(&format!("data {:016x}\n", r.data));
    let mut i = 0;
    while i < r.inputs.len() {
        let pair = r.inputs[i];
        let mut run = 1;
        while i + run < r.inputs.len() && r.inputs[i + run] == pair {
            run += 1;
        }
        s.push_str(&format!(
            "in {run} {} {}\n",
            encode(pair[0]),
            encode(pair[1])
        ));
        i += run;
    }
    for (t, fp) in &r.expect.checks {
        s.push_str(&format!("check {t} {fp:016x}\n"));
    }
    let e = &r.expect;
    s.push_str(&format!(
        "end {} {} {:016x} {}\n",
        e.ticks,
        e.outcome,
        e.fingerprint,
        counts_text(e.counts)
    ));
    s
}
