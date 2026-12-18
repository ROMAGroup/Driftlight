//! Turns matches and replays into one report: pass, warn or fail, the
//! evidence, and the numbers. Written as JSON (interface `roma.playtest/1`,
//! see `INTERFACES.md`), as Markdown for the CI job summary, and as one
//! annotation line other tools read from the CI run.

use std::collections::BTreeMap;
use std::fmt::Write;

use crate::matches::{Issue, Kind, MatchResult, Policy, SideStats};

/// Schema name and version of the JSON report and the annotation.
pub const SCHEMA: &str = "roma.playtest/1";

/// A single-move policy is flagged as dominant when it wins at least this
/// share of decided matches against the full bot...
pub const DOMINANT_RATE: f64 = 0.6;
/// ...and the 95% Wilson interval of that share lies wholly above one half,
/// so it is not luck.
pub const CONFIDENCE_Z: f64 = 1.96;
/// Mixed-vs-mixed matches that end with no result above this share are
/// flagged: bots that stall can't test the rules. When the 95% Wilson
/// interval of the share lies wholly above it, the run fails.
pub const STALL_SHARE: f64 = 0.2;
/// Issues listed in full in a report; the count is always complete.
pub const MAX_LISTED: usize = 50;

/// 95% Wilson score interval for `wins` out of `n`.
pub fn wilson(wins: u32, n: u32) -> (f64, f64) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let (n, p, z) = (f64::from(n), f64::from(wins) / f64::from(n), CONFIDENCE_Z);
    let z2 = z * z;
    let centre = p + z2 / (2.0 * n);
    let spread = z * (p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt();
    let d = 1.0 + z2 / n;
    (
        ((centre - spread) / d).max(0.0),
        ((centre + spread) / d).min(1.0),
    )
}

/// One policy's record against another, from the first one's side.
#[derive(Debug, Clone, PartialEq)]
pub struct Matchup {
    /// The side being measured.
    pub policy: Policy,
    /// Its opponent.
    pub against: Policy,
    /// Matches played (both sides, alternating).
    pub matches: u32,
    /// Won.
    pub wins: u32,
    /// Lost.
    pub losses: u32,
    /// Draws and matches stopped at the time limit.
    pub undecided: u32,
}

impl Matchup {
    /// Share of decided matches won, if any were decided.
    pub fn win_rate(&self) -> Option<f64> {
        let d = self.wins + self.losses;
        (d > 0).then(|| f64::from(self.wins) / f64::from(d))
    }

    /// 95% interval of the win rate over decided matches.
    pub fn interval(&self) -> (f64, f64) {
        wilson(self.wins, self.wins + self.losses)
    }

    /// Whether this side wins clearly more than half its decided matches.
    pub fn dominant(&self) -> bool {
        self.win_rate().is_some_and(|r| r >= DOMINANT_RATE) && self.interval().0 > 0.5
    }
}

/// Everything one playtest run found.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Report {
    /// Commit tested, if known.
    pub commit: String,
    /// Every match played.
    pub matches: Vec<MatchResult>,
    /// Replays checked, by file name.
    pub replays: Vec<String>,
    /// Problems from replays.
    pub replay_issues: Vec<Issue>,
    /// Wall time of the whole run, in seconds.
    pub wall_seconds: f64,
}

/// Something worth a look that does not fail the run.
#[derive(Debug, Clone, PartialEq)]
pub struct Warning {
    /// `dominant-move`, `side-bias`, `stalls` or `unused-move`.
    pub kind: &'static str,
    /// What and how sure.
    pub detail: String,
}

impl Report {
    /// Every failure, matches first.
    pub fn issues(&self) -> Vec<Issue> {
        self.matches
            .iter()
            .flat_map(|m| &m.issues)
            .chain(&self.replay_issues)
            .cloned()
            .chain(self.stall_issue())
            .collect()
    }

    /// A failure when full-bot matches surely stall more than
    /// [`STALL_SHARE`] of the time.
    fn stall_issue(&self) -> Option<Issue> {
        let s = self.side_bias();
        let (lo, _) = wilson(s.undecided, s.matches);
        (s.matches > 0 && lo > STALL_SHARE).then(|| Issue {
            kind: Kind::Stalls,
            source: "full bot vs full bot".to_string(),
            tick: 0,
            detail: format!(
                "{} of {} matches ended with no result (95% interval from {:.0}%): fix the bot so it finishes matches",
                s.undecided,
                s.matches,
                lo * 100.0
            ),
        })
    }

    /// Mixed-vs-mixed matches: the baseline.
    fn baseline(&self) -> impl Iterator<Item = &MatchResult> {
        self.matches
            .iter()
            .filter(|m| m.spec.policies == [Policy::Mixed; 2])
    }

