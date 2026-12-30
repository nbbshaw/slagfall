use crate::REGION_SIZE;
use crate::math::{Layer, NOISE_MAX, ONE30, mix, sin_cos_quarter};

/// Positions on the sphere are counted in this many units to a tile.
const UNITS: i64 = 256;

/// Molten seas lie at this height everywhere.
pub const SEA_LEVEL: i64 = -1100;

/// One region: a square on one of the cube's six faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RegionPos {
    pub face: u8,
    pub x: u16,
    pub y: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Up,
    Down,
}

/// What the surface is made of. The first three match crates/planet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Ground {
    Dust = 0,
    Rock = 1,
    OldSlag = 2,
    Glass = 3,
    MoltenSlag = 4,
    Fungus = 5,
    Ice = 6,
    Ruin = 7,
}

/// The seven region types in the design brief.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    GlassDesert = 0,
    SlagSea = 1,
    FungusForest = 2,
    PolarIce = 3,
    Canyon = 4,
    Megastructure = 5,
    Caves = 6,
}

impl Kind {
    pub const ALL: [Kind; 7] = [
        Kind::GlassDesert,
        Kind::SlagSea,
        Kind::FungusForest,
        Kind::PolarIce,
        Kind::Canyon,
        Kind::Megastructure,
        Kind::Caves,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::GlassDesert => "Glass desert",
            Kind::SlagSea => "Slag sea",
            Kind::FungusForest => "Fungus forest",
            Kind::PolarIce => "Polar ice",
            Kind::Canyon => "Sheltered canyon",
            Kind::Megastructure => "Ruined megastructure",
            Kind::Caves => "Caves",
        }
    }
}

/// The land at one point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample {
    pub height: i32,
    pub kind: Kind,
}

/// Each face as three axes: outwards, right and down. Right cross down points inwards, as on
/// a map seen from above. Faces 4 and 5 hold the poles.
const FACES: [[[i64; 3]; 3]; 6] = [
    [[0, 0, 1], [1, 0, 0], [0, -1, 0]],
    [[1, 0, 0], [0, 0, -1], [0, -1, 0]],
    [[0, 0, -1], [-1, 0, 0], [0, -1, 0]],
    [[-1, 0, 0], [0, 0, 1], [0, -1, 0]],
    [[0, 1, 0], [1, 0, 0], [0, 0, 1]],
    [[0, -1, 0], [1, 0, 0], [0, 0, -1]],
];

#[derive(Clone, Debug)]
pub struct Planet {
    size: u16,
    radius: i64,
    /// Shifts the edge of the ice. Hotter planets have smaller caps.
    ice_edge: i64,
    /// The axis that the shattered moon circles.
    orbit: [i64; 3],
    hills: Layer,
    bumps: Layer,
    ravines: Layer,
    elevation: Layer,
    cracks: Layer,
    climate: Layer,
    damp: Layer,
    ruins: Layer,
    hollow: Layer,
    pits: Layer,
    blocks: Layer,
    islands: Layer,
}

/// 0 below `from`, [`NOISE_MAX`] above `to`, and a straight line between.
fn ramp(value: i64, from: i64, to: i64) -> i64 {
    ((value - from) * NOISE_MAX / (to - from)).clamp(0, NOISE_MAX)
}

const fn percent(p: i64) -> i64 {
    NOISE_MAX * p / 100
}

impl Planet {
    /// A planet with `size` regions along each edge of a cube face, so `6 * size * size` in all.
    pub fn new(seed: u64, size: u16) -> Self {
        assert!((1..=16).contains(&size));
        let tile = |tiles: i64| tiles * UNITS;
        // Bigger planets get broader provinces, so a type can span several regions.
        let broad = 72 + 14 * i64::from(size);
        let layer = |number, cell| Layer::new(seed, number, tile(cell));
        let heat = (mix(seed ^ 0xea7) % 13) as i64 - 6;
        // The moon's orbit leans by up to about 35 degrees.
        let lean = (mix(seed ^ 0x0b17) % 40) as i64;
        let (sin, cos) = sin_cos_quarter(lean, 100);
        Self {
            size,
            // A quarter of the way round is one face: 64 * size tiles.
            radius: i64::from(size) * REGION_SIZE as i64 * UNITS * 2 * 1_000_000 / 3_141_593,
            ice_edge: percent(86 + heat),
            orbit: [sin, cos, 0],
            hills: layer(1, 32),
            bumps: layer(2, 8),
            ravines: layer(3, 36),
            elevation: layer(4, broad),
            cracks: layer(5, broad * 5 / 4),
            climate: layer(6, broad / 2),
            damp: layer(7, broad),
            ruins: layer(8, broad),
            hollow: layer(9, broad),
            pits: layer(10, 12),
            blocks: layer(11, 7),
            islands: layer(12, 24),
        }
    }

