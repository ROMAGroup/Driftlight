//! Drawing checks without a window: frames are drawn to a canvas and read
//! back. Pictures for people are in the PR; these guard the rules of what
//! must be visible.

use std::path::Path;

use driftlight::{Input, World, load_data, render};
use engine::Canvas;

fn frame(world: &World) -> Canvas {
    let (w, h) = render::canvas_size(world);
    let mut c = Canvas::new(w, h);
    render::draw(world, &mut c);
    c
}

fn world() -> World {
    let (t, a) = load_data(Path::new(env!("CARGO_MANIFEST_DIR"))).expect("data loads");
    World::new(t, a)
}

fn count(c: &Canvas, color: u32) -> usize {
    c.pixels().iter().filter(|&&p| p == color).count()
}

#[test]
fn canvas_fits_the_arena_and_status_bar() {
    let w = world();
    let (cw, ch) = render::canvas_size(&w);
    assert_eq!(cw, w.arena.width() * render::TILE as usize);
    assert_eq!(
        ch,
        w.arena.height() * render::TILE as usize + render::HUD as usize
    );
}

/// Pixels of `color` below the status bar, where the arena is drawn.
fn count_in_arena(c: &Canvas, color: u32) -> usize {
    c.pixels()[c.width() * render::HUD as usize..]
        .iter()
        .filter(|&&p| p == color)
        .count()
}

#[test]
fn both_fighters_are_drawn() {
    // Counted below the status bar: the bar's labels use the same colours,
    // so a whole-frame count passes with no fighter drawn at all.
    let c = frame(&world());
    assert!(
        count_in_arena(&c, engine::rgb(240, 132, 60)) > 200,
        "player 1"
    );
    assert!(
        count_in_arena(&c, engine::rgb(70, 200, 190)) > 200,
        "player 2"
    );
}

#[test]
fn attacks_show_a_warning_before_they_hit() {
    let mut w = world();
    for _ in 0..120 {
        w.step([Input::default(); 2]);
    }
    let warn = engine::rgb(255, 230, 120);
    assert_eq!(count(&frame(&w), warn), 0);
    let heavy = Input {
        heavy: true,
        ..Input::default()
    };
    w.step([heavy, Input::default()]);
    assert!(
        count(&frame(&w), warn) > 0,
        "startup shows the warning line"
    );
}

#[test]
fn match_end_says_who_won() {
    let mut w = world();
    w.fighters[0].stocks = 1;
    w.fighters[0].pos.y = 1_000.0;
    w.step([Input::default(); 2]);
    let before = frame(&world());
    let after = frame(&w);
    assert_ne!(before, after);
    // The result panel's text colour appears only once the match is over.
    let text = engine::rgb(236, 236, 240);
    assert!(count(&after, text) > count(&before, text) + 100);
}
