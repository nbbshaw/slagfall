//! One region: the data that Simulation, Interface and Art read.

use std::collections::VecDeque;

use crate::surface::Surface;
use crate::{
    HEIGHT_PER_TILE, LANDING_SIZE, REGION_SIZE, RegionId, RegionKind, Site, site, terrain,
};

/// How far around a tile to look when deciding whether it is exposed or sheltered.
const EXPOSURE_REACH: usize = 8;

/// Fall risk of a tile level with the land around it.
const LEVEL_RISK: i32 = 96;

/// Lowest fall risk, a quarter of level ground. A canyon is safer but never certain, so
/// sheltering there is not always the best answer.
const LOWEST_RISK: i32 = LEVEL_RISK / 4;

/// Height difference from the surrounding land that changes the risk by one.
const HEIGHT_PER_RISK: i32 = 5;

/// Tiles at least this far below the land around them have collected old slag.
const SLAG_DEPTH: i32 = 400;

/// Tiles that rise or drop this much to a neighbour are bare rock.
const ROCK_SLOPE: i32 = HEIGHT_PER_TILE * 5 / 8;

/// The landing site should be no further than this above or below the land around it, so the
/// pad is neither safe in a canyon nor doomed on a ridge.
const LANDING_EXPOSURE: i32 = 200;

/// How much each unit past [`LANDING_EXPOSURE`] counts against a landing site, compared with a
/// unit of unevenness.
const EXPOSURE_COST: i32 = 3;

/// How much each tile that cannot carry the pad counts against a landing site. One is worse than
/// any slope or cliff.
const SOFT_COST: i32 = 1 << 20;

/// How much each unit that the land past [`PAD_EASE`] breaks its limit counts against a landing
/// site. The easing would end there in a cliff, so this counts for much more than unevenness.
/// Still, a site a few units over the limit can win over much rougher ground. A site's whole cost
/// for this is at most half of [`SOFT_COST`], so firm ground always wins.
const CLIFF_COST: i32 = 64;

/// The landing site stays this far from the edge, so levelling it never changes the risk or
/// ground of a tile that a neighbouring region can see.
const LANDING_MARGIN: usize = 16;

/// The ground around the landing pad may rise or drop this much for each tile away from it.
const PAD_SLOPE: i32 = HEIGHT_PER_TILE * 3 / 4;

/// How far that limit reaches past the pad. Like [`LANDING_MARGIN`], this keeps the change out of
/// sight of the neighbouring regions.
const PAD_EASE: usize = LANDING_MARGIN - LANDING_SIZE / 2 - EXPOSURE_REACH;

/// The largest height change between two tiles that crews can walk.
pub const WALKABLE_STEP: i32 = HEIGHT_PER_TILE * 3 / 4;

/// Which region of the old flat land this is, until [`crate::Planet::region`] replaces it. Regions beside each other differ by 1.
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
/// ones at the end. Code that reads them must accept numbers it does not know.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Ground {
    /// Loose dust on gentle land.
    Dust = 0,
    /// Bare rock on steep land.
    Rock = 1,
    /// Slag from old falls, cooled in the low places.
    OldSlag = 2,
    /// Sand that old falls melted.
    Glass = 3,
    /// Slag that never cooled. It is level, and nothing can stand on it.
    MoltenSlag = 4,
    /// Growth that eats metal.
    Fungus = 5,
    /// Polar ice, the only source of water.
    Ice = 6,
    /// Floors and walls of an old building.
    Ruin = 7,
}

/// Everything known about one tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    /// [`HEIGHT_PER_TILE`] units make one tile width. Can be negative.
    pub height: i16,
    pub ground: Ground,
    /// Relative chance of a fall landing here, up to 255 and never 0. A tile with twice the number is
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
    kind: RegionKind,
    heights: Vec<i16>,
    ground: Vec<Ground>,
    fall_risk: Vec<u8>,
    landing_site: TilePos,
}

impl Region {
    /// Makes the region at a position on the planet that `seed` describes.
    pub fn generate(seed: u64, at: RegionPos) -> Self {
        let mut land = Land::new(seed, at);
        let landing_site = land.level_landing_site(|_, _| 0);
        Self::from_land(RegionKind::Canyon, &land, landing_site, |_, shape| {
            shape.ground(Ground::Dust)
        })
    }

    /// Makes one region of a globe.
    pub(crate) fn on_globe(surface: &Surface, at: RegionId, kind: RegionKind) -> Self {
        let (mut land, kinds) = Land::on_globe(surface, at);
        let landing_site = land.level_landing_site(|land, tile| {
            let wet = land
                .indexes_around(tile, LANDING_SIZE / 2 + 1)
                .filter(|&index| !surface.is_firm(kinds[index], land.heights[index]))
                .count() as i32;
            let cliff = land.cliff_after_easing(tile) * CLIFF_COST;
            wet * SOFT_COST + cliff.min(SOFT_COST / 2)
        });
        land.ease_landing_site(landing_site);
        Self::from_land(kind, &land, landing_site, |index, shape| {
            surface.ground(kinds[index], shape)
        })
    }