    pub fn size(&self) -> u16 {
        self.size
    }

    /// The radius in tiles, for drawing.
    pub fn radius_tiles(&self) -> f64 {
        self.radius as f64 / UNITS as f64
    }

    pub fn regions(&self) -> impl Iterator<Item = RegionPos> {
        let size = self.size;
        (0..6).flat_map(move |face| {
            (0..size).flat_map(move |y| (0..size).map(move |x| RegionPos { face, x, y }))
        })
    }

    /// Half tiles along one edge of a face, on each side of its centre.
    pub fn half_span(&self) -> i64 {
        i64::from(self.size) * REGION_SIZE as i64
    }

    /// The direction from the planet's centre to a place on a face, not yet of length one.
    /// `across` and `down` count half tiles from the middle of the face. Odd numbers are tile
    /// centres and even numbers are tile corners. Values may run past the edge of the face, up
    /// to twice [`Self::half_span`], and the land carries on smoothly.
    fn cube(&self, face: u8, across: i64, down: i64) -> [i64; 3] {
        let whole = 2 * self.half_span();
        let (sa, ca) = sin_cos_quarter(across, whole);
        let (sd, cd) = sin_cos_quarter(down, whole);
        let parts = [(ca * cd) >> 30, (sa * cd) >> 30, (sd * ca) >> 30];
        [0, 1, 2].map(|i| (0..3).map(|j| FACES[face as usize][j][i] * parts[j]).sum())
    }

    /// The same place as a point on the sphere, in units of 1/256 tile.
    pub fn point(&self, face: u8, across: i64, down: i64) -> [i64; 3] {
        let v = self.cube(face, across, down);
        let length = (v.iter().map(|c| c * c).sum::<i64>() as u64).isqrt() as i64;
        v.map(|c| c * self.radius / length)
    }

    /// The direction as decimals of length one. For drawing only.
    pub fn direction(&self, face: u8, across: i64, down: i64) -> [f64; 3] {
        let v = self.cube(face, across, down).map(|c| c as f64);
        let length = v.iter().map(|c| c * c).sum::<f64>().sqrt();
        v.map(|c| c / length)
    }

    /// The region under a direction. For taps only.
    pub fn region_at(&self, direction: [f64; 3]) -> RegionPos {
        let dot = |axis: [i64; 3]| (0..3).map(|i| axis[i] as f64 * direction[i]).sum::<f64>();
        let face = (0..6)
            .max_by(|&a, &b| dot(FACES[a][0]).total_cmp(&dot(FACES[b][0])))
            .unwrap_or(0);
        let [out, right, down] = FACES[face].map(dot);
        let place = |part: f64| {
            let turn = part.atan2(out) / std::f64::consts::FRAC_PI_2 + 0.5;
            ((turn * f64::from(self.size)) as i64).clamp(0, i64::from(self.size) - 1) as u16
        };
        RegionPos {
            face: face as u8,
            x: place(right),
            y: place(down),
        }
    }

