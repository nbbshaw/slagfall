use slagfall_planet::{Ground, RegionKind};

use crate::{checksum, samples, share};

#[test]
fn looks_like_itself_on_every_platform() {
    let regions = samples(RegionKind::Canyon);
    assert!(
        share(&regions, Ground::Dust) >= 40,
        "{}",
        share(&regions, Ground::Dust)
    );
    let found = checksum(&regions);
    assert_eq!(found, 0x13d2_77d6_7dfa_f743, "found {found:#x}");
}

/// Canyons shelter, so the most dangerous tenth of a region is far worse than the safest.
#[test]
fn canyons_shelter_from_the_falls() {
    let regions = samples(RegionKind::Canyon);
    let mut quiet = 0;
    for region in &regions {
        let mut risk = region.fall_risk().to_vec();
        risk.sort_unstable();
        let tenth = risk.len() / 10;
        let total = |tiles: &[u8]| tiles.iter().map(|&risk| u32::from(risk)).sum::<u32>();
        let (safest, worst) = (total(&risk[..tenth]), total(&risk[risk.len() - tenth..]));
        quiet += usize::from(worst < safest * 2);
    }
    assert!(
        quiet * 20 <= regions.len(),
        "{quiet} of {} regions",
        regions.len()
    );
}
