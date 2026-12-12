//! Play Driftlight in a window: you against the bot, or two players on one
//! keyboard with `--two`. Controls are listed in `src/controls.rs`.

use std::path::PathBuf;
use std::process::ExitCode;

use driftlight::controls::{PLAYER_1, PLAYER_2};
use driftlight::{Arena, Bot, Outcome, Tuning, World, load_data, render};
use engine::{Canvas, Game, Key, Keys, Settings};

const USAGE: &str = "usage: driftlight [--two] [--seed N] [--root DIR]
  --two      two players on one keyboard (default: you against the bot)
  --seed N   the bot's random seed
  --root DIR folder holding data/ (default: the current folder)
keys: player 1  A D move, W jump, S/Q aim down/up, F light, G heavy,
                Left Shift dodge, E dig, R place
      player 2  arrows move, Up jump, Down/I aim down/up, K light, L heavy,
                Right Shift dodge, O dig, P place
      Enter plays again after a match, Esc quits";

struct Play {
    tuning: Tuning,
    arena: Arena,
    world: World,
    bot: Option<Bot>,
    seed: u64,
    matches: u64,
}

impl Play {
    fn restart(&mut self) {
        self.matches += 1;
        self.world = World::new(self.tuning.clone(), self.arena.clone());
        if self.bot.is_some() {
            self.bot = Some(Bot::new(1, self.seed.wrapping_add(self.matches)));
        }
    }
}

impl Game for Play {
    fn update(&mut self, keys: &Keys) -> bool {
        if keys.held(Key::Escape) {
            return false;
        }
        if self.world.outcome != Outcome::Playing {
            if keys.held(Key::Enter) {
                self.restart();
            }
            return true;
        }
        let p1 = PLAYER_1.read(keys);
        let p2 = match &mut self.bot {
            Some(bot) => bot.think(&self.world),
            None => PLAYER_2.read(keys),
        };
        self.world.step([p1, p2]);
        true
    }

    fn draw(&self, canvas: &mut Canvas) {
        render::draw(&self.world, canvas);
    }
}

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
    let mut two = false;
    let mut seed: u64 = 1;
    let mut root = PathBuf::from(".");
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--two" => two = true,
            "--seed" => {
                seed = args
                    .next()
                    .and_then(|s| s.parse().ok())
                    .ok_or(format!("--seed needs a whole number.\n{USAGE}"))?
            }
            "--root" => {
                root = PathBuf::from(
                    args.next()
                        .ok_or(format!("--root needs a folder.\n{USAGE}"))?,
                )
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            other => return Err(format!("unknown argument `{other}`.\n{USAGE}")),
        }
    }
    let (tuning, arena) = load_data(&root)
        .map_err(|e| format!("{e}. Run from the repository folder or pass --root."))?;
    let world = World::new(tuning.clone(), arena.clone());
    let (width, height) = render::canvas_size(&world);
    let play = Play {
        tuning,
        arena,
        world,
        bot: (!two).then(|| Bot::new(1, seed)),
        seed,
        matches: 0,
    };
    let settings = Settings {
        title: "Driftlight".into(),
        width,
        height,
        scale: 2,
    };
    engine::run(settings, play).map_err(|e| e.to_string())
}