    /// The region across one edge. Also says which of its edges was crossed, and whether tiles
    /// along that edge are counted the other way there.
    pub fn neighbour(&self, at: RegionPos, side: Side) -> (RegionPos, Side, bool) {
        let last = self.size - 1;
        let inside = |x, y, entered| (RegionPos { x, y, ..at }, entered, false);
        match side {
            Side::Left if at.x > 0 => return inside(at.x - 1, at.y, Side::Right),
            Side::Right if at.x < last => return inside(at.x + 1, at.y, Side::Left),
            Side::Up if at.y > 0 => return inside(at.x, at.y - 1, Side::Down),
            Side::Down if at.y < last => return inside(at.x, at.y + 1, Side::Up),
            _ => {}
        }
        let [out, right, down] = FACES[at.face as usize];
        let flip = |v: [i64; 3]| v.map(|c| -c);
        let (towards, along, index) = match side {
            Side::Left => (flip(right), down, at.y),
            Side::Right => (right, down, at.y),
            Side::Up => (flip(down), right, at.x),
            Side::Down => (down, right, at.x),
        };
        let face = (0..6).find(|&f| FACES[f][0] == towards).unwrap_or(0);
        let [_, new_right, new_down] = FACES[face];
        // The edge we came over lies towards the old face's outward axis.
        let (entered, reversed) = if new_right == out {
            (Side::Right, new_down != along)
        } else if new_right == flip(out) {
            (Side::Left, new_down != along)
        } else if new_down == out {
            (Side::Down, new_right != along)
        } else {
            (Side::Up, new_right != along)
        };
        let index = if reversed { last - index } else { index };
        let (x, y) = match entered {
            Side::Left => (0, index),
            Side::Right => (last, index),
            Side::Up => (index, 0),
            Side::Down => (index, last),
        };
        (
            RegionPos {
                face: face as u8,
                x,
                y,
            },
            entered,
            reversed,
        )
    }

    /// Half-tile coordinates of a tile, which may lie outside the region.
    pub fn tile_centre(&self, at: RegionPos, x: i64, y: i64) -> (i64, i64) {
        let place = |region: u16, tile: i64| {
            2 * (i64::from(region) * REGION_SIZE as i64 + tile) + 1 - self.half_span()
        };
        (place(at.x, x), place(at.y, y))
    }

    /// The tile that really lies at a place up to one region outside this one, following the
    /// turn onto the next face. `None` beyond a cube corner, where only three regions meet.
    pub fn tile_beyond(&self, at: RegionPos, x: i64, y: i64) -> Option<(RegionPos, i64, i64)> {
        let last = REGION_SIZE as i64 - 1;
        let step = |at: RegionPos, x: i64, y: i64, side: Side| {
            let (next, entered, reversed) = self.neighbour(at, side);
            let (along, beyond) = match side {
                Side::Left => (y, -1 - x),
                Side::Right => (y, x - last - 1),
                Side::Up => (x, -1 - y),
                Side::Down => (x, y - last - 1),
            };
            // `along` can itself be outside when passing a region corner.
            let along = if reversed { last - along } else { along };
            match entered {
                Side::Left => (next, beyond, along),
                Side::Right => (next, last - beyond, along),
                Side::Up => (next, along, beyond),
                Side::Down => (next, along, last - beyond),
            }
        };
        let end = self.size - 1;
        let off_x = (x < 0 && at.x == 0) || (x > last && at.x == end);
        let off_y = (y < 0 && at.y == 0) || (y > last && at.y == end);
        if off_x && off_y {
            return None;
        }
        let (mut at, mut x, mut y) = (at, x, y);
        // Cross the inner border first, so the along-edge place is inside by the time we turn.
        for _ in 0..2 {
            let side_x = if x < 0 {
                Some(Side::Left)
            } else if x > last {
                Some(Side::Right)
            } else {
                None
            };
            let side_y = if y < 0 {
                Some(Side::Up)
            } else if y > last {
                Some(Side::Down)
            } else {
                None
            };
            let turns_x = (x < 0 && at.x == 0) || (x > last && at.x == end);
            let side = if turns_x {
                side_y.or(side_x)
            } else {
                side_x.or(side_y)
            };
            match side {
                Some(side) => (at, x, y) = step(at, x, y, side),
                None => break,
            }
        }
        Some((at, x, y))
    }

    pub fn sample(&self, face: u8, across: i64, down: i64) -> Sample {
        self.sample_point(self.point(face, across, down))
    }

