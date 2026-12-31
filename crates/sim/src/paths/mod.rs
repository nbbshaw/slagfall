//! Finding ways over the land.
//!
//! [`Region::can_step`] says what can be crossed between two tiles that share a side: nothing too
//! steep, and no molten slag. A diagonal step cuts a corner, so all four tiles around that
//! corner must be open to each other.
//!
//! [`Ways`] knows which steps the land allows. It never changes, because the land never does.
//! [`PathMap`] holds the distance from every tile to one goal, so any number of walkers with the
//! same goal can share it.

mod home;
mod laid;
mod line;
mod roads;
#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub(crate) use home::HomeWays;
pub(crate) use laid::{Turns, is_cut_by};
pub(crate) use roads::{Fast, Line};
use slagfall_planet::{REGION_SIZE, Region, TilePos};

use crate::point::Point;
use crate::{Rules, UNITS_PER_TILE};

pub(crate) const TILES: usize = REGION_SIZE * REGION_SIZE;

/// The steps to the eight tiles around one, sides before corners. The order settles which of two
/// equally short ways is taken, so changing it changes results.
const STEPS: [(i32, i32); 8] = [
    (0, -1),
    (1, 0),
    (0, 1),
    (-1, 0),
    (1, -1),
    (1, 1),
    (-1, 1),
    (-1, -1),
];

/// How long a step to a side is, in position units.
const SIDE: u32 = UNITS_PER_TILE as u32;

/// How long a step to a corner is: the square root of 2 times as long, rounded.
const CORNER: u32 = 362;

/// Stands for tiles with no way to the goal.
const NO_WAY: u32 = u32::MAX;

/// Which steps the land of one region allows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Ways {
    /// One bit for each of [`STEPS`], for every tile.
    open: Vec<u8>,
}

/// How far every tile is from one goal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PathMap {
    distances: Vec<u32>,
}

impl Ways {
    /// `None` if the rules let crews walk straight over everything.
    pub(crate) fn for_rules(rules: &Rules, region: &Region) -> Option<Self> {
        rules.crews.walk_around.then(|| Self::new(region))
    }

    pub(crate) fn new(region: &Region) -> Self {
        Self::where_joined(|a, b| region.can_step(tile(a), tile(b)))
    }

    /// `joined` says whether a walker can cross between two tiles that share a side.
    fn where_joined(joined: impl Fn(usize, usize) -> bool) -> Self {
        let open = (0..TILES).map(|from| {
            let mut bits = 0;
            for (bit, (dx, dy)) in STEPS.into_iter().enumerate() {
                let Some(to) = beside(from, dx, dy) else {
                    continue;
                };
                let is_open = if dx == 0 || dy == 0 {
                    joined(from, to)
                } else {
                    // On the map, because `to` is.
                    let across = (from as i32 + dx) as usize;
                    let along = (to as i32 - dx) as usize;
                    joined(from, across)
                        && joined(from, along)
                        && joined(across, to)
                        && joined(along, to)
                };
                bits |= u8::from(is_open) << bit;
            }
            bits
        });
        Self {
            open: open.collect(),
        }
    }

    /// The tiles one step away, and how long each step is.
    fn around(&self, from: usize) -> impl Iterator<Item = (usize, u32)> + use<> {
        let open = self.open[from];
        STEPS
            .into_iter()
            .enumerate()
            .filter(move |(bit, _)| open >> bit & 1 == 1)
            .filter_map(move |(_, (dx, dy))| {
                let length = if dx == 0 || dy == 0 { SIDE } else { CORNER };
                Some((beside(from, dx, dy)?, length))
            })
    }

    /// Whether the step from a tile to one of the eight around it is allowed.
    fn is_open(&self, from: usize, dx: i32, dy: i32) -> bool {
        STEPS
            .iter()
            .position(|&step| step == (dx, dy))
            .is_some_and(|bit| self.open[from] >> bit & 1 == 1)
    }

    /// The distance of every tile from `goal`.
    pub(crate) fn map_to(&self, goal: TilePos) -> PathMap {
        self.search(index(goal), None, |_, _, length| length)
    }

    /// `cost` says how much a step from one tile to another counts, given its length. It must be
    /// the same in both directions.
    ///
    /// Stops once it knows the way from `start`, if there is one. Tiles further from the goal
    /// than that may then have a distance that is too long, or none.
    fn search(
        &self,
        goal: usize,
        start: Option<usize>,
        cost: impl Fn(usize, usize, u32) -> u32,
    ) -> PathMap {
        let mut distances = vec![NO_WAY; TILES];
        distances[goal] = 0;
        let mut next = BinaryHeap::from([Reverse((0, goal))]);
        while let Some(Reverse((distance, from))) = next.pop() {
            if Some(from) == start {
                break;
            }
            if distance > distances[from] {
                continue;
            }
            for (to, length) in self.around(from) {
                let distance = distance + cost(from, to, length);
                if distance < distances[to] {
                    distances[to] = distance;
                    next.push(Reverse((distance, to)));
                }
            }
        }
        PathMap { distances }
    }

