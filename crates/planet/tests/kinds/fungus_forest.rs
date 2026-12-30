use slagfall_planet::{Ground, LANDING_SIZE, MIXED_EDGE, REGION_SIZE, Region, RegionKind, TilePos};

use crate::{checksum, count_failing, reachable, samples, share};

#[test]
fn looks_like_itself_on_every_platform() {
    let regions = samples(RegionKind::FungusForest);
    assert!(
        share(&regions, Ground::Fungus) >= 40,
        "{}",
        share(&regions, Ground::Fungus)
    );
    let found = checksum(&regions);
    assert_eq!(found, 0x4fff_9d0e_a835_3015, "found {found:#x}");
}

/// Tiles up to `reach` from the landing site.
fn around_pad(region: &Region, reach: usize) -> impl Iterator<Item = slagfall_planet::Tile> {
    let site = region.landing_site();
    (site.y - reach..=site.y + reach)
        .flat_map(move |y| (site.x - reach..=site.x + reach).map(move |x| TilePos { x, y }))
        .map(|at| region.tile(at).unwrap())
}

/// The hollows help a little, everywhere, but never as much as a canyon floor. They are full of
/// fungus, so cover has a price.
#[test]
fn cover_is_weak_and_among_the_fungus() {
    let wrong = count_failing(RegionKind::FungusForest, |region| {
        let mut risk = region.fall_risk().to_vec();
        risk.sort_unstable();
        let tenth = &risk[..risk.len() / 10];
        let safest = tenth.iter().map(|&risk| usize::from(risk)).sum::<usize>() / tenth.len();
        // Nearer the edge, some tiles are of a neighbour's kind, and bare ones there would say
        // nothing about the forest.
        let own = MIXED_EDGE..REGION_SIZE - MIXED_EDGE;
        let (mut covered, mut bare) = (0, 0);
        for (index, reached) in reachable(region).into_iter().enumerate() {
            let (x, y) = (index % REGION_SIZE, index / REGION_SIZE);
            let tile = region.tile(TilePos { x, y }).unwrap();
            if reached && tile.fall_risk <= 72 && own.contains(&x) && own.contains(&y) {
                covered += 1;
                bare += usize::from(tile.ground != Ground::Fungus);
            }
        }
        let near_pad = around_pad(region, 12).filter(|tile| tile.fall_risk <= 72);
        (45..=70).contains(&safest) && covered > 0 && bare * 5 <= covered && near_pad.count() >= 9
    });
    assert!(wrong <= 2, "{wrong} of 200 regions");
}

/// Fungus would eat the pad.
#[test]
fn landing_pads_stand_on_bare_ground() {
    let eaten = count_failing(RegionKind::FungusForest, |region| {
        around_pad(region, LANDING_SIZE / 2).all(|tile| tile.ground != Ground::Fungus)
    });
    assert_eq!(eaten, 0);
}
