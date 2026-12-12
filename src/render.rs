//! Draws a match onto the engine's canvas. Reads the world, never changes
//! it. Every attack shows a thin warning before it is live, and damage,
//! lives and blocks carried read at a glance (pillar 3).

use engine::{Canvas, Rgb, rgb};

use crate::arena::Tile;
use crate::world::{Action, Attack, FIGHTERS, Outcome, World};

/// Pixels per tile.
pub const TILE: i32 = 16;
/// Height of the status bar above the arena, in pixels.
pub const HUD: i32 = 40;

const SKY: Rgb = rgb(18, 20, 38);
const SKY_LOW: Rgb = rgb(30, 26, 56);
const DIRT: Rgb = rgb(132, 88, 52);
const DIRT_EDGE: Rgb = rgb(170, 122, 74);
const DIRT_GROUT: Rgb = rgb(112, 74, 44);
const DIRT_SHADE: Rgb = rgb(96, 62, 38);
const STONE: Rgb = rgb(96, 100, 112);
const STONE_EDGE: Rgb = rgb(132, 138, 152);
const STONE_GROUT: Rgb = rgb(80, 84, 96);
const STONE_FLECK: Rgb = rgb(84, 88, 100);
const STONE_SHADE: Rgb = rgb(72, 76, 88);
const TEXT: Rgb = rgb(236, 236, 240);
const DIM: Rgb = rgb(150, 150, 165);
const FAINT: Rgb = rgb(100, 100, 128); // lost-life pips: 3:1 on the bar
const BAR: Rgb = rgb(10, 10, 20);
const BAR_EDGE: Rgb = rgb(44, 44, 70);
const OUTLINE: Rgb = rgb(8, 8, 16);
const WARN: Rgb = rgb(255, 230, 120);
/// More lives than this show as one pip and a count, so the sides never meet.
const MAX_PIPS: i32 = 5;
const COLORS: [Rgb; FIGHTERS] = [rgb(240, 132, 60), rgb(70, 200, 190)];
const LIGHT_COLORS: [Rgb; FIGHTERS] = [rgb(255, 196, 140), rgb(170, 245, 236)];
/// Damage colour stops: white when fresh, through yellow and orange, to red
/// when one more hit can launch you off the arena.
const DAMAGE_RAMP: [(f32, Rgb); 4] = [
    (0.0, TEXT),
    (60.0, rgb(250, 214, 92)),
    (120.0, rgb(245, 140, 50)),
    (180.0, rgb(232, 64, 64)),
];

/// Canvas size for a world's arena: (width, height) in pixels.
pub fn canvas_size(world: &World) -> (usize, usize) {
    (
        world.arena.width() * TILE as usize,
        world.arena.height() * TILE as usize + HUD as usize,
    )
}

fn px(tiles: f32) -> i32 {
    (tiles * TILE as f32).round() as i32
}

fn lerp(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let ch = |shift: u32| {
        let (x, y) = (((a >> shift) & 0xFF) as f32, ((b >> shift) & 0xFF) as f32);
        ((x + (y - x) * t).round() as u32) << shift
    };
    ch(16) | ch(8) | ch(0)
}

/// The colour a damage percentage is shown in.
pub fn damage_color(damage: f32) -> Rgb {
    for pair in DAMAGE_RAMP.windows(2) {
        let ((d0, c0), (d1, c1)) = (pair[0], pair[1]);
        if damage < d1 {
            return lerp(c0, c1, (damage - d0) / (d1 - d0));
        }
    }
    DAMAGE_RAMP[DAMAGE_RAMP.len() - 1].1
}

