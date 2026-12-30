//! The land of a whole planet: each region's own kind of land, mixed at the edges.
//!
//! What lies at a place depends only on the planet and the place, never on which region asked.
//! That is what makes neighbouring regions line up, and the globe match the local maps.

use std::sync::OnceLock;

use crate::land::{LOWEST, Lands, Spot};
use crate::noise::{NOISE_MAX, SphereNoise, UNITS_PER_TILE};
use crate::region::TileShape;
use crate::{Ground, Place, Planet, PlanetSize, REGION_SIZE, RegionId, RegionKind, Side};

/// The height of a neighbour's land is mixed in up to this many tiles from an edge.
const BLEND_REACH: i32 = 8;

/// Only tiles this close to an edge can be of a neighbour's kind.
pub const MIXED_EDGE: usize = 8;

/// A region that would lose more than a quarter of its tiles keeps all but this many from an
/// edge, which is less than a quarter.
const STRICT_EDGE: i32 = 4;

/// Land must stand this far above a neighbour's level before the neighbour may spread onto it.
const CLEARANCE: i64 = 200;

const WHOLE: i64 = 1 << 16;

/// How far the border between two kinds wanders in each direction, in tiles.
const WANDER: i64 = 5;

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
    /// Pushes places aside in three directions, so that borders between kinds are not straight.
    wander: [SphereNoise; 3],
    /// Whether each region keeps to [`STRICT_EDGE`], worked out when first needed.
    strict: Vec<OnceLock<bool>>,
}

