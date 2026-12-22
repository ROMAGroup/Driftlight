//! The rules: fighters, attacks, digging and building, knock-outs. No
//! window, clock, GPU or audio. The world advances only on `step`, at a
//! fixed 60 ticks per second, so the same inputs always give the same match.

use crate::arena::{Arena, Tile};
use crate::math::{Vec2, ceil, floor};
use crate::tuning::Tuning;

/// Simulation ticks per second.
pub const TICKS_PER_SECOND: u32 = 60;

/// Fighters per match.
pub const FIGHTERS: usize = 2;

/// One fighter's buttons for one tick: what is held. Presses are found by
/// comparing with the last tick, so holding a button acts once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Input {
    /// -1 left, 0 none, 1 right.
    pub x: i8,
    /// Aims digging and placing up.
    pub up: bool,
    /// Aims digging and placing down.
    pub down: bool,
    /// Jump.
    pub jump: bool,
    /// Light attack: fast, short, weak.
    pub light: bool,
    /// Heavy attack: slow, long, strong.
    pub heavy: bool,
    /// Dodge: a short burst during which nothing hits you.
    pub dodge: bool,
    /// Dig the aimed dirt tile and carry it.
    pub dig: bool,
    /// Place a carried block in the aimed empty tile.
    pub place: bool,
}

/// The two attacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attack {
    /// Fast, short, weak.
    Light,
    /// Slow, long, strong.
    Heavy,
}

/// What a fighter is busy doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Free to act.
    Idle,
    /// Swinging. `tick` counts from 0; `landed` once it has hit.
    Attacking {
        /// Which attack.
        attack: Attack,
        /// Ticks since it started.
        tick: u32,
        /// Whether it already hit someone (each attack hits once).
        landed: bool,
    },
    /// Dodging; `tick` counts from 0.
    Dodging {
        /// Ticks since it started.
        tick: u32,
    },
}

/// One fighter. `pos` is the middle of the feet; the body is the box from
/// `pos.x - width/2` to `pos.x + width/2` and from `pos.y - height` to `pos.y`.
#[derive(Debug, Clone, PartialEq)]
pub struct Fighter {
    /// Feet position, in tiles.
    pub pos: Vec2,
    /// Velocity, tiles per tick.
    pub vel: Vec2,
    /// -1 facing left, 1 facing right.
    pub facing: i8,
    /// Standing on something solid.
    pub on_ground: bool,
    /// Jumps used since last landing.
    pub jumps_used: u32,
    /// Damage taken, in percent. More damage, more knockback.
    pub damage: f32,
    /// Lives left.
    pub stocks: u32,
    /// Blocks carried.
    pub blocks: u32,
    /// What it is doing.
    pub action: Action,
    /// Ticks left unable to act after being hit.
    pub hitstun: u32,
    /// Ticks left that nothing can hit it.
    pub invulnerable: u32,
    /// Ticks until it can dodge again.
    pub dodge_cooldown: u32,
    /// Ticks until it can dig or place again.
    pub build_cooldown: u32,
    /// Ticks until it comes back after a knock-out; 0 when in play.
    pub respawn: u32,
    /// Out of lives.
    pub out: bool,
    /// Last tick's buttons, to find presses.
    pub last_input: Input,
}

/// How the match stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Still going.
    Playing,
    /// Over; `Some(i)` won, `None` both went out on the same tick.
    Over(Option<usize>),
}

/// Something that happened this tick, for sound, effects and tests.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    /// `attacker` hit `target` with `attack`, launching it at `speed`.
    Hit {
        /// Who hit.
        attacker: usize,
        /// Who was hit.
        target: usize,
        /// Which attack.
        attack: Attack,
        /// Launch speed, tiles per tick.
        speed: f32,
    },
    /// A fighter was knocked out and lost a life.
    KnockedOut(usize),
    /// A fighter dug the tile at (x, y).
    Dug(usize, i32, i32),
    /// A fighter placed a block at (x, y).
    Placed(usize, i32, i32),
}

