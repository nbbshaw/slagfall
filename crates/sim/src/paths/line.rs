//! Whether a straight line can be walked.

use super::{Ways, beside, index, tile_of};
use crate::UNITS_PER_TILE;
use crate::point::Point;

/// Where a line next crosses from one tile to another in one direction, x or y.
struct Crossings {
    /// How far the line goes in this direction.
    length: i64,
    /// The step to the next tile: -1 or 1.
    step: i32,
    /// How far along this direction the next crossing is.
    next: i64,
    left: u32,
}

impl Crossings {
    fn new(from: i32, to: i32) -> Self {
        let into = from % UNITS_PER_TILE;
        let next = if to < from {
            into
        } else {
            UNITS_PER_TILE - into
        };
        Self {
            length: i64::from((to - from).abs()),
            step: (to - from).signum(),
            next: next.into(),
            left: (from / UNITS_PER_TILE).abs_diff(to / UNITS_PER_TILE),
        }
    }

    fn cross(&mut self) -> i32 {
        self.next += i64::from(UNITS_PER_TILE);
        self.left -= 1;
        self.step
    }
}

impl Ways {
    /// Whether a walker can go straight from one point to the other.
    ///
    /// Positions on the way are rounded to whole units, back towards the start. So a line that
    /// passes within a unit of a corner may put the walker on either side of it, and counts as
    /// going through the corner.
    pub(super) fn is_clear(&self, from: Point, to: Point) -> bool {
        let mut x = Crossings::new(from.x, to.x);
        let mut y = Crossings::new(from.y, to.y);
        let mut at = index(tile_of(from));
        while x.left > 0 || y.left > 0 {
            // Which crossing comes first, without dividing.
            let lead = x.next * y.length - y.next * x.length;
            let is_corner = x.left > 0 && y.left > 0 && lead.abs() <= x.length.max(y.length);
            let (dx, dy) = if is_corner {
                (x.cross(), y.cross())
            } else if y.left == 0 || (x.left > 0 && lead < 0) {
                (x.cross(), 0)
            } else {
                (0, y.cross())
            };
            if !self.is_open(at, dx, dy) {
                return false;
            }
            at = beside(at, dx, dy).expect("a line between two points on the map stays on it");
        }
        true
    }
}
