//! Checks for each kind of land, one file for each kind.

mod canyon;
mod fungus_forest;
mod glass_desert;
mod megastructure;
mod polar_ice;
mod slag_sea;

use slagfall_planet::{Ground, Planet, PlanetSize, REGION_SIZE, Region, RegionKind, TilePos};

/// Regions of one kind, from planets of every size.
fn samples(kind: RegionKind) -> Vec<Region> {
    let mut found = Vec::new();
    for seed in 0..5 {
        for size in PlanetSize::ALL {
            let planet = Planet::new(seed, size);
            let of_kind = size.regions().filter(|&at| planet.kind(at) == Some(kind));
            found.extend(of_kind.take(2).filter_map(|at| planet.region(at)));
        }
    }
    found
}

/// Covers the middle of each region, which only its own kind can change.
fn checksum(regions: &[Region]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut add = |byte: u8| hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    let middle = REGION_SIZE / 4..REGION_SIZE * 3 / 4;
    for region in regions {
        for y in middle.clone() {
            for x in middle.clone() {
                let tile = region.tile(TilePos { x, y }).unwrap();
                tile.height.to_le_bytes().into_iter().for_each(&mut add);
                add(tile.ground as u8);
                add(tile.fall_risk);
            }
        }
        add(region.landing_site().x as u8);
        add(region.landing_site().y as u8);
    }
    hash
}

/// The share of all tiles that are this ground, in percent.
fn share(regions: &[Region], ground: Ground) -> usize {
    let tiles = regions.iter().flat_map(Region::ground);
    let count = tiles.filter(|&&found| found == ground).count();
    count * 100 / (regions.len() * REGION_SIZE * REGION_SIZE)
}