/// The whole match state.
#[derive(Debug, Clone, PartialEq)]
pub struct World {
    tuning: Tuning,
    /// The tile grid, changed by digging and placing.
    pub arena: Arena,
    /// The fighters, player 1 first.
    pub fighters: [Fighter; FIGHTERS],
    /// Ticks since the match started.
    pub tick: u64,
    /// How the match stands.
    pub outcome: Outcome,
    /// What happened on the last tick.
    pub events: Vec<Event>,
}

impl World {
    /// Starts a match.
    pub fn new(tuning: Tuning, arena: Arena) -> Self {
        let fighter = |i: usize| Fighter {
            pos: arena.spawns[i],
            vel: Vec2::default(),
            facing: if i == 0 { 1 } else { -1 },
            on_ground: false,
            jumps_used: 0,
            damage: 0.0,
            stocks: tuning.stocks as u32,
            blocks: tuning.start_blocks as u32,
            action: Action::Idle,
            hitstun: 0,
            invulnerable: 0,
            dodge_cooldown: 0,
            build_cooldown: 0,
            respawn: 0,
            out: false,
            last_input: Input::default(),
        };
        let fighters = [fighter(0), fighter(1)];
        Self {
            tuning,
            arena,
            fighters,
            tick: 0,
            outcome: Outcome::Playing,
            events: Vec::new(),
        }
    }

    /// The tuning this match uses.
    pub fn tuning(&self) -> &Tuning {
        &self.tuning
    }

    /// Whether a fighter is on the field and can be hit or touched.
    pub fn in_play(&self, i: usize) -> bool {
        let f = &self.fighters[i];
        !f.out && f.respawn == 0
    }

    /// The body box of fighter `i`: (top-left, bottom-right).
    pub fn body(&self, i: usize) -> (Vec2, Vec2) {
        body(&self.tuning, &self.fighters[i])
    }

    /// The tile a fighter's dig or place aims at: beside it at chest
    /// height, or above its head with `up`, or under its feet with `down`.
    pub fn aim(&self, i: usize, input: Input) -> (i32, i32) {
        let t = &self.tuning;
        let f = &self.fighters[i];
        if input.down {
            (floor(f.pos.x), floor(f.pos.y + 0.5))
        } else if input.up {
            (floor(f.pos.x), floor(f.pos.y - t.fighter_height - 0.5))
        } else {
            let reach = f32::from(f.facing) * (t.fighter_width / 2.0 + 0.5);
            (
                floor(f.pos.x + reach),
                floor(f.pos.y - t.fighter_height / 2.0),
            )
        }
    }

    /// Advances one tick. Each fighter acts and moves in turn, then every
    /// live attack is checked against the positions after movement and all
    /// hits land together, so neither player is favoured.
    pub fn step(&mut self, inputs: [Input; FIGHTERS]) {
        self.events.clear();
        if self.outcome != Outcome::Playing {
            return;
        }
        for (i, input) in inputs.into_iter().enumerate() {
            self.act(i, input);
            self.fighters[i].last_input = input;
        }
        self.resolve_hits();
        for i in 0..FIGHTERS {
            self.check_blast_zone(i);
        }
        let out: Vec<usize> = (0..FIGHTERS).filter(|&i| self.fighters[i].out).collect();
        if !out.is_empty() {
            let alive: Vec<usize> = (0..FIGHTERS).filter(|&i| !self.fighters[i].out).collect();
            self.outcome = Outcome::Over(if alive.len() == 1 {
                Some(alive[0])
            } else {
                None
            });
        }
        self.tick += 1;
    }

