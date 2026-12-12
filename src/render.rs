//! Draws a match onto the engine's canvas. Reads the world, never changes
//! it. Every attack shows a thin warning before it is live (pillar 3).

use engine::{Canvas, Rgb, rgb};

use crate::arena::Tile;
use crate::world::{Action, Attack, FIGHTERS, Outcome, World};

/// Pixels per tile.
pub const TILE: i32 = 16;
/// Height of the status bar above the arena, in pixels.
pub const HUD: i32 = 28;

const SKY: Rgb = rgb(18, 20, 38);
const SKY_LOW: Rgb = rgb(26, 24, 52);
const DIRT: Rgb = rgb(132, 88, 52);
const DIRT_EDGE: Rgb = rgb(166, 118, 70);
const STONE: Rgb = rgb(96, 100, 112);
const STONE_EDGE: Rgb = rgb(128, 134, 148);
const TEXT: Rgb = rgb(236, 236, 240);
const DIM: Rgb = rgb(150, 150, 165);
const WARN: Rgb = rgb(255, 230, 120);
const COLORS: [Rgb; FIGHTERS] = [rgb(240, 132, 60), rgb(70, 200, 190)];
const LIGHT_COLORS: [Rgb; FIGHTERS] = [rgb(255, 196, 140), rgb(170, 245, 236)];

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

/// Draws the whole frame.
pub fn draw(world: &World, canvas: &mut Canvas) {
    let (w, h) = (canvas.width() as i32, canvas.height() as i32);
    canvas.fill_rect(0, 0, w, h / 2, SKY);
    canvas.fill_rect(0, h / 2, w, h - h / 2, SKY_LOW);
    draw_tiles(world, canvas);
    for i in 0..FIGHTERS {
        draw_fighter(world, canvas, i);
    }
    draw_hud(world, canvas);
}

fn draw_tiles(world: &World, canvas: &mut Canvas) {
    for y in 0..world.arena.height() as i32 {
        for x in 0..world.arena.width() as i32 {
            let (fill, edge) = match world.arena.get(x, y) {
                Tile::Empty => continue,
                Tile::Dirt => (DIRT, DIRT_EDGE),
                Tile::Stone => (STONE, STONE_EDGE),
            };
            let (sx, sy) = (x * TILE, y * TILE + HUD);
            canvas.fill_rect(sx, sy, TILE, TILE, fill);
            if !world.arena.get(x, y - 1).solid() {
                canvas.fill_rect(sx, sy, TILE, 3, edge);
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

    // Off screen: a marker at the nearest edge, so nobody gets lost.
    let (cw, ch) = (canvas.width() as i32, canvas.height() as i32);
    if x + bw < 0 || x > cw || y + bh < HUD || y > ch {
        let mx = (x + bw / 2).clamp(2, cw - 8);
        let my = (y + bh / 2).clamp(HUD + 2, ch - 8);
        canvas.fill_rect(mx, my, 6, 6, COLORS[i]);
        return;
    }

    let blink = f.invulnerable > 0 && (world.tick / 4) % 2 == 0;
    let body = if f.hitstun > 0 || blink {
        LIGHT_COLORS[i]
    } else {
        COLORS[i]
    };
    canvas.fill_rect(x, y, bw, bh, body);
    // Eye on the facing side.
    let eye_x = if f.facing > 0 { x + bw - 5 } else { x + 2 };
    canvas.fill_rect(eye_x, y + 5, 3, 3, SKY);

    if let Action::Attacking { attack, tick, .. } = f.action {
        let (startup, active, reach) = match attack {
            Attack::Light => (t.light_startup, t.light_active, t.light_reach),
            Attack::Heavy => (t.heavy_startup, t.heavy_active, t.heavy_reach),
        };
        let (startup, active) = (startup as u32, active as u32);
        let reach_px = px(reach);
        let hx = if f.facing > 0 { x + bw } else { x - reach_px };
        if tick < startup {
            // Warning: a thin line where the hit will land.
            canvas.fill_rect(hx, y + bh / 2, reach_px, 1, WARN);
        } else if tick < startup + active {
            canvas.fill_rect(hx, y + bh / 4, reach_px, bh / 2, LIGHT_COLORS[i]);
        }
    }
    if let Action::Dodging { .. } = f.action {
        canvas.outline_rect(x - 2, y - 2, bw + 4, bh + 4, TEXT);
    }
}

fn draw_hud(world: &World, canvas: &mut Canvas) {
    let w = canvas.width() as i32;
    canvas.fill_rect(0, 0, w, HUD, rgb(10, 10, 20));
    for (i, f) in world.fighters.iter().enumerate() {
        let label = format!("P{} {:>3}%", i + 1, f.damage.round() as i32);
        let detail = format!("LIVES {}  BLOCKS {}", f.stocks, f.blocks);
        let x = if i == 0 {
            6
        } else {
            w - 6 - Canvas::text_width(&detail, 1)
        };
        canvas.text(x, 4, &label, COLORS[i], 1);
        canvas.text(x, 16, &detail, DIM, 1);
    }
    if let Outcome::Over(winner) = world.outcome {
        let msg = match winner {
            Some(i) => format!("PLAYER {} WINS", i + 1),
            None => "DRAW".to_string(),
        };
        let scale = 3;
        let tw = Canvas::text_width(&msg, scale);
        let y = HUD + 40;
        let hint = "ENTER: PLAY AGAIN   ESC: QUIT";
        let hw = Canvas::text_width(hint, 1);
        let box_w = tw.max(hw) + 16;
        let panel = rgb(10, 10, 20);
        canvas.fill_rect((w - box_w) / 2, y - 8, box_w, 7 * scale + 30, panel);
        canvas.text((w - tw) / 2, y, &msg, TEXT, scale);
        canvas.text((w - hw) / 2, y + 7 * scale + 10, hint, DIM, 1);
    }
}
