# Driftlight

ROMA's first game (working title): a fast 2D fighting game on an arena of
blocks you dig and build mid-fight. Public brief: [GAME.md](GAME.md). Built
to production quality so ROMA's tools and agents learn from it before the
studio's first real game: when something here goes wrong, fix the cause in
the handbook, AgentEvals or the tool too, not only here.

Org context: read https://github.com/ROMAGroup/About/blob/main/AGENTS.md first.
How to work: follow https://github.com/ROMAGroup/DevelopmentHandbook/blob/main/AGENTS.md,
including its game pages (areas/game.md). Rules below only add to or override it.
Cross-repo rules: https://github.com/ROMAGroup/About/blob/main/working-across-repos.md
Every PR: run Rivet's change passport first ([rivet.md](https://github.com/ROMAGroup/DevelopmentHandbook/blob/main/standards/rivet.md)), then
review it with a fresh subagent, record the verdict and merge with the handbook's
`tools/merge_pr.py` ([review-before-merge.md](https://github.com/ROMAGroup/DevelopmentHandbook/blob/main/standards/review-before-merge.md)).

This file is the single source of truth for agent instructions in this repo.
`CLAUDE.md` and `GEMINI.md` only import it. Edit this file, never those two.

## Status
First playable slice, playable in a window: you against the bot, or two
players on one keyboard. Rules are headless, tested and replay exactly.
Shapes and colours only, no art or sound yet. Not yet playtested by a
person: that is the next step, on a local machine.

## Engine and languages
Its own small 2D engine in `engine/`, no third-party game engine (studio
lead, 2026-12-12; About's decisions.md): software pixel canvas, built-in
font, fixed 60 Hz step, keyboard. Only OS-level crates under it: `winit`
(window and events) and `softbuffer` (shows a pixel buffer). The engine
knows nothing about this game; rules never import the engine, and
`src/render.rs` only reads the rules' state. Rust stable, edition
2024. Formatter `cargo fmt`, linter `cargo clippy`.

## Build, run and test
```sh
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
cargo run --bin headless -- --seed 1                    # bot vs bot, summary line
cargo run --bin headless -- --seed 1 --shot frame.ppm   # also saves the last frame
cargo run --release -p playtest -- --matches 20         # headless playtest (CI: --matches 200)
```
The playtest ([docs/playtest.md](docs/playtest.md)) checks replays, physics,
desyncs, crashes and single-move dominance; CI's `playtest` job runs it on
every PR.

Look at frames with `--shot` (PPM; `convert frame.ppm frame.png`) before
calling a visual change done. In a container, the window itself runs under
`xvfb-run` (needs `libxkbcommon-x11-0` on Linux; desktops have it).

Local and interaction testing (feel, controls):
```sh
cargo run --release              # you against the bot
cargo run --release -- --two     # two players, one keyboard
```
Keys: `cargo run -- --help`. Try: walk, double jump, both attacks at low and
high damage, dodge through an attack, dig a hole and place a bridge, get
knocked off and come back, finish a match and press Enter.

## Layout
| Path | What goes there |
|------|-----------------|
| `GAME.md` | Public brief: pitch, pillars, what it is not, status. |
| `src/world.rs` | Every rule and all match state. Headless, deterministic. |
| `src/arena.rs` | The tile grid and map loading. |
| `src/bot.rs` | The bot that plays a fighter. |
| `src/tuning.rs` | Loads and checks `data/tuning.toml`; lists every key and range. |
| `src/render.rs` | Draws a match onto the engine's canvas. |
| `src/controls.rs` | Which keys drive which player. |
| `src/main.rs` | The game in a window. |
| `src/bin/headless.rs` | Bot-vs-bot match without a window; `--shot` saves a frame. |
| `engine/` | The game's own small 2D engine. No game code. |
| `data/` | `tuning.toml` (every gameplay number), `arena.txt` (the map). |
| `assets/` | Exported assets and `CREDITS.md`. None yet. |
| `tests/` | Headless rule, replay, tuning and drawing tests. |
| `docs/shots/` | Current screenshots, retaken when visuals change. |
| `playtest/` | Headless playtest: replays, bot matches and their checks. |
| `playtest/replays/` | Recorded replays that must keep playing out the same. |
| `INTERFACES.md` | The playtest report other repos read. |
| `docs/design.md` | How the systems work and why. |

## Game-specific rules
- **Rules stay deterministic.** Randomness only from a seeded `Rng`; no
  clock, thread or hash-map order in the rules; no `sin`,
  `cos` or fused multiply-add in rules until checked across platforms.
  Why: replays and the replay test depend on it.
- **A replay that stops matching is a finding, not noise.** If your
  change is meant to alter play, re-record
  (`cargo run --release -p playtest -- rerecord playtest/replays/*.replay`)
  and say in the PR why the `end` lines changed. Never re-record to get
  green when play was not meant to change.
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
- **AgentEvals scoreboard:** reads the `roma.playtest/1` annotation from
  CI's `playtest` job ([INTERFACES.md](INTERFACES.md)) for each PR.
- **Shared checks:** CI runs the handbook's repo-standard (required files,
  agent files, links, no names) and ci-budget jobs.
