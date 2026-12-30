//! Where something goes that the player lays from one place to another, such as a road.

use std::cmp::Reverse;

use slagfall_planet::TilePos;

use super::{CORNER, PathMap, SIDE, STEPS, TILES, Ways, beside, centre_of, index, tile, tile_of};
use crate::point::Point;

/// Which steps from tile to tile something that is laid may take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Turns {
    /// To all eight tiles around one. It keeps close to the straight line.
    AnyWay,
    /// Only to tiles that share a side. Of the shortest ways it takes one with the fewest
    /// corners between two places. A bend in between may add one that another way would save.
    SidesOnly,
}

/// Whether slag that lands at `lands_at` cuts what is laid on this tile. It does if the middle of
/// the tile is within `reach`.
pub(crate) fn is_cut_by(tile: usize, lands_at: Point, reach: i32) -> bool {
    centre_of(tile).within(reach, lands_at)
}

impl Ways {
    /// The tiles from the first of `places` to the last, by way of the others, along the shortest
    /// way that a crew could walk. `None` if there is no way. Each tile is listed once, so where
    /// the way turns back at a bend, two tiles in a row may lie apart.
    ///
    /// It keeps off the tiles that are `closed`, apart from the places themselves. The ground under
    /// a single place is not checked, because no step is taken there.
    pub(crate) fn lay(
        &self,
        places: &[Point],
        closed: impl Fn(usize) -> bool,
        turns: Turns,
    ) -> Option<Vec<usize>> {
        let ends: Vec<usize> = places.iter().map(|&at| index(tile_of(at))).collect();
        let ways = self.narrowed(|tile| closed(tile) && !ends.contains(&tile), turns);
        let mut all = ends.first().copied().into_iter().collect::<Vec<_>>();
        for pair in ends.windows(2) {
            for tile in ways.tiles_between(pair[0], pair[1], turns)? {
                if !all.contains(&tile) {
                    all.push(tile);
                }
            }
        }
        Some(all)
    }

    /// The same land with fewer steps allowed.
    fn narrowed(&self, closed: impl Fn(usize) -> bool, turns: Turns) -> Self {
        let is_closed = |from: usize, dx: i32, dy: i32| beside(from, dx, dy).is_some_and(&closed);
        let open = self.open.iter().enumerate().map(|(from, &open)| {
            let mut left = open;
            for (bit, (dx, dy)) in STEPS.into_iter().enumerate() {
                let is_corner = dx != 0 && dy != 0;
                // A step to a corner passes the two tiles beside it.
                if closed(from)
                    || is_closed(from, dx, dy)
                    || is_corner && turns == Turns::SidesOnly
                    || is_corner && (is_closed(from, dx, 0) || is_closed(from, 0, dy))
                {
                    left &= !(1 << bit);
                }
            }
            left
        });
        Self {
            open: open.collect(),
        }
    }

    /// Both ends included.
    fn tiles_between(&self, start: usize, goal: usize, turns: Turns) -> Option<Vec<usize>> {
        let map = self.map_to(tile(goal));
        map.distance_from(start)?;
        let corners = (turns == Turns::SidesOnly).then(|| self.corners_left(&map));
        let mut tiles = vec![start];
        let mut last_step = None;
        let mut at = start;
        while at != goal {
            let (_, next) = self.nearer(&map, at).min_by_key(|&(step, next)| {
                let corners = corners.as_ref().map_or(0, |left| {
                    left[next][step] + u32::from(last_step.is_some_and(|last| last != step))
                });
                (corners, off_line(tile(start), tile(goal), tile(next)))
            })?;
            last_step = STEPS
                .iter()
                .position(|&(dx, dy)| beside(at, dx, dy) == Some(next));
            tiles.push(next);
            at = next;
        }
        Some(tiles)
    }

    /// The steps from a tile that are on a shortest way to the goal of `map`: which of [`STEPS`]
    /// each is, and where it leads.
    fn nearer(&self, map: &PathMap, at: usize) -> impl Iterator<Item = (usize, usize)> {
        let steps = STEPS.into_iter().enumerate();
        let open = steps.filter(move |(step, _)| self.open[at] >> step & 1 == 1);
        open.filter_map(move |(step, (dx, dy))| {
            let length = if dx == 0 || dy == 0 { SIDE } else { CORNER };
            let next = beside(at, dx, dy)?;
            let left = map.distances[next].checked_add(length);
            (left == Some(map.distances[at])).then_some((step, next))
        })
    }

    /// The fewest corners on a shortest way to the goal of `map`, for each tile and each of
    /// [`STEPS`] that may have led to it.
    fn corners_left(&self, map: &PathMap) -> Vec<[u32; STEPS.len()]> {
        let mut nearest_first: Vec<usize> = (0..TILES).collect();
        nearest_first.retain(|&at| map.distance_from(at).is_some_and(|distance| distance > 0));
        nearest_first.sort_by_key(|&at| map.distances[at]);
        let mut left = vec![[0; STEPS.len()]; TILES];
        for at in nearest_first {
            let ways: Vec<_> = self.nearer(map, at).collect();
            left[at] = std::array::from_fn(|last| {
                let ways = ways.iter();
                let corners = ways.map(|&(step, next)| left[next][step] + u32::from(step != last));
                corners.min().unwrap_or(0)
            });
        }
        left
    }
}

/// How far a tile is from the line between two others, only good for comparing. Equal ones are
/// told apart by which side they are on, so that the tiles do not depend on the order of steps.
fn off_line(start: TilePos, goal: TilePos, at: TilePos) -> (i64, Reverse<i64>) {
    let to = |end: TilePos| {
        let (x, y) = (end.x as i64 - start.x as i64, end.y as i64 - start.y as i64);
        (x, y)
    };
    let ((goal_x, goal_y), (x, y)) = (to(goal), to(at));
    let off = goal_x * y - goal_y * x;
    (off.abs(), Reverse(off))
}
