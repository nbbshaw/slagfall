use slagfall_planet::{Ground, RegionKind};

use crate::{checksum, samples, share};

#[test]
fn looks_like_itself_on_every_platform() {
    let regions = samples(RegionKind::PolarIce);
    assert!(
        share(&regions, Ground::Ice) >= 40,
        "{}",
        share(&regions, Ground::Ice)
    );
    let found = checksum(&regions);
    assert_eq!(found, 0xbcad_d3ed_dfcd_af4b, "found {found:#x}");
}
