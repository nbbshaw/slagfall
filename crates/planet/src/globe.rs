//! How regions sit on the globe: a cube wrapped onto a sphere.
//!
//! Each of the six faces holds the same square grid of regions. Everything here depends only on
//! the planet's size, never on its seed.

use crate::REGION_SIZE;
use crate::noise::{UNITS_PER_TILE, sin_cos_quarter};

/// How many regions a planet has. The numbers are part of the format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum PlanetSize {
    /// 6 regions, for one evening.
    Tiny = 1,
    /// 24 regions, for many evenings.
    Small = 2,
    /// 54 regions, for a long game.
    Medium = 3,
    /// 96 regions, for the longest game.
    Large = 4,
}

/// Which region of the planet this is: a square on one of the cube's faces.
///
/// `x` runs right and `y` runs down on the region's own map, as seen from above the ground. Faces 4
/// and 5 hold the poles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RegionId {
    pub face: u8,
    pub x: u8,
    pub y: u8,
}

/// One edge of a region's map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Side {
    /// Where `x` is 0.
    Left = 0,
    Right = 1,
    /// Where `y` is 0.
    Up = 2,
    Down = 3,
}

impl Side {
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Up, Self::Down];
}

/// What you find when you leave a region over one of its edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crossing {
    pub to: RegionId,
    /// The edge of the new region that you enter by.
    pub enters: Side,
    /// Whether tiles along the new region's edge are counted the other way.
    pub reversed: bool,
}

/// A place on one face, counted in half tiles from the middle of the face. Odd numbers are tile
/// centres and even numbers are tile corners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub face: u8,
    pub across: i32,
    pub down: i32,
}

/// Each face as three axes: outwards, right and down. All six are seen from outside the globe, so
/// a map can be turned against its neighbour but never mirrored.
pub(crate) const FACES: [[[i64; 3]; 3]; 6] = [
    [[0, 0, 1], [1, 0, 0], [0, -1, 0]],
    [[1, 0, 0], [0, 0, -1], [0, -1, 0]],
    [[0, 0, -1], [-1, 0, 0], [0, -1, 0]],
    [[-1, 0, 0], [0, 0, 1], [0, -1, 0]],
    [[0, 1, 0], [1, 0, 0], [0, 0, 1]],
    [[0, -1, 0], [1, 0, 0], [0, 0, -1]],
];

impl PlanetSize {
    pub const ALL: [Self; 4] = [Self::Tiny, Self::Small, Self::Medium, Self::Large];

    /// Regions along each edge of a face.
    pub fn regions_per_edge(self) -> u8 {
        self as u8
    }

    pub fn region_count(self) -> usize {
        6 * usize::from(self.regions_per_edge()).pow(2)
    }

    /// Every region, in the order that [`Self::index`] counts them.
    pub fn regions(self) -> impl Iterator<Item = RegionId> {
        let edge = self.regions_per_edge();
        (0..6).flat_map(move |face| {
            (0..edge).flat_map(move |y| (0..edge).map(move |x| RegionId { face, x, y }))
        })
    }

    /// Whether a planet of this size has the region.
    pub fn contains(self, at: RegionId) -> bool {
        let edge = self.regions_per_edge();
        at.face < 6 && at.x < edge && at.y < edge
    }

    /// The region's place in a list of all regions, or `None` if this size does not have it.
    pub fn index(self, at: RegionId) -> Option<usize> {
        let edge = usize::from(self.regions_per_edge());
        self.contains(at)
            .then(|| (usize::from(at.face) * edge + usize::from(at.y)) * edge + usize::from(at.x))
    }

    /// The region across one edge, or `None` if this size does not have the first region.
    pub fn neighbour(self, at: RegionId, side: Side) -> Option<Crossing> {
        self.contains(at).then(|| self.cross(at, side))
    }

