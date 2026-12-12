//! Tuning values, loaded from `data/tuning.toml` at start.
//!
//! The file is flat `key = number` lines with `#` comments, a strict subset
//! of TOML, so it needs no parser crate. Every key is required and unknown
//! keys are errors, so a typo can't silently fall back to a default.

use std::fmt;
use std::path::Path;

/// Every tuning value the simulation reads. Units are per second.
#[derive(Debug, Clone, PartialEq)]
pub struct Tuning {
    /// World units from the arena's centre to each edge.
    pub arena_half_size: f32,
    /// Acceleration from a full nudge.
    pub thrust: f32,
    /// Fraction of speed lost per second.
    pub drag: f32,
    /// Speed is clamped to this.
    pub max_speed: f32,
    /// The player's collision radius.
    pub player_radius: f32,
    /// Light at the start of a run.
    pub light_start: f32,
    /// Light never goes above this.
    pub light_max: f32,
    /// Light lost per second.
    pub light_decay: f32,
    /// Light gained per spark collected.
    pub spark_light: f32,
    /// Sparks on the field at once.
    pub spark_count: u32,
    /// A spark's collision radius.
    pub spark_radius: f32,
}

/// Why the tuning file could not be used.
#[derive(Debug, Clone, PartialEq)]
pub struct TuningError(String);

impl fmt::Display for TuningError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "tuning file: {}", self.0)
    }
}

impl std::error::Error for TuningError {}

impl Tuning {
    /// Reads and parses a tuning file.
    pub fn load(path: &Path) -> Result<Self, TuningError> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| TuningError(format!("can't read {}: {e}", path.display())))?;
        Self::parse(&text)
    }

    /// Parses tuning text. Errors name the line and say what to fix.
    pub fn parse(text: &str) -> Result<Self, TuningError> {
        let mut values: Vec<(&str, f32, usize)> = Vec::new();
        for (i, raw) in text.lines().enumerate() {
            let line_no = i + 1;
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| TuningError(format!("line {line_no}: expected `key = number`")))?;
            let key = key.trim();
            let value: f32 = value
                .trim()
                .parse()
                .map_err(|_| TuningError(format!("line {line_no}: `{key}` is not a number")))?;
            if !value.is_finite() {
                return Err(TuningError(format!(
                    "line {line_no}: `{key}` must be finite"
                )));
            }
            if values.iter().any(|(k, _, _)| *k == key) {
                return Err(TuningError(format!("line {line_no}: `{key}` is set twice")));
            }
            values.push((key, value, line_no));
        }

        let mut take = |name: &str| -> Result<f32, TuningError> {
            let pos = values
                .iter()
                .position(|(k, _, _)| *k == name)
                .ok_or_else(|| TuningError(format!("missing `{name}`")))?;
            Ok(values.swap_remove(pos).1)
        };
        let spark_count = take("spark_count")?;
        if spark_count.fract() != 0.0 || !(0.0..=10_000.0).contains(&spark_count) {
            return Err(TuningError(
                "`spark_count` must be a whole number from 0 to 10000".into(),
            ));
        }
        let tuning = Tuning {
            arena_half_size: take("arena_half_size")?,
            thrust: take("thrust")?,
            drag: take("drag")?,
            max_speed: take("max_speed")?,
            player_radius: take("player_radius")?,
            light_start: take("light_start")?,
            light_max: take("light_max")?,
            light_decay: take("light_decay")?,
            spark_light: take("spark_light")?,
            spark_count: spark_count as u32,
            spark_radius: take("spark_radius")?,
        };
        if let Some((key, _, line_no)) = values.first() {
            return Err(TuningError(format!("line {line_no}: unknown key `{key}`")));
        }
        tuning.validate()?;
        Ok(tuning)
    }

    fn validate(&self) -> Result<(), TuningError> {
        let positive = [
            ("arena_half_size", self.arena_half_size),
            ("max_speed", self.max_speed),
            ("player_radius", self.player_radius),
            ("light_max", self.light_max),
            ("spark_radius", self.spark_radius),
        ];
        for (name, v) in positive {
            if v <= 0.0 {
                return Err(TuningError(format!("`{name}` must be above 0")));
            }
        }
        let non_negative = [
            ("thrust", self.thrust),
            ("drag", self.drag),
            ("light_decay", self.light_decay),
            ("spark_light", self.spark_light),
        ];
        for (name, v) in non_negative {
            if v < 0.0 {
                return Err(TuningError(format!("`{name}` must not be negative")));
            }
        }
        if self.light_start <= 0.0 || self.light_start > self.light_max {
            return Err(TuningError(
                "`light_start` must be above 0 and at most `light_max`".into(),
            ));
        }
        if self.player_radius >= self.arena_half_size {
            return Err(TuningError(
                "`player_radius` must be smaller than `arena_half_size`".into(),
            ));
        }
        Ok(())
    }
}
