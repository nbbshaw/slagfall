//! The land of a whole planet: each region's own kind of land, mixed at the edges.
//!
//! What lies at a place depends only on the planet and the place, never on which region asked.
//! That is what makes neighbouring regions line up, and the globe match the local maps.

use crate::land::Lands;
use crate::noise::{NOISE_MAX, SphereNoise};
use crate::region::TileShape;
use crate::{Ground, Place, Planet, PlanetSize, REGION_SIZE, RegionId, RegionKind, Side};

/// The height of a neighbour's land is mixed in up to this many tiles from an edge.
pub(crate) const BLEND_REACH: i32 = 8;

/// Only tiles this close to an edge can be of the neighbour's kind. So at least three quarters
/// of every region is its own kind.
pub const MIXED_EDGE: usize = 4;

const WHOLE: i64 = 1 << 16;

/// How strongly noise moves the border between two kinds, in tenths. More than 7 would break the
/// promise of [`MIXED_EDGE`].
const WANDER: i64 = 7;

/// What lies at one place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// In the same units as [`crate::Tile::height`].
    pub height: i32,
    pub kind: RegionKind,
}

/// The land of a planet, ready to be asked about any place on it.
pub struct Surface<'a> {
    planet: &'a Planet,
    lands: Lands,
    /// Moves the border of each region, in the order of [`PlanetSize::index`].
    borders: Vec<SphereNoise>,
}

impl<'a> Surface<'a> {
    pub(crate) fn new(planet: &'a Planet) -> Self {
        let borders = (0..planet.size().region_count() as u64)
            .map(|index| SphereNoise::new(planet.seed(), 1000 + index, 16))
            .collect();
        Self {
            planet,
            lands: Lands::new(planet.seed()),
            borders,
        }
    }

    pub fn size(&self) -> PlanetSize {
        self.planet.size()
    }

    pub(crate) fn is_firm(&self, kind: RegionKind, height: i32) -> bool {
        self.lands.of(kind).is_firm(height)
    }

    pub(crate) fn ground(&self, kind: RegionKind, shape: TileShape) -> Ground {
        self.lands.of(kind).ground(shape)
    }

    /// What lies at a place. It may be past the end of its face, as far as
    /// [`PlanetSize::tile_corner`] allows.
    pub fn at(&self, place: Place) -> Look {
        let size = self.size();
        let point = size.point(place);
        let place = size.fold(place);
        let (at, near) = nearest_edges(size, place);
        let inside = near.iter().map(|&(_, away)| away).min().unwrap_or(0) / 2 - BLEND_REACH;
        let spot = self.lands.spot(point, inside.max(0));

        // How much of the land here belongs to each region that is close enough.
        let mut shares = [(at, WHOLE); 4];
        let count = share_out(size, at, near, &mut shares);
        let mut total = 0;
        let mut height = 0;
        let mut best = (0, at);
        for &(region, share) in &shares[..count] {
            let index = size.index(region).expect("the place is on the planet");
            let share = if count == 1 {
                share
            } else {
                // Doubled, because noise seldom comes near its limits.
                let noise = (2 * self.borders[index].at(point)).clamp(-NOISE_MAX, NOISE_MAX);
                let wander = noise * WANDER / 10;
                share * (NOISE_MAX + wander) / NOISE_MAX
            };
            total += share;
            height += share * self.lands.of(self.planet.kinds()[index]).height(&spot);
            // The lowest region wins a tie, so both sides of a border agree.
            if share > best.0 || (share == best.0 && region < best.1) {
                best = (share, region);
            }
        }
        let index = size.index(best.1).expect("the place is on the planet");
        Look {
            height: (height / total) as i32,
            kind: self.planet.kinds()[index],
        }
    }
}

/// The region a place is in, and its nearest edge each way with the half tiles to it.
fn nearest_edges(size: PlanetSize, place: Place) -> (RegionId, [(Side, i32); 2]) {
    let width = 2 * REGION_SIZE as i32;
    let split = |part: i32, low: Side, high: Side| {
        let from_edge = part + size.half_span();
        let region = (from_edge / width).clamp(0, i32::from(size.regions_per_edge()) - 1);
        let inside = from_edge - region * width;
        let nearest = if inside * 2 < width {
            (low, inside)
        } else {
            (high, width - inside)
        };
        (region as u8, nearest)
    };
    let (x, across) = split(place.across, Side::Left, Side::Right);
    let (y, down) = split(place.down, Side::Up, Side::Down);
    let at = RegionId {
        face: place.face,
        x,
        y,
    };
    (at, [across, down])
}

/// Splits the land at a place between the regions around it, and returns how many share it.
fn share_out(
    size: PlanetSize,
    at: RegionId,
    [across, down]: [(Side, i32); 2],
    shares: &mut [(RegionId, i64); 4],
) -> usize {
    // Half on the edge itself, easing to nothing at the end of the reach.
    let over = |away: i32| {
        let reach = i64::from(2 * BLEND_REACH);
        let part = (reach - i64::from(away)).max(0) * WHOLE / (2 * reach);
        part * part / WHOLE * (3 * WHOLE - 2 * part) / WHOLE
    };
    let (x, y) = (over(across.1), over(down.1));
    let next_x = size.cross(at, across.0).to;
    let next_y = size.cross(at, down.0).to;
    let mut parts = [
        (WHOLE - x) * (WHOLE - y) / WHOLE,
        x * (WHOLE - y) / WHOLE,
        (WHOLE - x) * y / WHOLE,
        x * y / WHOLE,
    ];
    let mut opposite = at;
    if parts[3] > 0 {
        // Go over the border inside this face first, because the map turns on the other one.
        opposite = if next_x.face == at.face {
            size.cross(next_x, down.0).to
        } else if next_y.face == at.face {
            size.cross(next_y, across.0).to
        } else {
            // Only three regions meet at a corner of the cube, so they share the fourth part.
            let third = parts[3] / 3;
            for part in &mut parts[..3] {
                *part += third;
            }
            parts[3] = 0;
            at
        };
    }
    let mut count = 0;
    for share in [at, next_x, next_y, opposite].into_iter().zip(parts) {
        if share.1 > 0 {
            shares[count] = share;
            count += 1;
        }
    }
    count
}
