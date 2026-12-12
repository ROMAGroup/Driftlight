//! `playtest`: Driftlight's headless playtest. See `src/lib.rs` and
//! `docs/playtest.md`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use driftlight::{Arena, Tuning, World};
use playtest::{Config, matches, read_replays, replay};

const USAGE: &str = "\
usage:
  playtest [--matches N] [--seed N] [--seconds N] [--root DIR] [--replays DIR]
           [--json FILE] [--markdown FILE] [--annotate]
      Checks every replay, then plays bot matches with every check on.
      Exit 1 if anything failed; warnings alone exit 0.
  playtest record --seed N [--seconds N] [--root DIR] --out FILE.replay
      Records a full-bot match as a replay.
  playtest rerecord FILE.replay... [--root DIR]
      Keeps each replay's inputs and records what they now produce.";

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(msg) => {
            eprintln!("playtest: {msg}");
            ExitCode::from(2)
        }
    }
}

struct Data {
    tuning: Tuning,
    arena: Arena,
    hash: u64,
}

fn load(root: &Path) -> Result<Data, String> {
    let read = |p: &str| {
        let path = root.join(p);
        std::fs::read(&path).map_err(|e| format!("can't read {}: {e}", path.display()))
    };
    let (t, a) = (read("data/tuning.toml")?, read("data/arena.txt")?);
    let text =
        |b: &[u8], p: &str| String::from_utf8(b.to_vec()).map_err(|_| format!("{p} is not UTF-8"));
    Ok(Data {
        tuning: Tuning::parse(&text(&t, "data/tuning.toml")?).map_err(|e| e.to_string())?,
        arena: Arena::parse(&text(&a, "data/arena.txt")?).map_err(|e| e.to_string())?,
        hash: replay::data_hash(&t, &a),
    })
}

fn value(args: &mut impl Iterator<Item = String>, name: &str) -> Result<String, String> {
    args.next().ok_or(format!("{name} needs a value.\n{USAGE}"))
}

fn number(args: &mut impl Iterator<Item = String>, name: &str) -> Result<u64, String> {
    value(args, name)?
        .parse()
        .map_err(|_| format!("{name} must be a whole number.\n{USAGE}"))
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("can't write {}: {e}", path.display()))
}

fn run() -> Result<ExitCode, String> {
    let mut args = std::env::args().skip(1).peekable();
    match args.peek().map(String::as_str) {
        Some("record") => {
            args.next();
            record(args)
        }
        Some("rerecord") => {
            args.next();
            rerecord(args)
        }
        _ => check(args),
    }
}

fn check(mut args: impl Iterator<Item = String>) -> Result<ExitCode, String> {
    let mut config = Config::default();
    let mut root = PathBuf::from(".");
    let mut replays: Option<PathBuf> = None;
    let (mut json, mut markdown, mut annotate) = (None, None, false);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--matches" => {
                config.matches = u32::try_from(number(&mut args, "--matches")?)
                    .map_err(|_| "--matches is too large".to_string())?
            }
            "--seed" => config.seed = number(&mut args, "--seed")?,
            "--seconds" => config.seconds = number(&mut args, "--seconds")?,
            "--root" => root = PathBuf::from(value(&mut args, "--root")?),
            "--replays" => replays = Some(PathBuf::from(value(&mut args, "--replays")?)),
            "--json" => json = Some(PathBuf::from(value(&mut args, "--json")?)),
            "--markdown" => markdown = Some(PathBuf::from(value(&mut args, "--markdown")?)),
            "--annotate" => annotate = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(ExitCode::SUCCESS);
            }
            other => return Err(format!("unknown argument `{other}`.\n{USAGE}")),
        }
    }
    let data = load(&root)?;
    let dir = replays.unwrap_or_else(|| root.join("playtest/replays"));
    let files = read_replays(&dir)?;
    let mut report = playtest::run(&data.tuning, &data.arena, data.hash, &files, &config);
    // The commit under test, when CI provides it. Only recorded, never trusted.
    report.commit = std::env::var("GITHUB_SHA").unwrap_or_default();
    let md = report.to_markdown();
    print!("{md}");
    if let Some(p) = json {
        write(&p, &report.to_json())?;
    }
    if let Some(p) = markdown {
        write(&p, &md)?;
    }
    if annotate {
        println!("{}", report.annotation());
    }
    Ok(if report.result() == "fail" {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

fn record(mut args: impl Iterator<Item = String>) -> Result<ExitCode, String> {
    let (mut seed, mut seconds, mut root, mut out) = (None, 300, PathBuf::from("."), None);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seed" => seed = Some(number(&mut args, "--seed")?),
            "--seconds" => seconds = number(&mut args, "--seconds")?,
            "--root" => root = PathBuf::from(value(&mut args, "--root")?),
            "--out" => out = Some(PathBuf::from(value(&mut args, "--out")?)),
            other => return Err(format!("unknown argument `{other}`.\n{USAGE}")),
        }
    }
    let (seed, out) = match (seed, out) {
        (Some(s), Some(o)) => (s, o),
        _ => return Err(format!("record needs --seed and --out.\n{USAGE}")),
    };
    let data = load(&root)?;
    let inputs = matches::bot_inputs(&data.tuning, &data.arena, seed, matches::ticks(seconds));
    let expect = replay::simulate(World::new(data.tuning, data.arena), &inputs);
    let r = replay::Replay {
        notes: vec![format!(
            "Full-bot match, seed {seed}. Recorded by `playtest record`."
        )],
        data: data.hash,
        inputs,
        expect,
    };
    write(&out, &replay::write(&r))?;
    println!(
        "recorded {} ticks to {}: {}",
        r.expect.ticks,
        out.display(),
        r.expect.outcome
    );
    Ok(ExitCode::SUCCESS)
}

fn rerecord(mut args: impl Iterator<Item = String>) -> Result<ExitCode, String> {
    let (mut root, mut files) = (PathBuf::from("."), Vec::new());
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--root" => root = PathBuf::from(value(&mut args, "--root")?),
            _ => files.push(PathBuf::from(arg)),
        }
    }
    if files.is_empty() {
        return Err(format!("rerecord needs replay files.\n{USAGE}"));
    }
    let data = load(&root)?;
    for path in files {
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("can't read {}: {e}", path.display()))?;
        // Only the inputs are kept; a half-written file still has those.
        let mut r = replay::parse(&text)
            .or_else(|_| {
                replay::parse(&format!(
                    "{text}\nend 0 playing 0 hits=0 kos=0 dug=0 placed=0\n"
                ))
            })
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let before = r.expect.clone();
        r.expect = replay::simulate(
            World::new(data.tuning.clone(), data.arena.clone()),
            &r.inputs,
        );
        r.data = data.hash;
        write(&path, &replay::write(&r))?;
        let changed = if before == r.expect {
            "unchanged"
        } else {
            "changed"
        };
        println!(
            "{}: {changed}, {} after {} ticks",
            path.display(),
            r.expect.outcome,
            r.expect.ticks
        );
    }
    Ok(ExitCode::SUCCESS)
}