    /// Each single-move policy against the full bot.
    pub fn matchups(&self) -> Vec<Matchup> {
        let mut out: BTreeMap<Policy, Matchup> = BTreeMap::new();
        for m in &self.matches {
            let [a, b] = m.spec.policies;
            if a == b || (a != Policy::Mixed && b != Policy::Mixed) {
                continue;
            }
            let side = usize::from(a == Policy::Mixed);
            let p = m.spec.policies[side];
            let e = out.entry(p).or_insert(Matchup {
                policy: p,
                against: Policy::Mixed,
                matches: 0,
                wins: 0,
                losses: 0,
                undecided: 0,
            });
            e.matches += 1;
            match m.winner() {
                Some(w) if w == side => e.wins += 1,
                Some(_) => e.losses += 1,
                None => e.undecided += 1,
            }
        }
        out.into_values().collect()
    }

    /// Player 1's record against player 2 when both are the full bot.
    pub fn side_bias(&self) -> Matchup {
        let mut s = Matchup {
            policy: Policy::Mixed,
            against: Policy::Mixed,
            matches: 0,
            wins: 0,
            losses: 0,
            undecided: 0,
        };
        for m in self.baseline() {
            s.matches += 1;
            match m.winner() {
                Some(0) => s.wins += 1,
                Some(_) => s.losses += 1,
                None => s.undecided += 1,
            }
        }
        s
    }

    /// Both sides' stats summed over the mixed-vs-mixed matches.
    pub fn move_totals(&self) -> SideStats {
        let mut t = SideStats::default();
        for m in self.baseline() {
            for s in &m.sides {
                t.light_hits += s.light_hits;
                t.heavy_hits += s.heavy_hits;
                t.light_damage += s.light_damage;
                t.heavy_damage += s.heavy_damage;
                t.light_kos += s.light_kos;
                t.heavy_kos += s.heavy_kos;
                t.falls += s.falls;
                t.light_swings += s.light_swings;
                t.heavy_swings += s.heavy_swings;
                t.dodges += s.dodges;
                t.jumps += s.jumps;
                t.dug += s.dug;
                t.placed += s.placed;
            }
        }
        t
    }

    /// Everything flagged that does not fail the run.
    pub fn warnings(&self) -> Vec<Warning> {
        let mut w = Vec::new();
        for m in self.matchups() {
            if m.dominant() {
                let (lo, hi) = m.interval();
                w.push(Warning {
                    kind: "dominant-move",
                    detail: format!(
                        "{} beats the full bot in {} of {} decided matches ({:.0}%, 95% interval {:.0}-{:.0}%): that move alone wins",
                        m.policy.name(),
                        m.wins,
                        m.wins + m.losses,
                        m.win_rate().unwrap_or(0.0) * 100.0,
                        lo * 100.0,
                        hi * 100.0
                    ),
                });
            }
        }
        let s = self.side_bias();
        let (lo, hi) = s.interval();
        if s.wins + s.losses > 0 && (lo > 0.5 || hi < 0.5) {
            w.push(Warning {
                kind: "side-bias",
                detail: format!(
                    "player 1 wins {} of {} decided bot-vs-bot matches (95% interval {:.0}-{:.0}%): the arena or rules favour a side",
                    s.wins,
                    s.wins + s.losses,
                    lo * 100.0,
                    hi * 100.0
                ),
            });
        }
        let surely = wilson(s.undecided, s.matches).0 > STALL_SHARE;
        if s.matches > 0 && !surely && f64::from(s.undecided) / f64::from(s.matches) > STALL_SHARE {
            w.push(Warning {
                kind: "stalls",
                detail: format!(
                    "{} of {} bot-vs-bot matches ended with no result",
                    s.undecided, s.matches
                ),
            });
        }
        let t = self.move_totals();
        if s.matches > 0 {
            for (n, name) in [
                (t.light_swings, "light attack"),
                (t.heavy_swings, "heavy attack"),
                (t.dodges, "dodge"),
                (t.jumps, "jump"),
                (t.dug, "dig"),
                (t.placed, "place"),
            ] {
                if n == 0 {
                    w.push(Warning {
                        kind: "unused-move",
                        detail: format!(
                            "the bots never used {name} in {} matches, so bot play does not test it",
                            s.matches
                        ),
                    });
                }
            }
        }
        w
    }

