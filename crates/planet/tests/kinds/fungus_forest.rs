use slagfall_planet::{Ground, RegionKind};

use crate::{checksum, samples, share};

#[test]
fn looks_like_itself_on_every_platform() {
    let regions = samples(RegionKind::FungusForest);
    assert!(
        share(&regions, Ground::Fungus) >= 40,
        "{}",
        share(&regions, Ground::Fungus)
    );
    let found = checksum(&regions);
    assert_eq!(found, 0xd516_9a36_2187_b097, "found {found:#x}");
}