    /// `ground` gets the tile's place in the land's lists and its shape.
    fn from_land(
        kind: RegionKind,
        land: &Land,
        landing_site: TilePos,
        ground_of: impl Fn(usize, TileShape) -> Ground,
    ) -> Self {
        let mut heights = Vec::with_capacity(REGION_SIZE * REGION_SIZE);
        let mut ground = Vec::with_capacity(REGION_SIZE * REGION_SIZE);
        let mut fall_risk = Vec::with_capacity(REGION_SIZE * REGION_SIZE);
        for tile in tiles() {
            let shape = TileShape {
                height: land.height(tile),
                slope: land.slope(tile),
                above_surroundings: land.above_surroundings(tile),
            };
            heights.push(shape.height as i16);
            ground.push(ground_of(Land::index(tile), shape));
            let risk = LEVEL_RISK + shape.above_surroundings / HEIGHT_PER_RISK;
            fall_risk.push(risk.clamp(LOWEST_RISK, 255) as u8);
        }
        Self {
            kind,
            heights,
            ground,
            fall_risk,
            landing_site,
        }
    }

    /// Level dust with the same risk everywhere, for testing rules without terrain. It counts as
    /// a glass desert, because it is open land.
    pub fn flat() -> Self {
        let count = REGION_SIZE * REGION_SIZE;
        Self {
            kind: RegionKind::GlassDesert,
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

    pub fn kind(&self) -> RegionKind {
        self.kind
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

    /// Whether anything on foot can cross from one tile to another. They must share a side and
    /// differ by at most [`WALKABLE_STEP`] in height, and neither may be molten slag.
    pub fn can_step(&self, from: TilePos, to: TilePos) -> bool {
        let (Some(start), Some(end)) = (self.tile(from), self.tile(to)) else {
            return false;
        };
        let rise = i32::from(end.height) - i32::from(start.height);
        from.x.abs_diff(to.x) + from.y.abs_diff(to.y) == 1
            && rise.abs() <= WALKABLE_STEP
            && start.ground != Ground::MoltenSlag
            && end.ground != Ground::MoltenSlag
    }

    /// Which tiles can be walked to from this one, itself included, in the order of the lists.
    /// From molten slag or from outside the region, there are none.
    pub fn reachable_from(&self, start: TilePos) -> Vec<bool> {
        let steps = self.steps_from(start).into_iter();
        steps.map(|steps| steps.is_some()).collect()
    }

    /// The fewest steps to walk to each tile from this one, or `None` where there is no way, in
    /// the order of the lists. From molten slag or from outside the region, there is no way at all.
    pub fn steps_from(&self, start: TilePos) -> Vec<Option<u16>> {
        let mut steps = vec![None; REGION_SIZE * REGION_SIZE];
        if self
            .tile(start)
            .is_none_or(|tile| tile.ground == Ground::MoltenSlag)
        {
            return steps;
        }
        steps[start.y * REGION_SIZE + start.x] = Some(0);
        let mut open = VecDeque::from([(start, 0)]);
        while let Some((here, taken)) = open.pop_front() {
            let TilePos { x, y } = here;
            let beside = [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ];
            for next in beside.map(|(x, y)| TilePos { x, y }) {
                let index = next.y.wrapping_mul(REGION_SIZE).wrapping_add(next.x);
                if self.can_step(here, next) && steps[index].is_none() {
                    steps[index] = Some(taken + 1);
                    open.push_back((next, taken + 1));
                }
            }
        }
        steps
    }

    /// The places worth going to, always the same for the same land and seed. Pass the planet's
    /// seed. A site's id is its place in this list, counted from 1.
    pub fn sites(&self, seed: u64) -> Vec<Site> {
        site::place(self, seed)
    }

    /// A number that differs if any tile or the landing site differs, for comparing platforms.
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

/// What a tile's ground depends on.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TileShape {
    pub height: i32,
    /// The largest height change to one of the four neighbours.
    pub slope: i32,
    /// How far it stands above the average of the land around it.
    pub above_surroundings: i32,
}

impl TileShape {
    /// Rock where it is steep and old slag where it is deep, and otherwise `usual`.
    pub fn ground(self, usual: Ground) -> Ground {
        if self.slope >= ROCK_SLOPE {
            Ground::Rock
        } else if self.above_surroundings <= -SLAG_DEPTH {
            Ground::OldSlag
        } else {
            usual
        }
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

    /// Also gives the kind of land at each tile, in the same order as the heights.
    fn on_globe(surface: &Surface, at: RegionId) -> (Self, Vec<RegionKind>) {
        let size = surface.size();
        let first = -(EXPOSURE_REACH as i32);
        let side = Self::SIDE as i32;
        let (heights, kinds) = (0..side)
            .flat_map(|y| (0..side).map(move |x| (first + x, first + y)))
            .map(|(x, y)| {
                // Read the tiles that really lie across a border, so both sides agree on the
                // risk. Beyond a cube corner there is no tile, so extend this face instead.
                let (at, x, y) = size.tile_beyond(at, x, y).unwrap_or((at, x, y));
                let look = surface.at(size.centre_of(at, x, y));
                (look.height, look.kind)
            })
            .unzip();
        (Self { heights }, kinds)
    }

    fn index(tile: TilePos) -> usize {
        (tile.y + EXPOSURE_REACH) * Self::SIDE + tile.x + EXPOSURE_REACH
    }

    fn height(&self, tile: TilePos) -> i32 {
        self.heights[Self::index(tile)]
    }

    /// Places in the list for the square reaching `reach` tiles out from `tile`.
    fn indexes_around(&self, tile: TilePos, reach: usize) -> impl Iterator<Item = usize> + use<> {
        let first = Self::index(tile) - reach * (Self::SIDE + 1);
        (0..=2 * reach).flat_map(move |row| {
            let start = first + row * Self::SIDE;
            start..=start + 2 * reach
        })
    }

    /// Heights in the square reaching `reach` tiles out from `tile`.
    fn around(&self, tile: TilePos, reach: usize) -> impl Iterator<Item = i32> {
        self.indexes_around(tile, reach)
            .map(|index| self.heights[index])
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

    /// Picks a patch that is nearly level and neither sheltered nor exposed, levels it and
    /// returns its centre. Both count towards one score, so avoiding a ridge never forces a
    /// cliff at the edge of the pad.
    ///
    /// `extra_cost` is anything else that counts against a site.
    fn level_landing_site(&mut self, extra_cost: impl Fn(&Self, TilePos) -> i32) -> TilePos {
        let reach = LANDING_SIZE / 2;
        let inside = LANDING_MARGIN..REGION_SIZE - LANDING_MARGIN;
        let site = tiles()
            .filter(|tile| inside.contains(&tile.x) && inside.contains(&tile.y))
            .min_by_key(|&tile| {
                // One tile past the pad, so the step at its edge counts too.
                let (low, high) = self
                    .around(tile, reach + 1)
                    .fold((i32::MAX, i32::MIN), |(low, high), height| {
                        (low.min(height), high.max(height))
                    });
                let exposure = self.above_surroundings(tile).abs();
                high - low
                    + (exposure - LANDING_EXPOSURE).max(0) * EXPOSURE_COST
                    + extra_cost(self, tile)
            })
            .expect("the margin leaves tiles to choose from");

        let level = self.pad_level(site);
        for index in self.indexes_around(site, reach) {
            self.heights[index] = level;
        }
        site
    }

    /// The height a pad gets at a site: the average of the land it covers.
    fn pad_level(&self, site: TilePos) -> i32 {
        self.around(site, LANDING_SIZE / 2).sum::<i32>() / (LANDING_SIZE * LANDING_SIZE) as i32
    }

    /// How far the first tiles past the easing of a pad here would break its limit. At 0, the
    /// easing makes no step steeper than it was or than [`PAD_SLOPE`], whichever is more.
    fn cliff_after_easing(&self, site: TilePos) -> i32 {
        let level = self.pad_level(site);
        let reach = LANDING_SIZE / 2 + PAD_EASE + 1;
        let most = (PAD_EASE as i32 + 1) * PAD_SLOPE;
        let (left, right) = (site.x - reach, site.x + reach);
        let (top, bottom) = (site.y - reach, site.y + reach);
        let rows = (left..=right).flat_map(|x| [TilePos { x, y: top }, TilePos { x, y: bottom }]);
        let columns =
            (top..=bottom).flat_map(|y| [TilePos { x: left, y }, TilePos { x: right, y }]);
        rows.chain(columns)
            .map(|tile| ((self.height(tile) - level).abs() - most).max(0))
            .max()
            .unwrap_or(0)
    }

    /// Softens cliffs beside the pad, so crews can always walk off it.
    fn ease_landing_site(&mut self, site: TilePos) {
        let reach = LANDING_SIZE / 2;
        let level = self.height(site);
        for y in site.y - reach - PAD_EASE..=site.y + reach + PAD_EASE {
            for x in site.x - reach - PAD_EASE..=site.x + reach + PAD_EASE {
                let away = x.abs_diff(site.x).max(y.abs_diff(site.y));
                let most = away.saturating_sub(reach) as i32 * PAD_SLOPE;
                let height = &mut self.heights[Self::index(TilePos { x, y })];
                *height = (*height).clamp(level - most, level + most);
            }
        }
    }
}
