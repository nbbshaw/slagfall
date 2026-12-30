//! One planet: its heat, its spin, who lives there and what each region is.

use crate::noise::{NOISE_MAX, SphereNoise, mix, sin_cos_quarter};
use crate::{PlanetSize, REGION_SIZE, Region, RegionId, Surface};

/// The seven kinds of region. The numbers are part of the format, so only add new ones at the
/// end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum RegionKind {
    GlassDesert = 0,
    SlagSea = 1,
    FungusForest = 2,
    PolarIce = 3,
    Canyon = 4,
    Megastructure = 5,
    /// Reserved. No planet has caves yet, because they need a second layer of land.
    Caves = 6,
}

impl RegionKind {
    /// Every kind that a planet can have today.
    pub const ALL: [Self; 6] = [
        Self::GlassDesert,
        Self::SlagSea,
        Self::FungusForest,
        Self::PolarIce,
        Self::Canyon,
        Self::Megastructure,
    ];

    /// The first landing is on one of these if it can be. The others change under the crews'
    /// feet, or need rules that a new player has not met.
    fn is_gentle(self) -> bool {
        matches!(self, Self::GlassDesert | Self::Canyon | Self::Megastructure)
    }
}

/// Who holds land on a planet. The numbers are part of the format, so only add new ones at the
/// end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Opponent {
    Machines = 0,
    Wilds = 1,
}

/// Heat and spin each run from 0 up to this.
pub const LEVEL_MAX: u8 = 4;

/// The first landing is at most this many borders from polar ice, because colonies need water.
pub const ICE_REACH: u32 = 3;

/// A whole planet, made from a seed and a size. It never changes once made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Planet {
    seed: u64,
    size: PlanetSize,
    heat: u8,
    spin: u8,
    opponents: Vec<Opponent>,
    kinds: Vec<RegionKind>,
    landing_region: RegionId,
}

impl Planet {
    pub fn new(seed: u64, size: PlanetSize) -> Self {
        let mut draw = Draw::new(seed, size);
        let heat = draw.below(u64::from(LEVEL_MAX) + 1) as u8;
        let spin = draw.below(u64::from(LEVEL_MAX) + 1) as u8;
        // The opponents come before the regions, because some regions belong to one of them.
        let opponents = vec![Opponent::Machines, Opponent::Wilds];
        let kinds = choose_kinds(seed, size, heat, spin, &mut draw);
        let landing_region = choose_landing_region(size, &kinds, &mut draw);
        Self {
            seed,
            size,
            heat,
            spin,
            opponents,
            kinds,
            landing_region,
        }
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn size(&self) -> PlanetSize {
        self.size
    }

    /// 0 for the coldest planets, up to [`LEVEL_MAX`]. Hotter planets have less polar ice.
    pub fn heat(&self) -> u8 {
        self.heat
    }

    /// 0 for the slowest planets, up to [`LEVEL_MAX`]. The faster a planet turns, the more of it
    /// passes under the moon's debris, and the more slag seas it has.
    /// Do not show it on a planet without slag seas, where it changes nothing.
    pub fn spin(&self) -> u8 {
        self.spin
    }

    /// Everyone who holds land here at the start, lowest number first.
    pub fn opponents(&self) -> &[Opponent] {
        &self.opponents
    }

    /// What a region is, or `None` if this planet does not have it.
    pub fn kind(&self, at: RegionId) -> Option<RegionKind> {
        self.size.index(at).map(|index| self.kinds[index])
    }

    /// What every region is, in the order of [`PlanetSize::regions`].
    pub fn kinds(&self) -> &[RegionKind] {
        &self.kinds
    }

    /// Where every governor of this planet first lands.
    pub fn landing_region(&self) -> RegionId {
        self.landing_region
    }

    /// The land of one region, or `None` if this planet does not have it.
    pub fn region(&self, at: RegionId) -> Option<Region> {
        let kind = self.kind(at)?;
        Some(Region::on_globe(&self.surface(), at, kind))
    }

    /// The land seen from above, for drawing the globe. It is the same land as in the regions,
    /// before their landing sites are levelled.
    pub fn surface(&self) -> Surface<'_> {
        Surface::new(self)
    }

    /// A number that differs if anything here differs, for comparing platforms. It does not cover
    /// the land inside the regions.
    pub fn checksum(&self) -> u64 {
        let RegionId { face, x, y } = self.landing_region;
        let facts = [self.size as u8, self.heat, self.spin, face, x, y];
        let opponents = self.opponents.iter().map(|&opponent| opponent as u8);
        let kinds = self.kinds.iter().map(|&kind| kind as u8);
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for byte in self
            .seed
            .to_le_bytes()
            .into_iter()
            .chain(facts)
            .chain(opponents)
            .chain(kinds)
        {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
        hash
    }
}

/// A list of random numbers that starts again for each planet.
struct Draw(u64);

impl Draw {
    fn new(seed: u64, size: PlanetSize) -> Self {
        Self(mix(mix(seed) ^ size as u64))
    }

