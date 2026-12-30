//! Helpers for drawing the globe and for taps on it.
//!
//! These use decimals, which can differ between platforms, so a rule of the game must never use
//! them.

use crate::globe::FACES;
use crate::noise::UNITS_PER_TILE;
use crate::{Place, PlanetSize, RegionId};

/// The radius of the globe in tiles.
pub fn radius_in_tiles(size: PlanetSize) -> f64 {
    size.radius() as f64 / UNITS_PER_TILE as f64
}

/// The direction from the planet's centre to a place, of length one. The globe turns around `y`.
pub fn direction(size: PlanetSize, place: Place) -> [f64; 3] {
    let v = size.cube(place).map(|part| part as f64);
    let length = v.iter().map(|part| part * part).sum::<f64>().sqrt();
    v.map(|part| part / length)
}

/// The region under a direction from the planet's centre, which can have any length.
pub fn region_towards(size: PlanetSize, direction: [f64; 3]) -> RegionId {
    let dot = |axis: [i64; 3]| (0..3).map(|i| axis[i] as f64 * direction[i]).sum::<f64>();
    let face = (0..FACES.len())
        .max_by(|&a, &b| dot(FACES[a][0]).total_cmp(&dot(FACES[b][0])))
        .expect("a cube has faces");
    let [out, right, down] = FACES[face].map(dot);
    let edge = size.regions_per_edge();
    let place = |part: f64| {
        let turn = part.atan2(out) / std::f64::consts::FRAC_PI_2 + 0.5;
        ((turn * f64::from(edge)) as u8).min(edge - 1)
    };
    RegionId {
        face: face as u8,
        x: place(right),
        y: place(down),
    }
}
