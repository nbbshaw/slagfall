//! What the land of each kind of region looks like, one file for each kind.
//!
//! To change a kind, edit only its file here and its file in `tests/kinds/`. Its checksums cover
//! the middle of the region, which no other kind can reach.
//!
//! Each kind makes its own problem for the player, and its tests say which. A kind whose tests
//! only check its ground and its checksum is still a first shape.

mod canyon;
mod fungus_forest;
mod glass_desert;
mod megastructure;
mod polar_ice;
mod scatter;
mod slag_sea;

use crate::noise::{NOISE_MAX, SphereNoise};
use crate::region::TileShape;
use crate::{Ground, RegionKind};

/// One kind of land. Everything here must be in whole numbers and depend only on the seed and the
/// arguments. Where two kinds meet, their heights are mixed.
pub(crate) trait Land {
    /// Height at a place, with [`crate::HEIGHT_PER_TILE`] units to a tile's width. Keep it within
    /// 8000 of 0.
    fn height(&self, spot: &Spot) -> i64;

    /// What the surface is made of. Near an edge the height is a mix with the neighbour's.
    fn ground(&self, shape: TileShape) -> Ground;

    /// Whether the landing pad can stand on land of this height. If not everywhere, make sure
    /// there is firm land for a pad near [`Spot::middle`].
    fn is_firm(&self, _height: i32) -> bool {
        true
    }
}

/// What a kind of land can use to decide its height at a place.
pub(crate) struct Spot {
    /// Where it is on the globe, for reading a [`SphereNoise`].
    pub point: [i64; 3],
    /// The middle of the region it is in.
    pub middle: [i64; 3],
    /// Tiles from the part of the region where neighbours mix in: 0 there, and 24 in the middle.
    pub inside: i64,
    /// Hills up to 1200 high and about 32 tiles across. All kinds share them, so that land
    /// carries on over a border.
    pub hills: i64,
    /// Small bumps up to 160 high, also shared.
    pub bumps: i64,
}

/// 0 up to `from`, `most` from `to` on, and a straight line between.
fn ramp(value: i64, from: i64, to: i64, most: i64) -> i64 {
    (value - from).clamp(0, to - from) * most / (to - from)
}

/// A layer of noise for one kind of land. Each kind has ten, numbered from 0.
fn layer(seed: u64, kind: RegionKind, number: u64, cell: i64) -> SphereNoise {
    debug_assert!(number < 10);
    SphereNoise::new(seed, 200 + 10 * kind as u64 + number, cell)
}

/// Every kind of land on one planet.
pub(crate) struct Lands {
    hills: SphereNoise,
    bumps: SphereNoise,
    fungus_forest: fungus_forest::FungusForest,
    polar_ice: polar_ice::PolarIce,
    canyon: canyon::Canyon,
    megastructure: megastructure::Megastructure,
}

impl Lands {
    pub fn new(seed: u64) -> Self {
        Self {
            hills: SphereNoise::new(seed, 1, 32),
            bumps: SphereNoise::new(seed, 2, 8),
            fungus_forest: fungus_forest::FungusForest::new(seed),
            polar_ice: polar_ice::PolarIce::new(seed),
            canyon: canyon::Canyon::new(seed),
            megastructure: megastructure::Megastructure::new(seed),
        }
    }

    pub fn of(&self, kind: RegionKind) -> &dyn Land {
        match kind {
            RegionKind::GlassDesert => &glass_desert::GlassDesert,
            RegionKind::SlagSea => &slag_sea::SlagSea,
            RegionKind::FungusForest => &self.fungus_forest,
            RegionKind::PolarIce => &self.polar_ice,
            RegionKind::Megastructure => &self.megastructure,
            // No planet has caves yet.
            RegionKind::Canyon | RegionKind::Caves => &self.canyon,
        }
    }

    pub fn spot(&self, point: [i64; 3], middle: [i64; 3], inside: i32) -> Spot {
        Spot {
            point,
            middle,
            inside: i64::from(inside),
            hills: self.hills.at(point) * 1200 / NOISE_MAX,
            bumps: self.bumps.at(point) * 160 / NOISE_MAX,
        }
    }
}
