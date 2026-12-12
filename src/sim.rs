//! The game's rules and state. No window, GPU, audio or clock: it advances
//! only when `step` is called, so it runs headless in tests and CI and the
//! same seed and inputs always give the same run.

use crate::tuning::Tuning;

/// Simulation ticks per second. Fixed, so runs replay exactly.
pub const TICKS_PER_SECOND: u32 = 60;
const DT: f32 = 1.0 / TICKS_PER_SECOND as f32;

/// A 2D vector in world units.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec2 {
    /// Horizontal component.
    pub x: f32,
    /// Vertical component.
    pub y: f32,
}

impl Vec2 {
    /// Makes a vector.
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// Length of the vector.
    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    fn scale(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s)
    }

    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y)
    }

    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y)
    }

    /// Same direction, length at most `max`.
    pub fn clamp_length(self, max: f32) -> Self {
        let len = self.length();
        if len > max && len > 0.0 {
            self.scale(max / len)
        } else {
            self
        }
    }
}

/// The player's input for one tick: a nudge direction. Longer than 1 is
/// treated as 1, so every input device gets the same top thrust.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Input {
    /// Direction and strength of the nudge.
    pub nudge: Vec2,
}

/// Small, fast, seeded random numbers (SplitMix64). Every random choice in
/// the game comes from the one instance in `World`, so a seed replays a run.
#[derive(Debug, Clone, PartialEq)]
pub struct Rng(u64);

impl Rng {
    /// Makes a generator from a seed.
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// Next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A float in `[lo, hi)`.
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        let unit = (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32;
        lo + (hi - lo) * unit
    }
}

/// Whether the run is still going.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// The player still has light.
    Running,
    /// Light ran out. `step` does nothing more.
    Dark,
}

/// The whole game state.
#[derive(Debug, Clone, PartialEq)]
pub struct World {
    tuning: Tuning,
    rng: Rng,
    /// Ticks since the run started.
    pub tick: u64,
    /// Player position; the arena's centre is the origin.
    pub pos: Vec2,
    /// Player velocity.
    pub vel: Vec2,
    /// Light left. Zero ends the run.
    pub light: f32,
    /// Sparks collected this run. The score.
    pub collected: u32,
    /// Positions of the sparks on the field.
    pub sparks: Vec<Vec2>,
    /// Whether the run is still going.
    pub phase: Phase,
}

impl World {
    /// Starts a run.
    pub fn new(tuning: Tuning, seed: u64) -> Self {
        let mut world = Self {
            rng: Rng::new(seed),
            tick: 0,
            pos: Vec2::default(),
            vel: Vec2::default(),
            light: tuning.light_start,
            collected: 0,
            sparks: Vec::with_capacity(tuning.spark_count as usize),
            phase: Phase::Running,
            tuning,
        };
        for _ in 0..world.tuning.spark_count {
            let spark = world.random_spark();
            world.sparks.push(spark);
        }
        world
    }

    /// The tuning this run uses.
    pub fn tuning(&self) -> &Tuning {
        &self.tuning
    }

    /// Advances one tick. Order: thrust, drag, speed limit, move, walls,
    /// sparks, light.
    pub fn step(&mut self, input: Input) {
        if self.phase == Phase::Dark {
            return;
        }
        let t = &self.tuning;
        let nudge = input.nudge.clamp_length(1.0);
        self.vel = self.vel.add(nudge.scale(t.thrust * DT));
        self.vel = self.vel.scale((1.0 - t.drag * DT).max(0.0));
        self.vel = self.vel.clamp_length(t.max_speed);
        self.pos = self.pos.add(self.vel.scale(DT));

        // Walls: stop at the edge and lose the speed into it.
        let edge = t.arena_half_size - t.player_radius;
        if self.pos.x.abs() > edge {
            self.pos.x = self.pos.x.clamp(-edge, edge);
            self.vel.x = 0.0;
        }
        if self.pos.y.abs() > edge {
            self.pos.y = self.pos.y.clamp(-edge, edge);
            self.vel.y = 0.0;
        }

        let reach = t.player_radius + t.spark_radius;
        let (spark_light, light_max, light_decay) = (t.spark_light, t.light_max, t.light_decay);
        for i in 0..self.sparks.len() {
            if self.sparks[i].sub(self.pos).length() <= reach {
                self.collected += 1;
                self.light = (self.light + spark_light).min(light_max);
                self.sparks[i] = self.random_spark();
            }
        }

        self.light -= light_decay * DT;
        if self.light <= 0.0 {
            self.light = 0.0;
            self.phase = Phase::Dark;
        }
        self.tick += 1;
    }

    /// A fingerprint of the state, for replay checks. Equal runs give equal
    /// fingerprints; it is not a security hash.
    pub fn fingerprint(&self) -> u64 {
        let mut h: u64 = 0xCBF2_9CE4_8422_2325;
        let mut mix = |bits: u64| {
            for byte in bits.to_le_bytes() {
                h ^= u64::from(byte);
                h = h.wrapping_mul(0x0000_0100_0000_01B3);
            }
        };
        mix(self.tick);
        mix(u64::from(self.collected));
        for v in [self.pos.x, self.pos.y, self.vel.x, self.vel.y, self.light] {
            mix(u64::from(v.to_bits()));
        }
        for s in &self.sparks {
            mix(u64::from(s.x.to_bits()));
            mix(u64::from(s.y.to_bits()));
        }
        h
    }

    fn random_spark(&mut self) -> Vec2 {
        let edge = self.tuning.arena_half_size - self.tuning.spark_radius;
        Vec2::new(self.rng.range(-edge, edge), self.rng.range(-edge, edge))
    }
}

/// A simple bot: nudge toward the nearest spark. Used by the headless run
/// and tests; a stand-in for a player until there is a window.
pub fn seek_nearest(world: &World) -> Input {
    let nearest = world.sparks.iter().min_by(|a, b| {
        a.sub(world.pos)
            .length()
            .total_cmp(&b.sub(world.pos).length())
    });
    match nearest {
        Some(target) => {
            // Aim for where we'd stop, not where we are, so momentum
            // doesn't carry the bot past the spark.
            let to = target.sub(world.pos).sub(world.vel.scale(0.5));
            let len = to.length();
            let nudge = if len > 0.0 {
                to.scale(1.0 / len)
            } else {
                Vec2::default()
            };
            Input { nudge }
        }
        None => Input::default(),
    }
}
