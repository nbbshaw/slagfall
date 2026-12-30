//! Checks for where sites are placed.

use std::sync::LazyLock;

use slagfall_planet::{
    LANDING_SIZE, MIXED_EDGE, Planet, PlanetSize, REGION_SIZE, Region, RegionKind, RegionPos, Site,
    SiteKind, TilePos,
};

struct Sample {
    region: Region,
    sites: Vec<Site>,
}

const SAMPLES_PER_KIND: usize = 60;

/// The same number of regions of every kind, in order of kind. Made once, on several threads
/// because debug builds are slow.
static SAMPLES: LazyLock<Vec<Sample>> = LazyLock::new(|| {
    let planets: Vec<_> = (0..60)
        .map(|seed| Planet::new(seed, PlanetSize::Small))
        .collect();
    std::thread::scope(|scope| {
        let parts: Vec<_> = RegionKind::ALL
            .map(|kind| {
                let planets = &planets;
                scope.spawn(move || {
                    let regions = planets
                        .iter()
                        .flat_map(|planet| planet.size().regions().map(move |at| (planet, at)))
                        .filter(|&(planet, at)| planet.kind(at) == Some(kind));
                    regions
                        .take(SAMPLES_PER_KIND)
                        .map(|(planet, at)| {
                            let region = planet.region(at).unwrap();
                            let sites = region.sites(planet.seed());
                            Sample { region, sites }
                        })
                        .collect::<Vec<_>>()
                })
            })
            .into_iter()
            .collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().unwrap())
            .collect()
    })
});

fn samples(kind: RegionKind) -> impl Iterator<Item = &'static Sample> {
    SAMPLES
        .iter()
        .filter(move |sample| sample.region.kind() == kind)
}

fn distance(a: TilePos, b: TilePos) -> usize {
    (a.x.abs_diff(b.x).pow(2) + a.y.abs_diff(b.y).pow(2)).isqrt()
}

impl Sample {
    fn of(&self, kind: SiteKind) -> impl Iterator<Item = &Site> {
        self.sites.iter().filter(move |site| site.kind == kind)
    }

    fn tiles_from_pad(&self, site: &Site) -> usize {
        distance(site.at, self.region.landing_site())
    }

    /// The steps a crew takes from the pad.
    fn walk(&self, site: &Site) -> u16 {
        let steps = self.region.steps_from(self.region.landing_site());
        steps[site.at.y * REGION_SIZE + site.at.x].unwrap()
    }

    fn risk(&self, site: &Site) -> u32 {
        u32::from(self.region.tile(site.at).unwrap().fall_risk)
    }
}

const CHECKSUM_START: u64 = 0xcbf2_9ce4_8422_2325;

/// Adds the sites of one region to a checksum.
fn checksum(start: u64, sites: &[Site]) -> u64 {
    sites.iter().fold(start, |hash, site| {
        let TilePos { x, y } = site.at;
        let bytes = [site.kind as u8, x as u8, y as u8, site.richness];
        bytes.into_iter().fold(hash, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        })
    })
}

/// These numbers must match on every platform. Once a run uses sites, a change here on purpose
/// also raises `GENERATOR_VERSION`.
#[test]
fn every_kind_of_land_matches_every_platform() {
    let found = RegionKind::ALL.map(|kind| {
        let lists = samples(kind).map(|sample| &sample.sites[..]);
        lists.fold(CHECKSUM_START, checksum)
    });
    let expected = [
        0x156b_6e65_ff30_c562,
        0x39f4_3308_88b8_8269,
        0xf10c_d9ad_16dd_ec6a,
        0xf3a4_aed1_2d57_8822,
        0x4168_baf9_e918_4904,
        0x38b1_1c14_ff78_85c9,
    ];
    assert_eq!(found, expected, "found {found:#x?}");
}

