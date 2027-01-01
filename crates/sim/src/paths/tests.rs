use std::collections::VecDeque;

use slagfall_planet::{Planet, PlanetSize, RegionPos};

use super::*;
use crate::random::Random;

/// Land from a drawing, where nothing can stand on `#`. Everything outside it is open.
fn drawn(rows: &[&str]) -> Ways {
    let open = |index: usize| {
        let TilePos { x, y } = tile(index);
        rows.get(y).and_then(|row| row.as_bytes().get(x)) != Some(&b'#')
    };
    Ways::where_joined(|a, b| open(a) && open(b))
}

/// A quarter of the tiles are closed, so ways turn many corners. Unlike real land, it never
/// changes with the planet.
fn scattered(seed: u64) -> Ways {
    let mut random = Random::for_fall(seed, 0);
    let open: Vec<bool> = (0..TILES).map(|_| random.below(4) > 0).collect();
    Ways::where_joined(|a, b| open[a] && open[b])
}

fn at(x: usize, y: usize) -> TilePos {
    TilePos { x, y }
}

fn middle(x: usize, y: usize) -> Point {
    centre(at(x, y))
}

/// Many kinds of land, and the older land that runs still use.
fn regions() -> Vec<Region> {
    let planet = Planet::new(3, PlanetSize::Small);
    let globe = planet
        .size()
        .regions()
        .step_by(2)
        .map(|id| planet.region(id).unwrap());
    let older = (0..4).map(|seed| Region::generate(seed, RegionPos { x: 0, y: 0 }));
    globe.chain(older).collect()
}

fn random_point(random: &mut Random) -> Point {
    let mut place = || random.below(crate::MAP_SIZE as u32) as i32;
    Point {
        x: place(),
        y: place(),
    }
}

/// Walks a straight line one unit at a time, with every position rounded as it is for crews.
fn can_walk(ways: &Ways, from: Point, to: Point) -> bool {
    let mut here = tile_of(from);
    let mut position = from;
    let mut travelled = 0;
    while position != to {
        travelled += 1;
        position = from.towards(to, travelled);
        let next = tile_of(position);
        let dx = next.x as i32 - here.x as i32;
        let dy = next.y as i32 - here.y as i32;
        if (dx, dy) != (0, 0) && !ways.is_open(index(here), dx, dy) {
            return false;
        }
        here = next;
    }
    true
}

#[test]
fn on_open_land_the_way_is_a_straight_line() {
    let ways = Ways::new(&Region::flat());
    let mut random = Random::for_fall(1, 0);
    for _ in 0..200 {
        let (from, to) = (random_point(&mut random), random_point(&mut random));
        assert_eq!(ways.route(from, to), Some(vec![to]));
    }
}

#[test]
fn a_way_leads_round_a_wall() {
    let ways = drawn(&[
        "......", //
        ".####.", ".#..#.", ".#..#.", "....#.",
    ]);
    let route = ways.route(middle(3, 3), middle(5, 3)).unwrap();
    assert_eq!(route.last(), Some(&middle(5, 3)));
    assert!(route.len() > 2, "{route:?}");
    assert_eq!(
        ways.route(middle(0, 0), middle(5, 0)),
        Some(vec![middle(5, 0)])
    );
}

#[test]
fn a_search_that_stops_early_knows_the_whole_way() {
    let mut random = Random::for_fall(6, 0);
    let mut found = 0;
    for ways in (0..5).map(scattered).chain(regions().iter().map(Ways::new)) {
        for _ in 0..20 {
            let mut place = || tile_of(random_point(&mut random));
            let (from, to) = (place(), place());
            let distance = ways.map_to(to).distance(from);
            let early = ways.search(index(to), Some(index(from)), |_, _, length| length);
            assert_eq!(early.distance(from), distance, "{from:?} to {to:?}");
            found += u32::from(distance.is_some());
        }
    }
    assert!(found > 100, "only {found} had a way");
}

