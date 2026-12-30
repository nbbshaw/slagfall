//! Globe and local map generation for Slagfall. Builds and tests without the game engine.
//!
//! The same seed and inputs must give the same result on every platform, so everything here
//! uses whole numbers only.
//!
//! ```
//! use slagfall_planet::{Region, RegionPos, TilePos};
//!
//! let region = Region::generate(7, RegionPos { x: 0, y: 0 });
//! let tile = region.tile(TilePos { x: 10, y: 20 }).unwrap();
//! assert!(tile.fall_risk >= 1);
//! ```

pub mod drawing;
mod globe;
mod noise;
mod planet;
mod region;
mod terrain;

pub use globe::{Crossing, Place, PlanetSize, RegionId, Side};
pub use planet::{ICE_REACH, LEVEL_MAX, Opponent, Planet, RegionKind};
pub use region::{Ground, Region, RegionPos, Tile, TilePos};

/// Goes up whenever the same seed would give different land, or a planet with different facts,
/// kinds of region, opponents or landing region. Saves store it beside the seed
/// and position, because they do not store the tiles.
pub const GENERATOR_VERSION: u32 = 2;

/// Tiles along each side of a region.
pub const REGION_SIZE: usize = 64;

/// Height units in one tile width, so a slope of 45 degrees rises this much per tile.
pub const HEIGHT_PER_TILE: i32 = 256;

/// Tiles along each side of the level patch around [`Region::landing_site`].
pub const LANDING_SIZE: usize = 5;
