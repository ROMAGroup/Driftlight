# Headless playtest

`playtest/` plays Driftlight with no window and checks the play holds up.
It drives the rules' public API only (`World::step`, `Bot`,
`World::fingerprint`), like the engine. It does not replace playtests by
people: feel, readability and fun still need a person
(handbook `areas/game-ship.md`).

```sh
cargo run --release -p playtest                       # everything, as CI runs it with --matches 200
cargo run --release -p playtest -- --matches 20       # quicker
cargo run --release -p playtest -- record --seed 7 --out playtest/replays/bots-seed-7.replay
cargo run --release -p playtest -- rerecord playtest/replays/*.replay
```
Release builds: debug is about 25 times slower.

## What fails the run (exit 1, CI red)
| Kind | How it is found |
|------|-----------------|
| `replay` | Each `playtest/replays/*.replay` replays its inputs; the fingerprint at every 60th tick and the end state must match. Says between which ticks it diverged, and whether `data/` changed since recording. |
| `physics` | After every tick of every match, bot and mash alike (`playtest/src/checks.rs`): positions, speeds and damage are finite; speed stays under one tile per tick (the movement code's no-tunnelling assumption); no body inside a solid tile; dirt tiles plus carried blocks never change; lives never go up; carried blocks within the limit; "out" matches lives; the result is set once and never changes. |
| `desync` | Every match's recorded inputs are replayed into a fresh world; the fingerprint must match on every tick. Reports the first tick that differs. |
| `crash` | Panics in the rules are caught and reported with the tick, and the run goes on. |

Mash matches (`mash vs mash`) press seeded random buttons, held a few
ticks at a time, instead of the bot's. The bots never place blocks or aim
up and down, so without them the physics checks never saw those paths:
#11 lost a block whenever one was placed on a spawn, and bot play never
showed it. Each `--matches N` run plays N mash matches.

- `stalls`: full-bot matches end at the time limit more than 20% of the
  time, and the 95% Wilson interval is wholly above 20%. Bots that can't
  finish a match can't test the rules. This was a warning until
  2026-12-18; bots stalled in a third of matches for 14 merges and
  nobody fixed it, so it fails now.

Every failure names the match (`light-only vs mixed, seed 37`) and tick,
so it reproduces without re-running everything. Each check has a planted
bug in `playtest/tests/planted.rs` that it must catch.

## What warns (exit 0, shown in CI's job summary)
- `dominant-move`: the bot held to one move (`light-only`, `heavy-only`,
  `always-dodge`) beats the full bot in at least 60% of decided matches,
  and the 95% Wilson interval is wholly above 50%. Sides alternate every
  match, so arena side does not count.
- `side-bias`: player 1's win share in full-bot matches has a 95% interval
  that excludes 50%.
- `stalls`: over 20% of full-bot matches end at the time limit, but too
  few matches ran to be sure (sure is a failure, above).
- `unused-move`: the bots never used a move, so bot play does not test it.

Warnings do not fail CI because they are balance and bot questions for
the game's designers, not breakage; see "Open decisions".

## Replays
Plain text (format in `playtest/src/replay.rs`), so a diff shows what
changed. `bots-seed-*.replay` are recorded bot matches;
`dig-and-place.replay` is written by hand to cover digging and placing,
which the bots never do. When a rules or tuning change is meant to alter
play, re-record and say why in the PR: the diff of the `end` line
(hits, knock-outs, dug, placed) shows the effect.

## Baseline (2026-12-12, `--matches 200`, release, 4-core cloud container)
- 3 replays and 800 matches in 16 s (before mash matches; `--matches 200`
  is 1000 matches since #19). No physics, desync, crash or replay
  failures.
- `light-only` beats the full bot 138 to 39 (78%, interval 71-83%):
  flagged dominant. `heavy-only` wins 19% (13-26%); `always-dodge` 53%
  (44-61%). The bot lands 83% of its light attacks and 27% of its heavy
  ones, so heavy attacks mostly whiff against it. Part of this is the
  bot's play, not only the tuning: it is not proof light dominates people.
- Full-bot matches: player 1 63 wins, player 2 72, 65 with no result
  (33%, flagged as stalls). No side bias at 200 matches (an apparent one
  at 20 matches was noise).
- The bots never place a block.

Since 2026-12-18 (`--matches 200`): the bot walks out from under a
platform before jumping to an opponent above it, and turns round when it
stands on its opponent facing away. Stalls fell from 63 to 9 of 200.

## What it does not check
- Platforms: CI runs Linux only. Replays recorded on one OS are the check
  for float differences once CI runs others.
- Anything a person must see or feel, and frame time.
- Strong play: the bots are simple, so a balance problem only good players
  find will not show here.

## Open decisions
- Whether a `dominant-move` warning should fail CI. Default: warn only,
  until the studio lead or the game's designer sets a balance target.
- Fail a PR only on warnings it introduces (compare with `main`). Default:
  not yet; every run shows all warnings.
