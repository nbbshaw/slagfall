use slagfall_planet::drawing::{direction, radius_in_tiles, region_towards, tile_towards};
use slagfall_planet::{
    ICE_REACH, LEVEL_MAX, Planet, PlanetSize, REGION_SIZE, RegionId, RegionKind, Side, TilePos,
};

fn planets(size: PlanetSize) -> impl Iterator<Item = Planet> {
    (0..500).map(move |seed| Planet::new(seed, size))
}

fn count(planet: &Planet, kind: RegionKind) -> usize {
    planet.kinds().iter().filter(|&&k| k == kind).count()
}

/// These numbers must match on every platform. If you change the planets on purpose, raise
/// `GENERATOR_VERSION` and update them.
#[test]
fn checksums_match_every_platform() {
    let found = PlanetSize::ALL.map(|size| {
        planets(size)
            .chain([Planet::new(u64::MAX, size)])
            .fold(0_u64, |sum, planet| sum.rotate_left(5) ^ planet.checksum())
    });
    let expected = [
        0x2acf_d012_f164_4e17,
        0xb472_851a_0263_10b4,
        0xc03a_fe7c_362e_8256,
        0x47de_991a_c4af_4f7b,
    ];
    assert_eq!(found, expected, "found {found:#x?}");
}

#[test]
fn regions_are_counted_in_order() {
    for (size, count) in PlanetSize::ALL.into_iter().zip([6, 24, 54, 96]) {
        assert_eq!(size.region_count(), count);
        assert_eq!(size.regions().count(), count);
        for (index, at) in size.regions().enumerate() {
            assert_eq!(size.index(at), Some(index));
        }
        let edge = size.regions_per_edge();
        for (face, x, y) in [(6, 0, 0), (0, edge, 0), (0, 0, edge)] {
            let nowhere = RegionId { face, x, y };
            assert_eq!(size.index(nowhere), None);
            assert_eq!(Planet::new(1, size).kind(nowhere), None);
            assert_eq!(size.neighbour(nowhere, Side::Up), None);
            assert_eq!(size.tile_corner(nowhere, 0, 0), None);
            assert_eq!(size.tile_centre(nowhere, 0, 0), None);
            assert_eq!(size.tile_beyond(nowhere, 0, 0), None);
        }
    }
}

#[test]
fn every_planet_meets_the_targets_for_its_size() {
    for size in PlanetSize::ALL {
        for planet in planets(size) {
            let counts = RegionKind::ALL.map(|kind| count(&planet, kind));
            let different = counts.iter().filter(|&&count| count > 0).count();
            let most = counts.into_iter().max().unwrap();
            let seed = planet.seed();
            let (kinds, limit) = match size {
                PlanetSize::Tiny => (4..=5, 2),
                PlanetSize::Small => (5..=6, 9),
                PlanetSize::Medium => (6..=6, 14),
                PlanetSize::Large => (6..=6, 25),
            };
            assert!(kinds.contains(&different), "{size:?} {seed}: {counts:?}");
            assert!(most <= limit, "{size:?} {seed}: {counts:?}");
        }
    }
}

/// Colonies need water, so ice must exist, lie at the poles and be close to the first landing.
#[test]
fn ice_is_polar_and_near_the_landing_region() {
    for size in PlanetSize::ALL {
        for planet in planets(size) {
            let ice: Vec<_> = size
                .regions()
                .filter(|&at| planet.kind(at) == Some(RegionKind::PolarIce))
                .collect();
            assert!(!ice.is_empty());
            assert!(ice.iter().all(|at| at.face >= 4), "ice away from the poles");
            let landing = planet.landing_region();
            assert_ne!(planet.kind(landing), Some(RegionKind::PolarIce));
            // Crews can't leave the pad's island there until something links it to others.
            assert_ne!(planet.kind(landing), Some(RegionKind::SlagSea));
            let steps = size.steps_from(&ice)[size.index(landing).unwrap()];
            assert!(steps <= ICE_REACH, "{size:?} {}: {steps}", planet.seed());
        }
    }
}

/// The first landing is on a kind that new players can handle, if one is near enough to ice.
#[test]
fn the_landing_region_is_gentle_if_it_can_be() {
    let gentle = [
        RegionKind::GlassDesert,
        RegionKind::Canyon,
        RegionKind::Megastructure,
    ];
    for size in PlanetSize::ALL {
        for planet in planets(size) {
            let is_gentle = |at| gentle.contains(&planet.kind(at).unwrap());
            let ice: Vec<_> = size
                .regions()
                .filter(|&at| planet.kind(at) == Some(RegionKind::PolarIce))
                .collect();
            let steps = size.steps_from(&ice);
            let possible = size
                .regions()
                .zip(steps)
                .any(|(at, steps)| steps <= ICE_REACH && is_gentle(at));
            assert_eq!(is_gentle(planet.landing_region()), possible);
        }
    }
}

