//! Checks for the land of a whole planet, whatever kinds it has.

use slagfall_planet::drawing::{direction, radius_in_tiles, region_towards};
use slagfall_planet::{
    Ground, HEIGHT_PER_TILE, LANDING_SIZE, MIXED_EDGE, Place, Planet, PlanetSize, REGION_SIZE,
    Region, RegionId, Side, TilePos,
};

const LAST: i32 = REGION_SIZE as i32 - 1;

/// Fewer seeds for the bigger sizes, because debug builds are slow. The largest has the same
/// layout rules as 54 regions, and the tests below cover its borders.
fn planets() -> Vec<Planet> {
    let seeds = [6, 2, 1, 0];
    let sizes = PlanetSize::ALL.into_iter().zip(seeds);
    sizes
        .flat_map(|(size, seeds)| (0..seeds).map(move |seed| Planet::new(seed, size)))
        .collect()
}

/// Runs a check on every region, on several threads.
fn for_each_region(check: impl Fn(&Planet, RegionId, &Region) + Sync) {
    let planets = planets();
    let work: Vec<_> = planets
        .iter()
        .flat_map(|planet| planet.size().regions().map(move |at| (planet, at)))
        .collect();
    std::thread::scope(|scope| {
        for part in 0..4 {
            let (work, check) = (&work, &check);
            scope.spawn(move || {
                for &(planet, at) in work.iter().skip(part).step_by(4) {
                    check(planet, at, &planet.region(at).unwrap());
                }
            });
        }
    });
}

/// Runs a check on every size at the same time.
fn for_each_size(check: impl Fn(PlanetSize) + Sync) {
    std::thread::scope(|scope| {
        for size in PlanetSize::ALL {
            let check = &check;
            scope.spawn(move || check(size));
        }
    });
}

fn height(region: &Region, x: i32, y: i32) -> i32 {
    let at = TilePos {
        x: x as usize,
        y: y as usize,
    };
    i32::from(region.tile(at).unwrap().height)
}

/// Covers the edges, which the checksums of the kinds leave out. If you change a kind of land on
/// purpose, raise `GENERATOR_VERSION` and update this too.
#[test]
fn whole_regions_match_every_platform() {
    let found = PlanetSize::ALL.map(|size| {
        let planet = Planet::new(7, size);
        size.regions()
            .step_by(size.regions_per_edge().into())
            .fold(0_u64, |sum, at| {
                sum.rotate_left(5) ^ planet.region(at).unwrap().checksum()
            })
    });
    let expected = [
        0x51f1_fad8_9a1f_fe47,
        0x2804_bf2d_91ea_14a6,
        0x16cf_b2b9_3b29_ab87,
        0x8c9e_c742_4972_83c7,
    ];
    assert_eq!(found, expected, "found {found:#x?}");
}

/// Tiles near a corner of the cube look past the end of their face, and some places there round to
/// exactly on an edge. The kind chosen for those places shows in this region's risk.
#[test]
fn land_seen_past_a_cube_corner_matches_every_platform() {
    let planet = Planet::new(22, PlanetSize::Tiny);
    let at = RegionId {
        face: 1,
        x: 0,
        y: 0,
    };
    let found = planet.region(at).unwrap().checksum();
    assert_eq!(found, 0x724d_bae8_fe45_130f, "found {found:#x}");
}

#[test]
fn regions_match_the_globe_and_are_mostly_their_own_kind() {
    for_each_region(|planet, at, region| {
        let (size, surface) = (planet.size(), planet.surface());
        let kind = planet.kind(at).unwrap();
        assert_eq!(region.kind(), kind);
        let mut own = 0;
        for y in 0..=LAST {
            for x in 0..=LAST {
                let look = surface.at(size.tile_centre(at, x, y).unwrap());
                own += usize::from(look.kind == kind);
                let edge = x.min(y).min(LAST - x).min(LAST - y);
                assert!(look.kind == kind || edge < MIXED_EDGE as i32);
                // The landing site may change the land up to 8 tiles from the edge.
                if edge < 8 {
                    assert_eq!(look.height, height(region, x, y), "{at:?} {x} {y}");
                }
            }
        }
        assert!(own * 4 >= REGION_SIZE * REGION_SIZE * 3);
    });
}