#[test]
fn there_is_no_way_into_a_closed_place() {
    let ways = drawn(&[
        ".####", //
        ".#..#", ".####",
    ]);
    assert_eq!(ways.route(middle(0, 0), middle(2, 1)), None);
    assert_eq!(ways.route(middle(2, 1), middle(0, 0)), None);
    // Nothing can stand on the wall itself.
    assert_eq!(ways.route(middle(0, 0), middle(1, 1)), None);
    assert_eq!(ways.map_to(at(2, 1)).distance(at(0, 0)), None);
    assert_eq!(ways.map_to(at(2, 1)).distance(at(3, 1)), Some(SIDE));
}

/// Two walls that touch only at a corner leave no gap to slip through.
#[test]
fn corners_cannot_be_cut() {
    let ways = drawn(&[
        ".#", //
        "#.",
    ]);
    assert!(!ways.is_open(index(at(0, 0)), 1, 1));
    assert!(!ways.is_clear(middle(0, 0), middle(1, 1)));

    let one_side = drawn(&[
        "..", //
        "#.",
    ]);
    assert!(!one_side.is_clear(middle(0, 0), middle(1, 1)));
    // Passing within a unit of the corner counts as going through it.
    let near = Point { x: 129, y: 128 };
    assert!(!one_side.is_clear(near, middle(1, 1)));
    let wide = Point { x: 200, y: 128 };
    assert!(one_side.is_clear(wide, middle(1, 1)));
}

/// A steep line stays beside the edge of a column for whole tiles.
#[test]
fn a_line_along_an_edge_does_not_slip_past_a_closed_tile() {
    let ways = drawn(&[
        "....", //
        "....", ".#..", "....",
    ]);
    let (from, to) = (Point { x: 511, y: 254 }, Point { x: 513, y: 900 });
    assert!(!ways.is_clear(from, to));
    let mut start = from;
    for corner in ways.route(from, to).unwrap() {
        assert!(can_walk(&ways, start, corner), "{start:?} to {corner:?}");
        start = corner;
    }
}

/// Lines that start and end beside the edges of tiles, in every direction, where rounding matters
/// most.
#[test]
fn a_clear_line_can_be_walked() {
    let mut random = Random::for_fall(10, 0);
    let (mut clear, mut walkable) = (0, 0);
    for ways in (0..4).map(scattered) {
        for _ in 0..4000 {
            let corner = [random.between(4, 59), random.between(4, 59)];
            let mut beside = |reach: i32| {
                let [x, y] = corner.map(|tile| {
                    let edge = (tile + random.between(-reach, reach)) * UNITS_PER_TILE;
                    edge + random.between(-2, 2)
                });
                Point { x, y }
            };
            let (from, to) = (beside(0), beside(3));
            let can = can_walk(&ways, from, to);
            walkable += u32::from(can);
            if ways.is_clear(from, to) {
                clear += 1;
                assert!(can, "{from:?} to {to:?}");
            }
        }
    }
    // It may turn down a line that just fits, but not often.
    assert!(
        clear > 1000 && clear * 10 > walkable * 9,
        "{clear} of {walkable}"
    );
}

/// Compares every distance with a plain search that keeps improving until nothing changes.
#[test]
fn distances_are_the_shortest() {
    for region in regions().iter().step_by(5) {
        let ways = Ways::new(region);
        let goal = region.landing_site();
        let map = ways.map_to(goal);
        let mut expected = vec![NO_WAY; TILES];
        expected[index(goal)] = 0;
        let mut waiting = VecDeque::from([index(goal)]);
        while let Some(from) = waiting.pop_front() {
            for (to, length) in ways.around(from) {
                if expected[from] + length < expected[to] {
                    expected[to] = expected[from] + length;
                    waiting.push_back(to);
                }
            }
        }
        assert_eq!(map.distances, expected);
    }
}

