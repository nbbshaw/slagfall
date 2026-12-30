use slagfall_planet::{Ground, RegionKind};

use crate::{checksum, samples, share};

#[test]
fn looks_like_itself_on_every_platform() {
    let regions = samples(RegionKind::GlassDesert);
    assert!(
        share(&regions, Ground::Glass) >= 40,
        "{}",
        share(&regions, Ground::Glass)
    );
    let found = checksum(&regions);
    assert_eq!(found, 0xe12d_491d_0efe_536f, "found {found:#x}");
}
