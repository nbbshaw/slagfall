use slagfall_planet::{Region, RegionPos};

use super::{RoadTile, Roads};
use crate::paths::{TILES, centre_of, tile_of};
use crate::{RECORDINGS, Replay, Sim};

/// Two cuts can be close together and still be a long walk apart, with a cliff between them.
#[test]
fn a_crew_is_not_sent_round_a_cliff_to_the_next_cut() {
    let mut recordings = RECORDINGS.iter();
    let (_, text) = recordings.find(|(name, _)| *name == "roads.json").unwrap();
    let mut rules = Replay::from_json(text).unwrap().rules;
    rules.crews.walk_around = true;
    let land = Region::generate(2, RegionPos { x: 0, y: 0 });
    let mut sim = Sim::new(2, rules, land).unwrap();
    let cut_radius = sim.rules.roads.as_ref().unwrap().cut_radius_per_size;
    let widest = 2 * cut_radius * sim.rules.falls.largest_size as i32;

    let mut near = 0;
    let mut far = 0;
    for from in 0..TILES {
        let map = sim.ways.as_ref().unwrap().map_to(tile_of(centre_of(from)));
        for tile in (0..TILES).filter(|&tile| tile != from) {
            let at = centre_of(from);
            if !at.within(widest, centre_of(tile)) {
                continue;
            }
            let Some(walk) = map.distance_from(tile) else {
                continue;
            };
            let is_cut = true;
            let tiles = vec![RoadTile { tile, is_cut }];
            sim.roads = Some(Roads { tiles });
            let is_near = i64::from(walk) <= i64::from(widest);
            assert_eq!(sim.closest_cut(at), is_near.then_some(tile));
            *(if is_near { &mut near } else { &mut far }) += 1;
        }
        if near > 0 && far > 0 {
            return;
        }
    }
    panic!("the land has no cliff between tiles this close: {near} {far}");
}
