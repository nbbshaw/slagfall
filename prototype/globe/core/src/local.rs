//! A region's local map, in the shape that crates/planet already uses.

use crate::planet::SEA_LEVEL;
use crate::{Ground, HEIGHT_PER_TILE, Kind, Planet, REGION_SIZE, RegionPos, Sample};

const REACH: usize = 8;
const ROCK_SLOPE: i32 = HEIGHT_PER_TILE * 5 / 8;
const SLAG_DEPTH: i32 = 400;

const LANDING_REACH: usize = 2;
const LANDING_MARGIN: usize = 16;

pub struct LocalMap {
    /// Centre of a level 5 by 5 patch.
    pub landing_site: (usize, usize),
    pub heights: Vec<i16>,
    pub ground: Vec<Ground>,
    pub fall_risk: Vec<u8>,
}

impl LocalMap {
    pub fn generate(planet: &Planet, at: RegionPos) -> Self {
        Self::build(planet, at, 0, true)
    }

    /// Also covers `margin` tiles of the land around the region, for scenery.
    pub fn with_margin(planet: &Planet, at: RegionPos, margin: usize) -> Self {
        Self::build(planet, at, margin, true)
    }

    /// `stitched` reads the tiles that really lie across a cube edge, so both sides judge
    /// risk and rock from the same land. Without it, this face's grid is simply extended.
    pub fn build(planet: &Planet, at: RegionPos, margin: usize, stitched: bool) -> Self {
        let side = REGION_SIZE + 2 * margin;
        let wide = side + 2 * REACH;
        let first = -((margin + REACH) as i64);
        let mut land: Vec<Sample> = Vec::with_capacity(wide * wide);
        for y in 0..wide as i64 {
            for x in 0..wide as i64 {
                let (x, y) = (first + x, first + y);
                let real = if stitched && margin == 0 {
                    planet.tile_beyond(at, x, y)
                } else {
                    None
                };
                let (at, x, y) = real.unwrap_or((at, x, y));
                let (across, down) = planet.tile_centre(at, x, y);
                land.push(planet.sample(at.face, across, down));
            }
        }

        let landing_site = level_landing_site(&mut land, wide, margin + REACH);

        // Running sums make the average around each tile cheap.
        let mut sums = vec![0_i64; (wide + 1) * (wide + 1)];
        for y in 0..wide {
            let mut row = 0;
            for x in 0..wide {
                row += i64::from(land[y * wide + x].height);
                sums[(y + 1) * (wide + 1) + x + 1] = sums[y * (wide + 1) + x + 1] + row;
            }
        }

        let mut map = Self {
            landing_site,
            heights: Vec::with_capacity(side * side),
            ground: Vec::with_capacity(side * side),
            fall_risk: Vec::with_capacity(side * side),
        };
        let box_side = 2 * REACH + 1;
        for y in 0..side {
            for x in 0..side {
                let index = (y + REACH) * wide + x + REACH;
                let Sample { height, kind } = land[index];
                let slope = [index - 1, index + 1, index - wide, index + wide]
                    .into_iter()
                    .map(|other| (land[other].height - height).abs())
                    .max()
                    .unwrap_or(0);
                let sum = |x: usize, y: usize| sums[y * (wide + 1) + x];
                let total =
                    sum(x + box_side, y + box_side) - sum(x, y + box_side) - sum(x + box_side, y)
                        + sum(x, y);
                let above = height - (total / (box_side * box_side) as i64) as i32;
                map.heights.push(height as i16);
                map.ground
                    .push(if i64::from(height) <= SEA_LEVEL && kind == Kind::SlagSea {
                        Ground::MoltenSlag
                    } else if kind == Kind::Megastructure {
                        Ground::Ruin
                    } else if slope >= ROCK_SLOPE {
                        Ground::Rock
                    } else if kind == Kind::PolarIce {
                        Ground::Ice
                    } else if above <= -SLAG_DEPTH {
                        Ground::OldSlag
                    } else {
                        match kind {
                            Kind::GlassDesert => Ground::Glass,
                            Kind::FungusForest => Ground::Fungus,
                            _ => Ground::Dust,
                        }
                    });
                map.fall_risk.push((96 + above / 5).clamp(24, 255) as u8);
            }
        }
        map
    }

    /// 64-bit FNV-1a over every tile, as in crates/planet.
    pub fn checksum(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for index in 0..self.heights.len() {
            let [low, high] = self.heights[index].to_le_bytes();
            for byte in [low, high, self.ground[index] as u8, self.fall_risk[index]] {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
            }
        }
        hash
    }
}

/// Finds the flattest dry patch near the middle that is neither sheltered nor exposed, levels
/// it and returns its centre. The rules come from crates/planet.
fn level_landing_site(land: &mut [Sample], wide: usize, border: usize) -> (usize, usize) {
    let around = |land: &[Sample], x: usize, y: usize, reach: usize| {
        let (cx, cy) = (x + border, y + border);
        let (mut low, mut high, mut sum, mut wet) = (i32::MAX, i32::MIN, 0, 0);
        for row in cy - reach..=cy + reach {
            for s in &land[row * wide + cx - reach..=row * wide + cx + reach] {
                low = low.min(s.height);
                high = high.max(s.height);
                sum += s.height;
                wet += i32::from(s.kind == Kind::SlagSea);
            }
        }
        (high - low, sum / (2 * reach as i32 + 1).pow(2), wet)
    };
    let inside = LANDING_MARGIN..REGION_SIZE - LANDING_MARGIN;
    let mut best = (i32::MAX, (0, 0));
    for y in inside.clone() {
        for x in inside.clone() {
            let (uneven, _, wet) = around(land, x, y, LANDING_REACH + 1);
            // Only look at the wider land when this tile could still win.
            if uneven + wet * 1000 >= best.0 {
                continue;
            }
            let height = land[(y + border) * wide + x + border].height;
            let exposure = (height - around(land, x, y, REACH).1).abs();
            let score = uneven + wet * 1000 + (exposure - 200).max(0) * 3;
            if score < best.0 {
                best = (score, (x, y));
            }
        }
    }
    let (x, y) = best.1;
    let level = around(land, x, y, LANDING_REACH).1;
    for row in y - LANDING_REACH..=y + LANDING_REACH {
        let start = (row + border) * wide + x + border;
        for sample in &mut land[start - LANDING_REACH..=start + LANDING_REACH] {
            sample.height = level;
        }
    }
    (x, y)
}
