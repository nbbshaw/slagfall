use globe_core::{Ground, Kind, LocalMap, Planet, REGION_SIZE, Side};

const SIDES: [Side; 4] = [Side::Left, Side::Right, Side::Up, Side::Down];

#[test]
fn crossing_a_border_and_coming_back_returns_home() {
    for size in [1, 2, 3, 5] {
        let planet = Planet::new(1, size);
        for at in planet.regions() {
            for side in SIDES {
                let (next, entered, reversed) = planet.neighbour(at, side);
                assert_ne!(next, at);
                assert_eq!(planet.neighbour(next, entered), (at, side, reversed));
            }
        }
    }
}

/// Every tile along every border lies one tile width from its partner on the other side.
#[test]
fn tiles_line_up_across_every_border() {
    for size in [1, 2, 4] {
        let planet = Planet::new(1, size);
        let tile = 1.0 / planet.radius_tiles();
        let last = REGION_SIZE as i64 - 1;
        for at in planet.regions() {
            for i in 0..=last {
                for (x, y, bx, by) in [
                    (0, i, -1, i),
                    (last, i, last + 1, i),
                    (i, 0, i, -1),
                    (i, last, i, last + 1),
                ] {
                    let (next, nx, ny) = planet.tile_beyond(at, bx, by).unwrap();
                    assert!((0..=last).contains(&nx) && (0..=last).contains(&ny));
                    let place = |region: globe_core::RegionPos, x, y| {
                        let (across, down) = planet.tile_centre(region, x, y);
                        planet.direction(region.face, across, down)
                    };
                    let (a, b) = (place(at, x, y), place(next, nx, ny));
                    let gap = (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt() / tile;
                    assert!((0.6..1.05).contains(&gap), "{at:?} {x} {y}: {gap} tiles");
                }
            }
        }
    }
}

/// A place seen from the globe has the same height as the same place on the local map.
#[test]
fn local_maps_match_the_globe() {
    let planet = Planet::new(5, 3);
    for at in planet.regions() {
        let map = LocalMap::generate(&planet, at);
        let (px, py) = map.landing_site;
        for y in 0..REGION_SIZE {
            for x in 0..REGION_SIZE {
                if x.abs_diff(px) <= 2 && y.abs_diff(py) <= 2 {
                    continue; // Levelled for the landing pad.
                }
                let (across, down) = planet.tile_centre(at, x as i64, y as i64);
                let direction = planet.direction(at.face, across, down);
                assert_eq!(planet.region_at(direction), at);
                let globe = planet.sample(at.face, across, down);
                assert_eq!(globe.height, i32::from(map.heights[y * REGION_SIZE + x]));
            }
        }
    }
}

#[test]
fn landing_pads_are_level_and_dry() {
    for seed in 0..6 {
        let planet = Planet::new(seed, 3);
        for at in planet.regions() {
            let map = LocalMap::generate(&planet, at);
            let (px, py) = map.landing_site;
            let level = map.heights[py * REGION_SIZE + px];
            for y in py - 2..=py + 2 {
                for x in px - 2..=px + 2 {
                    assert_eq!(map.heights[y * REGION_SIZE + x], level);
                    // A sea with no island at all is a known gap. See the README.
                    if map.ground[y * REGION_SIZE + x] == Ground::MoltenSlag {
                        assert_eq!(planet.kind(at), Kind::SlagSea);
                    }
                }
            }
        }
    }
}

/// Must match on every platform.
#[test]
fn checksums_match_every_platform() {
    let found = [(0, 2), (7, 4), (u64::MAX, 8)].map(|(seed, size)| {
        let planet = Planet::new(seed, size);
        planet
            .regions()
            .step_by(size as usize)
            .fold(0_u64, |sum, at| {
                sum.rotate_left(5)
                    ^ LocalMap::generate(&planet, at).checksum()
                    ^ planet.kind(at) as u64
            })
    });
    let expected = [
        0x138a_5b03_26fd_106e,
        0x1cd3_d69a_a092_43a9,
        0x5308_01ef_9e81_442a,
    ];
    assert_eq!(found, expected, "found {found:#x?}");
}