/// Draws the whole frame.
pub fn draw(world: &World, canvas: &mut Canvas) {
    let (w, h) = (canvas.width() as i32, canvas.height() as i32);
    // One smooth gradient behind the arena: no seam across the middle.
    for y in HUD..h {
        let t = (y - HUD) as f32 / (h - HUD).max(1) as f32;
        canvas.fill_rect(0, y, w, 1, lerp(SKY, SKY_LOW, t));
    }
    draw_tiles(world, canvas);
    for i in 0..FIGHTERS {
        draw_fighter(world, canvas, i);
    }
    draw_tags(world, canvas);
    draw_hud(world, canvas);
    if let Outcome::Over(winner) = world.outcome {
        draw_result(world, canvas, winner);
    }
}

fn draw_tiles(world: &World, canvas: &mut Canvas) {
    let a = &world.arena;
    for y in 0..a.height() as i32 {
        for x in 0..a.width() as i32 {
            let tile = a.get(x, y);
            let (fill, edge, grout, shade) = match tile {
                Tile::Empty => continue,
                Tile::Dirt => (DIRT, DIRT_EDGE, DIRT_GROUT, DIRT_SHADE),
                Tile::Stone => (STONE, STONE_EDGE, STONE_GROUT, STONE_SHADE),
            };
            let (sx, sy) = (x * TILE, y * TILE + HUD);
            canvas.fill_rect(sx, sy, TILE, TILE, fill);
            // Faint grout on the right and bottom, so each tile reads as one
            // block you can dig or place.
            canvas.fill_rect(sx + TILE - 1, sy, 1, TILE, grout);
            canvas.fill_rect(sx, sy + TILE - 1, TILE, 1, grout);
            if tile == Tile::Stone {
                // Stone can't be dug: a fleck pattern sets it apart from dirt.
                canvas.fill_rect(sx + 3, sy + 5, 3, 2, STONE_FLECK);
                canvas.fill_rect(sx + 9, sy + 10, 3, 2, STONE_FLECK);
            }
            // Exposed faces: light on top and left, shade underneath.
            if !a.get(x, y - 1).solid() {
                canvas.fill_rect(sx, sy, TILE, 3, edge);
            }
            if !a.get(x - 1, y).solid() {
                canvas.fill_rect(sx, sy, 1, TILE, edge);
            }
            if !a.get(x, y + 1).solid() {
                canvas.fill_rect(sx, sy + TILE - 2, TILE, 2, shade);
            }
        }
    }
}

fn draw_fighter(world: &World, canvas: &mut Canvas, i: usize) {
    if !world.in_play(i) {
        return;
    }
    let t = world.tuning();
    let f = &world.fighters[i];
    let (min, max) = world.body(i);
    let (x, y) = (px(min.x), px(min.y) + HUD);
    let (bw, bh) = (px(max.x) - px(min.x), px(max.y) - px(min.y));

    let (cw, ch) = (canvas.width() as i32, canvas.height() as i32);
    if x + bw <= 0 || x >= cw || y + bh <= HUD || y >= ch {
        draw_offscreen(canvas, i, x + bw / 2, y + bh / 2);
        return;
    }

    let blink = f.invulnerable > 0 && (world.tick / 4) % 2 == 0;
    let body = if f.hitstun > 0 || blink {
        LIGHT_COLORS[i]
    } else {
        COLORS[i]
    };
    canvas.outline_rect(x - 1, y - 1, bw + 2, bh + 2, OUTLINE);
    canvas.fill_rect(x, y, bw, bh, body);
    // Eye on the facing side.
    let eye_x = if f.facing > 0 { x + bw - 5 } else { x + 2 };
    canvas.fill_rect(eye_x, y + 5, 3, 3, OUTLINE);

    if let Action::Attacking { attack, tick, .. } = f.action {
        let (startup, active, reach) = match attack {
            Attack::Light => (t.light_startup, t.light_active, t.light_reach),
            Attack::Heavy => (t.heavy_startup, t.heavy_active, t.heavy_reach),
        };
        let (startup, active) = (startup as u32, active as u32);
        let reach_px = px(reach);
        let hx = if f.facing > 0 { x + bw } else { x - reach_px };
        if tick < startup {
            // Warning: a line where the hit will land.
            canvas.fill_rect(hx, y + bh / 2, reach_px, 2, WARN);
        } else if tick < startup + active {
            canvas.fill_rect(hx, y + bh / 4, reach_px, bh / 2, LIGHT_COLORS[i]);
            canvas.outline_rect(hx, y + bh / 4, reach_px, bh / 2, COLORS[i]);
        }
    }
    if let Action::Dodging { .. } = f.action {
        canvas.outline_rect(x - 3, y - 3, bw + 6, bh + 6, TEXT);
    }
}