    /// [`Self::neighbour`] for a region that is known to exist.
    pub(crate) fn cross(self, at: RegionId, side: Side) -> Crossing {
        let last = self.regions_per_edge() - 1;
        let same_face = |x, y, enters| Crossing {
            to: RegionId { x, y, ..at },
            enters,
            reversed: false,
        };
        match side {
            Side::Left if at.x > 0 => return same_face(at.x - 1, at.y, Side::Right),
            Side::Right if at.x < last => return same_face(at.x + 1, at.y, Side::Left),
            Side::Up if at.y > 0 => return same_face(at.x, at.y - 1, Side::Down),
            Side::Down if at.y < last => return same_face(at.x, at.y + 1, Side::Up),
            _ => {}
        }

        let flip = |axis: [i64; 3]| axis.map(|part| -part);
        let [out, right, down] = FACES[usize::from(at.face)];
        let (towards, along, index) = match side {
            Side::Left => (flip(right), down, at.y),
            Side::Right => (right, down, at.y),
            Side::Up => (flip(down), right, at.x),
            Side::Down => (down, right, at.x),
        };
        let face = (0..6)
            .find(|&face| FACES[face][0] == towards)
            .expect("each axis points at one face");
        let [_, new_right, new_down] = FACES[face];
        // The edge we came over lies towards the old face's outward axis.
        let (enters, reversed) = if new_right == out {
            (Side::Right, new_down != along)
        } else if new_right == flip(out) {
            (Side::Left, new_down != along)
        } else if new_down == out {
            (Side::Down, new_right != along)
        } else {
            (Side::Up, new_right != along)
        };
        let index = if reversed { last - index } else { index };
        let (x, y) = match enters {
            Side::Left => (0, index),
            Side::Right => (last, index),
            Side::Up => (index, 0),
            Side::Down => (index, last),
        };
        Crossing {
            to: RegionId {
                face: face as u8,
                x,
                y,
            },
            enters,
            reversed,
        }
    }

    /// The fewest borders to cross from the nearest of `starts` to each region, in the order of
    /// [`Self::index`].
    pub fn steps_from(self, starts: &[RegionId]) -> Vec<u32> {
        let mut steps = vec![u32::MAX; self.region_count()];
        let mut queue = Vec::new();
        for &start in starts {
            if let Some(index) = self.index(start) {
                steps[index] = 0;
                queue.push((start, 0));
            }
        }
        let mut next = 0;
        while let Some(&(at, so_far)) = queue.get(next) {
            next += 1;
            for side in Side::ALL {
                let to = self.cross(at, side).to;
                if let Some(index) = self.index(to)
                    && steps[index] == u32::MAX
                {
                    steps[index] = so_far + 1;
                    queue.push((to, so_far + 1));
                }
            }
        }
        steps
    }

    /// Half tiles from the middle of a face to its edge.
    pub fn half_span(self) -> i32 {
        i32::from(self.regions_per_edge()) * REGION_SIZE as i32
    }

    /// The radius in the units of [`Self::point`]. A quarter of the way round is one face.
    pub(crate) fn radius(self) -> i64 {
        i64::from(self.half_span()) * UNITS_PER_TILE * 2 * 1_000_000 / 3_141_593
    }

    /// The tile that really lies at a place up to one region outside this one, following the turn
    /// onto the next face. `None` beyond a corner of the cube, where only three regions meet, and
    /// for a region that this size does not have.
    pub fn tile_beyond(self, at: RegionId, x: i32, y: i32) -> Option<(RegionId, i32, i32)> {
        if !self.contains(at) {
            return None;
        }
        let last = REGION_SIZE as i32 - 1;
        let edge = self.regions_per_edge() - 1;
        let outside = |place: i32, low: Side, high: Side| {
            if place < 0 {
                Some(low)
            } else if place > last {
                Some(high)
            } else {
                None
            }
        };
        let side_x = outside(x, Side::Left, Side::Right);
        let side_y = outside(y, Side::Up, Side::Down);
        let leaves_face = |side: Option<Side>| match side {
            Some(Side::Left) => at.x == 0,
            Some(Side::Right) => at.x == edge,
            Some(Side::Up) => at.y == 0,
            Some(Side::Down) => at.y == edge,
            None => false,
        };
        let (first, second) = match (leaves_face(side_x), leaves_face(side_y)) {
            (true, true) => return None,
            // Cross the border inside the face first, so the map only turns on the last step.
            (true, false) => (side_y, side_x),
            _ => (side_x, side_y),
        };
        let mut found = (at, x, y);
        for side in [first, second].into_iter().flatten() {
            let (at, x, y) = found;
            let Crossing {
                to,
                enters,
                reversed,
            } = self.cross(at, side);
            let (along, beyond) = match side {
                Side::Left => (y, -1 - x),
                Side::Right => (y, x - last - 1),
                Side::Up => (x, -1 - y),
                Side::Down => (x, y - last - 1),
            };
            let along = if reversed { last - along } else { along };
            found = match enters {
                Side::Left => (to, beyond, along),
                Side::Right => (to, last - beyond, along),
                Side::Up => (to, along, beyond),
                Side::Down => (to, along, last - beyond),
            };
        }
        Some(found)
    }

