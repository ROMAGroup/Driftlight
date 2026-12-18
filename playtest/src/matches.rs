//! Bot-vs-bot matches with every check switched on: physics after every
//! tick, a replay of the recorded inputs to catch desyncs, and panics caught
//! and reported instead of ending the run.

use std::panic::{AssertUnwindSafe, catch_unwind};

use driftlight::{
    Action, Arena, Attack, Bot, Event, FIGHTERS, Input, Outcome, Rng, TICKS_PER_SECOND, Tuning,
    World,
};

use crate::checks;

/// What went wrong, by kind. Every kind fails the playtest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// A physics or bookkeeping rule broke ([`checks::check`]).
    Physics,
    /// The same inputs gave a different match.
    Desync,
    /// The rules panicked.
    Crash,
    /// A recorded replay no longer plays out as recorded.
    Replay,
    /// Full-bot matches surely end with no result too often: bots that
    /// can't finish a match can't test the rules.
    Stalls,
}

impl Kind {
    /// Its name in reports.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Physics => "physics",
            Kind::Desync => "desync",
            Kind::Crash => "crash",
            Kind::Replay => "replay",
            Kind::Stalls => "stalls",
        }
    }
}

/// One problem found, with where to reproduce it.
#[derive(Debug, Clone, PartialEq)]
pub struct Issue {
    /// What kind of problem.
    pub kind: Kind,
    /// Which match or replay, in words that reproduce it.
    pub source: String,
    /// The tick it showed up on.
    pub tick: u64,
    /// What broke.
    pub detail: String,
}

/// How one side chooses its buttons: the game's bot, or the bot held to a
/// single option, to find out whether that option alone beats the full bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Policy {
    /// The game's bot as it is.
    Mixed,
    /// The bot, but every attack it starts is a light attack.
    LightOnly,
    /// The bot, but every attack it starts is a heavy attack.
    HeavyOnly,
    /// The bot, but it dodges every attack it sees coming when it can.
    AlwaysDodge,
    /// Not the bot: random buttons, each set held for a few ticks. Drives
    /// every input the bots never press (placing, aiming up and down,
    /// digging anywhere), so the physics checks see those paths too.
    Mash,
}

impl Policy {
    /// Every policy held to one option, tested against [`Policy::Mixed`].
    pub const SINGLE_MOVE: [Policy; 3] =
        [Policy::LightOnly, Policy::HeavyOnly, Policy::AlwaysDodge];

    /// Its name in reports.
    pub fn name(self) -> &'static str {
        match self {
            Policy::Mixed => "mixed",
            Policy::LightOnly => "light-only",
            Policy::HeavyOnly => "heavy-only",
            Policy::AlwaysDodge => "always-dodge",
            Policy::Mash => "mash",
        }
    }

    /// Turns the bot's buttons into this policy's. `last` is what this
    /// side pressed last tick, so presses stay presses. `seed` is the
    /// match's, so [`Policy::Mash`] repeats exactly.
    fn apply(self, world: &World, me: usize, bot: Input, last: Input, seed: u64) -> Input {
        let mut out = bot;
        let wants_attack = bot.light || bot.heavy;
        match self {
            Policy::Mixed => {}
            Policy::Mash => out = mash(seed, me, world.tick),
            Policy::LightOnly => {
                out.heavy = false;
                out.light = wants_attack && !last.light;
            }
            Policy::HeavyOnly => {
                out.light = false;
                out.heavy = wants_attack && !last.heavy;
            }
            Policy::AlwaysDodge => {
                let them = (me + 1) % FIGHTERS;
                if world.in_play(me) && world.in_play(them) {
                    let t = world.tuning();
                    let gap = (world.fighters[them].pos.x - world.fighters[me].pos.x).abs();
                    let coming = matches!(world.fighters[them].action, Action::Attacking { .. })
                        && gap < t.fighter_width + t.heavy_reach + 1.0;
                    if coming && world.fighters[me].dodge_cooldown == 0 {
                        out.dodge = !last.dodge;
                    }
                }
            }
        }
        out
    }
}

/// Ticks each random button set is held for, so holds and presses both
/// happen.
const MASH_HOLD: u64 = 6;

