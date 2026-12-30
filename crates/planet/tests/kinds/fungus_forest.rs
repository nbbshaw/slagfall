use slagfall_planet::{Ground, LANDING_SIZE, Region, RegionKind, TilePos};

use crate::{checksum, count_failing, samples, share, walkable_tiles_with};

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
        let covered = walkable_tiles_with(region, |tile| tile.fall_risk <= 72);
        let bare = walkable_tiles_with(region, |tile| {
            tile.fall_risk <= 72 && tile.ground != Ground::Fungus
        });
        let near_pad = around_pad(region, 12).filter(|tile| tile.fall_risk <= 72);
        (45..=70).contains(&safest) && bare * 5 <= covered && near_pad.count() >= 9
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
