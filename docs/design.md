# Design

How Driftlight's systems work and why.

## Simulation
- `src/sim.rs` holds every rule. It has no window, clock, GPU or audio and
  advances only on `World::step`, at a fixed 60 ticks per second.
- One tick, in order: add thrust from the nudge, apply drag, clamp to
  `max_speed`, move, stop at the walls, collect touched sparks (each adds
  `spark_light`, capped at `light_max`, and is replaced by a new random
  spark), then lose `light_decay`. Light at zero ends the run.
- All randomness comes from one seeded `Rng` in `World`. Same seed and same
  inputs give the same run, checked by `World::fingerprint` in the tests.
  Floats are plain IEEE `f32` add, multiply, divide and square root, which
  give the same results on every desktop platform; no `sin`, `cos` or
  fused multiply-add in the rules until that is checked across platforms.

## Tuning
- Every gameplay number is in `data/tuning.toml`, loaded at start. The
  format is flat `key = number` lines (a subset of TOML), parsed by
  `src/tuning.rs` with no crate. Every key is required, unknown or repeated
  keys are errors, and values are range-checked.

## Engine layer
- The game owns a thin layer between the rules and whatever draws the
  window, reads input and plays sound. Only that layer knows the engine,
  so the engine can change without touching rules or data. Which engine is
  the studio lead's call (About's decisions.md); until then there is no
  window.

## Bot
- `seek_nearest` nudges toward the nearest spark, aiming ahead of its own
  drift. It drives the headless run and the core-loop smoke test. With the
  current tuning it never runs out of light in 120 s, so the tuning is too
  generous for a skilled player; balance waits for a playable build.

## Budgets
Frame-time and memory budgets are set once the engine and window exist.
