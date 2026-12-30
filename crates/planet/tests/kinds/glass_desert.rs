use slagfall_planet::{Ground, HEIGHT_PER_TILE, REGION_SIZE, Region, RegionKind, TilePos};

use crate::{checksum, reachable, samples, share};

const SIZE: i32 = REGION_SIZE as i32;

#[test]
fn looks_like_itself_on_every_platform() {
    let regions = samples(RegionKind::GlassDesert);
    assert!(
        share(&regions, Ground::Glass) >= 80,
        "{}",
        share(&regions, Ground::Glass)
    );
    let found = checksum(&regions);
    assert_eq!(found, 0x9004_03a0_d58d_4725, "found {found:#x}");
}

/// A desert has no natural cover, on purpose, so no tile in it is much safer than level ground,
/// which has a risk of 96. Its edges are left out, because a neighbour's land mixes in there.
#[test]
fn nowhere_is_sheltered() {
    for region in samples(RegionKind::GlassDesert) {
        for y in 16..REGION_SIZE - 16 {
            for x in 16..REGION_SIZE - 16 {
                let risk = region.tile(TilePos { x, y }).unwrap().fall_risk;
                assert!((80..=112).contains(&risk), "risk {risk} at {x} {y}");
            }
        }
    }
}

/// From the landing pad, a crew sees another crew on at least four fifths of the tiles that no
/// neighbour's land mixes into. A swell beside the pad may hide more than that in one of 20.
#[test]
fn you_can_see_for_miles() {
    let regions = samples(RegionKind::GlassDesert);
    let mut hidden = 0;
    for region in &regions {
        let seen = (8..SIZE - 8)
            .flat_map(|y| (8..SIZE - 8).map(move |x| (x, y)))
            .filter(|&to| is_in_sight(region, to))
            .count();
        hidden += usize::from(seen * 5 < 48 * 48 * 4);
    }
    assert!(
        hidden * 20 <= regions.len(),
        "{hidden} of {}",
        regions.len()
    );
}

#[test]
fn crews_can_walk_almost_anywhere() {
    for region in samples(RegionKind::GlassDesert) {
        let found = reachable(&region);
        let walked = (8..REGION_SIZE - 8)
            .flat_map(|y| (8..REGION_SIZE - 8).map(move |x| y * REGION_SIZE + x))
            .filter(|&tile| found[tile])
            .count();
        assert!(walked * 100 >= 48 * 48 * 98, "only {walked} tiles");
    }
}

/// Whether the straight line from a crew at the pad to one at `to` stays above the land.
fn is_in_sight(region: &Region, to: (i32, i32)) -> bool {
    let crew = HEIGHT_PER_TILE / 2;
    let site = region.landing_site();
    let from = (site.x as i32, site.y as i32);
    let height = |x: i32, y: i32| i32::from(region.heights()[(y * SIZE + x) as usize]);
    let (eye, top) = (height(from.0, from.1) + crew, height(to.0, to.1) + crew);
    let steps = (to.0 - from.0).abs().max((to.1 - from.1).abs());
    let part =
        |a: i32, b: i32, step: i32| (2 * (a * (steps - step) + b * step) + steps) / (2 * steps);
    (1..steps).all(|step| {
        let ground = height(part(from.0, to.0, step), part(from.1, to.1, step));
        ground * steps <= eye * (steps - step) + top * step
    })
}
