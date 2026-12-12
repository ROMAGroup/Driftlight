# Design

How Driftlight's systems work and why.

## Rules (`src/world.rs`)
- Headless and deterministic: no window, clock, GPU, audio or threads.
  The world advances only on `World::step`, at 60 ticks per second, with
  one `Input` per fighter. Same inputs, same match: `World::fingerprint`
  checks it in the tests. Floats use only IEEE add, subtract, multiply,
  divide and square root, which give the same bits on every desktop
  platform; no `sin`, `cos` or fused multiply-add in rules until that is
  checked across platforms.
- Inputs are buttons held. A press is held-now and not-held-last-tick, so
  holding a button acts once.
- Each tick: every fighter acts and moves in turn; then every live attack
  is tested against positions after movement and all hits land together,
  so player order gives no advantage; then the blast zone is checked.
- Movement: x first, then y, against the tile grid. Every speed is capped
  under one tile per tick (tuning ranges), so a move can only enter the
  next column or row and never tunnels through a tile.
- Attacks have startup, active and recovery ticks, a reach in front of
  the body, and hit at most once. Launch speed is
  `knockback * (1 + growth * damage / 100)`, capped by `max_knockback`,
  so more damage means further launches; hitstun scales with speed.
- Dodge: a burst of speed and a window where nothing hits.
- Dig and place aim beside the fighter, or above/below with up/down.
  Dirt can be dug and placed; stone can't. Nobody can place a block inside
  a fighter.
- Leaving the arena by more than `blast_margin` loses a life. The last
  life lost ends the match.

## Data (`data/`)
- `tuning.toml`: every gameplay number, flat `key = number` lines (a
  subset of TOML) parsed by `src/tuning.rs` with no crate. The list of
  keys, ranges and meanings is declared once, in `src/tuning.rs`.
- `arena.txt`: the map. `.` empty, `#` dirt, `=` stone, `1` `2` spawns.

## Bot (`src/bot.rs`)
- Sees only what a player sees, with its own seeded random choices.
  Walks at the rival, attacks in reach, sometimes dodges, digs or jumps
  past walls, and heads back when off the stage. It is for tests and solo
  play, not a hard opponent. Known gap: on some seeds two bots stall
  without a result.

## Engine (next)
- The game's own small 2D engine, in this repo (studio lead,
  2026-12-12): window, pixel buffer, fixed-step loop, input, drawing. It
  reads the rules' state and never changes rules. OS libraries for the
  window are fine; no third-party game engine. Later it can be lifted
  into ROMA's real engine.

## Budgets
Frame-time and memory budgets are set once the engine draws frames.