#[test]
fn following_a_map_reaches_its_goal() {
    for region in regions() {
        let ways = Ways::new(&region);
        let goal = region.landing_site();
        let map = ways.map_to(goal);
        for start in (0..TILES).step_by(7) {
            let mut here = start;
            while let Some(next) = ways.next_index(&map, here) {
                assert!(map.distances[next] < map.distances[here]);
                here = next;
            }
            let has_way = map.distance(tile(start)).is_some();
            assert_eq!(here == index(goal), has_way);
        }
    }
}

/// Walks routes the way crews do, a step at a time from where each line began, with every
/// position rounded. Wherever a walker is stopped, it must be able to go on.
#[test]
fn walkers_never_leave_the_ways() {
    let mut random = Random::for_fall(7, 0);
    let mut walked = 0;
    let land = regions().iter().map(Ways::new).collect::<Vec<_>>();
    for ways in land.into_iter().chain((0..10).map(scattered)) {
        for _ in 0..12 {
            let (from, to) = (random_point(&mut random), random_point(&mut random));
            let Some(route) = ways.route(from, to) else {
                let map = ways.map_to(tile_of(to));
                assert_eq!(map.distance(tile_of(from)), None);
                continue;
            };
            walked += 1;
            assert_eq!(route.last(), Some(&to));
            let mut start = from;
            for corner in route {
                assert!(can_walk(&ways, start, corner), "{start:?} to {corner:?}");
                start = corner;
            }
        }
    }
    assert!(walked > 150, "only {walked} routes");
}

/// The route is cut short where walkers can see ahead, so it is never longer than along the
/// tiles, apart from the way between a point and the middle of its tile at each end.
#[test]
fn routes_are_no_longer_than_along_the_tiles() {
    let mut random = Random::for_fall(8, 0);
    for region in regions() {
        let ways = Ways::new(&region);
        for _ in 0..20 {
            let (from, to) = (random_point(&mut random), random_point(&mut random));
            let Some(route) = ways.route(from, to) else {
                continue;
            };
            let mut start = from;
            let mut length = 0;
            for corner in route {
                let (dx, dy) = (corner.x - start.x, corner.y - start.y);
                length += (i64::from(dx).pow(2) + i64::from(dy).pow(2)).isqrt();
                start = corner;
            }
            let tiles = ways.map_to(tile_of(to)).distance(tile_of(from)).unwrap();
            assert!(length <= i64::from(tiles + 2 * CORNER), "{length} {tiles}");
        }
    }
}

/// Changes only when the way itself is meant to change, because recordings then change too.
#[test]
fn routes_match_every_platform() {
    let mut random = Random::for_fall(9, 0);
    let mut hash = crate::checksum::Fnv::new();
    for ways in (0..5).map(scattered) {
        for _ in 0..20 {
            let (from, to) = (random_point(&mut random), random_point(&mut random));
            hash.add(&ways.route(from, to));
        }
    }
    let found = hash.finish();
    assert_eq!(found, 0xd3c7_749c_d8c2_eb65, "found {found:#x}");
}

/// Checks every step, and gives the length.
fn length(ways: &Ways, tiles: &[usize]) -> u32 {
    let steps = tiles.windows(2).map(|pair| {
        let step = ways.around(pair[0]).find(|&(to, _)| to == pair[1]);
        step.expect("the tiles are joined").1
    });
    steps.sum()
}

#[test]
fn laid_tiles_join_their_ends_by_the_shortest_way() {
    let mut random = Random::for_fall(11, 0);
    for ways in (0..10).map(scattered) {
        for _ in 0..10 {
            let (from, to) = (random_point(&mut random), random_point(&mut random));
            let map = ways.map_to(tile_of(to));
            let Some(tiles) = ways.lay(&[from, to], |_| false, Turns::AnyWay) else {
                assert_eq!(map.distance(tile_of(from)), None);
                continue;
            };
            assert_eq!(tiles.first(), Some(&index(tile_of(from))));
            assert_eq!(tiles.last(), Some(&index(tile_of(to))));
            assert_eq!(map.distance(tile_of(from)), Some(length(&ways, &tiles)));
        }
    }
}

