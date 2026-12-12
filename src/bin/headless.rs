//! Headless match: two bots play one match and a summary is printed. With
//! `--shot FILE` the last frame is saved as a PPM image, no window needed.

use std::path::PathBuf;
use std::process::ExitCode;

use driftlight::{Bot, Outcome, TICKS_PER_SECOND, World, load_data, render};
use engine::Canvas;

const USAGE: &str = "usage: headless [--seed N] [--seconds N] [--root DIR] [--shot FILE.ppm]";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("driftlight: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn number(args: &mut impl Iterator<Item = String>, name: &str) -> Result<u64, String> {
    args.next()
        .ok_or(format!("{name} needs a value. {USAGE}"))?
        .parse()
        .map_err(|_| format!("{name} must be a whole number. {USAGE}"))
}

fn run() -> Result<(), String> {
    let mut seed: u64 = 1;
    let mut seconds: u64 = 300;
    let mut root = PathBuf::from(".");
    let mut shot: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seed" => seed = number(&mut args, "--seed")?,
            "--seconds" => seconds = number(&mut args, "--seconds")?,
            "--root" => {
                root = PathBuf::from(
                    args.next()
                        .ok_or(format!("--root needs a value. {USAGE}"))?,
                )
            }
            "--shot" => {
                shot = Some(PathBuf::from(
                    args.next().ok_or(format!("--shot needs a file. {USAGE}"))?,
                ))
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            other => return Err(format!("unknown argument `{other}`. {USAGE}")),
        }
    }

    let (tuning, arena) = load_data(&root).map_err(|e| e.to_string())?;
    let mut world = World::new(tuning, arena);
    let mut bots = [Bot::new(0, seed), Bot::new(1, seed.wrapping_add(1))];
    let (mut hits, mut dug, mut placed) = (0, 0, 0);
    let max_ticks = seconds.saturating_mul(u64::from(TICKS_PER_SECOND));
    while world.tick < max_ticks && world.outcome == Outcome::Playing {
        let inputs = [bots[0].think(&world), bots[1].think(&world)];
        world.step(inputs);
        for e in &world.events {
            match e {
                driftlight::Event::Hit { .. } => hits += 1,
                driftlight::Event::Dug(..) => dug += 1,
                driftlight::Event::Placed(..) => placed += 1,
                driftlight::Event::KnockedOut(_) => {}
            }
        }
    }
    let secs = world.tick as f64 / f64::from(TICKS_PER_SECOND);
    let result = match world.outcome {
        Outcome::Playing => "time limit".to_string(),
        Outcome::Over(Some(w)) => format!("player {} won", w + 1),
        Outcome::Over(None) => "draw".to_string(),
    };
    let lives: Vec<String> = world
        .fighters
        .iter()
        .map(|f| f.stocks.to_string())
        .collect();
    println!(
        "seed {seed}: {result} after {secs:.1}s, lives {}, {hits} hits, {dug} dug, {placed} placed, fingerprint {:016x}",
        lives.join("-"),
        world.fingerprint()
    );
    if let Some(path) = shot {
        let (w, h) = render::canvas_size(&world);
        let mut canvas = Canvas::new(w, h);
        render::draw(&world, &mut canvas);
        std::fs::write(&path, canvas.to_ppm())
            .map_err(|e| format!("can't write {}: {e}", path.display()))?;
        println!("frame saved to {}", path.display());
    }
    Ok(())
}
