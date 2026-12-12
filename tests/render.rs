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

/// WCAG relative luminance of a colour.
fn luminance(c: u32) -> f64 {
    let ch = |v: u32| {
        let v = f64::from(v & 0xFF) / 255.0;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(c >> 16) + 0.7152 * ch(c >> 8) + 0.0722 * ch(c)
}

fn contrast(a: u32, b: u32) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[test]
fn everything_in_the_status_bar_stands_out_from_it() {
    // Readable at a glance (pillar 3): every colour drawn on the bar, at any
    // damage, meets WCAG's 3:1 for interface parts against the bar.
    let mut w = world();
    w.fighters[0].damage = 95.0;
    w.fighters[1].damage = 170.0;
    w.fighters[1].stocks = 1;
    let c = frame(&w);
    let bar = c.get(c.width() as i32 / 2, 2).expect("bar pixel");
    let mut seen = std::collections::BTreeMap::new();
    for p in &c.pixels()[..c.width() * (render::HUD as usize - 1)] {
        *seen.entry(*p).or_insert(0usize) += 1;
    }
    for (color, n) in seen {
        if color != bar {
            let r = contrast(color, bar);
            assert!(r >= 3.0, "{color:06x} ({n} px) is {r:.2}:1 on the bar");
        }
    }
}

#[test]
fn damage_text_is_large_and_grows_hotter() {
    let cold = render::damage_color(0.0);
    let hot = render::damage_color(170.0);
    assert_ne!(cold, hot);
    assert!(
        hot >> 16 > 200 && (hot >> 8) & 0xFF < 100,
        "high damage reads red"
    );
    assert!(
        contrast(hot, engine::rgb(10, 10, 20)) >= 4.5,
        "and stays readable"
    );
}

#[test]
fn the_background_has_no_hard_seam() {
    // The sky is one gradient: no row-to-row jump bigger than a shade.
    let c = frame(&world());
    let x = 2; // left edge: sky only, no tiles
    for y in render::HUD + 1..c.height() as i32 {
        let (a, b) = (c.get(x, y - 1).unwrap(), c.get(x, y).unwrap());
        let jump = [16, 8, 0]
            .iter()
            .map(|s| ((a >> s) & 0xFF).abs_diff((b >> s) & 0xFF))
            .max()
            .unwrap();
        assert!(jump <= 2, "seam at row {y}: {a:06x} to {b:06x}");
    }
}

#[test]
fn a_fighter_off_screen_gets_a_named_arrow_at_the_edge() {
    let mut w = world();
    for _ in 0..60 {
        w.step([Input::default(); 2]);
    }
    w.fighters[1].pos.x = -4.0;
    let c = frame(&w);
    let teal = engine::rgb(70, 200, 190);
    let near_left_edge = (render::HUD..c.height() as i32)
        .flat_map(|y| (0..40).map(move |x| (x, y)))
        .filter(|&(x, y)| c.get(x, y) == Some(teal))
        .count();
    assert!(
        near_left_edge > 50,
        "an arrow and a P2 label at the left edge, not a bare dot: {near_left_edge}"
    );
}

#[test]
fn the_result_panel_dims_the_arena_and_sits_in_its_middle() {
    let mut w = world();
    w.fighters[0].stocks = 1;
    w.fighters[0].pos.y = 1_000.0;
    w.step([Input::default(); 2]);
    let (before, after) = (frame(&world()), frame(&w));
    // A sky pixel far from the panel is darker once the match is over.
    let (x, y) = (2, render::HUD + 2);
    let lum = |c: &Canvas| luminance(c.get(x, y).unwrap());
    assert!(lum(&after) < lum(&before) * 0.7, "arena dimmed");
    // The panel's coloured top edge is centred left to right.
    let teal = engine::rgb(70, 200, 190);
    let rows: Vec<i32> = (render::HUD..after.height() as i32)
        .filter(|&y| {
            (0..after.width() as i32)
                .filter(|&x| after.get(x, y) == Some(teal))
                .count()
                > 100
        })
        .collect();
    let y = *rows.first().expect("panel edge in the winner's colour");
    let xs: Vec<i32> = (0..after.width() as i32)
        .filter(|&x| after.get(x, y) == Some(teal))
        .collect();
    let (l, r) = (xs[0], after.width() as i32 - 1 - xs[xs.len() - 1]);
    assert!((l - r).abs() <= 1, "centred: {l} px left, {r} px right");
}
