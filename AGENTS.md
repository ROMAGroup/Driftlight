# Driftlight

ROMA's first game (working title): a fast 2D fighting game on an arena of
blocks you dig and build mid-fight. Public brief: [GAME.md](GAME.md). Built
to production quality so ROMA's tools and agents learn from it before the
studio's first real game: when something here goes wrong, fix the cause in
the handbook, AgentEvals or the tool too, not only here.

How ROMA works: read
https://github.com/ROMAGroup/DevelopmentHandbook/blob/main/AGENTS.md first. It is
enough to start, and says when to open more; its game pages start at
areas/game.md. This file adds to it.
Only this file holds agent instructions here; `CLAUDE.md` and `GEMINI.md`
import it.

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
`src/render.rs` only reads the rules' state. Rust as in
`rust-toolchain.toml`, edition 2024. Formatter `cargo fmt`, linter `cargo clippy`.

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
`src/` holds the rules (`world.rs`: every rule and all match state), the bot,
drawing and the two programs; `engine/` the engine; `playtest/` the headless
playtest and its recorded replays; `data/` every gameplay number and the map.
`INTERFACES.md` is the playtest report that other repos read,
`docs/design.md` how the systems work, `docs/shots/` the current pictures,
retaken when visuals change.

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
- **AgentEvals scoreboard:** reads the `roma.playtest/1` annotation from
  CI's `playtest` job ([INTERFACES.md](INTERFACES.md)) for each PR.