impl<'a> Surface<'a> {
    pub(crate) fn new(planet: &'a Planet) -> Self {
        Self {
            planet,
            lands: Lands::new(planet.seed()),
            wander: [10, 11, 12].map(|layer| SphereNoise::new(planet.seed(), layer, 20)),
            strict: vec![OnceLock::new(); planet.size().region_count()],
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
        let (at, near) = nearest_edges(size, size.fold(place));
        let from_edge = near[0].1.min(near[1].1) / 2;
        let spot = self.lands.spot(
            point,
            size.index(at).expect("the region is on the planet"),
            near.map(|(side, away)| match side {
                Side::Left | Side::Up => away - REGION_SIZE as i32,
                Side::Right | Side::Down => REGION_SIZE as i32 - away,
            }),
        );

        let mut shares = [(at, WHOLE); 4];
        let count = share_out(size, at, near, &mut shares);
        let shares = &shares[..count];
        // Exactly on an edge, every region there must choose the same kind, whichever one asks.
        let owner = if near[0].1.min(near[1].1) == 0 {
            let most = shares.iter().map(|share| share.1).max();
            let equal = shares.iter().filter(|share| Some(share.1) == most);
            equal.map(|share| share.0).min().unwrap_or(at)
        } else {
            at
        };
        let mut kind = self.kind_of(owner);
        let mixes = shares
            .iter()
            .any(|&(region, _)| self.kind_of(region) != kind);
        if mixes && from_edge < MIXED_EDGE as i32 {
            let wanted = self.kind_of(self.wander_from(point));
            // A sea does not spill onto land below it, where it would stand up like a wall.
            let spills = self.lands.of(wanted).level().is_some_and(|level| {
                kind != wanted && self.lands.of(kind).height(&spot) < level + CLEARANCE
            });
            if wanted != kind && !spills && (from_edge < STRICT_EDGE || !self.is_strict(owner)) {
                kind = wanted;
            }
        }
        Look {
            height: self.mixed_height(kind, &spot, shares) as i32,
            kind,
        }
    }

    /// The height of a tile of this kind, from the regions that share the land there.
    fn mixed_height(&self, kind: RegionKind, spot: &Spot, shares: &[(RegionId, i64)]) -> i64 {
        let level_of = |region| self.lands.of(self.kind_of(region)).level();
        let (mut level, mut filled) = (None, 0);
        for &(region, share) in shares {
            if let Some(found) = level_of(region) {
                level = Some(found);
                filled += share;
            }
        }

        let (mut height, mut total) = (0, 0);
        for &(region, share) in shares {
            let other = self.kind_of(region);
            let mut part = self.lands.of(other).height(spot);
            if let Some(level) = level {
                if other != kind && level_of(region).is_some() {
                    // Without this, land beside a shore would sink towards the sea bed.
                    part = part.max(level);
                } else if level_of(region).is_none() {
                    // It climbs from the lowest land there is, so that nothing jumps where
                    // the mixing starts.
                    let below = (level - LOWEST) * (WHOLE - 2 * filled).max(0) / WHOLE;
                    part = part.max(level - below);
                }
            }
            height += share * part;
            total += share;
        }
        let height = height / total;
        // Filling after the mix lets the shore follow the shape of the land.
        self.lands
            .of(kind)
            .level()
            .map_or(height, |level| height.max(level))
    }

    fn kind_of(&self, at: RegionId) -> RegionKind {
        self.planet.kind(at).expect("the region is on the planet")
    }

    /// The region that the borders' wandering gives a point to.
    fn wander_from(&self, point: [i64; 3]) -> RegionId {
        let aside = [0, 1, 2].map(|axis| {
            // Doubled, because noise seldom comes near its limits.
            let noise = (2 * self.wander[axis].at(point)).clamp(-NOISE_MAX, NOISE_MAX);
            point[axis] + noise * WANDER * UNITS_PER_TILE / NOISE_MAX
        });
        self.size().region_under(aside)
    }

    /// Whether a region would lose more than a quarter of its tiles to other kinds.
    fn is_strict(&self, at: RegionId) -> bool {
        let index = self.size().index(at).expect("the region is on the planet");
        *self.strict[index].get_or_init(|| {
            let last = REGION_SIZE as i32 - 1;
            let kind = self.kind_of(at);
            let lost = (0..=last)
                .flat_map(|y| (0..=last).map(move |x| (x, y)))
                .filter(|&(x, y)| x.min(y).min(last - x).min(last - y) < MIXED_EDGE as i32)
                .filter(|&(x, y)| {
                    let point = self.size().point(self.size().centre_of(at, x, y));
                    self.kind_of(self.wander_from(point)) != kind
                })
                .count();
            lost * 4 > REGION_SIZE * REGION_SIZE
        })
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

/// The part of the land that comes from over an edge which is `away` half tiles off. It is half on
/// the edge itself, and eases to nothing at the end of the reach.
fn over_edge(away: i32) -> i64 {
    let reach = i64::from(2 * BLEND_REACH);
    let part = (reach - i64::from(away)).max(0) * WHOLE / (2 * reach);
    part * part / WHOLE * (3 * WHOLE - 2 * part) / WHOLE
}

/// Splits the land at a place between the regions around it, and returns how many share it.
fn share_out(
    size: PlanetSize,
    at: RegionId,
    [across, down]: [(Side, i32); 2],
    shares: &mut [(RegionId, i64); 4],
) -> usize {
    let (x, y) = (over_edge(across.1), over_edge(down.1));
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

#[cfg(test)]
mod tests {
    use super::*;

    fn own_tiles(surface: &Surface, at: RegionId) -> usize {
        let last = REGION_SIZE as i32 - 1;
        (0..=last)
            .flat_map(|y| (0..=last).map(move |x| (x, y)))
            .map(|(x, y)| surface.at(surface.size().centre_of(at, x, y)).kind)
            .filter(|&kind| Some(kind) == surface.planet.kind(at))
            .count()
    }

    /// Few regions need the strict rule. This one does.
    #[test]
    fn a_region_that_would_lose_too_much_turns_strict() {
        let planet = Planet::new(868, PlanetSize::Tiny);
        let at = RegionId {
            face: 0,
            x: 0,
            y: 0,
        };
        let three_quarters = REGION_SIZE * REGION_SIZE * 3 / 4;
        let mut loose = planet.surface();
        loose.strict = vec![OnceLock::from(false); planet.size().region_count()];
        assert!(own_tiles(&loose, at) < three_quarters);
        assert!(own_tiles(&planet.surface(), at) >= three_quarters);
    }

    #[test]
    fn a_strict_region_keeps_three_quarters() {
        let planet = Planet::new(1, PlanetSize::Tiny);
        let surface = planet.surface();
        let mut strict = planet.surface();
        strict.strict = vec![OnceLock::from(true); planet.size().region_count()];
        let mut changed = 0;
        for at in planet.size().regions() {
            let kept = own_tiles(&strict, at);
            assert!(kept * 4 >= 3 * REGION_SIZE * REGION_SIZE);
            changed += usize::from(kept > own_tiles(&surface, at));
        }
        assert!(changed > 0);
    }
}
