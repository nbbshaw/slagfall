//! Every crew walks to the landing pad again and again, so the distances from it are kept.

use super::{Fast, PathMap, Ways, index, tile_of};
use crate::point::Point;

/// How far every tile is from the pad. The ways found with this are the same as without it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HomeWays {
    pad: Point,
    on_foot: PathMap,
    /// With the roads there are now, for each speed that anyone has on them.
    by_road: Vec<(u32, PathMap)>,
}

impl HomeWays {
    pub(crate) fn new(ways: &Ways, pad: Point) -> Self {
        Self {
            pad,
            on_foot: ways.map_to(tile_of(pad)),
            by_road: Vec::new(),
        }
    }

    pub(crate) fn on_foot(&self) -> &PathMap {
        &self.on_foot
    }

    /// For when roads have changed. `speeds` has one entry for each speed on them.
    pub(crate) fn use_roads(&mut self, ways: &Ways, speeds: &[Fast]) {
        let goal = index(tile_of(self.pad));
        let map = |fast: &Fast| (fast.percent, ways.search(goal, None, fast.cost()));
        self.by_road = speeds.iter().map(map).collect();
    }

    /// The same, if this is where the walker goes.
    pub(crate) fn to(&self, goal: Point) -> Option<&Self> {
        (self.pad == goal).then_some(self)
    }

    pub(super) fn at_speed(&self, percent: u32) -> Option<&PathMap> {
        let mut maps = self.by_road.iter();
        maps.find(|(other, _)| *other == percent)
            .map(|(_, map)| map)
    }
}