/// Name tags over the heads: who is who without reading the bar. Under the
/// feet when a head is against the status bar; when two tags would touch
/// (fighters standing together), the second moves one row further out.
fn draw_tags(world: &World, canvas: &mut Canvas) {
    let (cw, ch) = (canvas.width() as i32, canvas.height() as i32);
    let mut placed: Vec<(i32, i32, i32)> = Vec::new(); // x, y, width
    for (i, color) in COLORS.iter().enumerate() {
        if !world.in_play(i) {
            continue;
        }
        let (min, max) = world.body(i);
        let (x, y) = (px(min.x), px(min.y) + HUD);
        let (bw, bh) = (px(max.x) - px(min.x), px(max.y) - px(min.y));
        if x + bw <= 0 || x >= cw || y + bh <= HUD || y >= ch {
            continue; // the off-screen arrow carries the name
        }
        let tag = format!("P{}", i + 1);
        let tw = Canvas::text_width(&tag, 1) - 1;
        let tx = x + (bw - tw) / 2;
        let above = y - 10 > HUD;
        let mut ty = if above { y - 10 } else { y + bh + 3 };
        let step = if above { -9 } else { 9 };
        while placed
            .iter()
            .any(|&(px0, py0, pw)| tx < px0 + pw + 2 && px0 < tx + tw + 2 && (ty - py0).abs() < 9)
        {
            ty += step;
        }
        if above && ty <= HUD {
            ty = y + bh + 3; // no room above: under the feet
        }
        placed.push((tx, ty, tw));
        canvas.text(tx, ty, &tag, *color, 1);
    }
}

/// A fighter outside the view: an arrow at the nearest edge pointing at it,
/// with its name, so nobody gets lost.
fn draw_offscreen(canvas: &mut Canvas, i: usize, cx: i32, cy: i32) {
    let (cw, ch) = (canvas.width() as i32, canvas.height() as i32);
    let mx = cx.clamp(10, cw - 11);
    let my = cy.clamp(HUD + 10, ch - 11);
    let color = COLORS[i];
    // Which edge: the arrow points out of the screen toward the fighter.
    let (dx, dy) = if cx < 0 {
        (-1, 0)
    } else if cx > cw {
        (1, 0)
    } else if cy < HUD {
        (0, -1)
    } else {
        (0, 1)
    };
    for k in 0..6 {
        // A triangle six rows deep, its point at the edge.
        let len = 2 * k + 1;
        let (ax, ay) = (mx + dx * (6 - k), my + dy * (6 - k));
        if dx != 0 {
            canvas.fill_rect(ax, ay - k, 1, len, color);
        } else {
            canvas.fill_rect(ax - k, ay, len, 1, color);
        }
    }
    let tag = format!("P{}", i + 1);
    let tw = Canvas::text_width(&tag, 1) - 1;
    let (lx, ly) = if dx < 0 {
        (mx + 4, my - 3)
    } else if dx > 0 {
        (mx - 4 - tw, my - 3)
    } else if dy < 0 {
        (mx - tw / 2, my + 4)
    } else {
        (mx - tw / 2, my - 12)
    };
    canvas.text(lx, ly, &tag, color, 1);
}