/// Random buttons for side `me` at `tick`: a pure function of its
/// arguments, so a mash match replays exactly.
fn mash(seed: u64, me: usize, tick: u64) -> Input {
    let mut rng = Rng::new(
        seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (me as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
            ^ (tick / MASH_HOLD),
    );
    let x = rng.below(3) as i8 - 1;
    let mut chance = |one_in: u32| rng.below(one_in) == 0;
    Input {
        x,
        up: chance(4),
        down: chance(4),
        jump: chance(4),
        light: chance(5),
        heavy: chance(8),
        dodge: chance(10),
        dig: chance(3),
        place: chance(3),
    }
}

/// One match to play.
#[derive(Debug, Clone, PartialEq)]
pub struct MatchSpec {
    /// Seed for both bots (the second gets `seed + 1`).
    pub seed: u64,
    /// Who plays player 1 and player 2.
    pub policies: [Policy; FIGHTERS],
    /// Ticks before the match is stopped with no result.
    pub max_ticks: u64,
}

impl MatchSpec {
    /// How to reproduce it, for reports.
    pub fn describe(&self) -> String {
        format!(
            "{} vs {}, seed {}",
            self.policies[0].name(),
            self.policies[1].name(),
            self.seed
        )
    }
}

/// What each side did in a match.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SideStats {
    /// Light attacks that hit.
    pub light_hits: u32,
    /// Heavy attacks that hit.
    pub heavy_hits: u32,
    /// Damage dealt with light attacks.
    pub light_damage: f32,
    /// Damage dealt with heavy attacks.
    pub heavy_damage: f32,
    /// Knock-outs where this side's light attack was the last hit.
    pub light_kos: u32,
    /// Knock-outs where this side's heavy attack was the last hit.
    pub heavy_kos: u32,
    /// Times this side was knocked out without being hit since it last
    /// came back (walked or fell off).
    pub falls: u32,
    /// Light attacks started.
    pub light_swings: u32,
    /// Heavy attacks started.
    pub heavy_swings: u32,
    /// Dodges started.
    pub dodges: u32,
    /// Jumps.
    pub jumps: u32,
    /// Tiles dug.
    pub dug: u32,
    /// Blocks placed.
    pub placed: u32,
}

/// How a match went.
#[derive(Debug, Clone, PartialEq)]
pub struct MatchResult {
    /// What was played.
    pub spec: MatchSpec,
    /// The result; `Playing` if it hit `max_ticks`.
    pub outcome: Outcome,
    /// Ticks played.
    pub ticks: u64,
    /// Problems found; empty if the match was sound.
    pub issues: Vec<Issue>,
    /// What each side did.
    pub sides: [SideStats; FIGHTERS],
    /// The state's fingerprint at the end.
    pub fingerprint: u64,
}

impl MatchResult {
    /// The winner's side, if any.
    pub fn winner(&self) -> Option<usize> {
        match self.outcome {
            Outcome::Over(w) => w,
            Outcome::Playing => None,
        }
    }
}

/// Plays one match with the real rules.
pub fn play(tuning: &Tuning, arena: &Arena, spec: &MatchSpec) -> MatchResult {
    play_with(tuning, arena, spec, |w, i| w.step(i))
}

/// Plays one match, advancing it with `step`. Tests pass a broken `step`
/// to prove each check catches what it should; the desync replay always
/// uses the real `World::step`.
pub fn play_with(
    tuning: &Tuning,
    arena: &Arena,
    spec: &MatchSpec,
    mut step: impl FnMut(&mut World, [Input; FIGHTERS]),
) -> MatchResult {
    let source = spec.describe();
    let mut world = World::new(tuning.clone(), arena.clone());
    let material = checks::material(&world);
    let mut bots = [
        Bot::new(0, spec.seed),
        Bot::new(1, spec.seed.wrapping_add(1)),
    ];
    let mut last = [Input::default(); FIGHTERS];
    let mut inputs: Vec<[Input; FIGHTERS]> = Vec::new();
    let mut prints: Vec<u64> = Vec::new();
    let mut issues = Vec::new();
    let mut sides = [SideStats::default(); FIGHTERS];
    let mut last_hit: [Option<Attack>; FIGHTERS] = [None; FIGHTERS];

    let run = catch_unwind(AssertUnwindSafe(|| {
        while world.tick < spec.max_ticks && world.outcome == Outcome::Playing {
            let mut now = [Input::default(); FIGHTERS];
            for i in 0..FIGHTERS {
                let raw = bots[i].think(&world);
                now[i] = spec.policies[i].apply(&world, i, raw, last[i], spec.seed);
            }
            let prev = world.clone();
            step(&mut world, now);
            inputs.push(now);
            last = now;
            prints.push(world.fingerprint());
            tally(&prev, &world, &mut sides, &mut last_hit);
            let broken = checks::check(&prev, &world, material);
            if !broken.is_empty() {
                for detail in broken {
                    issues.push(Issue {
                        kind: Kind::Physics,
                        source: source.clone(),
                        tick: world.tick,
                        detail,
                    });
                }
                // One broken tick is enough to report; later ticks build
                // on broken state and only add noise.
                break;
            }
        }
    }));

    if let Err(payload) = run {
        let msg = payload
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic with no message".into());
        issues.push(Issue {
            kind: Kind::Crash,
            source: source.clone(),
            tick: world.tick,
            detail: format!("the rules panicked: {msg}"),
        });
    } else if issues.is_empty() {
        issues.extend(desync(tuning, arena, &source, &inputs, &prints));
    }

    MatchResult {
        spec: spec.clone(),
        outcome: world.outcome,
        ticks: world.tick,
        issues,
        sides,
        fingerprint: world.fingerprint(),
    }
}