    fn act(&mut self, i: usize, input: Input) {
        let t = self.tuning.clone();
        let f = &mut self.fighters[i];
        if f.out {
            return;
        }
        if f.respawn > 0 {
            f.respawn -= 1;
            if f.respawn == 0 {
                f.pos = self.arena.spawns[i];
                f.invulnerable = t.respawn_invulnerable as u32;
                // Nothing to clear: `build` never places a block on a spawn.
            }
            return;
        }
        let last = f.last_input;
        let pressed = |now: bool, before: bool| now && !before;
        f.invulnerable = f.invulnerable.saturating_sub(1);
        f.dodge_cooldown = f.dodge_cooldown.saturating_sub(1);
        f.build_cooldown = f.build_cooldown.saturating_sub(1);

        let mut build = None;
        if f.hitstun > 0 {
            f.hitstun -= 1;
            f.vel.x *= 1.0 - t.launch_drag;
        } else {
            match f.action {
                Action::Idle => {
                    if input.x != 0 {
                        f.facing = input.x.signum();
                    }
                    if pressed(input.dodge, last.dodge) && f.dodge_cooldown == 0 {
                        f.action = Action::Dodging { tick: 0 };
                        f.invulnerable = f.invulnerable.max(t.dodge_ticks as u32);
                        f.dodge_cooldown = (t.dodge_ticks + t.dodge_cooldown) as u32;
                        let dir = if input.x != 0 { input.x } else { f.facing };
                        f.vel.x = f32::from(dir) * t.dodge_speed;
                    } else if pressed(input.light, last.light) {
                        f.action = Action::Attacking {
                            attack: Attack::Light,
                            tick: 0,
                            landed: false,
                        };
                    } else if pressed(input.heavy, last.heavy) {
                        f.action = Action::Attacking {
                            attack: Attack::Heavy,
                            tick: 0,
                            landed: false,
                        };
                    } else if f.build_cooldown == 0
                        && (pressed(input.dig, last.dig) || pressed(input.place, last.place))
                    {
                        // The button pressed now, not one still held.
                        build = Some(pressed(input.dig, last.dig));
                    }
                    if pressed(input.jump, last.jump) && f.jumps_used < t.jumps as u32 {
                        f.vel.y = -t.jump_speed;
                        f.jumps_used += 1;
                        f.on_ground = false;
                    }
                    if !matches!(f.action, Action::Dodging { .. }) {
                        let target = f32::from(input.x) * t.run_speed;
                        let accel = if f.on_ground {
                            t.ground_accel
                        } else {
                            t.air_accel
                        };
                        f.vel.x = approach(f.vel.x, target, accel);
                    }
                }
                Action::Attacking {
                    attack,
                    tick,
                    landed,
                } => {
                    if f.on_ground {
                        f.vel.x = approach(f.vel.x, 0.0, t.ground_accel);
                    }
                    let (startup, active, recovery) = timing(&t, attack);
                    let tick = tick + 1;
                    f.action = if tick >= startup + active + recovery {
                        Action::Idle
                    } else {
                        Action::Attacking {
                            attack,
                            tick,
                            landed,
                        }
                    };
                }
                Action::Dodging { tick } => {
                    let tick = tick + 1;
                    if tick >= t.dodge_ticks as u32 {
                        f.action = Action::Idle;
                    } else {
                        f.action = Action::Dodging { tick };
                    }
                }
            }
        }
        f.vel.y = (f.vel.y + t.gravity).min(t.max_fall);
        self.move_fighter(i);
        if let Some(dig) = build {
            self.build(i, input, dig);
        }
    }

    /// Moves along x then y, stopping at solid tiles. Speeds stay under one
    /// tile per tick (tuning ranges), so a move can only enter the next
    /// column or row and the blocking tile is always that one.
    fn move_fighter(&mut self, i: usize) {
        let (w, h) = (self.tuning.fighter_width, self.tuning.fighter_height);
        let mut f = self.fighters[i].clone();
        let box_at = |p: Vec2| {
            (
                Vec2::new(p.x - w / 2.0, p.y - h),
                Vec2::new(p.x + w / 2.0, p.y),
            )
        };

        let next = Vec2::new(f.pos.x + f.vel.x, f.pos.y);
        let (min, max) = box_at(next);
        if f.vel.x != 0.0 && self.arena.solid_in(min, max) {
            f.pos.x = if f.vel.x > 0.0 {
                floor(max.x) as f32 - w / 2.0
            } else {
                floor(min.x) as f32 + 1.0 + w / 2.0
            };
            f.vel.x = 0.0;
        } else {
            f.pos.x = next.x;
        }

        let next = Vec2::new(f.pos.x, f.pos.y + f.vel.y);
        let (min, max) = box_at(next);
        if f.vel.y != 0.0 && self.arena.solid_in(min, max) {
            f.pos.y = if f.vel.y > 0.0 {
                floor(max.y) as f32
            } else {
                floor(min.y) as f32 + 1.0 + h
            };
            f.vel.y = 0.0;
        } else {
            f.pos.y = next.y;
        }

        let (min, max) = box_at(f.pos);
        f.on_ground = f.vel.y >= 0.0
            && self
                .arena
                .solid_in(Vec2::new(min.x, max.y), Vec2::new(max.x, max.y + 0.01));
        if f.on_ground {
            f.jumps_used = 0;
        }
        self.fighters[i] = f;
    }