    /// `fail` if anything broke, else `warn` if anything was flagged, else `pass`.
    pub fn result(&self) -> &'static str {
        if !self.issues().is_empty() {
            "fail"
        } else if !self.warnings().is_empty() {
            "warn"
        } else {
            "pass"
        }
    }

    /// Failures by kind, every kind listed.
    pub fn failure_counts(&self) -> BTreeMap<&'static str, usize> {
        let mut c: BTreeMap<&'static str, usize> = [
            Kind::Physics,
            Kind::Desync,
            Kind::Crash,
            Kind::Replay,
            Kind::Stalls,
        ]
        .iter()
        .map(|k| (k.name(), 0))
        .collect();
        for i in self.issues() {
            *c.entry(i.kind.name()).or_default() += 1;
        }
        c
    }

    /// The full report as JSON.
    pub fn to_json(&self) -> String {
        let s = self.side_bias();
        let t = self.move_totals();
        let ticks: u64 = self.matches.iter().map(|m| m.ticks).sum();
        let mut j = String::from("{\n");
        let _ = writeln!(j, "  \"schema\": {},", q(SCHEMA));
        let _ = writeln!(j, "  \"game\": \"driftlight\",");
        let _ = writeln!(j, "  \"commit\": {},", q(&self.commit));
        let _ = writeln!(j, "  \"result\": {},", q(self.result()));
        let _ = writeln!(j, "  \"matches\": {},", self.matches.len());
        let _ = writeln!(j, "  \"ticks\": {ticks},");
        let _ = writeln!(j, "  \"replays\": {},", self.replays.len());
        let _ = writeln!(j, "  \"wall_seconds\": {:.2},", self.wall_seconds);
        let fc: Vec<String> = self
            .failure_counts()
            .iter()
            .map(|(k, v)| format!("{}: {v}", q(k)))
            .collect();
        let _ = writeln!(j, "  \"failure_counts\": {{{}}},", fc.join(", "));
        let issues = self.issues();
        let listed: Vec<String> = issues
            .iter()
            .take(MAX_LISTED)
            .map(|i| {
                format!(
                    "    {{\"kind\": {}, \"source\": {}, \"tick\": {}, \"detail\": {}}}",
                    q(i.kind.name()),
                    q(&i.source),
                    i.tick,
                    q(&i.detail)
                )
            })
            .collect();
        let _ = writeln!(
            j,
            "  \"failures\": [{}{}],",
            nl(&listed),
            listed.join(",\n")
        );
        let warns: Vec<String> = self
            .warnings()
            .iter()
            .map(|w| {
                format!(
                    "    {{\"kind\": {}, \"detail\": {}}}",
                    q(w.kind),
                    q(&w.detail)
                )
            })
            .collect();
        let _ = writeln!(j, "  \"warnings\": [{}{}],", nl(&warns), warns.join(",\n"));
        let _ = writeln!(
            j,
            "  \"baseline\": {{\"matches\": {}, \"p1_wins\": {}, \"p2_wins\": {}, \"undecided\": {}, \"p1_win_interval\": [{:.3}, {:.3}]}},",
            s.matches,
            s.wins,
            s.losses,
            s.undecided,
            s.interval().0,
            s.interval().1
        );
        let _ = writeln!(
            j,
            "  \"moves\": {{\"light\": {{\"swings\": {}, \"hits\": {}, \"damage\": {:.1}, \"kos\": {}}}, \"heavy\": {{\"swings\": {}, \"hits\": {}, \"damage\": {:.1}, \"kos\": {}}}, \"falls\": {}, \"dodges\": {}, \"jumps\": {}, \"dug\": {}, \"placed\": {}}},",
            t.light_swings,
            t.light_hits,
            t.light_damage,
            t.light_kos,
            t.heavy_swings,
            t.heavy_hits,
            t.heavy_damage,
            t.heavy_kos,
            t.falls,
            t.dodges,
            t.jumps,
            t.dug,
            t.placed
        );
        let ms: Vec<String> = self
            .matchups()
            .iter()
            .map(|m| {
                let (lo, hi) = m.interval();
                let rate = m
                    .win_rate()
                    .map_or("null".to_string(), |r| format!("{r:.3}"));
                format!(
                    "    {{\"policy\": {}, \"against\": {}, \"matches\": {}, \"wins\": {}, \"losses\": {}, \"undecided\": {}, \"win_rate\": {rate}, \"interval\": [{lo:.3}, {hi:.3}], \"dominant\": {}}}",
                    q(m.policy.name()),
                    q(m.against.name()),
                    m.matches,
                    m.wins,
                    m.losses,
                    m.undecided,
                    m.dominant()
                )
            })
            .collect();
        let _ = writeln!(j, "  \"single_move\": [{}{}]", nl(&ms), ms.join(",\n"));
        j.push_str("}\n");
        j
    }

    /// One line of compact JSON with the headline numbers, for a CI
    /// annotation that other repos read through GitHub's public API.
    pub fn summary_json(&self) -> String {
        let fc: Vec<String> = self
            .failure_counts()
            .iter()
            .map(|(k, v)| format!("{}:{v}", q(k)))
            .collect();
        let mut kinds: Vec<&str> = self.warnings().iter().map(|w| w.kind).collect();
        kinds.dedup();
        let wk: Vec<String> = kinds.iter().map(|k| q(k)).collect();
        format!(
            "{{\"schema\":{},\"game\":\"driftlight\",\"result\":{},\"matches\":{},\"replays\":{},\"failures\":{},\"failure_counts\":{{{}}},\"warnings\":{},\"warning_kinds\":[{}]}}",
            q(SCHEMA),
            q(self.result()),
            self.matches.len(),
            self.replays.len(),
            self.issues().len(),
            fc.join(","),
            self.warnings().len(),
            wk.join(",")
        )
    }

    /// The annotation line for GitHub Actions. Its title is the schema, so
    /// readers find it among other annotations.
    pub fn annotation(&self) -> String {
        let level = if self.result() == "fail" {
            "error"
        } else {
            "notice"
        };
        format!("::{level} title={SCHEMA}::{}", self.summary_json())
    }

    /// A short Markdown report for people: CI's job summary and the terminal.
    pub fn to_markdown(&self) -> String {
        let mut m = String::new();
        let issues = self.issues();
        let warnings = self.warnings();
        let s = self.side_bias();
        let t = self.move_totals();
        let _ = writeln!(
            m,
            "## Playtest: {}\n\n{} matches and {} replays in {:.1} s. {} failures, {} warnings.\n",
            self.result(),
            self.matches.len(),
            self.replays.len(),
            self.wall_seconds,
            issues.len(),
            warnings.len()
        );
        if !issues.is_empty() {
            let _ = writeln!(m, "### Failures\n");
            for i in issues.iter().take(MAX_LISTED) {
                let _ = writeln!(
                    m,
                    "- **{}** in {}, tick {}: {}",
                    i.kind.name(),
                    i.source,
                    i.tick,
                    i.detail
                );
            }
            if issues.len() > MAX_LISTED {
                let _ = writeln!(m, "- ...and {} more", issues.len() - MAX_LISTED);
            }
            m.push('\n');
        }
        if !warnings.is_empty() {
            let _ = writeln!(m, "### Warnings\n");
            for w in &warnings {
                let _ = writeln!(m, "- **{}**: {}", w.kind, w.detail);
            }
            m.push('\n');
        }
        let (lo, hi) = s.interval();
        let _ = writeln!(
            m,
            "### Bot vs bot\n\n{} matches: player 1 won {}, player 2 won {}, {} no result. Player 1 win share 95% interval {:.0}-{:.0}%.\n",
            s.matches,
            s.wins,
            s.losses,
            s.undecided,
            lo * 100.0,
            hi * 100.0
        );
        let _ = writeln!(
            m,
            "| Move | Started | Hits | Damage | KOs |\n|---|---|---|---|---|\n| light | {} | {} | {:.0} | {} |\n| heavy | {} | {} | {:.0} | {} |\n\nFalls (KO with no hit): {}. Dodges {}, jumps {}, dug {}, placed {}.\n",
            t.light_swings,
            t.light_hits,
            t.light_damage,
            t.light_kos,
            t.heavy_swings,
            t.heavy_hits,
            t.heavy_damage,
            t.heavy_kos,
            t.falls,
            t.dodges,
            t.jumps,
            t.dug,
            t.placed
        );
        let _ = writeln!(
            m,
            "### One move only, against the full bot\n\n| Policy | Matches | Won | Lost | No result | Win share (95% interval) | Dominant |\n|---|---|---|---|---|---|---|"
        );
        for x in self.matchups() {
            let (lo, hi) = x.interval();
            let rate = x
                .win_rate()
                .map_or("-".into(), |r| format!("{:.0}%", r * 100.0));
            let _ = writeln!(
                m,
                "| {} | {} | {} | {} | {} | {rate} ({:.0}-{:.0}%) | {} |",
                x.policy.name(),
                x.matches,
                x.wins,
                x.losses,
                x.undecided,
                lo * 100.0,
                hi * 100.0,
                if x.dominant() { "yes" } else { "no" }
            );
        }
        m
    }
}

fn nl(v: &[String]) -> &'static str {
    if v.is_empty() { "" } else { "\n" }
}

/// A JSON string literal.
pub fn q(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(o, "\\u{:04x}", c as u32);
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}