fn draw_hud(world: &World, canvas: &mut Canvas) {
    let w = canvas.width() as i32;
    canvas.fill_rect(0, 0, w, HUD, BAR);
    canvas.fill_rect(0, HUD - 1, w, 1, BAR_EDGE);
    let max_lives = world.tuning().stocks as i32;
    for (i, f) in world.fighters.iter().enumerate() {
        let right = i == 1;
        let color = COLORS[i];
        // Each side is laid out from its own outer edge, mirrored.
        let at = |x: i32, width: i32| if right { w - x - width } else { x };
        canvas.fill_rect(at(0, 4), 4, 4, HUD - 9, color);

        let name = format!("P{}", i + 1);
        canvas.text(at(10, Canvas::text_width(&name, 1) - 1), 5, &name, color, 1);
        let damage = format!("{}%", f.damage.round() as i32);
        let dw = Canvas::text_width(&damage, 2) - 2;
        canvas.text(at(10, dw), 16, &damage, damage_color(f.damage), 2);

        // Lives and blocks sit right of the damage, however wide it gets
        // (62 px fits up to "999%").
        let pips_x = 62.max(10 + dw + 8);
        if max_lives <= MAX_PIPS {
            // Lives as pips: filled for lives left, hollow for lives lost.
            for k in 0..max_lives {
                let px = at(pips_x + k * 10, 7);
                if k < f.stocks as i32 {
                    canvas.fill_rect(px, 7, 7, 7, color);
                } else {
                    canvas.outline_rect(px, 7, 7, 7, FAINT);
                }
            }
        } else {
            // Too many to show one by one: a pip and the count.
            let count = format!("X{}", f.stocks);
            let cw = Canvas::text_width(&count, 1) - 1;
            canvas.fill_rect(at(pips_x, 7), 7, 7, 7, color);
            let tx = if right {
                at(pips_x, 7) - 4 - cw
            } else {
                pips_x + 11
            };
            canvas.text(tx, 7, &count, TEXT, 1);
        }
        // Blocks carried: a small block and the count.
        let count = format!("{}", f.blocks);
        let cwid = Canvas::text_width(&count, 1) - 1;
        let block_x = at(pips_x, 7);
        canvas.fill_rect(block_x, 22, 7, 7, DIRT);
        canvas.fill_rect(block_x, 22, 7, 2, DIRT_EDGE);
        let text_x = if right {
            block_x - 4 - cwid
        } else {
            block_x + 11
        };
        canvas.text(text_x, 22, &count, DIM, 1);
    }
}

fn draw_result(world: &World, canvas: &mut Canvas, winner: Option<usize>) {
    let (w, h) = (canvas.width() as i32, canvas.height() as i32);
    // Dim the arena so the panel is the one thing to read.
    canvas.shade_rect(0, HUD, w, h - HUD, rgb(0, 0, 0), 140);
    let (msg, accent) = match winner {
        Some(i) => (format!("PLAYER {} WINS", i + 1), COLORS[i]),
        None => ("DRAW".to_string(), TEXT),
    };
    let lives: Vec<String> = world
        .fighters
        .iter()
        .map(|f| f.stocks.to_string())
        .collect();
    let detail = format!("LIVES LEFT {}", lives.join(" - "));
    let hint = "ENTER: PLAY AGAIN    ESC: QUIT";
    let scale = 3;
    let tw = Canvas::text_width(&msg, scale) - scale;
    let dw = Canvas::text_width(&detail, 1) - 1;
    let hw = Canvas::text_width(hint, 1) - 1;
    let box_w = tw.max(hw).max(dw) + 40;
    let box_h = 7 * scale + 52;
    let (bx, by) = ((w - box_w) / 2, HUD + (h - HUD - box_h) / 2);
    canvas.fill_rect(bx, by, box_w, box_h, BAR);
    canvas.outline_rect(bx, by, box_w, box_h, accent);
    canvas.fill_rect(bx, by, box_w, 3, accent);
    canvas.text((w - tw) / 2, by + 14, &msg, accent, scale);
    canvas.text((w - dw) / 2, by + 14 + 7 * scale + 8, &detail, TEXT, 1);
    canvas.text((w - hw) / 2, by + box_h - 13, hint, DIM, 1);
}
