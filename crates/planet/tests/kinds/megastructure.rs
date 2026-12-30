use slagfall_planet::{Ground, RegionKind};

use crate::{checksum, count_failing, land_matters, samples, share, walkable_tiles_with};

#[test]
fn looks_like_itself_on_every_platform() {
    let regions = samples(RegionKind::Megastructure);
    assert!(
        share(&regions, Ground::Ruin) >= 40,
        "{}",
        share(&regions, Ground::Ruin)
    );
    let found = checksum(&regions);
    assert_eq!(found, 0xacb0_46c4_e50d_b728, "found {found:#x}");
}

#[test]
fn cellars_shelter_and_yards_stay_open() {
    let wrong = count_failing(RegionKind::Megastructure, |region| {
        land_matters(region)
            && walkable_tiles_with(region, |tile| tile.fall_risk <= 48) >= 30
            && walkable_tiles_with(region, |tile| tile.fall_risk >= 88) >= 450
    });
    assert!(wrong <= 2, "{wrong} of 200 regions");
}