#[test]
fn landing_pads_are_level_firm_and_easy_to_leave() {
    for_each_region(|_, at, region| {
        let site = region.landing_site();
        let reach = LANDING_SIZE as i32 / 2;
        let (x, y) = (site.x as i32, site.y as i32);
        let level = height(region, x, y);
        let mut risk = 0;
        for down in -reach - 1..=reach + 1 {
            for across in -reach - 1..=reach + 1 {
                let step = (height(region, x + across, y + down) - level).abs();
                assert!(step < HEIGHT_PER_TILE, "{at:?}: {step} beside the pad");
                if across.abs().max(down.abs()) <= reach {
                    assert_eq!(step, 0);
                    let tile = region.tile(TilePos {
                        x: (x + across) as usize,
                        y: (y + down) as usize,
                    });
                    assert_ne!(tile.unwrap().ground, Ground::MoltenSlag, "{at:?}");
                    risk += i32::from(tile.unwrap().fall_risk);
                }
            }
        }
        let average = risk / (LANDING_SIZE * LANDING_SIZE) as i32;
        assert!((30..=160).contains(&average), "{at:?}: risk {average}");
    });
}

/// Levelling and easing the ground for a pad may move a slope, but never make a new cliff.
fn assert_no_new_cliffs(planet: &Planet, at: RegionId, region: &Region) {
    let (size, surface) = (planet.size(), planet.surface());
    let look = |x, y| surface.at(size.tile_centre(at, x, y).unwrap()).height;
    let slope_limit = HEIGHT_PER_TILE * 3 / 4;
    for y in 0..LAST {
        for x in 0..LAST {
            for (next_x, next_y) in [(x + 1, y), (x, y + 1)] {
                let before = (look(x, y) - look(next_x, next_y)).abs();
                let after = (height(region, x, y) - height(region, next_x, next_y)).abs();
                assert!(
                    after <= before.max(slope_limit),
                    "seed {} {size:?} {at:?} {x} {y}: {before} became {after}",
                    planet.seed()
                );
            }
        }
    }
}

#[test]
fn landing_pads_make_no_new_cliffs() {
    for_each_region(assert_no_new_cliffs);
}

/// Around a pad, the ground may rise or drop three quarters of a tile's width for each tile.
fn assert_easy_to_leave(planet: &Planet, at: RegionId, region: &Region) {
    let site = region.landing_site();
    let (x, y) = (site.x as i32, site.y as i32);
    let level = height(region, x, y);
    let reach = LANDING_SIZE as i32 / 2;
    // The easing covers 6 tiles, and a site is chosen so that the seventh needs none.
    for down in -reach - 7..=reach + 7 {
        for across in -reach - 7..=reach + 7 {
            let away = (across.abs().max(down.abs()) - reach).max(0);
            let step = (height(region, x + across, y + down) - level).abs();
            assert!(
                step <= away * HEIGHT_PER_TILE * 3 / 4,
                "seed {} {:?} {at:?}: {step} at {away} tiles from the pad",
                planet.seed(),
                planet.size()
            );
        }
    }
}

#[test]
fn the_ground_around_landing_pads_is_easy_to_leave() {
    for_each_region(assert_easy_to_leave);
}

/// The easing once stopped 6 tiles past this pad with a cliff.
#[test]
fn a_pad_on_uneven_land_makes_no_new_cliff() {
    let planet = Planet::new(52, PlanetSize::Large);
    let at = RegionId {
        face: 5,
        x: 0,
        y: 0,
    };
    assert_no_new_cliffs(&planet, at, &planet.region(at).unwrap());
}

#[test]
fn every_region_leaves_room_to_build() {
    for_each_region(|_, at, region| {
        let rock = region.ground().iter().filter(|&&g| g == Ground::Rock);
        assert!(rock.count() * 2 < region.ground().len(), "{at:?}");
    });
}

