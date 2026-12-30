//! Points scattered evenly through space, for land with round or many-sided shapes.

use crate::RegionKind;
use crate::noise::{UNITS_PER_TILE, mix};

/// One point in each cell of a grid through space, away from the cell's sides.
pub struct Scatter {
    key: u64,
    cell: i64,
}

impl Scatter {
    /// Points are about `cell` tiles apart. Numbers are shared with [`super::layer`].
    pub fn new(seed: u64, kind: RegionKind, number: u64, cell: i64) -> Self {
        debug_assert!(number < 10);
        Self {
            key: mix(mix(seed) ^ (200 + 10 * kind as u64 + number)),
            cell: cell * UNITS_PER_TILE,
        }
    }

    /// The way from a place to each scattered point in its cell and the 26 around it.
    pub fn around(&self, place: [i64; 3]) -> [[i64; 3]; 27] {
        let cell = place.map(|part| part.div_euclid(self.cell));
        std::array::from_fn(|index| {
            let step = [index % 3, index / 3 % 3, index / 9].map(|part| part as i64 - 1);
            let at = [0, 1, 2].map(|axis| cell[axis] + step[axis]);
            let hash = at
                .iter()
                .fold(self.key, |hash, &part| mix(hash ^ part as u64));
            [0, 1, 2].map(|axis| {
                let aside = (hash >> (16 * axis)) as i64 & 0xffff;
                let inside = self.cell / 4 + aside * self.cell / 2 / 0xffff;
                at[axis] * self.cell + inside - place[axis]
            })
        })
    }
}

/// The square of a length.
pub fn square(way: [i64; 3]) -> i64 {
    way.iter().map(|part| part * part).sum()
}
