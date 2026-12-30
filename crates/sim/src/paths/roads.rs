//! Ways that are quicker because of a road.

use super::{Ways, centre, index, tile, tile_of};
use crate::point::Point;

/// A straight line of a route.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Line {
    pub(crate) end: Point,
    /// How fast it is, where 100 is as fast as on open ground.
    pub(crate) percent: u32,
}

impl Line {
    /// A line over open ground.
    pub(crate) fn open(end: Point) -> Self {
        Self { end, percent: 100 }
    }

    /// How far a walker gets on open ground in the time this line takes.
    pub(crate) fn cost(self, start: Point) -> i64 {
        start.distance(self.end) * 100 / i64::from(self.percent)
    }
}

/// Where crews are fast, and how fast.
pub(crate) struct Fast {
    /// One for each tile of the land.
    pub(crate) tiles: Vec<bool>,
    pub(crate) percent: u32,
}

impl Fast {
    /// A step is fast only from one tile of road to another.
    fn joins(&self, from: usize, to: usize) -> bool {
        self.tiles[from] && self.tiles[to]
    }
}

impl Ways {
    /// Like [`Ways::route`], but the quickest way and not the shortest. The two are the same
    /// unless using a road saves time.
    pub(crate) fn route_by_road(&self, from: Point, to: Point, fast: &Fast) -> Option<Vec<Line>> {
        let on_foot: Vec<Line> = self.route(from, to)?.into_iter().map(Line::open).collect();
        let by_road = self.along_roads(from, to, fast);
        let time = |lines: &[Line]| -> i64 {
            let starts = std::iter::once(from).chain(lines.iter().map(|line| line.end));
            starts
                .zip(lines)
                .map(|(start, line)| line.cost(start))
                .sum()
        };
        if time(&by_road) < time(&on_foot) {
            Some(by_road)
        } else {
            Some(on_foot)
        }
    }

    /// The quickest way along the tiles, straightened where it leaves the road. There must be a
    /// way.
    fn along_roads(&self, from: Point, to: Point, fast: &Fast) -> Vec<Line> {
        let length = |from: usize, to: usize, length: u32| {
            if fast.joins(from, to) {
                length * 100 / fast.percent
            } else {
                length
            }
        };
        let start = index(tile_of(from));
        let map = self.search(index(tile_of(to)), Some(start), length);
        let mut lines: Vec<Line> = Vec::new();
        // The points since the road was left, or since the start.
        let mut open = vec![from];
        let mut at = start;
        // The way the last line goes, if it is along a road and began in the middle of a tile.
        let mut heading = None;
        while let Some(next) = self.next_by(&map, at, length) {
            let end = centre(tile(next));
            if fast.joins(at, next) {
                lines.extend(self.straightened(&open).into_iter().map(Line::open));
                let here = std::mem::replace(&mut open, vec![end]).pop();
                let direction = next as i32 - at as i32;
                let line = Line {
                    end,
                    percent: fast.percent,
                };
                match lines.last_mut() {
                    Some(last) if heading == Some(direction) => *last = line,
                    _ => lines.push(line),
                }
                heading = (here == Some(centre(tile(at)))).then_some(direction);
            } else {
                open.push(end);
                heading = None;
            }
            at = next;
        }
        if open.last() != Some(&to) {
            open.push(to);
        }
        lines.extend(self.straightened(&open).into_iter().map(Line::open));
        lines
    }
}
