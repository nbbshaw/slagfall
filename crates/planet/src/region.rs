//! One region: the data that Simulation, Interface and Art read.

use crate::{HEIGHT_PER_TILE, LANDING_SIZE, REGION_SIZE, terrain};

/// How far around a tile to look when deciding whether it is exposed or sheltered.
const EXPOSURE_REACH: usize = 8;

/// Fall risk of a tile level with the land around it.
const LEVEL_RISK: i32 = 96;

/// Height difference from the surrounding land that changes the risk by one.
const HEIGHT_PER_RISK: i32 = 5;

/// Tiles at least this far below the land around them have collected old slag.
const SLAG_DEPTH: i32 = 400;

/// Tiles that rise or drop this much to a neighbour are bare rock.
const ROCK_SLOPE: i32 = HEIGHT_PER_TILE * 5 / 8;

/// The landing site is no further than this above or below the land around it, so the pad is
/// neither safe in a canyon nor doomed on a ridge.
const LANDING_EXPOSURE: i32 = 200;

/// The landing site stays this far from the edge, so levelling it never changes the risk or
/// ground of a tile that a neighbouring region can see.
const LANDING_MARGIN: usize = 16;

/// Which region of the planet this is. Regions beside each other differ by 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RegionPos {
    pub x: i32,
    pub y: i32,
}

/// A tile inside one region, counted from its corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TilePos {
    pub x: usize,
    pub y: usize,
}

/// What the surface is made of. The numbers are part of the format, so only add new
/// ones at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Ground {
    /// Loose dust on gentle land.
    Dust = 0,
    /// Bare rock on steep land.
    Rock = 1,
    /// Slag from old falls, cooled in the low places.
    OldSlag = 2,
}

/// Everything known about one tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    /// [`HEIGHT_PER_TILE`] units make one tile width. Can be negative.
    pub height: i16,
    pub ground: Ground,
    /// Relative chance of a fall landing here, from 1 to 255. A tile with twice the number is
    /// twice as likely to be hit.
    pub fall_risk: u8,
}

/// The land of one region. It never changes once made: craters and buildings belong to the
/// simulation.
///
/// Lists hold [`REGION_SIZE`] rows of [`REGION_SIZE`] tiles, so the tile at `x`, `y` is at
/// `y * REGION_SIZE + x`. In Godot, `y` here is the ground's `z` axis.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    heights: Vec<i16>,
    ground: Vec<Ground>,
    fall_risk: Vec<u8>,
    landing_site: TilePos,
}

impl Region {
    /// Makes the region at a position on the planet that `seed` describes.
    pub fn generate(seed: u64, at: RegionPos) -> Self {
        let mut land = Land::new(seed, at);
        let landing_site = land.level_landing_site();

        let mut heights = Vec::with_capacity(REGION_SIZE * REGION_SIZE);
        let mut ground = Vec::with_capacity(REGION_SIZE * REGION_SIZE);
        let mut fall_risk = Vec::with_capacity(REGION_SIZE * REGION_SIZE);
        for tile in tiles() {
            let above_surroundings = land.above_surroundings(tile);
            heights.push(land.height(tile) as i16);
            ground.push(if land.slope(tile) >= ROCK_SLOPE {
                Ground::Rock
            } else if above_surroundings <= -SLAG_DEPTH {
                Ground::OldSlag
            } else {
                Ground::Dust
            });
            let risk = LEVEL_RISK + above_surroundings / HEIGHT_PER_RISK;
            fall_risk.push(risk.clamp(1, 255) as u8);
        }
        Self {
            heights,
            ground,
            fall_risk,
            landing_site,
        }
    }

    /// Level dust with the same risk everywhere, for testing rules without terrain.
    pub fn flat() -> Self {
        let count = REGION_SIZE * REGION_SIZE;
        Self {
            heights: vec![0; count],
            ground: vec![Ground::Dust; count],
            fall_risk: vec![LEVEL_RISK as u8; count],
            landing_site: TilePos {
                x: REGION_SIZE / 2,
                y: REGION_SIZE / 2,
            },
        }
    }

    /// The tile at a position, or `None` outside the region.
    pub fn tile(&self, at: TilePos) -> Option<Tile> {
        if at.x >= REGION_SIZE || at.y >= REGION_SIZE {
            return None;
        }
        let index = at.y * REGION_SIZE + at.x;
        Some(Tile {
            height: self.heights[index],
            ground: self.ground[index],
            fall_risk: self.fall_risk[index],
        })
    }

