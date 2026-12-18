//! Driftlight's headless playtest. It drives the game's own rules
//! (`driftlight::World`, `driftlight::Bot`) with no window and checks that
//! play holds up:
//!
//! - **Replays** (`playtest/replays/*.replay`): recorded inputs must play
//!   out exactly as recorded.
//! - **Bot matches**: physics and bookkeeping checked after every tick
//!   ([`checks`]), each match replayed from its own inputs to catch
//!   desyncs, and panics caught as crashes. Bots that stall in too many
//!   matches fail the run.
//! - **Mash matches**: random buttons against random buttons, seeded per
//!   match, so moves the bot never uses (placing blocks) are played too.
//! - **Single-move policies**: the bot held to one move plays the full bot;
//!   a move that wins on its own is flagged as dominant.
//!
//! Uses only the rules' public API, like the engine does.

#![forbid(unsafe_code)]

pub mod checks;
pub mod matches;
pub mod replay;
pub mod report;

use std::path::Path;
use std::time::Instant;

use driftlight::{Arena, Tuning, World};

pub use matches::{Issue, Kind, MatchResult, MatchSpec, Policy};
pub use report::Report;

/// What to run.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// Matches of each kind: full bot against itself, mash against mash,
    /// and per single-move policy.
    pub matches: u32,
    /// First seed; match `k` uses `seed + k`.
    pub seed: u64,
    /// Longest a match may run, in seconds of play.
    pub seconds: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            matches: 100,
            seed: 1,
            seconds: 300,
        }
    }
}

/// Every match a run plays: `matches` of the full bot against itself,
/// `matches` of random buttons against random buttons, then `matches` per
/// single-move policy, switching sides every match so neither
/// side's advantage counts for a policy.
pub fn schedule(config: &Config) -> Vec<MatchSpec> {
    let max_ticks = matches::ticks(config.seconds);
    let mut out = Vec::new();
    for k in 0..u64::from(config.matches) {
        out.push(MatchSpec {
            seed: config.seed.wrapping_add(k),
            policies: [Policy::Mixed; 2],
            max_ticks,
        });
    }
    for k in 0..u64::from(config.matches) {
        out.push(MatchSpec {
            seed: config.seed.wrapping_add(k),
            policies: [Policy::Mash; 2],
            max_ticks,
        });
    }
    for p in Policy::SINGLE_MOVE {
        for k in 0..u64::from(config.matches) {
            let policies = if k % 2 == 0 {
                [p, Policy::Mixed]
            } else {
                [Policy::Mixed, p]
            };
            out.push(MatchSpec {
                seed: config.seed.wrapping_add(k),
                policies,
                max_ticks,
            });
        }
    }
    out
}

/// Runs the whole playtest: replays in `replays` (if any), then every match.
pub fn run(
    tuning: &Tuning,
    arena: &Arena,
    data: u64,
    replays: &[(String, String)],
    config: &Config,
) -> Report {
    let start = Instant::now();
    let mut report = Report::default();
    for (name, text) in replays {
        report.replays.push(name.clone());
        let fresh = World::new(tuning.clone(), arena.clone());
        match replay::parse(text) {
            Ok(r) => report
                .replay_issues
                .extend(replay::verify(name, &r, fresh, data)),
            Err(e) => report.replay_issues.push(Issue {
                kind: Kind::Replay,
                source: format!("replay {name}"),
                tick: 0,
                detail: format!("can't read it: {e}"),
            }),
        }
    }
    for spec in schedule(config) {
        report.matches.push(matches::play(tuning, arena, &spec));
    }
    report.wall_seconds = start.elapsed().as_secs_f64();
    report
}

/// Reads `*.replay` files in `dir`, sorted by name. A missing directory
/// means no replays.
pub fn read_replays(dir: &Path) -> Result<Vec<(String, String)>, String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for e in entries {
        let path = e.map_err(|e| e.to_string())?.path();
        if path.extension().is_some_and(|x| x == "replay") {
            let text = std::fs::read_to_string(&path)
                .map_err(|e| format!("can't read {}: {e}", path.display()))?;
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            out.push((name, text));
        }
    }
    out.sort();
    Ok(out)
}
