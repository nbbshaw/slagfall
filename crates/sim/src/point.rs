//! Positions and distances.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Point {
    pub(crate) x: i32,
    pub(crate) y: i32,
}

impl Point {
    pub(crate) fn squared_distance(self, other: Self) -> i64 {
        let dx = i64::from(other.x - self.x);
        let dy = i64::from(other.y - self.y);
        dx * dx + dy * dy
    }

    /// To the nearest place on the straight line between these two.
    pub(crate) fn squared_distance_to_line(self, from: Self, to: Self) -> i64 {
        self.squared_distance(self.nearest_on_line(from, to))
    }

    pub(crate) fn nearest_on_line(self, from: Self, to: Self) -> Self {
        let length = from.squared_distance(to);
        if length == 0 {
            return from;
        }
        let (dx, dy) = (i64::from(to.x - from.x), i64::from(to.y - from.y));
        let along = i64::from(self.x - from.x) * dx + i64::from(self.y - from.y) * dy;
        let along = along.clamp(0, length);
        Self {
            x: from.x + (dx * along / length) as i32,
            y: from.y + (dy * along / length) as i32,
        }
    }

    pub(crate) fn within(self, distance: i32, other: Self) -> bool {
        self.squared_distance(other) <= i64::from(distance).pow(2)
    }

    /// In a straight line, rounded down.
    pub(crate) fn distance(self, other: Self) -> i64 {
        let dx = i64::from(other.x - self.x);
        let dy = i64::from(other.y - self.y);
        (dx * dx + dy * dy).isqrt()
    }

    /// The point `travelled` units along the straight line to `target`, or `target` itself
    /// once that far.
    pub(crate) fn towards(self, target: Self, travelled: i64) -> Self {
        let dx = i64::from(target.x - self.x);
        let dy = i64::from(target.y - self.y);
        let distance = self.distance(target);
        if distance <= travelled {
            return target;
        }
        Self {
            x: self.x + (dx * travelled / distance) as i32,
            y: self.y + (dy * travelled / distance) as i32,
        }
    }

    pub(crate) fn kept_inside(self, map_size: i32, margin: i32) -> Self {
        Self {
            x: self.x.clamp(margin, map_size - 1 - margin),
            y: self.y.clamp(margin, map_size - 1 - margin),
        }
    }
}