/// Runs still use the older land, so its sites must keep the same promises. It has no edges that
/// mix, but the same tiles are kept free.
#[test]
fn the_older_land_has_the_same_sites_on_every_platform() {
    let mut found = CHECKSUM_START;
    for seed in 0..40 {
        let region = Region::generate(seed, RegionPos { x: 0, y: 0 });
        let sites = region.sites(seed);
        let sample = Sample { region, sites };
        assert_reachable(&sample);
        assert_well_spaced(&sample);
        assert_metal_near(&sample);
        found = checksum(found, &sample.sites);
    }
    assert_eq!(found, 0xa64b_9f70_8060_e3a0, "found {found:#x}");
}

#[test]
fn crews_can_reach_every_site_and_stand_around_it() {
    assert_eq!(SAMPLES.len(), 6 * SAMPLES_PER_KIND);
    SAMPLES.iter().for_each(assert_reachable);
}

fn assert_reachable(sample: &Sample) {
    let reached = sample.region.reachable_from(sample.region.landing_site());
    let inside = MIXED_EDGE..REGION_SIZE - MIXED_EDGE;
    for site in &sample.sites {
        assert!(inside.contains(&site.at.x) && inside.contains(&site.at.y));
        for y in site.at.y - 1..=site.at.y + 1 {
            for x in site.at.x - 1..=site.at.x + 1 {
                assert!(reached[y * REGION_SIZE + x], "{site:?}");
            }
        }
    }
}

#[test]
fn sites_keep_their_distance_and_their_order() {
    SAMPLES.iter().for_each(assert_well_spaced);
}

/// Also from the pad, so that the first buildings have room beside it.
fn assert_well_spaced(sample: &Sample) {
    let pad = sample.region.landing_site();
    let sites = &sample.sites;
    assert!(sites.is_sorted_by_key(|site| site.kind));
    for (index, site) in sites.iter().enumerate() {
        let least = match site.kind {
            SiteKind::Factory => 16,
            kind if kind.is_machine() => 12,
            _ => 5,
        };
        assert!(sample.tiles_from_pad(site) >= least, "{site:?}");
        let beside_pad = site.at.x.abs_diff(pad.x).max(site.at.y.abs_diff(pad.y));
        assert!(beside_pad > LANDING_SIZE / 2 + 1, "{site:?}");
        for other in &sites[..index] {
            let machines = site.kind.is_machine() && other.kind.is_machine();
            let guards = [site, other]
                .iter()
                .any(|site| site.kind == SiteKind::GuardPost);
            let small = [site, other]
                .iter()
                .any(|site| !site.kind.is_machine() && site.richness <= 100);
            let least = match (machines, guards && small) {
                (true, _) => 10,
                (_, true) => 7,
                _ => 4,
            };
            assert!(distance(site.at, other.at) >= least, "{site:?} {other:?}");
        }
    }
}

/// Every region must be playable, so none may be without metal that is easy to get to.
#[test]
fn there_is_always_metal_near_the_pad() {
    SAMPLES.iter().for_each(assert_metal_near);
}

fn assert_metal_near(sample: &Sample) {
    let nearest = sample
        .of(SiteKind::Metal)
        .map(|site| sample.walk(site))
        .min();
    assert!(nearest.is_some_and(|steps| steps <= 14), "{nearest:?}");
}

/// Canyon walls make long ways round, so this looks at many of the regions that players start on.
#[test]
fn first_landings_have_metal_close_by_and_a_factory_to_find() {
    std::thread::scope(|scope| {
        for part in 0..4 {
            scope.spawn(move || {
                for seed in (100..260).skip(part).step_by(4) {
                    let planet = Planet::new(seed, PlanetSize::Small);
                    let region = planet.region(planet.landing_region()).unwrap();
                    let sites = region.sites(seed);
                    let sample = Sample { region, sites };
                    assert_metal_near(&sample);
                    let factory = sample.of(SiteKind::Factory).next().unwrap();
                    assert!(sample.walk(factory) <= 60, "{factory:?}");
                }
            });
        }
    });
}

