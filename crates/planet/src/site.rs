//! Sites: the places on the land worth going to, such as metal in the ground.

use crate::noise::mix;
use crate::{Ground, MIXED_EDGE, REGION_SIZE, Region, RegionKind, TilePos};

/// Deposits leave this many tiles around the middle of the landing pad free.
const PAD_ROOM: i32 = 5;

/// Machines stay this far from the middle of the landing pad, and this far from each other.
const MACHINES_FROM_PAD: i32 = 12;
const MACHINES_APART: i32 = 10;

/// The factory is the main site. Finding it ends the scouting, so crews at the pad must not see it.
const FACTORY_FROM_PAD: i32 = 16;

/// All other sites are at least this far from each other, so that two crews can work side by side.
const APART: i32 = 4;

/// Guards see 5 tiles, so small deposits stay out of their sight. A large one may be guarded.
const SMALL_FROM_GUARDS: i32 = 7;

// What counts against a tile, from most to least. A site takes the tile with the lowest cost, so
// it always gets the best that its region has.
const COST_PER_STEP_OFF: u64 = 2000;
const COST_OF_OTHER_GROUND: u64 = 1000;
const COST_PER_RISK: u64 = 4;
/// Up to this much is added at random, or every site would stand on the very highest or lowest
/// tile.
const RANDOM_COST: u64 = 300;

/// What is at a site. The numbers are part of the format, so only add new ones at the end. Code
/// that reads them must skip numbers it does not know.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum SiteKind {
    /// Ordinary metal in the ground.
    Metal = 0,
    /// Ice thick enough to cut, for water.
    Ice = 1,
    /// The next four hold machines left from before.
    Depot = 2,
    GuardPost = 3,
    RepairBay = 4,
    Factory = 5,
    /// Raw materials for goods. Each kind of land has two of ice and these.
    Sulphur = 6,
    Copper = 7,
    Sand = 8,
}

impl SiteKind {
    /// Every kind, in order of number.
    pub const ALL: [Self; 9] = [
        Self::Metal,
        Self::Ice,
        Self::Depot,
        Self::GuardPost,
        Self::RepairBay,
        Self::Factory,
        Self::Sulphur,
        Self::Copper,
        Self::Sand,
    ];

    pub fn is_machine(self) -> bool {
        matches!(
            self,
            Self::Depot | Self::GuardPost | Self::RepairBay | Self::Factory
        )
    }

    /// What this kind looks for in a region, one entry for each site.
    fn wishes(self, land: RegionKind) -> Vec<Wish> {
        use RegionKind as Land;
        // A small deposit near the pad, and a large one far out in the open.
        let pair = |ground| {
            [Wish::near(100), Wish::far(250)]
                .map(|wish| Wish { ground, ..wish })
                .into()
        };
        match (self, land) {
            // Shelter has a price: a canyon is the safest land and the poorest in metal.
            (Self::Metal, Land::Canyon) => vec![Wish::near(60), Wish::far(100)],
            // Rich, but all on one island, with nothing further out.
            (Self::Metal, Land::SlagSea) => vec![
                Wish::near(100),
                Wish::open(200, [10, 20]),
                Wish::open(200, [10, 20]),
            ],
            (Self::Metal, Land::PolarIce) => vec![Wish::near(100), Wish::far(150)],
            (Self::Metal, _) => vec![Wish::near(100), Wish::far(150), Wish::far(200)],
            (Self::Ice, Land::PolarIce) => vec![
                Wish::near(100).on(Ground::Ice),
                Wish::far(150).on(Ground::Ice),
                Wish::far(200).on(Ground::Ice),
            ],
            (Self::Ice, _) => Vec::new(),
            (Self::Sulphur | Self::Sand, Land::SlagSea) => {
                vec![Wish::near(100), Wish::open(250, [10, 20])]
            }
            (Self::Sulphur | Self::Sand, Land::GlassDesert) => pair(Some(Ground::Glass)),
            (Self::Sulphur, Land::Canyon | Land::Megastructure) => pair(None),
            (Self::Copper, Land::Megastructure) => pair(None),
            (Self::Copper, Land::Canyon | Land::PolarIce) => pair(Some(Ground::Rock)),
            (Self::Copper | Self::Sand, Land::FungusForest) => pair(Some(Ground::Dust)),
            (Self::Sulphur | Self::Copper | Self::Sand, _) => Vec::new(),
            // They would share the pad's small island with the crews. They can come once islands are
            // linked.
            (_, Land::SlagSea) => Vec::new(),
            (Self::Depot | Self::GuardPost | Self::RepairBay, _) => {
                vec![Wish::anywhere([14, 32])]
            }
            // The hardest one is the furthest away.
            (Self::Factory, _) => vec![Wish::anywhere([24, 44])],
        }
    }
}

/// One place worth going to. It never changes: what is left there, and who holds it, belong to
/// the simulation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Site {
    pub kind: SiteKind,
    pub at: TilePos,
    /// How much there is, in percent of an ordinary site of this kind. Always 100 for machines.
    pub richness: u8,
}

/// The land that a site would rather be on.
#[derive(Clone, Copy)]
enum Lie {
    /// Where falls are likely.
    Open,
    /// Where they are not.
    Sheltered,
    Any,
}

