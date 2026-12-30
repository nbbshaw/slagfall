use slagfall_planet::{Ground, RegionKind};

use crate::{assert_land_matters, checksum, samples, share};

#[test]
fn looks_like_itself_on_every_platform() {
    let regions = samples(RegionKind::Canyon);
    assert!(
        share(&regions, Ground::Dust) >= 40,
        "{}",
        share(&regions, Ground::Dust)
    );
    let found = checksum(&regions);
    assert_eq!(found, 0x31d9_7cfa_ac85_da4a, "found {found:#x}");
}

#[test]
fn canyons_shelter_from_the_falls() {
    assert_land_matters(RegionKind::Canyon);
}
