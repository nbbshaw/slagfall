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

/// No land is lower than this. The land beside a slag sea depends on it, because it climbs to the
/// sea from here.
pub(crate) const LOWEST: i64 = -2800;

/// One kind of land. Everything here must be in whole numbers and depend only on the seed and the
/// arguments. Where two kinds meet, their heights are mixed.
pub(crate) trait Land {
    /// Height at a place, with [`crate::HEIGHT_PER_TILE`] units to a tile's width. Keep it from
    /// [`LOWEST`] to 8000.
    fn height(&self, spot: &Spot) -> i64;

    /// The height that something fills this land to, such as molten slag. No tile of this kind is
    /// lower, and a neighbour's land climbs to this level where the two meet.
    fn level(&self) -> Option<i64> {
        None
    }

    /// What the surface is made of. Near an edge the height is a mix with the neighbour's.
    fn ground(&self, shape: TileShape) -> Ground;

    /// Whether the landing pad can stand on land of this height. If not everywhere, make sure
    /// there is always firm land for it near the middle of the region.
    fn is_firm(&self, _height: i32) -> bool {
        true
    }
}

/// What a kind of land can use to decide its height at a place.
pub(crate) struct Spot {
    /// Where it is on the globe, for reading a [`SphereNoise`].
    pub point: [i64; 3],
    /// Which region it is in, as [`crate::PlanetSize::index`] gives it.
    pub region: usize,
    /// Half tiles right of and below the middle of that region, on its own map. On an edge of the
    /// region the land must not depend on this or on `region`, because the neighbour works out the
    /// same place with its own. Slag seas come closest: they use them up to 3 tiles from an edge.
    pub from_middle: [i64; 2],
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
    slag_sea: slag_sea::SlagSea,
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
            slag_sea: slag_sea::SlagSea::new(seed),
            fungus_forest: fungus_forest::FungusForest::new(seed),
            polar_ice: polar_ice::PolarIce::new(seed),
            canyon: canyon::Canyon::new(seed),
            megastructure: megastructure::Megastructure::new(seed),
        }
    }

    pub fn of(&self, kind: RegionKind) -> &dyn Land {
        match kind {
            RegionKind::GlassDesert => &glass_desert::GlassDesert,
            RegionKind::SlagSea => &self.slag_sea,
            RegionKind::FungusForest => &self.fungus_forest,
            RegionKind::PolarIce => &self.polar_ice,
            RegionKind::Megastructure => &self.megastructure,
            // No planet has caves yet.
            RegionKind::Canyon | RegionKind::Caves => &self.canyon,
        }
    }

    /// Fills in the parts of a spot that all kinds share.
    pub fn spot(&self, point: [i64; 3], region: usize, from_middle: [i32; 2]) -> Spot {
        Spot {
            point,
            region,
            from_middle: from_middle.map(i64::from),
            hills: self.hills.at(point) * 1200 / NOISE_MAX,
            bumps: self.bumps.at(point) * 160 / NOISE_MAX,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::noise::{UNITS_PER_TILE, mix};

    #[test]
    fn no_land_is_too_low() {
        for seed in 0..300 {
            let lands = Lands::new(seed);
            for number in 0..300 {
                let part = |axis: u64| mix(seed ^ (number << 32) ^ (axis << 48)) as i64;
                // Anywhere in or around the largest planet, and anywhere in a region.
                let point = [1, 2, 3].map(|axis| part(axis) % (200 * UNITS_PER_TILE));
                let from_middle = [4, 5].map(|axis| (part(axis) % 64) as i32);
                let spot = lands.spot(point, 7, from_middle);
                for kind in RegionKind::ALL {
                    let height = lands.of(kind).height(&spot);
                    assert!(height >= LOWEST, "{kind:?} is at {height} for seed {seed}");
                }
            }
        }
    }
}