#[test]
fn laid_tiles_keep_off_closed_ones() {
    let ways = Ways::new(&Region::flat());
    let mut random = Random::for_fall(13, 0);
    let closed: Vec<bool> = (0..TILES).map(|_| random.below(5) == 0).collect();
    let mut laid = 0;
    for turns in [Turns::AnyWay, Turns::SidesOnly] {
        for _ in 0..40 {
            let places = [(); 3].map(|()| random_point(&mut random));
            let Some(tiles) = ways.lay(&places, |tile| closed[tile], turns) else {
                continue;
            };
            laid += 1;
            let ends = places.map(|at| index(tile_of(at)));
            assert!(ends.iter().all(|end| tiles.contains(end)));
            assert!(
                tiles
                    .iter()
                    .all(|&tile| !closed[tile] || ends.contains(&tile))
            );
            let once: std::collections::BTreeSet<_> = tiles.iter().collect();
            assert_eq!(once.len(), tiles.len());
        }
    }
    assert!(laid > 40, "only {laid}");
}

#[test]
fn along_the_sides_there_is_one_corner_on_open_land() {
    let ways = Ways::new(&Region::flat());
    let (from, to) = (middle(5, 9), middle(12, 30));
    let tiles = ways.lay(&[from, to], |_| false, Turns::SidesOnly).unwrap();
    assert_eq!(length(&ways, &tiles), (7 + 21) * SIDE);
    assert_eq!(corners(&tiles), 1);
}

#[test]
fn along_the_sides_there_are_no_more_corners_than_needed() {
    // Going down first is the only way with one corner, because the other way is closed.
    let ways = Ways::new(&Region::flat());
    let closed = [
        index(tile_of(middle(20, 10))),
        index(tile_of(middle(15, 14))),
    ];
    let (from, to) = (middle(10, 10), middle(20, 20));
    let tiles = ways.lay(&[from, to], |tile| closed.contains(&tile), Turns::SidesOnly);
    assert_eq!(corners(&tiles.unwrap()), 1);
}

fn corners(tiles: &[usize]) -> usize {
    let steps: Vec<i32> = tiles
        .windows(2)
        .map(|pair| pair[1] as i32 - pair[0] as i32)
        .collect();
    steps.windows(2).filter(|pair| pair[0] != pair[1]).count()
}

#[test]
fn slag_cuts_the_tiles_whose_middle_it_reaches() {
    let (tile, middle) = (index(at(5, 9)), middle(5, 9));
    let beside = |x: i32| Point {
        x: middle.x + x,
        ..middle
    };
    assert!(is_cut_by(tile, beside(128), 128));
    assert!(!is_cut_by(tile, beside(129), 128));
}

/// Three roads between random places, and how long a route takes on them.
fn with_random_roads(ways: &Ways, random: &mut Random, percent: u32) -> Fast {
    let mut tiles = vec![false; TILES];
    for _ in 0..3 {
        let (from, to) = (random_point(random), random_point(random));
        for tile in ways
            .lay(&[from, to], |_| false, Turns::AnyWay)
            .unwrap_or_default()
        {
            tiles[tile] = true;
        }
    }
    Fast { tiles, percent }
}

fn time(from: Point, lines: &[Line]) -> i64 {
    let mut start = from;
    lines
        .iter()
        .map(|line| line.cost(std::mem::replace(&mut start, line.end)))
        .sum()
}

