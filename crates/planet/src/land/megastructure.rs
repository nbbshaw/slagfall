//! Ruined megastructures: the square rooms, cellars and yards of buildings as big as hills.
//!
//! The rooms are blocks of a grid through the whole planet, cut open by the ground. So walls are
//! straight, carry on over every border, and lean differently from region to region.

use super::{Land, Spot, layer, ramp};
use crate::noise::{NOISE_MAX, SphereNoise, UNITS_PER_TILE, mix};
use crate::region::TileShape;
use crate::{Ground, RegionKind};

/// The width of a room, in units of the globe.
const ROOM: i64 = 12 * UNITS_PER_TILE;

/// Floors change height over this far on each side of a wall's middle.
const STEP: i64 = 3 * UNITS_PER_TILE / 2;

const CELLAR: i64 = -560;
const YARD: i64 = 0;
const UPPER_FLOOR: i64 = 330;

const WALL: i64 = 2 * UNITS_PER_TILE;
const WALL_HEIGHT: i64 = 300;

const WHOLE: i64 = 1 << 12;

pub struct Megastructure {
    key: u64,
    /// Where walls still stand.
    standing: SphereNoise,
}

impl Megastructure {
    pub fn new(seed: u64) -> Self {
        Self {
            key: mix(mix(seed) ^ (200 + 10 * RegionKind::Megastructure as u64)),
            standing: layer(seed, RegionKind::Megastructure, 1, 9),
        }
    }

    fn floor(&self, room: [i64; 3]) -> i64 {
        let hash = room
            .iter()
            .fold(self.key, |hash, &part| mix(hash ^ part as u64));
        match hash % 8 {
            0..=2 => CELLAR,
            3..=6 => YARD,
            _ => UPPER_FLOOR,
        }
    }
}

impl Land for Megastructure {
    fn height(&self, spot: &Spot) -> i64 {
        let radius = spot.point.iter().map(|part| part * part).sum::<i64>();
        // For each direction of the grid: the nearest wall, the room before it, how far past the
        // wall the place is, and the share of the room behind it.
        let walls = spot.point.map(|part| {
            let wall = (part + ROOM / 2).div_euclid(ROOM);
            // Walls that cut the ground at a flat angle would look wider, so measure along it.
            let steepness = ((radius - part * part) as u64).isqrt() as i64;
            let past = (part - wall * ROOM) * (radius as u64).isqrt() as i64 / steepness.max(1);
            (wall - 1, past)
        });
        let mut floor = 0;
        for corner in 0..8 {
            let behind = [0, 1, 2].map(|axis| corner >> axis & 1);
            let share = [0, 1, 2].iter().fold(WHOLE, |share, &axis| {
                let far = ramp(walls[axis].1, -STEP, STEP, WHOLE);
                share * if behind[axis] == 1 { far } else { WHOLE - far } / WHOLE
            });
            if share > 0 {
                floor += share * self.floor([0, 1, 2].map(|axis| walls[axis].0 + behind[axis]));
            }
        }
        let from_wall = walls.iter().map(|wall| wall.1.abs()).min().unwrap_or(WALL);
        let standing = ramp(self.standing.at(spot.point), 0, NOISE_MAX / 4, WALL_HEIGHT);
        let wall = standing - ramp(from_wall, 0, WALL, standing);
        floor / WHOLE + wall + spot.hills / 4 + spot.bumps / 4
    }

    fn ground(&self, shape: TileShape) -> Ground {
        // Walls are part of the ruin, however steep.
        TileShape { slope: 0, ..shape }.ground(Ground::Ruin)
    }
}
