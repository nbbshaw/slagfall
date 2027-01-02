//! One belt: the tiles it runs over, and where it is cut.

use serde::{Deserialize, Serialize};
use slagfall_planet::REGION_SIZE;

use super::Spot;
use super::splits::Split;
use crate::paths::{TILES, centre_of as centre};
use crate::point::Point;
use crate::production::BeltId;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Belt {
    pub(super) id: u32,
    pub(super) from: u32,
    /// `None` is the landing pad.
    pub(super) to: Option<u32>,
    pub(super) flow: BeltId,
    /// While it `waits`, this is when it would be ready if the salvage ends on time.
    pub(super) ready_on_step: u32,
    /// Ordered in the salvage, and laid as the calm begins. Until then it costs nothing to change
    /// one's mind.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) waits: bool,
    pub(super) line: Line,
    /// `None` if it starts at a building of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) split: Option<Split>,
    /// Whether the player has been told that its goods go another way.
    #[serde(default, skip_serializing_if = "is_false")]
    pub(super) is_passed: bool,
}

impl Belt {
    pub(super) fn joins(&self, building: u32) -> bool {
        self.from == building || self.to == Some(building)
    }
}

fn is_false(flag: &bool) -> bool {
    !flag
}

impl Belt {
    /// Whether it is laid. It may be cut.
    pub(super) fn is_ready(&self, step: u32) -> bool {
        !self.waits && self.ready_on_step <= step
    }
}

/// Each tile shares a side with the next. The first and the last lie under what the belt joins,
/// and are never cut. The first tile of a belt that leaves another one is a tile of that one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Line {
    /// Numbers in the lists of the land.
    pub(super) tiles: Vec<usize>,
    /// Places in `tiles`, in order.
    pub(super) cuts: Vec<usize>,
}

impl Line {
    /// Leaves out every part that comes back to a tile where the line has been, such as the way
    /// into a dead end and out again.
    pub(super) fn new(tiles: impl IntoIterator<Item = usize>) -> Self {
        let mut kept = Vec::new();
        for tile in tiles {
            if let Some(first) = kept.iter().position(|&other| other == tile) {
                kept.truncate(first);
            }
            kept.push(tile);
        }
        Self {
            tiles: kept,
            cuts: Vec::new(),
        }
    }

    fn between(&self) -> &[usize] {
        &self.tiles[1..self.tiles.len() - 1]
    }

    pub(super) fn length(&self) -> u32 {
        self.between().len() as u32
    }

    /// Whether it lies on this tile, other than under what it joins.
    pub(super) fn covers(&self, tile: usize) -> bool {
        self.between().contains(&tile)
    }

    pub(super) fn middle(&self) -> Point {
        centre(self.tiles[self.tiles.len() / 2])
    }

    /// Both ends and every corner.
    pub(super) fn corners(&self) -> Vec<Spot> {
        let last = self.tiles.len() - 1;
        let turns = |at: usize| {
            let [before, here, after] = [at - 1, at, at + 1].map(|at| self.tiles[at] as i32);
            here - before != after - here
        };
        let corners = (0..=last).filter(|&at| at == 0 || at == last || turns(at));
        corners.map(|at| spot(centre(self.tiles[at]))).collect()
    }

    pub(super) fn is_cut(&self) -> bool {
        !self.cuts.is_empty()
    }

    /// Whether it is cut on this place in `tiles` or before it.
    pub(super) fn is_cut_up_to(&self, place: usize) -> bool {
        self.cuts.first().is_some_and(|&cut| cut <= place)
    }

    pub(super) fn is_cut_after(&self, place: usize) -> bool {
        self.cuts.last().is_some_and(|&cut| cut > place)
    }

    pub(super) fn first(&self) -> usize {
        self.tiles[0]
    }

    /// The tile at this place, unless it lies under what the line joins.
    pub(super) fn place_between(&self, place: usize) -> Option<usize> {
        let is_between = (1..self.tiles.len() - 1).contains(&place);
        is_between.then(|| self.tiles[place])
    }

    /// The tile nearest to this point and its place, leaving out both ends.
    pub(super) fn nearest_to(&self, at: Point) -> Option<(usize, usize)> {
        let tiles = (1..).zip(self.between().iter().copied());
        tiles.min_by_key(|&(_, tile)| square_distance(at, centre(tile)))
    }

    pub(super) fn cuts(&self) -> impl ExactSizeIterator<Item = Point> {
        self.cuts.iter().map(|&at| centre(self.tiles[at]))
    }

    pub(super) fn nearest_cut(&self, from: Point) -> Option<Point> {
        self.cuts().min_by_key(|&cut| square_distance(from, cut))
    }

    /// Whether the middle of any of its tiles is within `reach` of this place, cut or not.
    pub(super) fn comes_within(&self, reach: i32, of: Point) -> bool {
        let mut middles = self.between().iter().map(|&tile| centre(tile));
        middles.any(|middle| middle.within(reach, of))
    }

    /// The whole tile that slag landing there cuts: the nearest, if its middle is within
    /// `reach`. `None` if the slag misses, or if the belt is cut there already.
    pub(super) fn hit_by(&self, lands_at: Point, reach: i32) -> Option<Hit> {
        let middles = self.between().iter().map(|&tile| centre(tile));
        let (place, at) = (1..)
            .zip(middles)
            .filter(|(_, middle)| middle.within(reach, lands_at))
            .min_by_key(|(_, middle)| square_distance(lands_at, *middle))?;
        (!self.cuts.contains(&place)).then_some(Hit { place, at })
    }

    pub(super) fn cut(&mut self, hit: &Hit) {
        if let Err(index) = self.cuts.binary_search(&hit.place) {
            self.cuts.insert(index, hit.place);
        }
    }

    /// Mends the cut at exactly this point, if there is one.
    pub(super) fn mend(&mut self, at: Point) {
        self.cuts.retain(|&cut| centre(self.tiles[cut]) != at);
    }

    /// Whether the rest of the code can count on it, after loading.
    pub(super) fn is_sound(&self) -> bool {
        let beside = |pair: &[usize]| {
            let [a, b] = [pair[0], pair[1]].map(|tile| (tile % REGION_SIZE, tile / REGION_SIZE));
            a.0.abs_diff(b.0) + a.1.abs_diff(b.1) == 1
        };
        self.tiles.len() >= 2
            && self.tiles.iter().all(|&tile| tile < TILES)
            && self.tiles.windows(2).all(beside)
            && self.cuts.is_sorted_by(|a, b| a < b)
            && self
                .cuts
                .iter()
                .all(|&cut| cut > 0 && cut < self.tiles.len() - 1)
    }
}

pub(super) struct Hit {
    place: usize,
    pub(super) at: Point,
}

pub(super) fn spot(at: Point) -> Spot {
    Spot { x: at.x, y: at.y }
}

fn square_distance(a: Point, b: Point) -> i64 {
    i64::from(a.x - b.x).pow(2) + i64::from(a.y - b.y).pow(2)
}