/// What one site looks for. None of it is certain, because not all land has it.
struct Wish {
    richness: u8,
    /// Steps that a crew takes from the middle of the landing pad, at least and at most. A canyon
    /// wall can make a place that looks close a long walk.
    steps: [i32; 2],
    lie: Lie,
    ground: Option<Ground>,
}

impl Wish {
    /// A safe start, close to the pad.
    fn near(richness: u8) -> Self {
        Self {
            richness,
            steps: [6, 14],
            lie: Lie::Sheltered,
            ground: None,
        }
    }

    /// Worth more, but a long walk to a dangerous place.
    fn far(richness: u8) -> Self {
        Self::open(richness, [18, 36])
    }

    fn open(richness: u8, steps: [i32; 2]) -> Self {
        Self {
            richness,
            steps,
            lie: Lie::Open,
            ground: None,
        }
    }

    fn anywhere(steps: [i32; 2]) -> Self {
        Self {
            richness: 100,
            steps,
            lie: Lie::Any,
            ground: None,
        }
    }

    fn on(self, ground: Ground) -> Self {
        Self {
            ground: Some(ground),
            ..self
        }
    }

    fn cost(&self, tile: crate::Tile, walk: i32) -> u64 {
        let [least, most] = self.steps;
        let off = (least - walk).max(walk - most).max(0) as u64;
        let risk = u64::from(tile.fall_risk);
        let lie = match self.lie {
            Lie::Open => u64::from(u8::MAX) - risk,
            Lie::Sheltered => risk,
            Lie::Any => 0,
        };
        let other_ground = self.ground.is_some_and(|ground| ground != tile.ground);
        off * COST_PER_STEP_OFF
            + u64::from(other_ground) * COST_OF_OTHER_GROUND
            + lie * COST_PER_RISK
    }
}

/// Tiles between two places in a straight line, rounded down.
fn distance(a: TilePos, b: TilePos) -> i32 {
    let square = a.x.abs_diff(b.x).pow(2) + a.y.abs_diff(b.y).pow(2);
    square.isqrt() as i32
}

/// A later kind gives way to the earlier ones, so new kinds go at the end. The factory comes before
/// the other machines, because the scouting ends when crews find it.
const PLACING_ORDER: [SiteKind; 9] = [
    SiteKind::Metal,
    SiteKind::Ice,
    SiteKind::Factory,
    SiteKind::Depot,
    SiteKind::GuardPost,
    SiteKind::RepairBay,
    SiteKind::Sulphur,
    SiteKind::Copper,
    SiteKind::Sand,
];

/// How far a new site of a kind and richness must be from one that is already there.
fn apart((kind, richness): (SiteKind, u8), other: &Site) -> i32 {
    let is_small = |kind: SiteKind, richness| !kind.is_machine() && richness <= 100;
    let seen_by_guards = kind == SiteKind::GuardPost && is_small(other.kind, other.richness)
        || other.kind == SiteKind::GuardPost && is_small(kind, richness);
    if kind.is_machine() && other.kind.is_machine() {
        MACHINES_APART
    } else if seen_by_guards {
        SMALL_FROM_GUARDS
    } else {
        APART
    }
}

/// The sites of one region, in order of kind.
pub(crate) fn place(region: &Region, seed: u64) -> Vec<Site> {
    let pad = region.landing_site();
    let steps = region.steps_from(pad);
    let open = with_room_around(&steps);
    // The checksum makes regions of one planet differ, although they share its seed.
    let key = mix(mix(seed) ^ region.checksum());
    let mut sites: Vec<Site> = Vec::new();
    for kind in PLACING_ORDER {
        let own_key = mix(key ^ kind as u64);
        for (number, wish) in kind.wishes(region.kind()).into_iter().enumerate() {
            let wish_key = mix(own_key ^ number as u64);
            let from_pad = match kind {
                SiteKind::Factory => FACTORY_FROM_PAD,
                _ if kind.is_machine() => MACHINES_FROM_PAD,
                _ => PAD_ROOM,
            };
            let is_free = |at: TilePos| {
                distance(at, pad) >= from_pad
                    && sites
                        .iter()
                        .all(|other| distance(at, other.at) >= apart((kind, wish.richness), other))
            };
            let best = open
                .iter()
                .copied()
                .filter(|&at| is_free(at))
                .min_by_key(|&at| {
                    let index = at.y * REGION_SIZE + at.x;
                    let tile = region.tile(at).expect("the tile is in the region");
                    let random = mix(wish_key ^ index as u64) % RANDOM_COST;
                    // The place settles ties, so the choice is the same everywhere.
                    let walk = steps[index].expect("open tiles can be walked to");
                    (wish.cost(tile, i32::from(walk)) + random, index)
                });
            sites.extend(best.map(|at| Site {
                kind,
                at,
                richness: wish.richness,
            }));
        }
    }
    sites.sort_by_key(|site| site.kind);
    sites
}

/// Tiles that can be walked to, together with the eight around them. None is near an edge, where
/// the land is partly the neighbour's.
fn with_room_around(steps: &[Option<u16>]) -> Vec<TilePos> {
    let inside = MIXED_EDGE..REGION_SIZE - MIXED_EDGE;
    inside
        .clone()
        .flat_map(|y| inside.clone().map(move |x| TilePos { x, y }))
        .filter(|&TilePos { x, y }| {
            (y - 1..=y + 1).all(|y| (x - 1..=x + 1).all(|x| steps[y * REGION_SIZE + x].is_some()))
        })
        .collect()
}
