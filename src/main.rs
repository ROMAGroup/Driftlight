//! Headless run: plays one seeded run with the seek bot and prints a
//! summary. There is no window yet; see AGENTS.md "Status".

use std::path::PathBuf;
use std::process::ExitCode;

use driftlight::{Phase, TICKS_PER_SECOND, Tuning, World, seek_nearest};

const USAGE: &str = "usage: driftlight [--seed N] [--seconds N] [--tuning PATH]";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("driftlight: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut seed: u64 = 1;
    let mut seconds: u64 = 120;
    let mut tuning_path = PathBuf::from("data/tuning.toml");
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or(format!("{name} needs a value. {USAGE}"));
        match arg.as_str() {
            "--seed" => {
                seed = value("--seed")?
                    .parse()
                    .map_err(|_| format!("--seed must be a whole number. {USAGE}"))?
            }
            "--seconds" => {
                seconds = value("--seconds")?
                    .parse()
                    .map_err(|_| format!("--seconds must be a whole number. {USAGE}"))?
            }
            "--tuning" => tuning_path = PathBuf::from(value("--tuning")?),
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            other => return Err(format!("unknown argument `{other}`. {USAGE}")),
        }
    }

    let tuning = Tuning::load(&tuning_path).map_err(|e| e.to_string())?;
    let mut world = World::new(tuning, seed);
    let max_ticks = seconds.saturating_mul(u64::from(TICKS_PER_SECOND));
    while world.tick < max_ticks && world.phase == Phase::Running {
        let input = seek_nearest(&world);
        world.step(input);
    }
    let survived = world.tick as f64 / f64::from(TICKS_PER_SECOND);
    let ended = match world.phase {
        Phase::Running => "time limit",
        Phase::Dark => "light ran out",
    };
    println!(
        "seed {seed}: {} sparks, survived {survived:.1}s ({ended}), light {:.2}, fingerprint {:016x}",
        world.collected,
        world.light,
        world.fingerprint()
    );
    Ok(())
}