/// Steps in height and risk over a border should be like those inside a region.
#[test]
fn neighbours_line_up() {
    for_each_size(|size| {
        let planet = Planet::new(5, size);
        let regions: Vec<_> = size
            .regions()
            .map(|at| planet.region(at).unwrap())
            .collect();
        let place = |side, along| match side {
            Side::Left => (0, along),
            Side::Right => (LAST, along),
            Side::Up => (along, 0),
            Side::Down => (along, LAST),
        };
        let look = |region: &Region, (x, y): (i32, i32)| {
            let tile = region.tile(TilePos {
                x: x as usize,
                y: y as usize,
            });
            let tile = tile.unwrap();
            [i32::from(tile.height), i32::from(tile.fall_risk)]
        };
        // The total and the largest step, for height and then risk.
        let mut inside = [(0, 0); 2];
        let mut across = [(0, 0); 2];
        let (mut inside_count, mut across_count) = (0, 0);
        let add = |sums: &mut [(i32, i32); 2], a: [i32; 2], b: [i32; 2]| {
            for i in 0..2 {
                let step = (a[i] - b[i]).abs();
                sums[i] = (sums[i].0 + step, sums[i].1.max(step));
            }
        };
        for (at, region) in size.regions().zip(&regions) {
            for along in 0..=LAST {
                for x in 0..LAST {
                    add(
                        &mut inside,
                        look(region, (x, along)),
                        look(region, (x + 1, along)),
                    );
                    inside_count += 1;
                }
                for side in Side::ALL {
                    let there = size.neighbour(at, side).unwrap();
                    let beyond = if there.reversed { LAST - along } else { along };
                    let other = &regions[size.index(there.to).unwrap()];
                    add(
                        &mut across,
                        look(region, place(side, along)),
                        look(other, place(there.enters, beyond)),
                    );
                    across_count += 1;
                }
            }
        }
        for i in 0..2 {
            let (usual, found) = (inside[i].0 / inside_count, across[i].0 / across_count);
            assert!(found <= usual * 2 + 2, "{size:?}: {found} against {usual}");
            assert!(
                across[i].1 <= inside[i].1 * 3 / 2,
                "{size:?}: {across:?} {inside:?}"
            );
        }
    });
}

/// The tile over a border is the one that really lies there, also past a corner of a region.
#[test]
fn tiles_beyond_a_border_are_close_by() {
    for size in PlanetSize::ALL {
        for at in size.regions() {
            let mut missing = 0;
            for (x, y) in [
                (-1, -1),
                (LAST + 1, -1),
                (-1, LAST + 1),
                (LAST + 1, LAST + 1),
            ] {
                let Some((there, tx, ty)) = size.tile_beyond(at, x, y) else {
                    missing += 1;
                    continue;
                };
                assert_ne!(there, at);
                let here = direction(
                    size,
                    size.tile_centre(at, x.clamp(0, LAST), y.clamp(0, LAST))
                        .unwrap(),
                );
                let other = direction(size, size.tile_centre(there, tx, ty).unwrap());
                let gap = (0..3)
                    .map(|i| (here[i] - other[i]).powi(2))
                    .sum::<f64>()
                    .sqrt();
                assert!(gap * radius_in_tiles(size) < 1.8, "{at:?} {x} {y}");
            }
            let corners = match size {
                PlanetSize::Tiny => 4,
                _ => usize::from(
                    at.x % (size.regions_per_edge() - 1) == 0
                        && at.y % (size.regions_per_edge() - 1) == 0,
                ),
            };
            assert_eq!(missing, corners);
        }
    }
}