/// Replays `inputs` into a fresh world with the real rules and finds the
/// first tick whose fingerprint differs from `prints`.
fn desync(
    tuning: &Tuning,
    arena: &Arena,
    source: &str,
    inputs: &[[Input; FIGHTERS]],
    prints: &[u64],
) -> Option<Issue> {
    let mut world = World::new(tuning.clone(), arena.clone());
    for (n, (input, want)) in inputs.iter().zip(prints).enumerate() {
        world.step(*input);
        let got = world.fingerprint();
        if got != *want {
            return Some(Issue {
                kind: Kind::Desync,
                source: source.to_string(),
                tick: n as u64 + 1,
                detail: format!(
                    "replaying the match's own inputs gave fingerprint {got:016x}, the match had {want:016x}"
                ),
            });
        }
    }
    None
}

fn tally(
    prev: &World,
    now: &World,
    sides: &mut [SideStats; FIGHTERS],
    last_hit: &mut [Option<Attack>; FIGHTERS],
) {
    for (i, f) in now.fighters.iter().enumerate() {
        let p = &prev.fighters[i];
        let s = &mut sides[i];
        let started = |a: Action| match a {
            Action::Attacking {
                tick: 0, attack, ..
            } => Some(Some(attack)),
            Action::Dodging { tick: 0 } => Some(None),
            _ => None,
        };
        if p.action != f.action {
            match started(f.action) {
                Some(Some(Attack::Light)) => s.light_swings += 1,
                Some(Some(Attack::Heavy)) => s.heavy_swings += 1,
                Some(None) => s.dodges += 1,
                None => {}
            }
        }
        if f.jumps_used > p.jumps_used {
            s.jumps += f.jumps_used - p.jumps_used;
        }
    }
    let t = now.tuning();
    for e in &now.events {
        match *e {
            Event::Hit {
                attacker,
                target,
                attack,
                ..
            } => {
                let s = &mut sides[attacker];
                match attack {
                    Attack::Light => {
                        s.light_hits += 1;
                        s.light_damage += t.light_damage;
                    }
                    Attack::Heavy => {
                        s.heavy_hits += 1;
                        s.heavy_damage += t.heavy_damage;
                    }
                }
                last_hit[target] = Some(attack);
            }
            Event::KnockedOut(i) => {
                let other = (i + 1) % FIGHTERS;
                match last_hit[i].take() {
                    Some(Attack::Light) => sides[other].light_kos += 1,
                    Some(Attack::Heavy) => sides[other].heavy_kos += 1,
                    None => sides[i].falls += 1,
                }
            }
            Event::Dug(i, ..) => sides[i].dug += 1,
            Event::Placed(i, ..) => sides[i].placed += 1,
        }
    }
}

/// Ticks in `seconds` of play.
pub fn ticks(seconds: u64) -> u64 {
    seconds.saturating_mul(u64::from(TICKS_PER_SECOND))
}

/// The inputs of a full-bot match, tick by tick, for recording a replay.
pub fn bot_inputs(
    tuning: &Tuning,
    arena: &Arena,
    seed: u64,
    max_ticks: u64,
) -> Vec<[Input; FIGHTERS]> {
    let mut world = World::new(tuning.clone(), arena.clone());
    let mut bots = [Bot::new(0, seed), Bot::new(1, seed.wrapping_add(1))];
    let mut out = Vec::new();
    while world.tick < max_ticks && world.outcome == Outcome::Playing {
        let now = [bots[0].think(&world), bots[1].think(&world)];
        world.step(now);
        out.push(now);
    }
    out
}
