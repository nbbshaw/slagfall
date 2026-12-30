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
/// `x` runs right and `y` runs down on the region's own map. Faces 4 and 5 hold the poles.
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
    Left = 0,
    Right = 1,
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

/// Each face as three axes: outwards, right and down.
const FACES: [[[i64; 3]; 3]; 6] = [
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

    /// The region across one edge. A region that this size does not have gives a meaningless
    /// answer, so check with [`Self::contains`] first.
    pub fn neighbour(self, at: RegionId, side: Side) -> Crossing {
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
                let to = self.neighbour(at, side).to;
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

    /// The radius of the globe in tiles, for drawing. A quarter of the way round is one face.
    pub fn radius_in_tiles(self) -> f64 {
        self.radius() as f64 / UNITS_PER_TILE as f64
    }

    /// The radius in the units of [`Self::point`].
    pub(crate) fn radius(self) -> i64 {
        i64::from(self.half_span()) * UNITS_PER_TILE * 2 * 1_000_000 / 3_141_593
    }

    /// The upper left corner of a tile. `x` and `y` may lie outside the region but not past the
    /// end of its face.
    pub fn tile_corner(self, at: RegionId, x: i32, y: i32) -> Place {
        let place = |region: u8, tile: i32| {
            2 * (i32::from(region) * REGION_SIZE as i32 + tile) - self.half_span()
        };
        Place {
            face: at.face,
            across: place(at.x, x),
            down: place(at.y, y),
        }
    }

    /// The centre of a tile, with the same limits as [`Self::tile_corner`].
    pub fn tile_centre(self, at: RegionId, x: i32, y: i32) -> Place {
        let corner = self.tile_corner(at, x, y);
        Place {
            across: corner.across + 1,
            down: corner.down + 1,
            ..corner
        }
    }

    /// The direction from the planet's centre, not yet of length one. Equal steps on the face are
    /// equal angles, which keeps tiles close to one size.
    fn cube(self, place: Place) -> [i64; 3] {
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

    /// The direction from the planet's centre, of length one. The globe turns around `y`. For
    /// drawing only, because decimals can differ between platforms.
    pub fn direction(self, place: Place) -> [f64; 3] {
        let v = self.cube(place).map(|part| part as f64);
        let length = v.iter().map(|part| part * part).sum::<f64>().sqrt();
        v.map(|part| part / length)
    }

    /// The region under a direction from the planet's centre. For taps only, because decimals can
    /// differ between platforms.
    pub fn region_towards(self, direction: [f64; 3]) -> RegionId {
        let dot = |axis: [i64; 3]| (0..3).map(|i| axis[i] as f64 * direction[i]).sum::<f64>();
        let face = (0..FACES.len())
            .max_by(|&a, &b| dot(FACES[a][0]).total_cmp(&dot(FACES[b][0])))
            .expect("a cube has faces");
        let [out, right, down] = FACES[face].map(dot);
        let edge = self.regions_per_edge();
        let place = |part: f64| {
            let turn = part.atan2(out) / std::f64::consts::FRAC_PI_2 + 0.5;
            ((turn * f64::from(edge)) as u8).min(edge - 1)
        };
        RegionId {
            face: face as u8,
            x: place(right),
            y: place(down),
        }
    }
}
