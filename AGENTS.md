# Driftlight

ROMA's first game, a small prototype (working title): a light that drifts
on momentum and must catch sparks before it goes dark. Public brief:
[GAME.md](GAME.md). Its main job is to give ROMA's tools a real game to
build, test and measure.

Org context: read https://github.com/ROMAGroup/About/blob/main/AGENTS.md first.
How to work: follow https://github.com/ROMAGroup/DevelopmentHandbook/blob/main/AGENTS.md,
including its game pages (areas/game.md). Rules below only add to or override it.
Cross-repo rules: https://github.com/ROMAGroup/About/blob/main/working-across-repos.md

This file is the single source of truth for agent instructions in this repo.
`CLAUDE.md` and `GEMINI.md` only import it. Edit this file, never those two.

## Status
Milestone 1, core loop, headless only. The rules run, are tested and
replay exactly; a bot (`seek_nearest`) plays them. No window, so nothing is
playable by a person yet and nothing has been playtested.

## Engine and languages
Not chosen yet: `TODO(lead)`, recorded in About's decisions.md when made.
Until then the game is plain Rust (stable, edition 2024) with no engine
and no dependencies. Whatever engine comes goes behind a thin layer the game
owns (docs/design.md); the rules in `src/sim.rs` never import it.
Formatter `cargo fmt`, linter `cargo clippy`.

## Build, run and test
```sh
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
cargo run -- --seed 1 --seconds 120   # headless run, prints a summary line
```
Local and interaction testing: nothing to try by hand until there is a
window.

## Layout
| Path | What goes there |
|------|-----------------|
| `GAME.md` | Public brief: pitch, pillars, what it is not, status. |
| `src/sim.rs` | Every rule and all game state. Headless, deterministic. |
| `src/tuning.rs` | Loads and checks `data/tuning.toml`. |
| `src/main.rs` | Headless run with the bot. |
| `data/tuning.toml` | Every gameplay number. |
| `assets/` | Exported assets and `CREDITS.md`. None yet. |
| `tests/` | Headless rule, replay and tuning tests. |
| `docs/design.md` | How the systems work and why. |

## Game-specific rules
- **Rules stay deterministic.** All randomness goes through `World`'s
  `Rng`; no clock, thread or hash-map order in `src/sim.rs`; no `sin`,
  `cos` or fused multiply-add in rules until checked across platforms.
  Why: replays and the replay test depend on it.
- **Every gameplay number is in `data/tuning.toml`**, required and
  range-checked by `src/tuning.rs`. A new key gets a check and a test case.

## Hooked into ROMA's tools
- **Dashboard:** CI's `report` step sends each run to software health as
  project `driftlight`, via Dashboard's `report-action` and GitHub OIDC
  (no secret). It runs only when the repository variable `DASHBOARD_URL`
  is set; the address is a server detail and never goes in this repo.
  Someone with `projects.manage` adds the project in Dashboard
  (Software health > Add project, repository `ROMAGroup/Driftlight`).
- **SourceControl:** the repo stays on Git until the studio lead moves
  it. `.sc-visibility` marks it all public. To try the bridge: `sc init` a
  new directory, copy `.sc-visibility` into it (a Git commit's policy can
  only make files more private), then `sc git import <this repo>` and
  `sc git export <dir>`. Files round-trip; commit ids change because Git
  signatures are not kept.
- **AgentEvals:** before picking an agent, model or workflow for a task
  here, check AgentEvals results for that kind of task, or say "not
  measured". A task agents keep getting wrong here becomes an eval there,
  with no private game details.
- **Shared checks:** CI runs the handbook's repo-standard (required files,
  agent files, links, no names) and ci-budget jobs.