/// The land carries on past the end of a face, for drawing scenery. A wrong turn there would show
/// as a jump, or as land of the wrong kind.
#[test]
fn an_extended_face_shows_the_land_that_is_there() {
    // Steep land and rounding stay below 310 on 1,600 planets. Being 4 tiles off reaches 500.
    const JUMP: i32 = 400;
    // Reading lines this many half tiles apart is enough, because a jump runs along a whole edge.
    const APART: usize = 5;
    let check = |size: PlanetSize, seed: u64| {
        let reach = match size {
            PlanetSize::Tiny => 16,
            PlanetSize::Small => 32,
            _ => 64,
        };
        let planet = Planet::new(seed, size);
        let surface = planet.surface();
        let at = RegionId {
            face: (seed % 6) as u8,
            x: 0,
            y: 0,
        };
        // In half tiles, from the outer end of the scenery to 16 tiles inside the region.
        let start = size.tile_corner(at, -reach, -reach).unwrap();
        let length = 2 * (reach + 16);
        let (mut right, mut all) = (0, 0);
        for line in (0..length).step_by(APART) {
            for turned in [false, true] {
                let places = (0..length).map(|along| {
                    let (x, y) = if turned { (line, along) } else { (along, line) };
                    Place {
                        across: start.across + x,
                        down: start.down + y,
                        ..start
                    }
                });
                let looks: Vec<_> = places.map(|place| (place, surface.at(place))).collect();
                for four in looks.windows(4) {
                    let step = |i: usize| (four[i + 1].1.height - four[i].1.height).abs();
                    // A slope is as steep on at least one side. Where the kind changes, a shore
                    // may really be a cliff.
                    let jump = step(1) - step(0).max(step(2));
                    assert!(
                        jump < JUMP || four[1].1.kind != four[2].1.kind,
                        "seed {seed} {size:?} {:?}: {jump}",
                        four[1].0
                    );
                }
                for (place, look) in looks.iter().step_by(APART) {
                    let there = region_towards(size, direction(size, *place));
                    right += usize::from(planet.kind(there) == Some(look.kind));
                    all += 1;
                }
            }
        }
        (right, all)
    };
    let check = &check;
    std::thread::scope(|scope| {
        for size in PlanetSize::ALL {
            let parts: Vec<_> = (0..2)
                .map(|part| {
                    scope.spawn(move || {
                        let seeds = (part..60).step_by(2);
                        seeds
                            .map(|seed| check(size, seed))
                            .fold((0, 0), |sum, found| (sum.0 + found.0, sum.1 + found.1))
                    })
                })
                .collect();
            scope.spawn(move || {
                let found = parts.into_iter().map(|part| part.join().unwrap());
                let (right, all) = found.fold((0, 0), |sum, part| (sum.0 + part.0, sum.1 + part.1));
                // The rest is near borders, where kinds mix.
                assert!(right * 100 > all * 85, "{size:?}: {right} of {all}");
            });
        }
    });
}

#[test]
fn a_place_on_the_edge_is_the_same_on_both_faces() {
    for_each_size(|size| {
        let planet = Planet::new(9, size);
        let surface = planet.surface();
        let at = RegionId {
            face: 4,
            x: 0,
            y: 0,
        };
        for along in 0..=REGION_SIZE as i32 {
            let there = size.neighbour(at, Side::Left).unwrap();
            assert_eq!(there.enters, Side::Up);
            let along_there = if there.reversed { 64 - along } else { along };
            let here = surface.at(size.tile_corner(at, 0, along).unwrap());
            let other = surface.at(size.tile_corner(there.to, along_there, 0).unwrap());
            assert!((here.height - other.height).abs() <= 2);
            assert_eq!(here.kind, other.kind);
        }
    });
}

/// A place exactly on an edge is the same land whichever region asks. The globe reads both, so any
/// difference leaves a gap in it.
#[test]
fn both_sides_of_an_edge_agree_on_it() {
    let last = REGION_SIZE as i32;
    let corner_on = |side, along| match side {
        Side::Left => (0, along),
        Side::Right => (last, along),
        Side::Up => (along, 0),
        Side::Down => (along, last),
    };
    let check = |size: PlanetSize, seed| {
        let planet = Planet::new(seed, size);
        let surface = planet.surface();
        for at in size.regions() {
            for side in Side::ALL {
                let there = size.neighbour(at, side).unwrap();
                for along in 0..=last {
                    let beyond = if there.reversed { last - along } else { along };
                    let look = |at, (x, y)| surface.at(size.tile_corner(at, x, y).unwrap());
                    let here = look(at, corner_on(side, along));
                    let other = look(there.to, corner_on(there.enters, beyond));
                    let place = format!("seed {seed} {size:?} {at:?} {side:?} {along}");
                    assert_eq!(here.kind, other.kind, "{place}");
                    let step = (here.height - other.height).abs();
                    assert!(step <= 2, "{place}: {step}");
                }
            }
        }
    };
    std::thread::scope(|scope| {
        for part in 0..4 {
            scope.spawn(move || {
                for seed in (part..24).step_by(4) {
                    check(PlanetSize::Tiny, seed);
                    check(PlanetSize::Small, seed);
                }
            });
        }
    });
}