    fn sample_point(&self, p: [i64; 3]) -> Sample {
        // Closeness to the pole and to the moon's path, from 0 to NOISE_MAX.
        let polar = p[1].abs() * NOISE_MAX / self.radius;
        let off_path = (0..3)
            .map(|i| self.orbit[i] * p[i] / ONE30)
            .sum::<i64>()
            .abs();
        let under_moon = ramp(off_path * NOISE_MAX / self.radius, percent(45), 0);

        let cold = polar + self.climate.at(p) / 8;
        let ice = ramp(cold, self.ice_edge - percent(4), self.ice_edge);
        let thaw = NOISE_MAX - ice;

        // Debris digs basins under the moon's path, and the lowest fill with molten slag.
        let broad = self.elevation.at(p) * 2600 / NOISE_MAX - under_moon * 900 / NOISE_MAX;
        let crack = self.cracks.at(p).abs();
        let canyon = ramp(crack, percent(11), percent(5));
        // The crust stands high along the cracks, so canyons have something to cut into.
        let uplift = ramp(crack, percent(24), percent(6)) * 1700 / NOISE_MAX;
        let broad = broad + uplift;
        // Buildings stand clear of the ice and the cracks.
        let clear = thaw * (NOISE_MAX - canyon) / NOISE_MAX;
        let ruin = ramp(self.ruins.at(p), percent(22), percent(30)) * clear / NOISE_MAX;
        let hollow = ramp(self.hollow.at(p), percent(16), percent(24)) * clear / NOISE_MAX;
        let damp = self.damp.at(p);

        let hills = self.hills.at(p) * 1300 / NOISE_MAX;
        let bumps = self.bumps.at(p) * 180 / NOISE_MAX;
        // Ravines run everywhere, as in crates/planet, and cut deepest along the cracks.
        let ravine_width = NOISE_MAX / 6;
        let wall = (ravine_width - self.ravines.at(p).abs()).clamp(0, ravine_width * 2 / 3);
        let depth = 700 + 1500 * canyon / NOISE_MAX;
        let ravine = wall * depth / (ravine_width * 2 / 3);

        // One gorge runs unbroken down the middle of each crack.
        let gorge = ramp(crack, percent(3), percent(1)) * 2200 / NOISE_MAX;

        let mut height = broad + hills + bumps - ravine.max(gorge);
        if hollow > 0 {
            let pit = ramp(self.pits.at(p), percent(30), percent(50));
            height -= pit * 900 / NOISE_MAX * hollow / NOISE_MAX;
        }
        if ruin > 0 {
            // Slabs of old building on a levelled site.
            let slab = self.blocks.block(p).max(0) * 900 / NOISE_MAX;
            let site = broad + hills / 4 + slab;
            height += (site - height) * ruin / NOISE_MAX;
        }
        // Rafts of crust float in every sea, so there is always somewhere to land.
        let raft = SEA_LEVEL - 500 + ramp(self.islands.at(p), 0, percent(45)) * 900 / NOISE_MAX;
        height = height.max(raft + bumps);
        // Ice fills low ground, so no molten sea reaches the poles.
        let floor = SEA_LEVEL + 300 + bumps;
        height += (height.max(floor) - height) * ice / NOISE_MAX;

        let kind = if ice > NOISE_MAX / 2 {
            Kind::PolarIce
        } else if height <= SEA_LEVEL && thaw > 0 && canyon < NOISE_MAX / 2 {
            Kind::SlagSea
        } else if canyon > 0 {
            Kind::Canyon
        } else if ruin > NOISE_MAX / 2 {
            Kind::Megastructure
        } else if hollow > NOISE_MAX / 2 {
            Kind::Caves
        } else if damp > 0 {
            Kind::FungusForest
        } else {
            Kind::GlassDesert
        };
        Sample {
            height: height.max(SEA_LEVEL) as i32,
            kind,
        }
    }

    /// The most common kind of land in a region, judged at 64 evenly spread tiles.
    pub fn kind(&self, at: RegionPos) -> Kind {
        self.kind_share(at).0
    }

    /// The region's kind, and how many of the 64 tiles tried are of that kind.
    pub fn kind_share(&self, at: RegionPos) -> (Kind, u32) {
        let mut counts = [0_u32; 7];
        for index in 0..64 {
            let (across, down) = self.tile_centre(at, index % 8 * 8 + 4, index / 8 * 8 + 4);
            counts[self.sample(at.face, across, down).kind as usize] += 1;
        }
        // The first of equals wins, so ties are settled the same way everywhere.
        Kind::ALL
            .into_iter()
            .map(|kind| (kind, counts[kind as usize]))
            .reduce(|best, next| if next.1 > best.1 { next } else { best })
            .unwrap_or((Kind::GlassDesert, 0))
    }
}
