//! Checks for each kind of land, one file for each kind.

mod canyon;
mod fungus_forest;
mod glass_desert;
mod megastructure;
mod polar_ice;
mod slag_sea;

use slagfall_planet::{
    Ground, HEIGHT_PER_TILE, Planet, PlanetSize, REGION_SIZE, Region, RegionId, RegionKind, Tile,
    TilePos,
};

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

/// How many of 200 regions of one kind fail a check.
fn count_failing(kind: RegionKind, passes: impl Fn(&Region) -> bool + Sync) -> usize {
    let planets: Vec<_> = (100..180)
        .map(|seed| Planet::new(seed, PlanetSize::Small))
        .collect();
    let places: Vec<_> = planets
        .iter()
        .flat_map(|planet| planet.size().regions().map(move |at| (planet, at)))
        .filter(|&(planet, at)| planet.kind(at) == Some(kind))
        .take(200)
        .collect();
    assert_eq!(places.len(), 200);
    let fails = |&&(planet, at): &&(&Planet, RegionId)| !passes(&planet.region(at).unwrap());
    std::thread::scope(|scope| {
        let parts: Vec<_> = places
            .chunks(50)
            .map(|part| scope.spawn(move || part.iter().filter(fails).count()))
            .collect();
        parts.into_iter().map(|part| part.join().unwrap()).sum()
    })
}

/// The most that the height may change between two tiles for a crew to walk across. This is a
/// starting guess: the simulation has no limit yet.
const WALKABLE: i32 = HEIGHT_PER_TILE * 3 / 4;

/// Whether a crew can walk to each tile from the landing pad without leaving the region.
fn reachable(region: &Region) -> Vec<bool> {
    let site = region.landing_site();
    let mut reached = vec![false; REGION_SIZE * REGION_SIZE];
    reached[site.y * REGION_SIZE + site.x] = true;
    let mut next = vec![site];
    while let Some(TilePos { x, y }) = next.pop() {
        let here = region.tile(TilePos { x, y }).unwrap();
        let beside = [
            (x.wrapping_sub(1), y),
            (x + 1, y),
            (x, y.wrapping_sub(1)),
            (x, y + 1),
        ];
        for (x, y) in beside {
            let at = TilePos { x, y };
            let Some(there) = region.tile(at) else {
                continue;
            };
            let step = (i32::from(there.height) - i32::from(here.height)).abs();
            let index = y * REGION_SIZE + x;
            if !reached[index] && step <= WALKABLE && there.ground != Ground::MoltenSlag {
                reached[index] = true;
                next.push(at);
            }
        }
    }
    reached
}

/// The share of all tiles that a crew can walk to and that pass a check, in tenths of a percent.
fn walkable_tiles_with(region: &Region, check: impl Fn(Tile) -> bool) -> usize {
    let places = (0..REGION_SIZE).flat_map(|y| (0..REGION_SIZE).map(move |x| TilePos { x, y }));
    let count = places
        .zip(reachable(region))
        .filter(|&(at, reached)| reached && check(region.tile(at).unwrap()))
        .count();
    count * 1000 / (REGION_SIZE * REGION_SIZE)
}

/// Whether a fall is at least twice as likely on the most dangerous tenth of the tiles as on the
/// safest.
fn land_matters(region: &Region) -> bool {
    let mut risk = region.fall_risk().to_vec();
    risk.sort_unstable();
    let tenth = risk.len() / 10;
    let total = |tiles: &[u8]| tiles.iter().map(|&risk| u32::from(risk)).sum::<u32>();
    total(&risk[risk.len() - tenth..]) >= total(&risk[..tenth]) * 2
}

/// For kinds whose land is about risk: it must matter in 99 of 100 regions.
fn assert_land_matters(kind: RegionKind) {
    let quiet = count_failing(kind, land_matters);
    assert!(
        quiet <= 2,
        "{quiet} of 200 regions have too little risk contrast"
    );
}
