//! The arena: a grid of tiles, loaded from a text map in `data/`.

use crate::math::{Vec2, ceil, floor};
use crate::tuning::DataError;

/// Overlaps smaller than this, in tiles, are float rounding, not contact.
/// Well above an `f32` step at the largest coordinates a map allows.
pub const TOUCH: f32 = 1.0e-3;

/// One cell of the arena.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tile {
    /// Nothing: fighters pass through.
    Empty,
    /// Solid; can be dug out and placed.
    Dirt,
    /// Solid; can't be dug.
    Stone,
}

impl Tile {
    /// Whether fighters collide with it.
    pub fn solid(self) -> bool {
        self != Tile::Empty
    }
}

/// The tile grid. Row 0 is the top; `y` grows downward, in tiles.
#[derive(Debug, Clone, PartialEq)]
pub struct Arena {
    width: usize,
    height: usize,
    tiles: Vec<Tile>,
    /// Where each fighter starts and comes back, in map order (`1`, `2`).
    pub spawns: Vec<Vec2>,
}

impl Arena {
    /// Parses a map. `.` empty, `#` dirt, `=` stone, `1` and `2` spawn
    /// points (empty cells; the fighter stands on the tile below). Every
    /// row must have the same width.
    pub fn parse(text: &str) -> Result<Self, DataError> {
        let rows: Vec<&str> = text
            .lines()
            .map(str::trim_end)
            .filter(|l| !l.is_empty() && !l.starts_with(';'))
            .collect();
        let height = rows.len();
        let width = rows.first().map_or(0, |r| r.chars().count());
        if width == 0 || height == 0 {
            return Err(DataError("arena: the map is empty".into()));
        }
        if width > 1000 || height > 1000 {
            return Err(DataError("arena: maps are at most 1000 by 1000".into()));
        }
        let mut tiles = Vec::with_capacity(width * height);
        let mut spawns: [Option<Vec2>; 2] = [None, None];
        for (y, row) in rows.iter().enumerate() {
            if row.chars().count() != width {
                return Err(DataError(format!(
                    "arena row {}: {} wide, the first row is {width}",
                    y + 1,
                    row.chars().count()
                )));
            }
            for (x, c) in row.chars().enumerate() {
                let tile = match c {
                    '.' => Tile::Empty,
                    '#' => Tile::Dirt,
                    '=' => Tile::Stone,
                    '1' | '2' => {
                        let i = usize::from(c == '2');
                        if spawns[i].is_some() {
                            return Err(DataError(format!("arena: spawn `{c}` appears twice")));
                        }
                        // Feet at the bottom of the spawn cell, centred.
                        spawns[i] = Some(Vec2::new(x as f32 + 0.5, (y + 1) as f32));
                        Tile::Empty
                    }
                    other => {
                        return Err(DataError(format!(
                            "arena row {}: unknown tile `{other}` (use . # = 1 2)",
                            y + 1
                        )));
                    }
                };
                tiles.push(tile);
            }
        }
        let spawns = spawns
            .into_iter()
            .enumerate()
            .map(|(i, s)| s.ok_or_else(|| DataError(format!("arena: no spawn `{}`", i + 1))))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            width,
            height,
            tiles,
            spawns,
        })
    }

    /// Reads and parses a map file.
    pub fn load(path: &std::path::Path) -> Result<Self, DataError> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| DataError(format!("can't read {}: {e}", path.display())))?;
        Self::parse(&text)
    }

    /// Width in tiles.
    pub fn width(&self) -> usize {
        self.width
    }

    /// Height in tiles.
    pub fn height(&self) -> usize {
        self.height
    }

    /// The tile at a cell. Outside the grid is empty.
    pub fn get(&self, x: i32, y: i32) -> Tile {
        self.index(x, y).map_or(Tile::Empty, |i| self.tiles[i])
    }

    /// Sets a cell. Returns false if it is outside the grid.
    pub fn set(&mut self, x: i32, y: i32, tile: Tile) -> bool {
        match self.index(x, y) {
            Some(i) => {
                self.tiles[i] = tile;
                true
            }
            None => false,
        }
    }

    /// Whether a cell is inside the grid.
    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.index(x, y).is_some()
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        (x < self.width && y < self.height).then(|| y * self.width + x)
    }

    /// Whether any solid tile overlaps the box `[min, max)` by more than
    /// [`TOUCH`]. A box snapped flush against a tile is built as
    /// `edge ± half width ∓ half width`, which can round a hair into the
    /// tile; that must still count as touching, not overlapping.
    pub fn solid_in(&self, min: Vec2, max: Vec2) -> bool {
        let (x0, x1) = (floor(min.x + TOUCH), ceil(max.x - TOUCH));
        let (y0, y1) = (floor(min.y + TOUCH), ceil(max.y - TOUCH));
        (y0..y1).any(|y| (x0..x1).any(|x| self.get(x, y).solid()))
    }
}