    fn below(&mut self, end: u64) -> u64 {
        self.0 = mix(self.0);
        self.0 % end
    }
}

/// Gives every region a kind that suits its place, and always meets the targets for its size:
///
/// | Regions | Different kinds | Most of one kind |
/// | --- | --- | --- |
/// | 6 | 4 or 5 | 2 |
/// | 24 | 5 or 6 | 9 |
/// | 54 | every kind that can be made | 14 |
/// | 96 | every kind that can be made | 25 |
fn choose_kinds(
    seed: u64,
    size: PlanetSize,
    heat: u8,
    spin: u8,
    draw: &mut Draw,
) -> Vec<RegionKind> {
    let count = size.region_count();
    let middle = REGION_SIZE as i32 / 2;
    let points: Vec<_> = size
        .regions()
        .map(|at| size.point(size.tile_corner(at, middle, middle)))
        .collect();
    // Bigger planets have broader provinces.
    let cell = 40 + 20 * i64::from(size.regions_per_edge());
    let noise = |kind: RegionKind| SphereNoise::new(seed, 100 + kind as u64, cell);

    // The planet has ice and only some other kinds. One is gentle enough to land on.
    let mut others: Vec<_> = RegionKind::ALL
        .into_iter()
        .filter(|&kind| kind != RegionKind::PolarIce)
        .collect();
    let wanted = match size {
        PlanetSize::Tiny => 3 + draw.below(2) as usize,
        PlanetSize::Small => 4 + draw.below(2) as usize,
        PlanetSize::Medium | PlanetSize::Large => others.len(),
    };
    while others.len() > wanted {
        let out = draw.below(others.len() as u64) as usize;
        let gentle = others.iter().filter(|kind| kind.is_gentle()).count();
        if gentle > 1 || !others[out].is_gentle() {
            others.remove(out);
        }
    }

    let mut kinds = vec![None; count];
    let mut free = count;
    // Best score first. The place settles ties, so the order is the same everywhere.
    let mut take_best = |kind, wanted: usize, score: &dyn Fn([i64; 3]) -> i64| {
        let mut order: Vec<_> = (0..count).filter(|&i| kinds[i].is_none()).collect();
        order.sort_by_cached_key(|&index| (-score(points[index]), index));
        for &index in &order[..wanted] {
            kinds[index] = Some(kind);
        }
        free -= wanted;
    };

    // Ice takes the coldest places. The noise is too weak to move it away from the poles.
    let ice = match size {
        PlanetSize::Tiny => 1 + usize::from(heat < LEVEL_MAX / 2),
        // From a fifth of the planet down to a twelfth.
        _ => (count * (24 - 14 * usize::from(heat) / usize::from(LEVEL_MAX))).div_ceil(120),
    };
    let chill = noise(RegionKind::PolarIce);
    take_best(RegionKind::PolarIce, ice, &|point| {
        point[1].abs() * NOISE_MAX / size.radius() + chill.at(point) / 16
    });

    // Seas gather under the path of the moon's debris, which leans by up to about 35 degrees.
    let (lean_sin, lean_cos) = sin_cos_quarter(draw.below(40) as i64, 100);
    if let Some(index) = others.iter().position(|&kind| kind == RegionKind::SlagSea) {
        others.remove(index);
        let seas = match size {
            PlanetSize::Tiny => 1 + usize::from(spin > LEVEL_MAX / 2),
            // From a twelfth of the planet up to a quarter.
            _ => (count * (10 + 20 * usize::from(spin) / usize::from(LEVEL_MAX))).div_ceil(120),
        };
        let basins = noise(RegionKind::SlagSea);
        take_best(RegionKind::SlagSea, seas, &|point| {
            let off_path = ((lean_sin * point[0] + lean_cos * point[1]) >> 30).abs();
            basins.at(point) / 2 - off_path * NOISE_MAX / size.radius()
        });
    }

    // The other kinds share what is left. Each first gets its best place, then they fill up.
    let mut choices = Vec::new();
    for &kind in &others {
        let layer = noise(kind);
        for index in (0..count).filter(|&index| kinds[index].is_none()) {
            choices.push((-layer.at(points[index]), kind, index));
        }
    }
    choices.sort_unstable();
    let most = match size {
        PlanetSize::Tiny => 2,
        _ => (free * 5).div_ceil(others.len() * 4),
    };
    let mut used = [0; RegionKind::Caves as usize + 1];
    for limit in [1, most] {
        for &(_, kind, index) in &choices {
            if kinds[index].is_none() && used[kind as usize] < limit {
                kinds[index] = Some(kind);
                used[kind as usize] += 1;
            }
        }
    }
    kinds
        .into_iter()
        .map(|kind| kind.expect("the limits leave room for every region"))
        .collect()
}

/// Picks a gentle region near ice, or failing that any region beside or near ice.
fn choose_landing_region(size: PlanetSize, kinds: &[RegionKind], draw: &mut Draw) -> RegionId {
    let regions: Vec<_> = size.regions().collect();
    let with = |wanted: &dyn Fn(usize) -> bool| -> Vec<RegionId> {
        (0..regions.len())
            .filter(|&index| wanted(index))
            .map(|index| regions[index])
            .collect()
    };
    let ice = with(&|index| kinds[index] == RegionKind::PolarIce);
    let steps = size.steps_from(&ice);
    let near = |index: usize| (1..=ICE_REACH).contains(&steps[index]);
    let mut sites = with(&|index| near(index) && kinds[index].is_gentle());
    if sites.is_empty() {
        sites = with(&near);
    }
    sites[draw.below(sites.len() as u64) as usize]
}