    pub fn heights(&self) -> &[i16] {
        &self.heights
    }

    pub fn ground(&self) -> &[Ground] {
        &self.ground
    }

    pub fn fall_risk(&self) -> &[u8] {
        &self.fall_risk
    }

    /// Centre of a level patch, [`LANDING_SIZE`] tiles on each side, for the landing pad.
    pub fn landing_site(&self) -> TilePos {
        self.landing_site
    }

    /// A number that differs if any part of the region differs, for comparing platforms.
    /// This is 64-bit FNV-1a over each tile, then the landing site.
    pub fn checksum(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        let mut add = |byte: u8| {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        };
        for index in 0..self.heights.len() {
            let [low, high] = self.heights[index].to_le_bytes();
            add(low);
            add(high);
            add(self.ground[index] as u8);
            add(self.fall_risk[index]);
        }
        add(self.landing_site.x as u8);
        add(self.landing_site.y as u8);
        hash
    }
}

/// Every tile position, row by row.
fn tiles() -> impl Iterator<Item = TilePos> {
    (0..REGION_SIZE).flat_map(|y| (0..REGION_SIZE).map(move |x| TilePos { x, y }))
}

/// Heights for a region and a border around it, so tiles at the edge can see their neighbours.
struct Land {
    heights: Vec<i32>,
}

impl Land {
    const SIDE: usize = REGION_SIZE + 2 * EXPOSURE_REACH;

    fn new(seed: u64, at: RegionPos) -> Self {
        let size = REGION_SIZE as i64;
        let left = i64::from(at.x) * size - EXPOSURE_REACH as i64;
        let top = i64::from(at.y) * size - EXPOSURE_REACH as i64;
        let side = Self::SIDE as i64;
        let heights = (0..side)
            .flat_map(|y| (0..side).map(move |x| terrain::height(seed, left + x, top + y)))
            .collect();
        Self { heights }
    }

    fn index(tile: TilePos) -> usize {
        (tile.y + EXPOSURE_REACH) * Self::SIDE + tile.x + EXPOSURE_REACH
    }

    fn height(&self, tile: TilePos) -> i32 {
        self.heights[Self::index(tile)]
    }

    /// Heights in the square reaching `reach` tiles out from `tile`.
    fn around(&self, tile: TilePos, reach: usize) -> impl Iterator<Item = i32> {
        let first = Self::index(tile) - reach * (Self::SIDE + 1);
        (0..=2 * reach).flat_map(move |row| {
            let start = first + row * Self::SIDE;
            self.heights[start..=start + 2 * reach].iter().copied()
        })
    }

    /// How far a tile stands above the average of the land around it.
    fn above_surroundings(&self, tile: TilePos) -> i32 {
        let count = (2 * EXPOSURE_REACH + 1).pow(2) as i32;
        self.height(tile) - self.around(tile, EXPOSURE_REACH).sum::<i32>() / count
    }

    /// The largest height change to one of the four neighbours.
    fn slope(&self, tile: TilePos) -> i32 {
        let index = Self::index(tile);
        [index - 1, index + 1, index - Self::SIDE, index + Self::SIDE]
            .map(|other| (self.heights[other] - self.heights[index]).abs())
            .into_iter()
            .max()
            .unwrap_or(0)
    }

    /// Finds the most level patch that is neither sheltered nor exposed, levels it and returns
    /// its centre.
    fn level_landing_site(&mut self) -> TilePos {
        let reach = LANDING_SIZE / 2;
        let inside = LANDING_MARGIN..REGION_SIZE - LANDING_MARGIN;
        let site = tiles()
            .filter(|tile| inside.contains(&tile.x) && inside.contains(&tile.y))
            .min_by_key(|&tile| {
                let (low, high) = self
                    .around(tile, reach)
                    .fold((i32::MAX, i32::MIN), |(low, high), height| {
                        (low.min(height), high.max(height))
                    });
                let extreme = self.above_surroundings(tile).abs() > LANDING_EXPOSURE;
                (extreme, high - low)
            })
            .expect("the margin leaves tiles to choose from");

        let level = self.around(site, reach).sum::<i32>() / (LANDING_SIZE * LANDING_SIZE) as i32;
        let first = Self::index(site) - reach * (Self::SIDE + 1);
        for row in 0..LANDING_SIZE {
            let start = first + row * Self::SIDE;
            self.heights[start..start + LANDING_SIZE].fill(level);
        }
        site
    }
}
