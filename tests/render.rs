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

/// Pixels of `color` in the status bar, as (count, leftmost x, rightmost x).
fn in_bar(c: &Canvas, color: u32) -> (usize, i32, i32) {
    let (mut n, mut lo, mut hi) = (0, i32::MAX, i32::MIN);
    for y in 0..render::HUD - 1 {
        for x in 0..c.width() as i32 {
            if c.get(x, y) == Some(color) {
                n += 1;
                lo = lo.min(x);
                hi = hi.max(x);
            }
        }
    }
    (n, lo, hi)
}

#[test]
fn many_lives_never_collide_or_leave_the_bar() {
    // Review finding: 20+ lives drew P2's pips over P1's (tuning allows 99).
    let (mut t, a) = load_data(Path::new(env!("CARGO_MANIFEST_DIR"))).expect("data");
    for lives in [3.0, 20.0, 99.0] {
        t.stocks = lives;
        let c = frame(&World::new(t.clone(), a.clone()));
        let (n1, _, right1) = in_bar(&c, engine::rgb(240, 132, 60));
        let (n2, left2, _) = in_bar(&c, engine::rgb(70, 200, 190));
        assert!(n1 > 0 && n2 > 0, "{lives} lives: both sides drawn");
        assert!(
            right1 < left2,
            "{lives} lives: P1 ends at {right1}, P2 starts at {left2}"
        );
    }
}

#[test]
fn huge_damage_is_drawn_whole() {
    // Review finding: "1000%" ran under the block icon.
    let mut w = world();
    w.fighters[0].damage = 1234.0;
    let c = frame(&w);
    let color = render::damage_color(1234.0);
    let mut alone = Canvas::new(200, 40);
    alone.text(0, 0, "1234%", color, 2);
    let want = alone.pixels().iter().filter(|&&p| p == color).count();
    let (got, _, _) = in_bar(&c, color);
    assert!(got >= want, "all {want} damage pixels visible, got {got}");
}

#[test]
fn damage_is_drawn_at_double_size() {
    // Review finding: no test noticed the damage text shrinking to scale 1.
    let mut w = world();
    w.fighters[0].damage = 88.0;
    let c = frame(&w);
    let color = render::damage_color(88.0);
    let rows = (0..render::HUD)
        .filter(|&y| (0..c.width() as i32 / 2).any(|x| c.get(x, y) == Some(color)))
        .count();
    assert_eq!(rows, 14, "7-pixel font at scale 2");
}

#[test]
fn name_tags_stay_visible_at_the_top_of_the_arena() {
    // Review finding: the tag was drawn under the status bar and vanished.
    let mut w = world();
    for _ in 0..60 {
        w.step([Input::default(); 2]);
    }
    let h = w.tuning().fighter_height;
    w.fighters[0].pos.y = h + 0.1; // head just below the bar
    let c = frame(&w);
    let orange = engine::rgb(240, 132, 60);
    // Orange outside the fighter's body box is the tag (the body is
    // orange too, and nothing else orange is drawn in the arena).
    let (min, max) = w.body(0);
    let px = |v: f32| (v * render::TILE as f32).round() as i32;
    let (bx0, bx1) = (px(min.x) - 1, px(max.x) + 1);
    let (by0, by1) = (px(min.y) + render::HUD - 1, px(max.y) + render::HUD + 1);
    let tag = (render::HUD..c.height() as i32)
        .flat_map(|y| (0..c.width() as i32).map(move |x| (x, y)))
        .filter(|&(x, y)| !(bx0 <= x && x < bx1 && by0 <= y && y < by1))
        .filter(|&(x, y)| c.get(x, y) == Some(orange))
        .count();
    assert!(tag > 10, "P1's tag is visible in the arena: {tag} px");
}

#[test]
fn a_fighter_just_past_the_right_edge_gets_an_arrow() {
    // Review finding: strict comparisons left a fighter at exactly the edge
    // invisible, with no arrow.
    let mut w = world();
    for _ in 0..60 {
        w.step([Input::default(); 2]);
    }
    let width = w.arena.width() as f32;
    w.fighters[1].pos.x = width + w.tuning().fighter_width / 2.0;
    let c = frame(&w);
    let teal = engine::rgb(70, 200, 190);
    let cw = c.width() as i32;
    let arrow = (render::HUD..c.height() as i32)
        .flat_map(|y| (cw - 40..cw).map(move |x| (x, y)))
        .filter(|&(x, y)| c.get(x, y) == Some(teal))
        .count();
    assert!(arrow > 50, "arrow and tag at the right edge: {arrow}");
}

#[test]
fn name_tags_of_overlapping_fighters_do_not_collide() {
    // Seen in the real window: fighters standing together drew "P2P1" with
    // the tags touching or covering each other.
    let mut w = world();
    for _ in 0..60 {
        w.step([Input::default(); 2]);
    }
    w.fighters[1].pos = w.fighters[0].pos;
    let c = frame(&w);
    let (min, max) = w.body(0);
    let px = |v: f32| (v * render::TILE as f32).round() as i32;
    let body = |x: i32, y: i32| {
        px(min.x) - 1 <= x
            && x <= px(max.x)
            && px(min.y) + render::HUD - 1 <= y
            && y <= px(max.y) + render::HUD
    };
    let tag_box = |color: u32| {
        let pts: Vec<(i32, i32)> = (render::HUD..c.height() as i32)
            .flat_map(|y| (0..c.width() as i32).map(move |x| (x, y)))
            .filter(|&(x, y)| !body(x, y) && c.get(x, y) == Some(color))
            .collect();
        assert!(pts.len() > 10, "tag {color:06x} visible: {} px", pts.len());
        let ys: Vec<i32> = pts.iter().map(|p| p.1).collect();
        (*ys.iter().min().unwrap(), *ys.iter().max().unwrap())
    };
    let (a0, a1) = tag_box(engine::rgb(240, 132, 60));
    let (b0, b1) = tag_box(engine::rgb(70, 200, 190));
    assert!(
        a1 < b0 || b1 < a0,
        "tags stacked, not side by side: P1 rows {a0}-{a1}, P2 rows {b0}-{b1}"
    );
}