    fn build(&mut self, i: usize, input: Input, dig: bool) {
        let (x, y) = self.aim(i, input);
        let max_blocks = self.tuning.max_blocks as u32;
        let cooldown = self.tuning.build_cooldown as u32;
        let tile = self.arena.get(x, y);
        if dig {
            if tile == Tile::Dirt && self.fighters[i].blocks < max_blocks {
                self.arena.set(x, y, Tile::Empty);
                self.fighters[i].blocks += 1;
                self.fighters[i].build_cooldown = cooldown;
                self.events.push(Event::Dug(i, x, y));
            }
        } else if tile == Tile::Empty
            && self.arena.contains(x, y)
            && self.fighters[i].blocks > 0
            && !self.cell_has_fighter(x, y)
            && !self.cell_on_spawn(x, y)
        {
            self.arena.set(x, y, Tile::Dirt);
            self.fighters[i].blocks -= 1;
            self.fighters[i].build_cooldown = cooldown;
            self.events.push(Event::Placed(i, x, y));
        }
    }

    /// Whether a fighter's body standing on either spawn covers the cell,
    /// so a block placed there would put a returning fighter inside it.
    fn cell_on_spawn(&self, x: i32, y: i32) -> bool {
        self.arena.spawns.iter().any(|&pos| {
            let (min, max) = feet_body(&self.tuning, pos);
            floor(min.x) <= x && x < ceil(max.x) && floor(min.y) <= y && y < ceil(max.y)
        })
    }

    fn cell_has_fighter(&self, x: i32, y: i32) -> bool {
        (0..FIGHTERS).any(|j| {
            if !self.in_play(j) {
                return false;
            }
            let (min, max) = self.body(j);
            floor(min.x) <= x && x < ceil(max.x) && floor(min.y) <= y && y < ceil(max.y)
        })
    }

    fn resolve_hits(&mut self) {
        let t = &self.tuning;
        let mut hits = Vec::new();
        for a in 0..FIGHTERS {
            let Action::Attacking {
                attack,
                tick,
                landed: false,
            } = self.fighters[a].action
            else {
                continue;
            };
            let (startup, active, _) = timing(t, attack);
            if tick < startup || tick >= startup + active || !self.in_play(a) {
                continue;
            }
            let reach = match attack {
                Attack::Light => t.light_reach,
                Attack::Heavy => t.heavy_reach,
            };
            let (min, max) = self.body(a);
            let (hx0, hx1) = if self.fighters[a].facing > 0 {
                (max.x, max.x + reach)
            } else {
                (min.x - reach, min.x)
            };
            for target in 0..FIGHTERS {
                if target == a || !self.in_play(target) || self.fighters[target].invulnerable > 0 {
                    continue;
                }
                let (tmin, tmax) = self.body(target);
                if hx0 < tmax.x && tmin.x < hx1 && min.y < tmax.y && tmin.y < max.y {
                    hits.push((a, target, attack));
                }
            }
        }
        for (a, target, attack) in hits {
            let (damage, knockback) = match attack {
                Attack::Light => (t.light_damage, t.light_knockback),
                Attack::Heavy => (t.heavy_damage, t.heavy_knockback),
            };
            let dir = f32::from(self.fighters[a].facing);
            if let Action::Attacking { landed, .. } = &mut self.fighters[a].action {
                *landed = true;
            }
            let f = &mut self.fighters[target];
            f.damage += damage;
            let speed =
                (knockback * (1.0 + t.knockback_growth * f.damage / 100.0)).min(t.max_knockback);
            let raw = Vec2::new(dir * (1.0 - t.launch_lift), -t.launch_lift);
            let len = raw.length();
            f.vel = if len > 0.0 {
                raw * (speed / len)
            } else {
                Vec2::default()
            };
            f.hitstun = (speed * t.hitstun_per_speed) as u32;
            f.action = Action::Idle;
            f.on_ground = false;
            self.events.push(Event::Hit {
                attacker: a,
                target,
                attack,
                speed,
            });
        }
    }

