//! Prototype of a whole planet from one seed. Whole numbers only, so every platform agrees.
//!
//! The planet is a cube wrapped onto a sphere: six faces of `size` by `size` regions, each
//! 64 by 64 tiles. Height and ground depend only on the seed and the tile's point on the
//! sphere. The globe and the local maps read the same function, which is why they match.

mod local;
mod math;
mod planet;

pub use local::LocalMap;
pub use planet::{Ground, Kind, Planet, RegionPos, Sample, Side};

pub const REGION_SIZE: usize = 64;
pub const HEIGHT_PER_TILE: i32 = 256;