    /// The next tile on the shortest way to the goal of `map`. `None` at the goal, and where
    /// there is no way.
    fn next_index(&self, map: &PathMap, from: usize) -> Option<usize> {
        self.next_by(map, from, |_, _, length| length)
    }

    /// The same, for a map that was made with this `cost`.
    fn next_by(
        &self,
        map: &PathMap,
        from: usize,
        cost: impl Fn(usize, usize, u32) -> u32,
    ) -> Option<usize> {
        let left = map.distances[from];
        if left == NO_WAY {
            return None;
        }
        self.around(from)
            .find(|&(to, length)| {
                map.distances[to].checked_add(cost(from, to, length)) == Some(left)
            })
            .map(|(to, _)| to)
    }

    /// The points to walk through in straight lines, ending with `to`. `None` if there is no way.
    ///
    /// On open land this is `to` alone. Positions rounded on the way always lie on a tile that
    /// the walker can go on from.
    pub(crate) fn route(&self, from: Point, to: Point) -> Option<Vec<Point>> {
        self.route_with(None, from, to)
    }

    /// `home` saves the search. It must be for walks to the same place.
    pub(crate) fn route_with(
        &self,
        home: Option<&HomeWays>,
        from: Point,
        to: Point,
    ) -> Option<Vec<Point>> {
        if self.is_clear(from, to) {
            return Some(vec![to]);
        }
        let mut at = index(tile_of(from));
        let map = match home {
            Some(home) => Cow::Borrowed(home.on_foot()),
            None => Cow::Owned(self.search(index(tile_of(to)), Some(at), |_, _, length| length)),
        };
        if map.distances[at] == NO_WAY {
            return None;
        }
        // Every point here can be reached from the one before in a straight line.
        let mut points = vec![from];
        while let Some(next) = self.next_index(&map, at) {
            points.push(centre(tile(next)));
            at = next;
        }
        points.push(to);
        Some(self.straightened(&points))
    }

    /// The same way with fewer points, and without the first.
    fn straightened(&self, points: &[Point]) -> Vec<Point> {
        let mut route = Vec::new();
        let mut reached = 0;
        while reached < points.len() - 1 {
            // The furthest point in sight. A shorter way round a corner than along the tiles.
            let sight = (reached + 2..points.len())
                .rev()
                .find(|&further| self.is_clear(points[reached], points[further]));
            reached = sight.unwrap_or(reached + 1);
            route.push(points[reached]);
        }
        route
    }
}

impl PathMap {
    /// How far `from` is from the goal in position units, along the tiles. `None` if there is no
    /// way.
    pub(crate) fn distance(&self, from: TilePos) -> Option<u32> {
        self.distance_from(index(from))
    }

    /// The same, for a tile given by its place in the lists of the land.
    pub(crate) fn distance_from(&self, tile: usize) -> Option<u32> {
        Some(self.distances[tile]).filter(|&distance| distance != NO_WAY)
    }
}

fn index(at: TilePos) -> usize {
    at.y * REGION_SIZE + at.x
}

fn tile(index: usize) -> TilePos {
    TilePos {
        x: index % REGION_SIZE,
        y: index / REGION_SIZE,
    }
}

/// The tile `dx`, `dy` away, unless that is off the map.
fn beside(from: usize, dx: i32, dy: i32) -> Option<usize> {
    let TilePos { x, y } = tile(from);
    let x = x.checked_add_signed(dx as isize)?;
    let y = y.checked_add_signed(dy as isize)?;
    (x < REGION_SIZE && y < REGION_SIZE).then(|| index(TilePos { x, y }))
}

/// The tile under a point on the map.
pub(crate) fn tile_of(at: Point) -> TilePos {
    TilePos {
        x: (at.x / UNITS_PER_TILE) as usize,
        y: (at.y / UNITS_PER_TILE) as usize,
    }
}

/// The place of the tile under a point in the lists of the land.
pub(crate) fn index_of(at: Point) -> usize {
    index(tile_of(at))
}

/// The middle of a tile given by its place in the lists of the land.
pub(crate) fn centre_of(index: usize) -> Point {
    centre(tile(index))
}

pub(crate) fn centre(of: TilePos) -> Point {
    let middle = |tile: usize| tile as i32 * UNITS_PER_TILE + UNITS_PER_TILE / 2;
    Point {
        x: middle(of.x),
        y: middle(of.y),
    }
}
