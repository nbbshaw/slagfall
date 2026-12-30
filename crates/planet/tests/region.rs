use std::sync::LazyLock;

use slagfall_planet::{
    Ground, HEIGHT_PER_TILE, LANDING_SIZE, Planet, PlanetSize, REGION_SIZE, Region, RegionPos,
    TilePos, WALKABLE_STEP,
};

fn at(x: i32, y: i32) -> RegionPos {
    RegionPos { x, y }
}

/// Made once and shared, on several threads because debug builds are slow.
static SAMPLES: LazyLock<Vec<Region>> = LazyLock::new(|| {
    let make = |seed: u64| Region::generate(seed, at(seed as i32 % 7 - 3, seed as i32 % 5 - 2));
    std::thread::scope(|scope| {
        let parts: Vec<_> = (0..6)
            .map(|part| {
                scope.spawn(move || (part * 50..(part + 1) * 50).map(make).collect::<Vec<_>>())
            })
            .collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().unwrap())
            .collect()
    })
});

/// These numbers must match on every platform. If you change the land on purpose, raise
/// `GENERATOR_VERSION` and update them.
#[test]
fn checksums_match_every_platform() {
    let found = [
        Region::generate(0, at(0, 0)),
        Region::generate(7, at(-3, 12)),
        Region::generate(u64::MAX, at(i32::MIN, i32::MAX)),
        Region::flat(),
    ]
    .map(|region| region.checksum());
    let expected = [
        0x2056_9b73_029f_21f7,
        0x6cd7_e5fd_d202_ae50,
        0xcf71_1ee7_372d_4023,
        0xe79a_172d_14bb_d46d,
    ];
    assert_eq!(found, expected, "found {found:#x?}");
}

/// Four regions can miss a change that only affects some land, so this covers every sample.
#[test]
fn sample_checksums_match_every_platform() {
    let combined = SAMPLES
        .iter()
        .fold(0_u64, |sum, region| sum.rotate_left(5) ^ region.checksum());
    assert_eq!(combined, 0x909c_6678_e3ad_3cb6, "found {combined:#x}");
}

#[test]
fn seed_and_position_both_change_the_land() {
    let region = Region::generate(1, at(0, 0));
    assert_eq!(region, Region::generate(1, at(0, 0)));
    assert_ne!(region, Region::generate(2, at(0, 0)));
    assert_ne!(region, Region::generate(1, at(1, 0)));
    assert_ne!(region, Region::generate(1, at(0, 1)));
}

/// Steps across a border should be no bigger than the steps inside a region.
#[test]
fn neighbours_line_up() {
    let last = REGION_SIZE - 1;
    for seed in 0..50 {
        let here = Region::generate(seed, at(-1, -1));
        let right = Region::generate(seed, at(0, -1));
        let below = Region::generate(seed, at(-1, 0));
        let height =
            |region: &Region, x, y| i32::from(region.tile(TilePos { x, y }).unwrap().height);
        let steepest = (0..REGION_SIZE)
            .flat_map(|a| (0..last).map(move |b| (a, b)))
            .map(|(a, b)| {
                let across = (height(&here, b, a) - height(&here, b + 1, a)).abs();
                let down = (height(&here, a, b) - height(&here, a, b + 1)).abs();
                across.max(down)
            })
            .max()
            .unwrap();
        for i in 0..REGION_SIZE {
            let across = (height(&here, last, i) - height(&right, 0, i)).abs();
            let down = (height(&here, i, last) - height(&below, i, 0)).abs();
            assert!(
                across.max(down) <= steepest * 3 / 2,
                "seed {seed}, tile {i}"
            );
        }
    }
}

#[test]
fn landing_site_is_level_and_can_be_hit() {
    for region in SAMPLES.iter() {
        let site = region.landing_site();
        let reach = LANDING_SIZE / 2;
        let level = region.tile(site).unwrap().height;
        let mut risk = 0;
        for y in site.y - reach..=site.y + reach {
            for x in site.x - reach..=site.x + reach {
                let tile = region.tile(TilePos { x, y }).unwrap();
                assert_eq!(tile.height, level);
                risk += u32::from(tile.fall_risk);
            }
        }
        for i in 0..LANDING_SIZE {
            let (left, top) = (site.x - reach, site.y - reach);
            for (x, y) in [
                (left - 1, top + i),
                (left + LANDING_SIZE, top + i),
                (left + i, top - 1),
                (left + i, top + LANDING_SIZE),
            ] {
                let beside = region.tile(TilePos { x, y }).unwrap().height;
                let step = (i32::from(beside) - i32::from(level)).abs();
                assert!(step <= HEIGHT_PER_TILE, "step of {step} beside the pad");
            }
        }
        let average = risk / (LANDING_SIZE * LANDING_SIZE) as u32;
        assert!((30..=160).contains(&average), "average risk {average}");
    }
}