    /// The upper left corner of a tile, or `None` if this size does not have the region. `x` and
    /// `y` may lie outside the region. Past the end of the face, its grid is extended: up to 64
    /// tiles for 54 and 96 regions, 32 for 24 and 16 for 6. Further out the grid folds up. The real
    /// tiles there belong to another face.
    pub fn tile_corner(self, at: RegionId, x: i32, y: i32) -> Option<Place> {
        self.contains(at).then(|| self.corner_of(at, x, y))
    }

    /// The centre of a tile, with the same limits as [`Self::tile_corner`].
    pub fn tile_centre(self, at: RegionId, x: i32, y: i32) -> Option<Place> {
        self.contains(at).then(|| self.centre_of(at, x, y))
    }

    /// [`Self::tile_corner`] for a region that is known to exist.
    pub(crate) fn corner_of(self, at: RegionId, x: i32, y: i32) -> Place {
        let place = |region: u8, tile: i32| {
            2 * (i32::from(region) * REGION_SIZE as i32 + tile) - self.half_span()
        };
        Place {
            face: at.face,
            across: place(at.x, x),
            down: place(at.y, y),
        }
    }

    /// [`Self::tile_centre`] for a region that is known to exist.
    pub(crate) fn centre_of(self, at: RegionId, x: i32, y: i32) -> Place {
        let corner = self.corner_of(at, x, y);
        Place {
            across: corner.across + 1,
            down: corner.down + 1,
            ..corner
        }
    }

    /// Moves a place past the end of its face to the face it really lies on, to about a
    /// half tile.
    pub(crate) fn fold(self, place: Place) -> Place {
        let span = self.half_span();
        if place.across.abs() <= span && place.down.abs() <= span {
            return place;
        }
        let (face, [out, right, down]) = face_towards(self.point(place));
        // The furthest place whose angle is no more than the one wanted.
        let find = |part: i64| {
            let (mut low, mut high) = (-span, span);
            while low < high {
                let middle = low + (high - low + 1) / 2;
                if self.is_past(out, part, middle) {
                    low = middle;
                } else {
                    high = middle - 1;
                }
            }
            low
        };
        Place {
            face,
            across: find(right),
            down: find(down),
        }
    }

    /// The region under a point near the globe.
    pub(crate) fn region_under(self, point: [i64; 3]) -> RegionId {
        let (face, [out, right, down]) = face_towards(point);
        let width = 2 * REGION_SIZE as i32;
        // Counts the borders between regions that the point is past.
        let find = |part: i64| {
            (1..self.regions_per_edge())
                .filter(|&border| {
                    self.is_past(out, part, i32::from(border) * width - self.half_span())
                })
                .count() as u8
        };
        RegionId {
            face,
            x: find(right),
            y: find(down),
        }
    }

    /// Whether a point is at least `half_tiles` from the middle of its face, along the axis of
    /// `part`. `out` is how far out it lies.
    fn is_past(self, out: i64, part: i64, half_tiles: i32) -> bool {
        let (sin, cos) = sin_cos_quarter(i64::from(half_tiles), 2 * i64::from(self.half_span()));
        sin * out <= cos * part
    }

    /// The direction from the planet's centre, not yet of length one. Equal steps on the face are
    /// equal angles, which keeps tiles close to one size.
    pub(crate) fn cube(self, place: Place) -> [i64; 3] {
        let whole = 2 * i64::from(self.half_span());
        let (sin_a, cos_a) = sin_cos_quarter(i64::from(place.across), whole);
        let (sin_d, cos_d) = sin_cos_quarter(i64::from(place.down), whole);
        let parts = [
            (cos_a * cos_d) >> 30,
            (sin_a * cos_d) >> 30,
            (sin_d * cos_a) >> 30,
        ];
        let axes = FACES[usize::from(place.face)];
        [0, 1, 2].map(|i| (0..3).map(|j| axes[j][i] * parts[j]).sum())
    }

    /// The place as a point on the sphere, in [`UNITS_PER_TILE`]. The land is made from this.
    pub(crate) fn point(self, place: Place) -> [i64; 3] {
        let v = self.cube(place);
        let length = (v.iter().map(|part| part * part).sum::<i64>() as u64).isqrt() as i64;
        v.map(|part| part * self.radius() / length)
    }
}

/// The face that a point lies over, and the point's parts along that face's three axes.
fn face_towards(point: [i64; 3]) -> (u8, [i64; 3]) {
    let dot = |axis: [i64; 3]| (0..3).map(|i| axis[i] * point[i]).sum::<i64>();
    let face = (0..FACES.len())
        .max_by_key(|&face| dot(FACES[face][0]))
        .expect("a cube has faces");
    (face as u8, FACES[face].map(dot))
}
