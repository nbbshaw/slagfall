use slagfall_planet::{Ground, RegionKind};

use crate::{checksum, samples, share};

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