/// Heat and spin must show, or they would be hidden numbers.
#[test]
fn heat_melts_ice_and_spin_adds_seas() {
    for size in [PlanetSize::Medium, PlanetSize::Large] {
        let mut ice = [0; LEVEL_MAX as usize + 1];
        let mut seas = ice;
        for planet in planets(size) {
            ice[usize::from(planet.heat())] = count(&planet, RegionKind::PolarIce);
            seas[usize::from(planet.spin())] = count(&planet, RegionKind::SlagSea);
        }
        assert!(
            ice.is_sorted_by(|colder, hotter| colder > hotter),
            "{ice:?}"
        );
        assert!(
            seas.is_sorted_by(|slower, faster| slower < faster),
            "{seas:?}"
        );
    }
}

#[test]
fn crossing_a_border_and_coming_back_returns_home() {
    for size in PlanetSize::ALL {
        for at in size.regions() {
            for side in Side::ALL {
                let there = size.neighbour(at, side).unwrap();
                assert_ne!(there.to, at);
                let back = size.neighbour(there.to, there.enters).unwrap();
                assert_eq!((back.to, back.enters), (at, side));
                assert_eq!(back.reversed, there.reversed);
            }
        }
    }
}

/// Every tile along every border lies about one tile from its partner on the other side.
#[test]
fn tiles_line_up_across_every_border() {
    let last = REGION_SIZE as i32 - 1;
    let on_edge = |side, along| match side {
        Side::Left => (0, along),
        Side::Right => (last, along),
        Side::Up => (along, 0),
        Side::Down => (along, last),
    };
    for size in PlanetSize::ALL {
        let look = |at, (x, y)| direction(size, size.tile_centre(at, x, y).unwrap());
        for at in size.regions() {
            for side in Side::ALL {
                let there = size.neighbour(at, side).unwrap();
                for along in 0..=last {
                    let beyond = if there.reversed { last - along } else { along };
                    let here = look(at, on_edge(side, along));
                    let other = look(there.to, on_edge(there.enters, beyond));
                    let gap = (0..3)
                        .map(|i| (here[i] - other[i]).powi(2))
                        .sum::<f64>()
                        .sqrt()
                        * radius_in_tiles(size);
                    assert!((0.6..1.05).contains(&gap), "{at:?} {side:?} {along}: {gap}");
                }
            }
        }
    }
}

#[test]
fn a_tap_finds_the_region_under_it() {
    for size in PlanetSize::ALL {
        for at in size.regions() {
            for (x, y) in [(0, 0), (63, 0), (31, 32), (0, 63), (63, 63)] {
                let towards = direction(size, size.tile_centre(at, x, y).unwrap());
                assert_eq!(region_towards(size, towards), at);
            }
        }
    }
}

#[test]
fn a_direction_finds_the_tile_it_points_at() {
    let tiles = REGION_SIZE as i32;
    for size in PlanetSize::ALL {
        for at in size.regions() {
            for (x, y) in (0..tiles).flat_map(|y| (0..tiles).map(move |x| (x, y))) {
                let towards = direction(size, size.tile_centre(at, x, y).unwrap());
                let tile = TilePos {
                    x: x as usize,
                    y: y as usize,
                };
                assert_eq!(tile_towards(size, towards), (at, tile));
            }
        }
        // Edges and corners of the cube belong to several faces. Any of them will do.
        for (x, y, z) in (0..27).map(|i| (i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1)) {
            let (at, tile) = tile_towards(size, [x, y, z].map(f64::from));
            assert!(size.contains(at));
            assert!(tile.x < REGION_SIZE && tile.y < REGION_SIZE);
        }
    }
}

/// Three regions meet at each corner of the cube. A tap there must find one of them.
#[test]
fn a_tap_on_a_cube_corner_finds_a_region() {
    for size in PlanetSize::ALL {
        for corner in 0..8 {
            let towards = [1, 2, 4].map(|bit| if corner & bit == 0 { 1.0 } else { -1.0 });
            assert!(size.contains(region_towards(size, towards)), "{towards:?}");
        }
    }
}

/// Seen from above, `y` grows clockwise from `x` on every map. If one were mirrored, a neighbour
/// could not be placed beside it by turning.
#[test]
fn no_map_is_mirrored() {
    for size in PlanetSize::ALL {
        for at in size.regions() {
            let look = |x, y| direction(size, size.tile_corner(at, x, y).unwrap());
            let up = look(32, 32);
            let [right, down] =
                [look(33, 32), look(32, 33)].map(|v| [0, 1, 2].map(|i| v[i] - up[i]));
            let turn = (0..3)
                .map(|i| (i, (i + 1) % 3, (i + 2) % 3))
                .map(|(i, j, k)| up[i] * (right[j] * down[k] - right[k] * down[j]))
                .sum::<f64>();
            assert!(turn < 0.0, "{at:?}");
        }
    }
}

#[test]
fn every_kind_has_a_name_of_its_own() {
    let names = RegionKind::ALL.map(RegionKind::name);
    assert_eq!(
        names,
        [
            "glass_desert",
            "slag_sea",
            "fungus_forest",
            "polar_ice",
            "canyon",
            "megastructure"
        ]
    );
}
