//! What must hold after every tick of any match: the rules' physics and
//! bookkeeping. Each check names the fighter, the tick and what broke, so a
//! failure in CI says where to look without re-running anything.

use driftlight::{Outcome, Tile, Vec2, World};

/// How far a body may overlap a solid tile before it counts as inside it.
/// Wall and floor clamps add and subtract half a width, which can leave a
/// body a rounding error into the tile it stopped at; a real embed is far
/// deeper than this.
pub const EMBED_TOLERANCE: f32 = 1e-3;

/// The movement code relies on every speed staying under one tile per tick
/// (`docs/design.md`, "Movement"): faster, and a fighter can pass through a
/// tile.
pub const MAX_SPEED: f32 = 1.0;

/// Dirt tiles in the arena plus blocks carried. Digging moves one tile into
/// a fighter's carry and placing moves it back, so this never changes in a
/// match. A change means blocks were made or lost.
pub fn material(world: &World) -> u64 {
    let a = &world.arena;
    let mut n = 0u64;
    for y in 0..a.height() as i32 {
        for x in 0..a.width() as i32 {
            if a.get(x, y) == Tile::Dirt {
                n += 1;
            }
        }
    }
    n + world
        .fighters
        .iter()
        .map(|f| u64::from(f.blocks))
        .sum::<u64>()
}

/// Checks `now` against the tick before it, `prev`. `material` is the
/// match's starting [`material`]. Returns one line per broken rule; empty
/// means the tick is sound.
pub fn check(prev: &World, now: &World, material_at_start: u64) -> Vec<String> {
    let mut out = Vec::new();
    let t = now.tuning();
    let expected_tick = if prev.outcome == Outcome::Playing {
        prev.tick + 1
    } else {
        prev.tick
    };
    if now.tick != expected_tick {
        out.push(format!(
            "tick went from {} to {}, expected {expected_tick}",
            prev.tick, now.tick
        ));
    }
    for (i, f) in now.fighters.iter().enumerate() {
        let who = format!("player {}", i + 1);
        let p = &prev.fighters[i];
        let numbers = [f.pos.x, f.pos.y, f.vel.x, f.vel.y, f.damage];
        if numbers.iter().any(|v| !v.is_finite()) {
            out.push(format!(
                "{who}: position, speed or damage is not a finite number (pos {:?}, vel {:?}, damage {})",
                f.pos, f.vel, f.damage
            ));
            continue;
        }
        if now.in_play(i) {
            if f.vel.x.abs() >= MAX_SPEED || f.vel.y.abs() >= MAX_SPEED {
                out.push(format!(
                    "{who}: speed ({:.3}, {:.3}) tiles per tick reaches {MAX_SPEED}, so it can pass through tiles",
                    f.vel.x, f.vel.y
                ));
            }
            let (min, max) = now.body(i);
            let e = EMBED_TOLERANCE;
            let inner = (
                Vec2::new(min.x + e, min.y + e),
                Vec2::new(max.x - e, max.y - e),
            );
            if now.arena.solid_in(inner.0, inner.1) {
                out.push(format!(
                    "{who}: body ({:.3}, {:.3})..({:.3}, {:.3}) is inside a solid tile",
                    min.x, min.y, max.x, max.y
                ));
            }
        }
        if f.damage < 0.0 {
            out.push(format!("{who}: damage {} is below zero", f.damage));
        }
        if f.stocks > p.stocks {
            out.push(format!(
                "{who}: lives went up from {} to {}",
                p.stocks, f.stocks
            ));
        }
        if f.stocks as f32 > t.stocks {
            out.push(format!(
                "{who}: {} lives, more than the {} a match starts with",
                f.stocks, t.stocks
            ));
        }
        if f.blocks as f32 > t.max_blocks {
            out.push(format!(
                "{who}: carries {} blocks, the limit is {}",
                f.blocks, t.max_blocks
            ));
        }
        if f.out != (f.stocks == 0) {
            out.push(format!(
                "{who}: out is {} with {} lives left",
                f.out, f.stocks
            ));
        }
    }
    let m = material(now);
    if m != material_at_start {
        out.push(format!(
            "dirt tiles plus carried blocks went from {material_at_start} to {m}: blocks were made or lost"
        ));
    }
    let anyone_out = now.fighters.iter().any(|f| f.out);
    match (now.outcome, anyone_out) {
        (Outcome::Playing, true) => out.push("a fighter is out but the match goes on".into()),
        (Outcome::Over(_), false) => out.push("the match is over but nobody is out".into()),
        _ => {}
    }
    if prev.outcome != Outcome::Playing && now.outcome != prev.outcome {
        out.push(format!(
            "the result changed after the match ended: {:?} to {:?}",
            prev.outcome, now.outcome
        ));
    }
    out
}
