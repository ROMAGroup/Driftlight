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
  next column or row and never tunnels through a tile. Overlaps under
  `arena::TOUCH` (rounding when snapping flush to a wall) count as touching.
- Attacks have startup, active and recovery ticks, a reach in front of
  the body, and hit at most once. Launch speed is
  `knockback * (1 + growth * damage / 100)`, capped by `max_knockback`,
  so more damage means further launches; hitstun scales with speed.
- Dodge: a burst of speed and a window where nothing hits.
- Dig and place aim beside the fighter, or above/below with up/down.
  Dirt can be dug and placed; stone can't. Nobody can place a block inside
  a fighter or on a spawn point, so nobody comes back inside a block and
  dirt plus carried blocks never changes in a match.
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
  play, not a hard opponent. Known gaps, measured by the playtest
  (2026-12-12, 200 matches): a third of bot-vs-bot matches stall with no
  result, the bots never place a block, and they land only 27% of heavy
  attacks.

## Playtest (`playtest/`)
- A separate crate that uses only the rules' public API, so it tests what
  the engine and players get. Replays, physics invariants after every
  tick, a desync replay of every match, panics caught as crashes, and the
  bot held to one move against the full bot to find dominant moves.
  Details and baseline: [playtest.md](playtest.md).
- `World::fingerprint` covers every field that changes in a match
  (action, facing, cooldowns, held buttons and the result too), so a
  desync is caught on the tick it starts.

## Engine (`engine/`)
- The game's own small 2D engine (studio lead, 2026-12-12). No game code
  in it, so it can move into ROMA's real engine later.
- `Canvas`: a CPU pixel buffer the game draws on (rectangles, outlines,
  built-in 5x7 font). Works without a window, so tests and `--shot` draw
  real frames. `blit_scaled` shows it at the largest whole-number scale
  that fits, centred, nearest-neighbour, so pixels stay sharp.
- `run`: opens the window (`winit`) and shows the canvas (`softbuffer`).
  `Game::update` runs exactly 60 times a second from an accumulator; after
  a stall it runs at most 5 steps to catch up, then drops the backlog
  rather than freezing. `draw` runs once per shown frame.
- `Keys`: physical key positions, so controls sit in the same place on
  any layout. A key pressed and released between two steps still counts
  for the next step, so quick taps are never lost (found when a scripted
  tap of Esc did nothing). Focus loss releases every key.
- Why software drawing, not a GPU API: the slice is rectangles and text;
  a CPU buffer is simple, works everywhere and needs no shaders. Revisit
  when frame time says so.

## Look (`src/render.rs`)
- 16 pixels per tile, a 40-pixel status bar on top. Players are orange
  and teal, also told apart by side, a `P1`/`P2` tag over each head and
  the bar's labels, not colour alone.
- Status bar, mirrored per side from its outer edge: name, damage large
  (scale 2) and coloured by danger (white, yellow, orange, red at 180%),
  lives as pips (hollow when lost) and blocks carried as an icon and count.
  Everything on the bar meets WCAG's 3:1 against it (`tests/render.rs`).
- The sky is one smooth gradient (no seam); tiles show grout, lit top and
  left faces and a shaded underside, and stone has flecks, so each block
  reads as one you can dig or place.
- Every attack shows a yellow warning line where it will land during
  startup, then the outlined live hit; a hit fighter flashes light;
  invulnerable fighters blink; a dodge shows a white outline. A fighter
  off screen shows an arrow at the edge pointing at it, with its tag.
- Match end: the arena dims, and a panel centred in it names the winner in
  their colour, with lives left and the keys to restart or quit.
- Checked by `tests/render.rs` and AgentEvals' frame check
  (`python3 -m harness frame shot.ppm --hud 40`: seams, bar contrast).

## Budgets
Frame-time and memory budgets: not set yet. Set them after the first
local playtest measures a frame on a real machine.
