use slagfall_planet::{Ground, RegionKind};

use crate::{checksum, samples, share};

#[test]
fn looks_like_itself_on_every_platform() {
    let regions = samples(RegionKind::SlagSea);
    assert!(
        share(&regions, Ground::MoltenSlag) > 25,
        "{}",
        share(&regions, Ground::MoltenSlag)
    );
    let found = checksum(&regions);
    assert_eq!(found, 0x8998_66b6_3f62_7aaa, "found {found:#x}");
}
