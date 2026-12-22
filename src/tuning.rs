//! Tuning values, loaded from `data/tuning.toml` at start.
//!
//! The file is flat `key = number` lines with `#` comments, a strict subset
//! of TOML, so it needs no parser crate. Every key is required, unknown or
//! repeated keys are errors and every value is range-checked, so a typo
//! can't silently become a default.

use std::fmt;
use std::path::Path;

/// Why a data file could not be used.
#[derive(Debug, Clone, PartialEq)]
pub struct DataError(pub String);

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DataError {}

/// Declares `Tuning` once: field, allowed range and meaning. The parser,
/// the range checks and the docs all come from this one list.
macro_rules! tuning {
    ($($(#[doc = $doc:literal])* $name:ident: $lo:literal ..= $hi:literal,)*) => {
        /// Every gameplay number. Distances are in tiles, times in ticks
        /// (60 per second), speeds in tiles per tick.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Tuning {
            $($(#[doc = $doc])* pub $name: f32,)*
        }

        impl Tuning {
            /// Parses tuning text. Errors name the line or key and say
            /// what to fix.
            pub fn parse(text: &str) -> Result<Self, DataError> {
                let mut values = parse_pairs(text)?;
                let mut take = |key: &str, lo: f32, hi: f32| -> Result<f32, DataError> {
                    let pos = values.iter().position(|(k, _, _)| k == key).ok_or_else(|| {
                        DataError(format!("tuning: missing `{key}`"))
                    })?;
                    let (_, v, line) = values.swap_remove(pos);
                    if !(lo..=hi).contains(&v) {
                        return Err(DataError(format!(
                            "tuning line {line}: `{key}` is {v}, must be from {lo} to {hi}"
                        )));
                    }
                    Ok(v)
                };
                let tuning = Tuning { $($name: take(stringify!($name), $lo, $hi)?,)* };
                if let Some((key, _, line)) = values.first() {
                    return Err(DataError(format!("tuning line {line}: unknown key `{key}`")));
                }
                if tuning.start_blocks > tuning.max_blocks {
                    return Err(DataError(format!(
                        "tuning: `start_blocks` is {}, more than `max_blocks` ({}): a fighter would start over its limit",
                        tuning.start_blocks, tuning.max_blocks
                    )));
                }
                Ok(tuning)
            }
        }
    };
}

tuning! {
    /// Downward acceleration per tick.
    gravity: 0.0 ..= 0.1,
    /// Fastest fall, tiles per tick. Under 1 so nothing skips a tile.
    max_fall: 0.05 ..= 0.9,
    /// Top running speed.
    run_speed: 0.01 ..= 0.9,
    /// Speed gained per tick toward the run speed on the ground.
    ground_accel: 0.001 ..= 1.0,
    /// Same, in the air.
    air_accel: 0.0 ..= 1.0,
    /// Upward speed of a jump.
    jump_speed: 0.05 ..= 0.9,
    /// Jumps before landing again, the first included.
    jumps: 1.0 ..= 5.0,
    /// Fighter width.
    fighter_width: 0.2 ..= 3.0,
    /// Fighter height.
    fighter_height: 0.2 ..= 3.0,
    /// Light attack: ticks before the hit is live.
    light_startup: 0.0 ..= 60.0,
    /// Light attack: ticks the hit is live.
    light_active: 1.0 ..= 60.0,
    /// Light attack: ticks of recovery after.
    light_recovery: 0.0 ..= 120.0,
    /// Light attack: damage added, in percent.
    light_damage: 0.0 ..= 100.0,
    /// Light attack: knockback speed at 0% damage.
    light_knockback: 0.0 ..= 0.9,
    /// Light attack: reach in front of the fighter.
    light_reach: 0.1 ..= 5.0,
    /// Heavy attack: ticks before the hit is live.
    heavy_startup: 0.0 ..= 120.0,
    /// Heavy attack: ticks the hit is live.
    heavy_active: 1.0 ..= 60.0,
    /// Heavy attack: ticks of recovery after.
    heavy_recovery: 0.0 ..= 120.0,
    /// Heavy attack: damage added, in percent.
    heavy_damage: 0.0 ..= 100.0,
    /// Heavy attack: knockback speed at 0% damage.
    heavy_knockback: 0.0 ..= 0.9,
    /// Heavy attack: reach in front of the fighter.
    heavy_reach: 0.1 ..= 5.0,
    /// Extra knockback per 100% of the target's damage, as a multiple.
    knockback_growth: 0.0 ..= 10.0,
    /// Knockback never exceeds this, tiles per tick (under 1, see max_fall).
    max_knockback: 0.1 ..= 0.95,
    /// Upward share of a hit's launch direction, 0 flat to 1 straight up.
    launch_lift: 0.0 ..= 1.0,
    /// Ticks a hit fighter can't act, per tile-per-tick of knockback.
    hitstun_per_speed: 0.0 ..= 200.0,
    /// Fraction of launch speed lost per tick while flying.
    launch_drag: 0.0 ..= 0.5,
    /// Dodge: ticks the fighter can't be hit.
    dodge_ticks: 1.0 ..= 60.0,
    /// Dodge: ticks before another dodge.
    dodge_cooldown: 0.0 ..= 240.0,
    /// Dodge: speed of the dodge burst.
    dodge_speed: 0.0 ..= 0.9,
    /// Ticks between digs or places.
    build_cooldown: 0.0 ..= 120.0,
    /// Blocks a fighter can carry.
    max_blocks: 0.0 ..= 999.0,
    /// Blocks each fighter starts with.
    start_blocks: 0.0 ..= 999.0,
    /// Lives per fighter.
    stocks: 1.0 ..= 99.0,
    /// How far past the arena's edges a fighter is knocked out, in tiles.
    blast_margin: 0.0 ..= 100.0,
    /// Ticks a knocked-out fighter waits before coming back.
    respawn_ticks: 0.0 ..= 600.0,
    /// Ticks a fighter can't be hit after coming back.
    respawn_invulnerable: 0.0 ..= 600.0,
}

impl Tuning {
    /// Reads and parses a tuning file.
    pub fn load(path: &Path) -> Result<Self, DataError> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| DataError(format!("can't read {}: {e}", path.display())))?;
        Self::parse(&text)
    }
}

fn parse_pairs(text: &str) -> Result<Vec<(String, f32, usize)>, DataError> {
    let mut values: Vec<(String, f32, usize)> = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = i + 1;
        let body = raw.split('#').next().unwrap_or("").trim();
        if body.is_empty() {
            continue;
        }
        let (key, value) = body
            .split_once('=')
            .ok_or_else(|| DataError(format!("tuning line {line}: expected `key = number`")))?;
        let key = key.trim();
        let value: f32 = value
            .trim()
            .parse()
            .map_err(|_| DataError(format!("tuning line {line}: `{key}` is not a number")))?;
        if !value.is_finite() {
            return Err(DataError(format!(
                "tuning line {line}: `{key}` must be finite"
            )));
        }
        if values.iter().any(|(k, _, _)| k == key) {
            return Err(DataError(format!(
                "tuning line {line}: `{key}` is set twice"
            )));
        }
        values.push((key.to_string(), value, line));
    }
    Ok(values)
}