/// Going further must be a choice: more metal, for more risk. The difference is smallest in a glass
/// desert, which is nearly even on purpose.
#[test]
fn richer_metal_is_in_more_danger() {
    for kind in RegionKind::ALL {
        let (mut first, mut others, mut count) = (0, 0, 0);
        for sample in samples(kind) {
            let metal: Vec<_> = sample.of(SiteKind::Metal).collect();
            for site in &metal[1..] {
                assert!(site.richness > metal[0].richness);
                first += sample.risk(metal[0]);
                others += sample.risk(site);
                count += 1;
            }
        }
        assert!(count >= SAMPLES_PER_KIND);
        assert!(others * 100 >= first * 110, "{kind:?}: {first} {others}");
    }
}

#[test]
fn metal_and_ice_depend_on_the_land() {
    let metal = |kind| {
        let sites = samples(kind).flat_map(|sample| sample.of(SiteKind::Metal));
        sites.map(|site| u32::from(site.richness)).sum::<u32>()
    };
    for kind in RegionKind::ALL {
        let ice = samples(kind).flat_map(|sample| sample.of(SiteKind::Ice));
        if kind == RegionKind::PolarIce {
            assert_eq!(ice.count(), 3 * SAMPLES_PER_KIND);
        } else {
            assert_eq!(ice.count(), 0, "water only comes from polar ice");
        }
        assert!(metal(RegionKind::Canyon) <= metal(kind));
        assert!(metal(RegionKind::SlagSea) >= metal(kind));
    }
}

/// The first landing is on a glass desert, a canyon or a megastructure. All have sulphur, because
/// what it makes is the first thing a new player learns.
#[test]
fn each_kind_of_land_has_two_more_materials() {
    use SiteKind::{Copper, Ice, Sand, Sulphur};
    for kind in RegionKind::ALL {
        let own = match kind {
            RegionKind::GlassDesert | RegionKind::SlagSea => [Sulphur, Sand],
            RegionKind::FungusForest => [Copper, Sand],
            RegionKind::PolarIce => [Ice, Copper],
            RegionKind::Canyon | RegionKind::Megastructure => [Sulphur, Copper],
            RegionKind::Caves => unreachable!("no planet has caves yet"),
        };
        for material in [Ice, Sulphur, Copper, Sand] {
            let mut short = 0;
            for sample in samples(kind) {
                let found: Vec<_> = sample.of(material).collect();
                if !own.contains(&material) {
                    assert!(found.is_empty(), "{material:?} in {kind:?}");
                } else if found.len() < 2 {
                    short += 1;
                } else {
                    assert!(found[0].richness < found[1].richness);
                    let far = sample.walk(found[1]);
                    assert!(kind == RegionKind::SlagSea || (18..=60).contains(&far));
                }
            }
            // Some islands in slag seas are too small.
            let most = usize::from(kind == RegionKind::SlagSea) * SAMPLES_PER_KIND / 20;
            assert!(short <= most, "{short} without {material:?} in {kind:?}");
        }
    }
}

/// Crews could not get away from machines on the small island in a slag sea.
#[test]
fn only_slag_seas_have_no_machines() {
    for sample in SAMPLES.iter() {
        let sea = sample.region.kind() == RegionKind::SlagSea;
        for kind in SiteKind::ALL.into_iter().filter(|kind| kind.is_machine()) {
            assert_eq!(sample.of(kind).count(), usize::from(!sea), "{kind:?}");
        }
    }
}

#[test]
fn the_seed_and_the_land_both_change_the_sites() {
    let flat = Region::flat();
    assert_eq!(flat.sites(1), flat.sites(1));
    assert_ne!(flat.sites(1), flat.sites(2));
    assert_eq!(flat.sites(1).len(), 11);
    let land = |x| Region::generate(1, RegionPos { x, y: 0 }).sites(1);
    assert_ne!(land(0), land(1));
}
