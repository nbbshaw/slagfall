use slagfall_planet::{Ground, RegionKind};

use crate::{checksum, count_failing, samples, share, walkable_tiles_with};

#[test]
fn looks_like_itself_on_every_platform() {
    let regions = samples(RegionKind::PolarIce);
    assert!(
        share(&regions, Ground::Ice) >= 40,
        "{}",
        share(&regions, Ground::Ice)
    );
    let found = checksum(&regions);
    assert_eq!(found, 0x1de0_a9d0_85a2_f472, "found {found:#x}");
}

/// Crevasses are few, and sheltering in one costs the water: most of the ice is in the open.
#[test]
fn the_ice_is_an_open_sheet_with_few_crevasses() {
    let wrong = count_failing(RegionKind::PolarIce, |region| {
        let open = walkable_tiles_with(region, |tile| tile.fall_risk >= 88);
        let sheltered = walkable_tiles_with(region, |tile| tile.fall_risk <= 48);
        let ice = walkable_tiles_with(region, |tile| tile.ground == Ground::Ice);
        let sheltered_ice = walkable_tiles_with(region, |tile| {
            tile.ground == Ground::Ice && tile.fall_risk <= 48
        });
        open >= 600 && (3..=180).contains(&sheltered) && sheltered_ice * 20 <= ice
    });
    assert!(wrong <= 4, "{wrong} of 200 regions");
}