/// The land must matter. This compares the most dangerous tenth of each region with the
/// safest tenth. A few quiet regions are allowed, but none without a difference.
#[test]
fn shape_of_the_land_changes_the_risk() {
    let mut quiet = 0;
    for region in SAMPLES.iter() {
        let mut risk = region.fall_risk().to_vec();
        risk.sort_unstable();
        assert!(risk[0] >= 24, "lowest risk {}", risk[0]);
        let tenth = risk.len() / 10;
        let total = |tiles: &[u8]| tiles.iter().map(|&r| u32::from(r)).sum::<u32>();
        let safest = total(&risk[..tenth]);
        let worst = total(&risk[risk.len() - tenth..]);
        assert!(worst * 2 >= safest * 3, "worst {worst}, safest {safest}");
        quiet += usize::from(worst < safest * 2);
    }
    assert!(quiet <= SAMPLES.len() / 100, "{quiet} quiet regions");
}

#[test]
fn every_region_leaves_room_to_build() {
    for region in SAMPLES.iter() {
        let rock = region
            .ground()
            .iter()
            .filter(|&&g| g == Ground::Rock)
            .count();
        assert!(rock * 2 < region.ground().len(), "{rock} rock tiles");
    }
}

#[test]
fn tiles_outside_the_region_do_not_exist() {
    let region = Region::flat();
    assert!(
        region
            .tile(TilePos {
                x: REGION_SIZE,
                y: 0
            })
            .is_none()
    );
    assert!(
        region
            .tile(TilePos {
                x: 0,
                y: REGION_SIZE
            })
            .is_none()
    );
}

#[test]
fn walking_needs_a_shared_side_a_gentle_step_and_firm_ground() {
    let flat = Region::flat();
    let tile = |x, y| TilePos { x, y };
    assert!(flat.can_step(tile(5, 5), tile(5, 6)));
    assert!(!flat.can_step(tile(5, 5), tile(5, 5)));
    assert!(!flat.can_step(tile(5, 5), tile(6, 6)));
    assert!(!flat.can_step(tile(5, 5), tile(5, 7)));
    assert!(!flat.can_step(tile(REGION_SIZE - 1, 0), tile(REGION_SIZE, 0)));
    assert!(
        flat.reachable_from(tile(0, 0))
            .into_iter()
            .all(|found| found)
    );
    let steps = flat.steps_from(tile(2, 3));
    assert_eq!(steps[3 * REGION_SIZE + 2], Some(0));
    assert_eq!(steps[10 * REGION_SIZE + 6], Some(11));
    let outside = flat.reachable_from(tile(0, REGION_SIZE));
    assert!(outside.into_iter().all(|found| !found));

    // Every pair of neighbours on real land, both ways, against the rule itself.
    let planet = Planet::new(0, PlanetSize::Medium);
    let (mut steep, mut molten) = (0, 0);
    for at in planet.size().regions() {
        let region = planet.region(at).unwrap();
        for index in 0..REGION_SIZE * (REGION_SIZE - 1) {
            let here = tile(index % REGION_SIZE, index / REGION_SIZE);
            let below = tile(here.x, here.y + 1);
            let [a, b] = [here, below].map(|at| region.tile(at).unwrap());
            let is_steep = (i32::from(a.height) - i32::from(b.height)).abs() > WALKABLE_STEP;
            let is_molten = [a, b].iter().any(|tile| tile.ground == Ground::MoltenSlag);
            steep += usize::from(is_steep);
            molten += usize::from(is_molten);
            assert_eq!(region.can_step(here, below), !is_steep && !is_molten);
            assert_eq!(region.can_step(below, here), !is_steep && !is_molten);
        }
    }
    assert!(steep > 0 && molten > 0);
}
