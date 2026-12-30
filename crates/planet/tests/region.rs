use slagfall_planet::{Ground, LANDING_SIZE, REGION_SIZE, Region, RegionPos, TilePos};

fn at(x: i32, y: i32) -> RegionPos {
    RegionPos { x, y }
}

fn samples() -> impl Iterator<Item = Region> {
    (0..300).map(|seed| Region::generate(seed, at(seed as i32 % 7 - 3, seed as i32 % 5 - 2)))
}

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
        0x08dc_a115_3d96_ddd1,
        0x1dd9_5fc3_3a3d_8663,
        0x91fd_bc24_59e7_b711,
        0xe79a_172d_14bb_d46d,
    ];
    assert_eq!(found, expected, "found {found:#x?}");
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
    for region in samples() {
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
        let average = risk / (LANDING_SIZE * LANDING_SIZE) as u32;
        assert!((30..=160).contains(&average), "average risk {average}");
    }
}

/// The land must matter. This compares the most dangerous tenth of each region with the
/// safest tenth. A few quiet regions are allowed, but none without a difference.
#[test]
fn shape_of_the_land_changes_the_risk() {
    let mut quiet = 0;
    for region in samples() {
        let mut risk = region.fall_risk().to_vec();
        risk.sort_unstable();
        assert!(risk[0] >= 1);
        let tenth = risk.len() / 10;
        let total = |tiles: &[u8]| tiles.iter().map(|&r| u32::from(r)).sum::<u32>();
        let safest = total(&risk[..tenth]);
        let worst = total(&risk[risk.len() - tenth..]);
        assert!(worst * 2 >= safest * 3, "worst {worst}, safest {safest}");
        quiet += usize::from(worst < safest * 2);
    }
    assert!(quiet <= samples().count() / 100, "{quiet} quiet regions");
}

#[test]
fn every_region_leaves_room_to_build() {
    for region in samples() {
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
