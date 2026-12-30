use slagfall_planet::{
    Ground, Planet, PlanetSize, REGION_SIZE, Region, RegionId, RegionKind, Side,
};

use crate::{checksum, reachable, samples, share};

const LAST: i32 = REGION_SIZE as i32 - 1;

/// No molten slag may stand higher than this above dry land beside it.
const HIGHEST_WALL: i32 = 700;

#[test]
fn looks_like_itself_on_every_platform() {
    let regions = samples(RegionKind::SlagSea);
    let molten = share(&regions, Ground::MoltenSlag);
    assert!((40..=65).contains(&molten), "{molten}");
    let found = checksum(&regions);
    assert_eq!(found, 0x8998_66b6_3f62_7aaa, "found {found:#x}");
}

/// Pieces of dry land in the middle of a region, away from its edges, as lists of tiles.
fn islands(region: &Region) -> Vec<Vec<usize>> {
    let middle = 8..REGION_SIZE - 8;
    let mut dry: Vec<bool> = (0..REGION_SIZE * REGION_SIZE)
        .map(|index| {
            middle.contains(&(index % REGION_SIZE))
                && middle.contains(&(index / REGION_SIZE))
                && region.ground()[index] != Ground::MoltenSlag
        })
        .collect();
    let mut found = Vec::new();
    for start in 0..dry.len() {
        if !std::mem::take(&mut dry[start]) {
            continue;
        }
        let mut island = vec![start];
        let mut next = 0;
        while next < island.len() {
            let tile = island[next];
            for beside in [tile - 1, tile + 1, tile - REGION_SIZE, tile + REGION_SIZE] {
                if std::mem::take(&mut dry[beside]) {
                    island.push(beside);
                }
            }
            next += 1;
        }
        found.push(island);
    }
    found
}

/// The question in a slag sea is which island to stand on, so there must be a choice: the pad's
/// island is one of several, and at least two others are big enough to stand on.
#[test]
fn there_are_islands_to_choose_from() {
    let regions = samples(RegionKind::SlagSea);
    let mut few = 0;
    for region in &regions {
        let site = region.landing_site();
        let pad = site.y * REGION_SIZE + site.x;
        let (home, mut others): (Vec<_>, Vec<_>) = islands(region)
            .into_iter()
            .partition(|island| island.contains(&pad));
        let tiles = home[0].len();
        assert!((150..=900).contains(&tiles), "{tiles} tiles around the pad");
        others.retain(|island| island.len() >= 12);
        few += usize::from(others.len() < 2);
    }
    assert!(few * 20 <= regions.len(), "{few} of {}", regions.len());
}

/// The hollow on the pad's own island is its shelter: ground at least an eighth safer than level
/// land, which has a risk of 96. In 9 of 10 regions, crews can walk to 12 tiles of it.
#[test]
fn crews_can_walk_to_shelter() {
    let regions = samples(RegionKind::SlagSea);
    let mut without = 0;
    for region in &regions {
        let walked = reachable(region).into_iter().zip(region.fall_risk());
        let sheltered = walked.filter(|&(found, &risk)| found && risk <= 84).count();
        without += usize::from(sheltered < 12);
    }
    assert!(
        without * 10 <= regions.len(),
        "{without} of {}",
        regions.len()
    );
}

struct Shores {
    /// How far the slag stands above the dry land beside it, at most.
    wall: i32,
    /// Tiles from the edge to the first molten one, along each edge with land beyond it.
    to_land: Vec<Option<i32>>,
    /// Whether each tile along an edge is molten, where another sea lies beyond it.
    to_sea: Vec<bool>,
}

fn shores(planet: &Planet, at: RegionId) -> Shores {
    let (size, surface) = (planet.size(), planet.surface());
    let kind_beyond = |side| planet.kind(size.neighbour(at, side).unwrap().to);
    // One tile past two of the edges, to see over them.
    let side = REGION_SIZE + 1;
    let looks: Vec<_> = (0..side as i32)
        .flat_map(|y| (0..side as i32).map(move |x| (x, y)))
        .map(|(x, y)| surface.at(size.tile_centre(at, x, y).unwrap()))
        .collect();
    // Islands of crust are higher than the sea, so its lowest tiles are the molten ones.
    let lands = looks.iter().filter(|look| look.kind == RegionKind::SlagSea);
    let level = lands.map(|look| look.height).min().unwrap_or(i32::MIN);
    let is_molten =
        |index: usize| looks[index].kind == RegionKind::SlagSea && looks[index].height == level;

    let mut wall = 0;
    for y in 0..REGION_SIZE {
        for x in 0..REGION_SIZE {
            let here = y * side + x;
            for beside in [here + 1, here + side] {
                if is_molten(here) != is_molten(beside) {
                    let dry = if is_molten(here) { beside } else { here };
                    wall = wall.max(level - looks[dry].height);
                }
            }
        }
    }
    let (mut to_land, mut to_sea) = (Vec::new(), Vec::new());
    for edge in Side::ALL {
        for along in 8..=LAST - 8 {
            let mut inwards = (0..=LAST).map(|deep| {
                let (x, y) = match edge {
                    Side::Left => (deep, along),
                    Side::Right => (LAST - deep, along),
                    Side::Up => (along, deep),
                    Side::Down => (along, LAST - deep),
                };
                is_molten(y as usize * side + x as usize)
            });
            if kind_beyond(edge) == Some(RegionKind::SlagSea) {
                to_sea.push(inwards.next().unwrap());
            } else {
                to_land.push(inwards.position(|molten| molten).map(|deep| deep as i32));
            }
        }
    }
    Shores {
        wall,
        to_land,
        to_sea,
    }
}

#[test]
fn shores_wind_and_seas_join() {
    let planets: Vec<_> = (0..12)
        .map(|seed| Planet::new(seed, PlanetSize::Small))
        .collect();
    let places: Vec<_> = planets
        .iter()
        .flat_map(|planet| planet.size().regions().map(move |at| (planet, at)))
        .filter(|&(planet, at)| {
            let is_sea = |at| planet.kind(at) == Some(RegionKind::SlagSea);
            let mut beside = Side::ALL
                .into_iter()
                .map(|side| planet.size().neighbour(at, side).unwrap().to);
            is_sea(at) || beside.any(is_sea)
        })
        .collect();
    let mut joined = (0, 0);
    std::thread::scope(|scope| {
        let work: Vec<_> = (0..4)
            .map(|part| {
                let mine = places.iter().skip(part).step_by(4);
                scope.spawn(move || {
                    mine.map(|&(planet, at)| (planet, at, shores(planet, at)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        for (planet, at, shores) in work.into_iter().flat_map(|work| work.join().unwrap()) {
            let wall = shores.wall;
            assert!(wall <= HIGHEST_WALL, "a wall of slag {wall} high at {at:?}");
            if planet.kind(at) != Some(RegionKind::SlagSea) {
                continue;
            }
            // A straight shore has the same distance everywhere.
            let tiles = &shores.to_land;
            let alike = |tile: &Option<i32>| tiles.iter().filter(|&other| other == tile).count();
            let most = tiles.iter().map(alike).max().unwrap_or(0);
            assert!(most * 3 <= tiles.len() * 2, "a straight shore at {at:?}");
            joined.0 += shores.to_sea.iter().filter(|&&molten| molten).count();
            joined.1 += shores.to_sea.len();
        }
    });
    let (molten, tiles) = joined;
    assert!(tiles > 0);
    assert!(molten * 2 > tiles, "{molten} of {tiles} tiles between seas");
}