    fn check_blast_zone(&mut self, i: usize) {
        if !self.in_play(i) {
            return;
        }
        let m = self.tuning.blast_margin;
        let (w, h) = (self.arena.width() as f32, self.arena.height() as f32);
        let f = &mut self.fighters[i];
        let outside = f.pos.x < -m
            || f.pos.x > w + m
            || f.pos.y > h + m
            || f.pos.y - self.tuning.fighter_height < -m;
        if !outside {
            return;
        }
        f.stocks = f.stocks.saturating_sub(1);
        f.damage = 0.0;
        f.vel = Vec2::default();
        f.action = Action::Idle;
        f.hitstun = 0;
        f.jumps_used = 0;
        if f.stocks == 0 {
            f.out = true;
        } else {
            f.respawn = (self.tuning.respawn_ticks as u32).max(1);
        }
        self.events.push(Event::KnockedOut(i));
    }

    /// A fingerprint of the state, for replay checks. Equal matches give
    /// equal fingerprints; it is not a security hash. It covers every field
    /// that changes during a match, so two runs that drift apart in any of
    /// them (not only position) differ here on the tick they drift.
    pub fn fingerprint(&self) -> u64 {
        let mut h: u64 = 0xCBF2_9CE4_8422_2325;
        let mut mix = |bits: u64| {
            for byte in bits.to_le_bytes() {
                h ^= u64::from(byte);
                h = h.wrapping_mul(0x0000_0100_0000_01B3);
            }
        };
        mix(self.tick);
        mix(match self.outcome {
            Outcome::Playing => 0,
            Outcome::Over(None) => 1,
            Outcome::Over(Some(i)) => 2 + i as u64,
        });
        for f in &self.fighters {
            for v in [f.pos.x, f.pos.y, f.vel.x, f.vel.y, f.damage] {
                mix(u64::from(v.to_bits()));
            }
            for n in [
                f.stocks,
                f.blocks,
                f.hitstun,
                f.respawn,
                f.jumps_used,
                f.invulnerable,
                f.dodge_cooldown,
                f.build_cooldown,
            ] {
                mix(u64::from(n));
            }
            let (kind, attack, tick, landed) = match f.action {
                Action::Idle => (0, 0, 0, false),
                Action::Attacking {
                    attack,
                    tick,
                    landed,
                } => (1, attack as u64, tick, landed),
                Action::Dodging { tick } => (2, 0, tick, false),
            };
            mix(kind);
            mix(attack);
            mix(u64::from(tick));
            mix(u64::from(landed));
            mix(f.facing as u64);
            mix(u64::from(f.on_ground));
            mix(u64::from(f.out));
            let i = f.last_input;
            mix(i.x as u64);
            for b in [
                i.up, i.down, i.jump, i.light, i.heavy, i.dodge, i.dig, i.place,
            ] {
                mix(u64::from(b));
            }
        }
        for y in 0..self.arena.height() as i32 {
            for x in 0..self.arena.width() as i32 {
                mix(self.arena.get(x, y) as u64);
            }
        }
        h
    }
}

fn body(t: &Tuning, f: &Fighter) -> (Vec2, Vec2) {
    feet_body(t, f.pos)
}

/// The body box of a fighter whose feet are at `pos`.
fn feet_body(t: &Tuning, pos: Vec2) -> (Vec2, Vec2) {
    (
        Vec2::new(pos.x - t.fighter_width / 2.0, pos.y - t.fighter_height),
        Vec2::new(pos.x + t.fighter_width / 2.0, pos.y),
    )
}

/// (startup, active, recovery) ticks of an attack.
fn timing(t: &Tuning, attack: Attack) -> (u32, u32, u32) {
    match attack {
        Attack::Light => (
            t.light_startup as u32,
            t.light_active as u32,
            t.light_recovery as u32,
        ),
        Attack::Heavy => (
            t.heavy_startup as u32,
            t.heavy_active as u32,
            t.heavy_recovery as u32,
        ),
    }
}

fn approach(v: f32, target: f32, step: f32) -> f32 {
    if v < target {
        (v + step).min(target)
    } else {
        (v - step).max(target)
    }
}