#[test]
fn routes_by_road_keep_to_the_ways_and_are_never_slower() {
    let mut random = Random::for_fall(10, 0);
    let mut quicker = 0;
    let land = regions().iter().map(Ways::new).collect::<Vec<_>>();
    for ways in land.into_iter().chain((0..10).map(scattered)) {
        let fast = with_random_roads(&ways, &mut random, 200);
        for _ in 0..8 {
            let (from, to) = (random_point(&mut random), random_point(&mut random));
            let by_road = ways.route_by_road(None, from, to, &fast);
            let on_foot = ways.route(from, to);
            assert_eq!(by_road.is_some(), on_foot.is_some());
            let (Some(by_road), Some(on_foot)) = (by_road, on_foot) else {
                continue;
            };
            assert_eq!(by_road.last().map(|line| line.end), Some(to));
            let on_foot: Vec<Line> = on_foot.into_iter().map(Line::open).collect();
            let (road, foot) = (time(from, &by_road), time(from, &on_foot));
            assert!(road <= foot && 2 * road + 100 >= foot, "{road} {foot}");
            quicker += u32::from(road < foot);
            // A fast line must have road under it all the way. Only one that begins away from the
            // middle of a tile may cut a corner.
            let mut start = from;
            for line in &by_road {
                let length = start.distance(line.end);
                let mut on_line = (0..=length).map(|far| start.towards(line.end, far));
                let on_corner =
                    |at: Point| at.x % UNITS_PER_TILE == 0 && at.y % UNITS_PER_TILE == 0;
                let on_road = |at: Point| fast.tiles[index_of(at)] || on_corner(at);
                let in_middle = start == centre(tile_of(start));
                assert!(line.percent == 100 || !in_middle || on_line.all(on_road));
                start = line.end;
            }
            let mut start = from;
            for line in &by_road {
                assert!(can_walk(&ways, start, line.end), "{start:?} to {line:?}");
                start = line.end;
            }
        }
    }
    assert!(quicker > 30, "only {quicker} routes used a road");
}

#[test]
fn kept_distances_change_no_way_home() {
    let mut random = Random::for_fall(11, 0);
    let mut roads_used = 0;
    let land = regions().iter().map(Ways::new).collect::<Vec<_>>();
    for ways in land.into_iter().chain((0..10).map(scattered)) {
        let pad = random_point(&mut random);
        let mut home = HomeWays::new(&ways, pad);
        // The second time with other roads, so that old distances would show.
        for _ in 0..2 {
            let on_foot = with_random_roads(&ways, &mut random, 200);
            let driving = Fast {
                tiles: on_foot.tiles.clone(),
                percent: 300,
            };
            let speeds = [on_foot, driving];
            home.use_roads(&ways, &speeds);
            for _ in 0..10 {
                let from = random_point(&mut random);
                let kept = home.to(pad);
                assert!(kept.is_some());
                let shortest = ways.route(from, pad);
                assert_eq!(ways.route_with(kept, from, pad), shortest);
                for fast in &speeds {
                    let quickest = ways.route_by_road(None, from, pad, fast);
                    assert_eq!(ways.route_by_road(kept, from, pad, fast), quickest);
                    let lines = quickest.unwrap_or_default();
                    roads_used += u32::from(lines.iter().any(|line| line.percent > 100));
                }
            }
        }
        let elsewhere = Point {
            x: pad.x ^ 1,
            ..pad
        };
        assert_eq!(home.to(elsewhere), None);
    }
    assert!(roads_used > 30, "only {roads_used} ways used a road");
}

/// Changes only when the way itself is meant to change, because recordings then change too.
#[test]
fn roads_match_every_platform() {
    let mut random = Random::for_fall(12, 0);
    let mut hash = crate::checksum::Fnv::new();
    for ways in (0..5).map(scattered) {
        let fast = with_random_roads(&ways, &mut random, 170);
        hash.add(&fast.tiles);
        for _ in 0..20 {
            let (from, to) = (random_point(&mut random), random_point(&mut random));
            let lines = ways
                .route_by_road(None, from, to, &fast)
                .unwrap_or_default();
            let ends: Vec<Point> = lines.iter().map(|line| line.end).collect();
            hash.add(&ends);
            let places = [from, random_point(&mut random), to];
            for turns in [Turns::AnyWay, Turns::SidesOnly] {
                hash.add(&ways.lay(&places, |_| false, turns));
            }
        }
    }
    let found = hash.finish();
    assert_eq!(found, 0xb67b_7be5_c1c9_6a8f, "found {found:#x}");
}
