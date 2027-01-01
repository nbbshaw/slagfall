use slagfall_sim::{
    BeaconCall, BeaconEvent, BeaconOrder, BeaconRules, Changes, CrewSight, Land, PileView,
    ScoutingEvent, ScoutingRules, WallRules, ZoneView,
};

use super::buildings::{place, with_buildings};
use super::roads::{lay, refused, with_roads};
use super::trucks::{self, with_trucks};
use super::upgrades::{fit, free_upgrades};
use super::*;

/// Short sight, so that most of the map is hidden.
pub fn hiding_rules() -> Rules {
    let mut rules = rules();
    rules.scouting = Some(ScoutingRules {
        pad_sight: 6,
        crew_sight: CrewSight {
            glass_desert: 4,
            slag_sea: 4,
            fungus_forest: 4,
            polar_ice: 4,
            canyon: 4,
            megastructure: 4,
            caves: 4,
        },
        building_sight: 2,
        goal_percent: 60,
        stops_for_slag: true,
    });
    rules
}

fn hiding(seed: u64) -> Sim {
    sim_with(seed, hiding_rules())
}

fn seen_at(sim: &Sim, x: i32, y: i32) -> bool {
    sim.seen()[(y / 256 * 64 + x / 256) as usize] == 1
}

#[test]
fn everything_is_seen_while_scouting_is_off() {
    let mut sim = sim(1);
    assert!(sim.seen().iter().all(|&seen| seen == 1));
    let forecasts = run(&mut sim, WARNING_AT)
        .into_iter()
        .filter(|event| matches!(event.kind, EventKind::ZoneForecast(_)));
    assert_eq!(forecasts.count(), 4);
    let snapshot = serde_json::to_value(sim.snapshot()).unwrap();
    assert!(snapshot.get("scouting").is_none());
}

#[test]
fn only_metal_on_seen_ground_is_known() {
    let known = sim(1).snapshot().piles;
    let mut sim = hiding(1);
    let shown = sim.snapshot().piles;
    let expected: Vec<_> = known
        .iter()
        .filter(|pile| seen_at(&sim, pile.x, pile.y))
        .cloned()
        .collect();
    assert_eq!(shown, expected);

    let hidden = known.iter().find(|pile| !shown.contains(pile)).unwrap();
    let pile = hidden.id;
    let refused = |reason| vec![EventKind::OrderRefused { reason }];
    let order = Order::Gather { crew: 1, pile };
    assert_eq!(
        give(&mut sim, order.clone()),
        refused(RefusedReason::NoSuchPile)
    );

    give(&mut sim, move_crew(1, hidden.x, hidden.y));
    let events = run(&mut sim, 600);
    let found = events.iter().filter(|event| {
        matches!(event.kind, EventKind::Scouting(ScoutingEvent::PileFound { pile: id, .. }) if id == pile)
    });
    assert_eq!(found.count(), 1, "told once");
    assert!(sim.snapshot().piles.contains(hidden));
    assert!(matches!(
        give(&mut sim, order)[0],
        EventKind::CrewOrdered { .. }
    ));
}

#[test]
fn ground_stays_seen_after_a_crew_has_left() {
    let mut sim = hiding(1);
    let far = (1000, 1000);
    assert!(!seen_at(&sim, far.0, far.1));
    give(&mut sim, move_crew(1, far.0, far.1));
    run(&mut sim, 400);
    assert!(seen_at(&sim, far.0, far.1));
    let seen = sim.snapshot().scouting.unwrap().seen_tiles;
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    run(&mut sim, 400);
    assert!(seen_at(&sim, far.0, far.1));
    let view = sim.snapshot().scouting.unwrap();
    assert!(view.seen_tiles >= seen);
    let count = sim.seen().iter().filter(|&&seen| seen == 1).count() as u32;
    assert_eq!(view.seen_tiles, count);
    assert_eq!(view.seen_percent, count * 100 / 4096);
}

#[test]
fn a_shield_cannot_stand_on_unseen_ground() {
    let mut rules = hiding_rules();
    rules.salvage.old_pile_metal = 1000;
    let mut sim = sim_with(1, rules);
    let refused = vec![EventKind::OrderRefused {
        reason: RefusedReason::NotSeen,
    }];
    let (x, y) = (100, 100);
    assert_eq!(give(&mut sim, Order::BuildShield { x, y }), refused);
    let shield = 1;
    let order = Order::MoveShield { shield, x, y };
    assert_eq!(give(&mut sim, order), refused);
}

/// The total is always known. Every zone is either shown or counted as hidden.
#[test]
fn the_forecast_says_how_much_it_leaves_out() {
    let mut hidden_somewhere = false;
    for seed in 0..10 {
        let mut sim = hiding(seed);
        let calm = sim.snapshot().scouting.unwrap();
        assert_eq!((calm.fall_slag, calm.hidden_zones), (8, 0));
        run(&mut sim, WARNING_AT);
        let now = sim.snapshot();
        let view = now.scouting.unwrap();
        assert_eq!(now.zones.len() as u32 + view.hidden_zones, 4);
        hidden_somewhere |= view.hidden_zones > 0;
    }
    assert!(hidden_somewhere);
}

#[test]
fn a_crew_walking_up_to_a_hidden_zone_is_told() {
    let seed = (0..).find(|&seed| {
        let mut sim = hiding(seed);
        run(&mut sim, WARNING_AT);
        sim.snapshot().scouting.unwrap().hidden_zones > 0
    });
    let seed = seed.unwrap();
    let mut open = sim(seed);
    run(&mut open, WARNING_AT);
    let mut sim = hiding(seed);
    run(&mut sim, WARNING_AT);
    let shown = sim.snapshot().zones;
    let zone = open.snapshot().zones;
    let zone = zone.iter().find(|zone| !shown.contains(zone)).unwrap();
    give(&mut sim, move_crew(1, zone.x, zone.y));
    let events = kinds(run(&mut sim, 400));
    let told = EventKind::ZoneForecast(zone.clone());
    assert_eq!(events.iter().filter(|&event| *event == told).count(), 1);
    assert!(sim.snapshot().zones.contains(zone));
}

/// The zones that `open`, the same run without scouting, shows and `sim` does not.
fn hidden_zones(open: &Sim, sim: &Sim) -> Vec<ZoneView> {
    let shown = sim.snapshot().zones;
    let mut zones = open.snapshot().zones;
    zones.retain(|zone| !shown.contains(zone));
    zones
}

/// How far the zone is from the closest ground that has been seen, squared.
pub fn gap_to_seen(sim: &Sim, zone: &ZoneView) -> i32 {
    let seen = sim.seen();
    let gap = |at: i32, start: i32| at - at.clamp(start, start + 255);
    let gaps = (0..64 * 64).filter(|&tile| seen[tile as usize] == 1);
    gaps.map(|tile| gap(zone.x, tile % 64 * 256).pow(2) + gap(zone.y, tile / 64 * 256).pow(2))
        .min()
        .unwrap()
}

#[test]
fn slag_that_lands_shows_the_other_zones_on_that_ground() {
    let mut rules = hiding_rules();
    rules.falls.first_zones = 100;
    rules.falls.first_slag = 100;
    rules.falls.near_pad_percent = 0;
    rules.pad.damage_per_size = 0;
    let mut told_while_landing = 0;
    for seed in 0..10 {
        let mut sim = sim_with(seed, rules.clone());
        let mut open = sim_with(
            seed,
            Rules {
                scouting: None,
                ..rules.clone()
            },
        );
        run(&mut sim, FALL_AT);
        run(&mut open, FALL_AT);
        let mut forecast: Vec<u32> = sim.snapshot().zones.iter().map(|zone| zone.zone).collect();
        let mut seen_before = 0;
        while sim.step() < SALVAGE_AT && sim.outcome().is_none() {
            for event in kinds(sim.advance()) {
                match event {
                    EventKind::ZoneForecast(zone) => {
                        told_while_landing += 1;
                        forecast.push(zone.zone);
                    }
                    EventKind::SlagLanded { zone, .. } => {
                        assert!(
                            forecast.contains(&zone),
                            "seed {seed}: no forecast of {zone}"
                        );
                    }
                    _ => {}
                }
            }
            open.advance();
            let seen = sim.snapshot().scouting.unwrap().seen_tiles;
            if seen == seen_before {
                continue;
            }
            seen_before = seen;
            for zone in hidden_zones(&open, &sim) {
                let gap = gap_to_seen(&sim, &zone);
                assert!(gap > zone.radius.pow(2), "seed {seed}: {zone:?} is in view");
            }
        }
    }
    assert!(told_while_landing > 0);
}

#[test]
fn slag_that_cools_out_of_sight_is_not_mentioned() {
    let (mut told, mut kept_quiet) = (0, 0);
    for seed in 0..10 {
        let (mut sim, mut open) = (hiding(seed), sim(seed));
        for _ in 0..2 * CYCLE {
            let events = kinds(sim.advance());
            let mut all = kinds(open.advance());
            all.retain(|event| matches!(event, EventKind::SlagCooled { .. }));
            for event in all {
                let EventKind::SlagCooled { x, y, .. } = event else {
                    unreachable!()
                };
                let seen = seen_at(&sim, x, y);
                assert_eq!(events.contains(&event), seen, "seed {seed}: {event:?}");
                *(if seen { &mut told } else { &mut kept_quiet }) += 1;
            }
        }
    }
    assert!(told > 0 && kept_quiet > 0);
}

/// Finding a pile on the very step it cools tells what is left, and not what was there before.
#[test]
fn a_pile_is_found_with_what_it_holds_after_cooling() {
    let mut found_as_it_cooled = 0;
    for seed in 0..40 {
        let mut open = sim(seed);
        run(&mut open, SALVAGE_AT);
        let mut start = hiding(seed);
        run(&mut start, SALVAGE_AT);
        let known = start.snapshot().piles;
        for hot in open.snapshot().piles {
            let hidden = known.iter().all(|pile| pile.id != hot.id);
            let (Some(cools), true) = (hot.cools_at_step, hidden) else {
                continue;
            };
            // Walks there once to learn how long it takes, and then sets out in time.
            let walk = |wait: u32| {
                let mut sim = Sim::load(&start.save("test", Land::Flat)).unwrap().0;
                run(&mut sim, wait);
                give(&mut sim, move_crew(1, hot.x, hot.y));
                (0..1500).find_map(|_| {
                    let events = kinds(sim.advance());
                    let found = events.iter().any(|event| {
                        matches!(event, EventKind::Scouting(ScoutingEvent::PileFound { pile, .. })
                            if *pile == hot.id)
                    });
                    found.then_some((sim.step(), events))
                })
            };
            let Some((first, _)) = walk(0) else { continue };
            if first > cools {
                continue;
            }
            let (step, events) = walk(cools - first).unwrap();
            if step != cools {
                continue;
            }
            found_as_it_cooled += 1;
            for event in events {
                if let EventKind::Scouting(ScoutingEvent::PileFound {
                    pile, rare_metal, ..
                }) = event
                    && pile == hot.id
                {
                    assert_eq!(rare_metal, hot.rare_metal_after_cooling, "seed {seed}");
                }
            }
        }
    }
    assert!(found_as_it_cooled > 0);
}

/// A shield counts from the moment it is ordered, without waiting for the next step.
#[test]
fn a_zone_that_a_shield_would_meet_is_shown_at_once() {
    let mut told = 0;
    let reach = rules().falls.zone_radius + rules().shields.radius;
    for seed in 0..60 {
        let (mut sim, mut open) = (hiding(seed), sim(seed));
        run(&mut sim, WARNING_AT);
        run(&mut open, WARNING_AT);
        for zone in hidden_zones(&open, &sim) {
            let place = (0..64 * 64).find_map(|tile| {
                let (x, y) = (tile % 64 * 256 + 128, tile / 64 * 256 + 128);
                let near = (x - zone.x).pow(2) + (y - zone.y).pow(2) <= reach.pow(2);
                (near && seen_at(&sim, x, y)).then_some((x, y))
            });
            let Some((x, y)) = place else { continue };
            let hidden = !sim.snapshot().zones.contains(&zone);
            let events = give(&mut sim, Order::MoveShield { shield: 1, x, y });
            let answer = events.contains(&EventKind::ZoneForecast(zone));
            assert_eq!(answer, hidden, "seed {seed}: {events:?}");
            told += u32::from(answer);
        }
    }
    assert!(told > 0);
}

#[test]
fn a_building_stands_only_on_ground_that_is_all_seen() {
    let mut sim = sim_with(1, with_buildings(hiding_rules()));
    let refused = vec![EventKind::OrderRefused {
        reason: RefusedReason::NotSeen,
    }];
    assert_eq!(give(&mut sim, place("shed", 1000, 1000)), refused);
    let (mut good, mut partly_seen) = (0, 0);
    for tile in 0..64 * 64 {
        let (x, y) = (tile % 64 * 256 + 128, tile / 64 * 256 + 128);
        let spot = sim.building_spot("hall", x, y).unwrap();
        if spot.refused == Some(RefusedReason::OutsideMap) {
            continue;
        }
        let tiles = (spot.tile_y..spot.tile_y + spot.depth)
            .flat_map(|y| (spot.tile_x..spot.tile_x + spot.width).map(move |x| (x, y)));
        let seen = tiles.filter(|&(x, y)| seen_at(&sim, x * 256, y * 256));
        let seen = seen.count() as i32;
        let whole = seen == spot.width * spot.depth;
        assert_eq!(
            spot.refused != Some(RefusedReason::NotSeen),
            whole,
            "{spot:?}"
        );
        good += u32::from(whole);
        partly_seen += u32::from(seen > 0 && !whole);
    }
    assert!(good > 0 && partly_seen > 0);
}

/// Slag one size larger than forecast must not reach a building without a warning either.
#[test]
fn a_zone_that_could_hurt_a_building_is_shown_at_once() {
    let mut told = 0;
    for seed in 0..100 {
        let mut rules = with_buildings(hiding_rules());
        rules.crews.gather_per_second = 40;
        let falls = rules.falls.clone();
        let (mut sim, mut open) = (sim_with(seed, rules), sim(seed));
        let Some(pile) = sim.snapshot().piles.first().map(|pile| pile.id) else {
            continue;
        };
        give(&mut sim, Order::Gather { crew: 1, pile });
        run(&mut sim, WARNING_AT);
        run(&mut open, WARNING_AT);
        for zone in hidden_zones(&open, &sim) {
            let size = (zone.likely_size + 1).min(falls.largest_size) as i32;
            let reach = falls.zone_radius + size * falls.blast_radius_per_size;
            let spot = (0..64 * 64).find_map(|tile| {
                let (x, y) = (tile % 64 * 256 + 128, tile / 64 * 256 + 128);
                let near = (x - zone.x).pow(2) + (y - zone.y).pow(2) <= reach.pow(2);
                let spot = sim.building_spot("shed", x, y).unwrap();
                (near && spot.refused.is_none()).then_some((x, y))
            });
            let Some((x, y)) = spot else { continue };
            let hidden = !sim.snapshot().zones.contains(&zone);
            let events = give(&mut sim, place("shed", x, y));
            let answer = events.contains(&EventKind::ZoneForecast(zone));
            assert_eq!(answer, hidden, "seed {seed}: {events:?}");
            told += u32::from(answer);
        }
    }
    assert!(told > 0);
}

/// A crew drives out and walks home, once with a truck and once without.
#[test]
fn a_zone_that_could_hurt_a_truck_left_outside_is_never_hidden() {
    let mut told = 0;
    for seed in 0..100 {
        let mut rules = with_trucks(hiding_rules());
        rules.trucks.as_mut().unwrap().metal_cost = 0;
        let falls = rules.falls.clone();
        let mut open = sim(seed);
        let [with, without] = [true, false].map(|drives| {
            let mut sim = sim_with(seed, rules.clone());
            if drives {
                give(&mut sim, trucks::build());
                give(&mut sim, trucks::take(1, 1));
            }
            run(&mut sim, 50);
            give(&mut sim, move_crew(1, 13_000, 8_320));
            run(&mut sim, 400);
            if drives {
                give(&mut sim, trucks::leave(1));
            }
            give(&mut sim, move_crew(1, 8_320, 8_320));
            run(&mut sim, WARNING_AT - 450);
            sim
        });
        run(&mut open, WARNING_AT);
        let truck = with.snapshot().trucks.unwrap().placed.swap_remove(0);
        assert_eq!((truck.x, truck.driver), (13_000, None));
        let hidden = hidden_zones(&open, &with);
        for zone in hidden_zones(&open, &without) {
            let size = (zone.likely_size + 1).min(falls.largest_size) as i32;
            let reach = falls.zone_radius + size * falls.blast_radius_per_size;
            let near = (truck.x - zone.x).pow(2) + (truck.y - zone.y).pow(2) <= reach.pow(2);
            assert!(!near || !hidden.contains(&zone), "seed {seed}");
            told += u32::from(!hidden.contains(&zone));
        }
    }
    assert!(told > 0);
}

/// The land here has cliffs, so that some shortest ways lead over unseen ground.
#[test]
fn roads_lie_only_on_seen_ground() {
    let region = Region::generate(2, RegionPos { x: 0, y: 0 });
    let mut sim = Sim::new(2, with_roads(hiding_rules()), region).unwrap();
    let seen = sim.seen();
    let middle = |tile: usize| {
        (
            (tile % 64) as i32 * 256 + 128,
            (tile / 64) as i32 * 256 + 128,
        )
    };
    let known: Vec<usize> = (0..64 * 64).filter(|&tile| seen[tile] == 1).collect();
    let mut planned = 0;
    for (from, to) in known.iter().step_by(3).zip(known.iter().rev().step_by(5)) {
        let plan = sim.road_plan(middle(*from), middle(*to), None).unwrap();
        planned += plan.tiles.len();
        assert!(plan.tiles.iter().all(|&tile| seen[tile] == 1));
    }
    assert!(planned > 0);
    let pad = sim.snapshot().pad;
    let answer = give(&mut sim, lay(pad.x, pad.y, 100, 100));
    assert_eq!(answer, refused(RefusedReason::NotSeen));
}

/// `road_cut` would tell where slag came down, so what counts is every place in the zone.
#[test]
fn a_zone_is_shown_if_slag_anywhere_in_it_could_cut_a_road() {
    let mut told = 0;
    for seed in 0..100 {
        let mut rules = with_roads(hiding_rules());
        rules.roads.as_mut().unwrap().metal_per_tile = 1;
        rules.roads.as_mut().unwrap().cut_radius_per_size = 512;
        rules.falls.blast_radius_per_size = 0;
        // Many zones at the edge of what is seen.
        rules.falls.first_zones = 20;
        rules.falls.first_slag = 40;
        rules.falls.near_pad_percent = 100;
        rules.falls.near_pad_distance = 5000;
        let falls = rules.falls.clone();
        let mut all_seen = rules.clone();
        all_seen.scouting = None;
        let (mut sim, mut open) = (sim_with(seed, rules), sim_with(seed, all_seen));
        let Some(pile) = sim.snapshot().piles.first().map(|pile| pile.id) else {
            continue;
        };
        give(&mut sim, Order::Gather { crew: 1, pile });
        run(&mut sim, WARNING_AT);
        run(&mut open, WARNING_AT);
        let seen = sim.seen();
        for zone in hidden_zones(&open, &sim) {
            let size = (zone.likely_size + 1).min(falls.largest_size) as i32;
            let away = |&(x, y): &(i32, i32)| {
                let (dx, dy) = (i64::from(x - zone.x), i64::from(y - zone.y));
                (dx * dx + dy * dy).isqrt() as i32
            };
            let middles = (0..64 * 64).filter(|&tile| seen[tile as usize] == 1);
            let middles = middles.map(|tile| (tile % 64 * 256 + 128, tile / 64 * 256 + 128));
            let closest = middles.min_by_key(away).unwrap();
            // Only slag that lands on this side of the zone could reach so far.
            let reach = size * 512;
            if !(reach + 256..reach + falls.zone_radius).contains(&away(&closest)) {
                continue;
            }
            let hidden = !sim.snapshot().zones.contains(&zone);
            let events = give(&mut sim, lay(8_320, 8_320, closest.0, closest.1));
            let laid = matches!(events[0], EventKind::Roads(RoadEvent::RoadLaid { .. }));
            if laid && hidden {
                assert!(
                    events.contains(&EventKind::ZoneForecast(zone)),
                    "seed {seed}"
                );
                told += 1;
            }
        }
    }
    assert!(told > 0);
}

#[test]
fn a_zone_that_could_cut_a_road_is_shown_at_once() {
    let mut rules = with_roads(hiding_rules());
    rules.roads.as_mut().unwrap().cut_radius_per_size = MAP_SIZE;
    let mut sims = (0..100).map(|seed| sim_with(seed, rules.clone()));
    let mut sim = sims
        .find(|sim| !sim.snapshot().piles.is_empty())
        .expect("some run starts with metal in sight");
    let pile = sim.snapshot().piles[0].id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    run(&mut sim, WARNING_AT);
    let hidden = sim.snapshot().scouting.unwrap().hidden_zones;
    assert!(hidden > 0);
    let pad = sim.snapshot().pad;
    let events = give(&mut sim, lay(pad.x, pad.y, pad.x + 5 * 256, pad.y));
    let shown = events
        .iter()
        .filter(|event| matches!(event, EventKind::ZoneForecast(_)));
    assert_eq!(shown.count(), hidden as usize);
    assert_eq!(sim.snapshot().scouting.unwrap().hidden_zones, 0);
}

/// The slag can be one size larger than forecast, so a zone is shown if even that could reach the
/// pad or a crew. `close_calls` makes sure that the runs hold cases which only that size reaches.
#[test]
fn the_player_is_warned_of_slag_one_size_larger_than_forecast() {
    let mut rules = hiding_rules();
    let scouting = rules.scouting.as_mut().unwrap();
    scouting.pad_sight = 1;
    scouting.crew_sight.glass_desert = 1;
    rules.falls.near_pad_percent = 0;
    let mut open_rules = rules.clone();
    open_rules.scouting = None;
    let blast =
        |zone: &ZoneView, size: u32| zone.radius + size as i32 * rules.falls.blast_radius_per_size;
    let (mut close_to_pad, mut close_to_crew) = (0, 0);
    for seed in 0..60 {
        let (mut sim, mut open) = (
            sim_with(seed, rules.clone()),
            sim_with(seed, open_rules.clone()),
        );
        for sim in [&mut sim, &mut open] {
            give(sim, move_crew(1, 3000, 3000));
            run(sim, WARNING_AT);
        }
        let crews = sim.snapshot().crews;
        let pad = sim.snapshot().pad;
        let hidden = hidden_zones(&open, &sim);
        for zone in open.snapshot().zones {
            let reaches = |size: u32, x: i32, y: i32, extra: i32| {
                let reach = i64::from(blast(&zone, size) + extra);
                let (dx, dy) = (i64::from(zone.x - x), i64::from(zone.y - y));
                dx * dx + dy * dy <= reach * reach
            };
            let pad_hit = |size| reaches(size, pad.x, pad.y, rules.pad.radius);
            let crew_hit = |size| crews.iter().any(|crew| reaches(size, crew.x, crew.y, 0));
            let most = (zone.likely_size + 1).min(rules.falls.largest_size);
            if hidden.contains(&zone) {
                assert!(!pad_hit(most) && !crew_hit(most), "seed {seed}: {zone:?}");
            } else if gap_to_seen(&sim, &zone) > zone.radius.pow(2) {
                let usual = zone.likely_size;
                close_to_pad += u32::from(pad_hit(most) && !pad_hit(usual) && !crew_hit(most));
                close_to_crew += u32::from(crew_hit(most) && !crew_hit(usual) && !pad_hit(most));
            }
        }
    }
    assert!(close_to_pad > 0 && close_to_crew > 0);
}

#[test]
fn a_shield_with_a_wider_dome_shows_the_zones_it_would_meet() {
    let hidden = |part: bool| {
        let mut rules = free_upgrades(hiding_rules());
        rules.shields.radius = 1200;
        rules.falls.near_pad_percent = 0;
        rules.falls.blast_radius_per_size = 0;
        let dome = &mut rules.upgrades.as_mut().unwrap().parts[0];
        dome.changes = Changes::Shield {
            radius_percent: 1000,
            damage_percent: 100,
        };
        let mut sim = sim_with(1, rules);
        if part {
            fit(&mut sim, "tuned_dome", 1);
        }
        run(&mut sim, WARNING_AT);
        sim.snapshot().scouting.unwrap().hidden_zones
    };
    assert!(hidden(false) > 0);
    assert_eq!(hidden(true), 0);
}

/// With slag that reaches everything, every zone could harm the pad, so none may be hidden.
#[test]
fn a_zone_that_could_do_harm_is_never_hidden() {
    let mut rules = hiding_rules();
    rules.falls.blast_radius_per_size = MAP_SIZE;
    let mut sim = sim_with(1, rules);
    run(&mut sim, WARNING_AT);
    assert_eq!(sim.snapshot().zones.len(), 4);
}

#[test]
fn unseen_slag_is_heard_but_not_placed() {
    let mut heard = 0;
    for seed in 0..10 {
        let mut sim = hiding(seed);
        run(&mut sim, WARNING_AT);
        let hidden = sim.snapshot().scouting.unwrap().hidden_zones;
        let events = kinds(run(&mut sim, SALVAGE_AT - WARNING_AT));
        let unseen = events.iter().filter(|event| {
            matches!(
                event,
                EventKind::Scouting(ScoutingEvent::SlagLandedUnseen { .. })
            )
        });
        assert_eq!(unseen.count() as u32, hidden, "seed {seed}");
        heard += hidden;
        for event in events {
            if let EventKind::SlagLanded { pile, x, y, .. } = event {
                assert!(seen_at(&sim, x, y));
                assert!(sim.snapshot().piles.iter().any(|other| other.id == pile));
            }
        }
    }
    assert!(heard > 0);
}

#[test]
fn the_type_of_region_sets_how_far_crews_see() {
    let seen = |region| {
        let mut rules = hiding_rules();
        let rules_here = rules.scouting.as_mut().unwrap();
        rules_here.pad_sight = 1;
        rules_here.crew_sight.glass_desert = 9;
        let sim = Sim::new(1, rules, region).unwrap();
        sim.snapshot().scouting.unwrap().seen_tiles
    };
    // Flat land counts as a glass desert, and land from a seed as a canyon.
    let canyon = Region::generate(1, RegionPos { x: 0, y: 0 });
    assert!(seen(canyon) < seen(Region::flat()));
}

#[test]
fn bad_scouting_numbers_are_refused() {
    let with = |change: fn(&mut ScoutingRules)| {
        let mut rules = hiding_rules();
        change(rules.scouting.as_mut().unwrap());
        Sim::new(1, rules, Region::flat()).unwrap_err()
    };
    assert!(
        with(|rules| rules.crew_sight.canyon = 0).starts_with("scouting.json: crew_sight canyon")
    );
    assert!(with(|rules| rules.pad_sight = 65).contains("pad_sight"));
    assert!(with(|rules| rules.building_sight = 17).contains("building_sight"));
    assert!(with(|rules| rules.goal_percent = 101).contains("goal_percent"));
}

/// Everything it says can be worked out from the snapshot, and what stays hidden stays put.
#[test]
fn a_beacon_neither_calls_nor_gives_away_hidden_slag() {
    let (mut left_out, mut may_shrink_out_of_sight) = (0, 0);
    for seed in 0..40 {
        let mut rules = hiding_rules();
        rules.beacon = Some(BeaconRules {
            metal_cost: 1,
            reach: MAP_SIZE,
            hold: 5,
        });
        rules.pad.health = 10_000;
        // Enough to tell the count of hidden zones from what each of them weighs.
        (rules.falls.first_zones, rules.falls.first_slag) = (5, 9);
        let largest = rules.falls.largest_size;
        let mut sim = sim_with(seed, rules);
        for pile in sim.snapshot().piles.iter().take(3) {
            let crew = 1 + pile.id % 3;
            give(
                &mut sim,
                Order::Gather {
                    crew,
                    pile: pile.id,
                },
            );
        }
        run(&mut sim, WARNING_AT);
        let now = sim.snapshot();
        let pad = (now.pad.x, now.pad.y);
        let unseen = (0..64)
            .flat_map(|y| (0..64).map(move |x| (x * 256, y * 256)))
            .find(|&(x, y)| !seen_at(&sim, x, y))
            .unwrap();
        let reason = RefusedReason::NotSeen;
        assert_eq!(
            sim.beacon_spot(unseen.0, unseen.1).unwrap().refused,
            Some(reason)
        );
        let order = |(x, y)| Order::Beacon(BeaconOrder::PlaceBeacon { x, y });
        assert_eq!(
            give(&mut sim, order(unseen)),
            [EventKind::OrderRefused { reason }]
        );

        let call = sim.beacon_spot(pad.0, pad.1).unwrap().call;
        let scouting = now.scouting.unwrap();
        let shown: u32 = now.zones.iter().map(|zone| zone.likely_size).sum();
        let hidden = scouting.hidden_zones;
        let hidden_can_shrink = hidden.min(scouting.fall_slag - shown - hidden);
        let is_called = |zone: &&ZoneView| call.takes.contains(&zone.zone);
        assert_eq!(now.zones.iter().filter(is_called).count(), call.takes.len());
        let called = now.zones.iter().filter(is_called);
        let grow = called.filter(|zone| zone.likely_size < largest).count() as u32;
        let others = now.zones.iter().filter(|zone| !is_called(zone));
        let shrink = others.filter(|zone| zone.likely_size > 1).count() as u32;
        assert_eq!(
            call.largest_size,
            call.size + grow.min(shrink + hidden_can_shrink),
            "seed {seed}"
        );
        may_shrink_out_of_sight += u32::from(shrink < grow && hidden_can_shrink > 0);

        if now.metal == 0 || call.takes.is_empty() {
            continue;
        }
        give(&mut sim, order(pad));
        let events = kinds(run(&mut sim, SALVAGE_AT - WARNING_AT));
        let unseen = events.iter().filter(|event| {
            matches!(
                event,
                EventKind::Scouting(ScoutingEvent::SlagLandedUnseen { .. })
            )
        });
        assert_eq!(unseen.count() as u32, hidden, "seed {seed}");
        left_out += hidden;
    }
    assert!(left_out > 0 && may_shrink_out_of_sight > 0);
}

/// The same run twice, and only one of them hides anything.
#[test]
fn a_wall_does_not_give_away_slag_nobody_has_found() {
    let mut kept_back = 0;
    for seed in 0..20 {
        let [mut open, mut hidden] = [rules(), hiding_rules()].map(|mut rules| {
            rules.walls = Some(WallRules {
                health: 60,
                distance: 768,
                damage_per_size: 15,
                metal_per_second: 1,
                health_per_metal: 3,
                health_per_slag_metal: 6,
                slag_reach: MAP_SIZE,
                trapped_sizes: 2,
                traps_from_health: 21,
                crumbles: 40,
                tells_side: true,
            });
            rules.pad.health = 10_000;
            sim_with(seed, rules)
        });
        run(&mut open, 2 * CYCLE);
        run(&mut hidden, 2 * CYCLE);
        let now = hidden.snapshot();
        let (open, hidden) = (open.snapshot().walls.unwrap(), now.walls.unwrap());
        assert_eq!(open.leans_to, hidden.leans_to);
        for (open, hidden) in open.sides.iter().zip(&hidden.sides) {
            let is_known = |slag| now.piles.iter().any(|pile| pile.id == slag);
            assert!(hidden.slag.is_none_or(is_known), "seed {seed}: {hidden:?}");
            kept_back += u32::from(open.slag.is_some_and(|slag| !is_known(slag)));
        }
    }
    assert!(kept_back > 0);
}

/// The zone still lands in its own place, so the beacon must not claim it.
#[test]
fn a_beacon_that_called_nothing_does_not_claim_a_zone_uncovered_later() {
    const REACH: i32 = 3000;
    let mut uncovered = 0;
    for seed in 0..60 {
        let mut rules = hiding_rules();
        rules.beacon = Some(BeaconRules {
            metal_cost: 1,
            reach: REACH,
            hold: 5,
        });
        rules.pad.health = 10_000;
        rules.crews.health = 10_000;
        rules.falls.near_pad_percent = 0;
        let mut sim = sim_with(seed, rules);
        // It takes some metal in sight to pay with.
        let Some(pile) = sim.snapshot().piles.first().map(|pile| pile.id) else {
            continue;
        };
        give(&mut sim, Order::Gather { crew: 1, pile });
        run(&mut sim, WARNING_AT);
        let now = sim.snapshot();
        let from_pad = |&(x, y): &(i32, i32)| (x - now.pad.x).pow(2) + (y - now.pad.y).pow(2);
        let calls_nothing = |&(x, y): &(i32, i32)| {
            let spot = sim.beacon_spot(x, y).unwrap();
            spot.refused.is_none() && spot.call.takes.is_empty()
        };
        let furthest = (0..64 * 64)
            .map(|tile| (tile % 64 * 256, tile / 64 * 256))
            .filter(calls_nothing)
            .max_by_key(from_pad);
        let Some((x, y)) = furthest else { continue };
        give(&mut sim, Order::Beacon(BeaconOrder::PlaceBeacon { x, y }));
        run(&mut sim, FALL_AT - WARNING_AT);
        for crew in 1..=3 {
            let away = |at: i32, pad: i32| (2 * at - pad).clamp(0, MAP_SIZE - 1);
            let (x, y) = (away(x, now.pad.x), away(y, now.pad.y));
            give(&mut sim, move_crew(crew, x, y));
        }
        for _ in FALL_AT..SALVAGE_AT - 1 {
            for event in kinds(sim.advance()) {
                if let EventKind::ZoneForecast(zone) = event {
                    let far = (zone.x - x).pow(2) + (zone.y - y).pow(2);
                    uncovered += u32::from(far <= REACH * REACH);
                }
            }
            let beacon = sim.snapshot().beacon.unwrap().standing.unwrap();
            assert_eq!(beacon.call, BeaconCall::default(), "seed {seed}");
        }
    }
    assert!(uncovered > 0);
}

fn in_view_at(sim: &Sim, x: i32, y: i32) -> bool {
    sim.in_view()[(y / 256 * 64 + x / 256) as usize] == 1
}

#[test]
fn everything_is_in_view_while_scouting_is_off() {
    assert_eq!(sim(1).in_view(), [1; 64 * 64]);
}

#[test]
fn ground_is_in_view_only_while_a_standing_crew_is_near() {
    let mut sim = hiding(1);
    let (x, y) = (1000, 1000);
    give(&mut sim, move_crew(1, x, y));
    run(&mut sim, 400);
    assert!(in_view_at(&sim, x, y));
    give(&mut sim, move_crew(1, 5000, 1000));
    let number = |sim: &Sim| sim.snapshot().scouting.unwrap().view_number;
    let mut changes = 0;
    for _ in 0..400 {
        let before = (sim.in_view(), number(&sim));
        sim.advance();
        let now = sim.in_view();
        let mut tiles = now.iter().zip(sim.seen());
        assert!(tiles.all(|(&in_view, seen)| in_view <= seen));
        assert_eq!(now == before.0, number(&sim) == before.1);
        changes += u32::from(now != before.0);
    }
    assert!(changes > 5);
    assert!(seen_at(&sim, x, y) && !in_view_at(&sim, x, y));
    assert!(in_view_at(&sim, 5000, 1000));
}

#[test]
fn the_pad_always_sees() {
    let mut sim = hiding(1);
    for (crew, x) in [(1, 1000), (2, 3000), (3, 5000)] {
        give(&mut sim, move_crew(crew, x, 1000));
    }
    run(&mut sim, 500);
    let pad = sim.snapshot().pad;
    let (near, beyond) = (pad.x + 6 * 256, pad.x + 7 * 256);
    assert!(in_view_at(&sim, near, pad.y) && !in_view_at(&sim, beyond, pad.y));
}

#[test]
fn a_crew_that_is_down_sees_nothing() {
    let mut rules = hiding_rules();
    rules.weather = super::weather::rules_with_fog().weather;
    let weather = rules.weather.as_mut().unwrap();
    (weather.first_fall, weather.falls_between) = (2, 1);
    weather.acid_fog.crew_damage_per_second = 100;
    rules.falls.blast_radius_per_size = 0;
    rules.pad.health = 10_000;
    let mut sim = sim_with(1, rules);
    give(&mut sim, move_crew(1, 1000, 1000));
    run(&mut sim, CYCLE + WARNING_AT - 1);
    assert!(in_view_at(&sim, 1000, 1000));
    run(&mut sim, 20);
    assert_eq!(sim.snapshot().crews[0].health, 0);
    assert!(!in_view_at(&sim, 1000, 1000));
}

/// Crew 1 has paid for a shed with metal it found, and gone home. Also says where the shed is.
fn with_shed(rules: Rules) -> (Sim, i32, i32) {
    let mut rules = with_buildings(rules);
    // Weak enough for one fall to ruin it.
    rules.buildings.as_mut().unwrap().kinds[0].health = 10;
    let mut sim = sim_with(1, rules);
    let pile = super::sim(1).snapshot().piles[0].clone();
    let (x, y) = (pile.x, pile.y);
    give(&mut sim, move_crew(1, x, y));
    run(&mut sim, 600);
    let gather = Order::Gather {
        crew: 1,
        pile: pile.id,
    };
    give(&mut sim, gather);
    run(&mut sim, 50);
    let events = give(&mut sim, place("shed", x, y));
    assert!(matches!(events[0], EventKind::Buildings(_)), "{events:?}");
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    run(&mut sim, 600);
    (sim, x, y)
}

#[test]
fn a_building_keeps_the_ground_around_it_in_view() {
    let (sim, x, y) = with_shed(hiding_rules());
    let (near, beyond) = (x + 2 * 256, x + 3 * 256);
    assert!(in_view_at(&sim, x, y) && in_view_at(&sim, near, y));
    assert!(seen_at(&sim, beyond, y) && !in_view_at(&sim, beyond, y));
}

#[test]
fn a_building_shows_no_ground_that_nobody_has_seen() {
    let mut rules = hiding_rules();
    rules.scouting.as_mut().unwrap().building_sight = 16;
    let (sim, x, y) = with_shed(rules);
    let (in_view, seen) = (sim.in_view(), sim.seen());
    assert!(
        in_view
            .iter()
            .zip(&seen)
            .all(|(in_view, seen)| in_view <= seen)
    );
    let far = [(-10, 0), (10, 0), (0, -10), (0, 10)];
    let mut far = far.map(|(dx, dy)| (x + dx * 256, y + dy * 256)).into_iter();
    let on_map = |at: i32| (0..64 * 256).contains(&at);
    assert!(far.any(|(x, y)| on_map(x) && on_map(y) && !seen_at(&sim, x, y)));
}

#[test]
fn a_ruin_sees_nothing() {
    let mut rules = hiding_rules();
    rules.falls.blast_radius_per_size = 16_384;
    rules.pad.health = 10_000;
    rules.crews.health = 10_000;
    rules.shields.start.clear();
    let (mut sim, x, y) = with_shed(rules);
    assert!(in_view_at(&sim, x, y));
    let steps = SALVAGE_AT - sim.step();
    run(&mut sim, steps);
    assert_eq!(sim.snapshot().buildings.unwrap().placed[0].health, 0);
    assert!(seen_at(&sim, x, y) && !in_view_at(&sim, x, y));
}

#[test]
fn a_loaded_run_has_the_same_ground_in_view() {
    let mut sim = hiding(1);
    give(&mut sim, move_crew(1, 1000, 1000));
    run(&mut sim, 200);
    let saved = sim.save("test", Land::Flat);
    let (loaded, _) = Sim::load(&saved).unwrap();
    assert_eq!(loaded.in_view(), sim.in_view());
    assert_eq!(loaded.snapshot().scouting, sim.snapshot().scouting);
}

#[test]
fn a_loaded_run_has_the_same_ground_to_scout() {
    let mut rules = hiding_rules();
    rules.crews.walk_around = true;
    rules.scouting.as_mut().unwrap().pad_sight = 25;
    let land = Land::Generated;
    let sim = Sim::new(1, rules, land.region(1)).unwrap();
    let scouting = sim.snapshot().scouting.unwrap();
    assert!(scouting.seen_percent > scouting.seen_tiles * 100 / 4096);
    let (loaded, _) = Sim::load(&sim.save("test", land)).unwrap();
    assert_eq!(loaded.snapshot().scouting, Some(scouting));
}

/// Who stopped because of slag that came to light, and when.
fn stopped(events: &[Event]) -> Vec<(u32, u32)> {
    let only = events.iter().filter_map(|event| match event.kind {
        EventKind::CrewFinished {
            crew,
            reason: FinishedReason::SlagAhead,
            ..
        } => Some((event.step, crew)),
        _ => None,
    });
    only.collect()
}

/// How far the worst slag of this zone could hurt a crew.
fn danger(zone: &ZoneView) -> f64 {
    let falls = rules().falls;
    let worst = falls.largest_size.min(zone.likely_size + 1) as i32;
    f64::from(falls.zone_radius + worst * falls.blast_radius_per_size)
}

fn away(sim: &Sim, zone: &ZoneView) -> f64 {
    let crew = &sim.snapshot().crews[0];
    f64::from(crew.x - zone.x).hypot(f64::from(crew.y - zone.y))
}

/// The warning begins with one zone hidden, and crew 1 sets off for the middle of it.
fn walk_into_the_unknown(mut rules: Rules, sight: u32) -> (Sim, ZoneView) {
    (rules.falls.first_zones, rules.falls.first_slag) = (1, 2);
    rules.falls.near_pad_percent = 0;
    rules.crews.speed_per_second = 2000;
    let crew_sight = &mut rules.scouting.as_mut().unwrap().crew_sight;
    crew_sight.glass_desert = sight;
    let mut open = rules.clone();
    open.scouting = None;
    let found = (0..).find_map(|seed| {
        let (mut sim, mut open) = (sim_with(seed, rules.clone()), sim_with(seed, open.clone()));
        run(&mut sim, WARNING_AT);
        run(&mut open, WARNING_AT);
        let zone = hidden_zones(&open, &sim).pop()?;
        Some((sim, zone))
    });
    let (mut sim, zone) = found.unwrap();
    give(&mut sim, move_crew(1, zone.x, zone.y));
    (sim, zone)
}

#[test]
fn a_crew_stops_at_the_edge_of_slag_it_uncovers() {
    for sight in [1, 4, 30] {
        let (mut sim, zone) = walk_into_the_unknown(hiding_rules(), sight);
        let mut events = Vec::new();
        while stopped(&events).is_empty() {
            assert!(sim.step() < FALL_AT, "it never stopped");
            events.extend(sim.advance());
            // Also while it has yet to come to the edge of what it has seen from afar.
            let (loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
            assert_eq!(loaded.checksum(), sim.checksum());
        }
        let told = EventKind::ZoneForecast(zone.clone());
        assert!(events.iter().any(|event| event.kind == told));
        let (far, step) = (away(&sim, &zone), 200.0);
        let edge = danger(&zone);
        assert!(far > edge && far <= edge + step, "{far} {edge}");
        let crew = &sim.snapshot().crews[0];
        assert_eq!(crew.task, TaskKind::Idle);
        run(&mut sim, 20);
        assert_eq!(away(&sim, &zone), far, "it waits there for an order");

        // The player has read the forecast, so the same order is meant.
        give(&mut sim, move_crew(1, zone.x, zone.y));
        let events = run(&mut sim, 60);
        assert_eq!(stopped(&events), []);
        assert_eq!(away(&sim, &zone), 0.0);
    }
}

#[test]
fn a_crew_goes_on_if_the_rule_is_off_or_the_player_knew() {
    let mut rules = hiding_rules();
    rules.scouting.as_mut().unwrap().stops_for_slag = false;
    let (mut sim, zone) = walk_into_the_unknown(rules, 4);
    assert_eq!(stopped(&run(&mut sim, 100)), []);
    assert_eq!(away(&sim, &zone), 0.0);

    // It sees the zone from afar. The player sends it on before it is there.
    let (mut sim, zone) = walk_into_the_unknown(hiding_rules(), 30);
    sim.advance();
    assert_eq!(sim.snapshot().zones, std::slice::from_ref(&zone));
    give(&mut sim, move_crew(1, zone.x, zone.y));
    assert_eq!(stopped(&run(&mut sim, 100)), []);
    assert_eq!(away(&sim, &zone), 0.0);
}

/// What the warning begins with is announced in time, also to a crew that is on its way.
#[test]
fn a_crew_goes_on_through_slag_that_was_announced_as_usual() {
    let mut rules = hiding_rules();
    rules.scouting.as_mut().unwrap().pad_sight = 64;
    let mut sim = sim_with(1, rules);
    run(&mut sim, WARNING_AT - 1);
    let mut later = sim_with(1, sim.rules().clone());
    run(&mut later, WARNING_AT);
    let zone = later.snapshot().zones[0].clone();
    give(&mut sim, move_crew(1, zone.x, zone.y));
    let events = run(&mut sim, FALL_AT - WARNING_AT);
    assert_eq!(stopped(&events), []);
    assert_eq!(away(&sim, &zone), 0.0);
}

#[test]
fn a_crew_on_its_way_home_never_stops_for_slag() {
    let mut rules = hiding_rules();
    rules.falls.first_zones = 12;
    rules.falls.first_slag = 24;
    rules.falls.near_pad_percent = 0;
    let (mut surprised, mut stopped_moving) = (0, 0);
    for seed in 0..10 {
        for home in [true, false] {
            let mut sim = sim_with(seed, rules.clone());
            let pad = sim.snapshot().pad;
            // Out along two sides of a triangle, so that the third is new ground.
            give(&mut sim, move_crew(1, 300, pad.y));
            run(&mut sim, WARNING_AT / 2);
            give(&mut sim, move_crew(1, 300, 300));
            run(&mut sim, WARNING_AT / 2);
            let order = Order::ShelterCrew { crew: 1 };
            give(
                &mut sim,
                if home {
                    order
                } else {
                    move_crew(1, pad.x, pad.y)
                },
            );
            let events = run(&mut sim, FALL_AT - WARNING_AT);
            let stops = stopped(&events).len();
            if home {
                let is_forecast = |event: &&Event| matches!(event.kind, EventKind::ZoneForecast(_));
                surprised += events.iter().filter(is_forecast).count();
                assert_eq!(stops, 0);
            } else {
                stopped_moving += stops;
            }
        }
    }
    assert!(surprised > 0 && stopped_moving > 0);
}

/// The player placed the beacon, so where the slag comes down is no surprise.
#[test]
fn a_crew_never_stops_inside_slag_that_a_beacon_called() {
    let mut called = 0;
    for seed in 0..48 {
        let mut rules = hiding_rules();
        rules.scouting.as_mut().unwrap().crew_sight.glass_desert = 12;
        rules.falls.near_pad_percent = 0;
        rules.beacon = Some(BeaconRules {
            metal_cost: 1,
            reach: 4000,
            hold: 5,
        });
        let mut sim = sim_with(seed, rules);
        // It takes some metal in sight to pay with.
        let Some(pile) = sim.snapshot().piles.first().map(|pile| pile.id) else {
            continue;
        };
        give(&mut sim, Order::Gather { crew: 2, pile });
        run(&mut sim, FALL_AT - 60);
        give(&mut sim, move_crew(1, 300, 300));
        let before = run(&mut sim, 59);
        if !stopped(&before).is_empty() {
            continue;
        }
        let crew = sim.snapshot().crews[0].clone();
        let (x, y) = (crew.x + 70, crew.y + 70);
        give(&mut sim, Order::Beacon(BeaconOrder::PlaceBeacon { x, y }));
        let events = run(&mut sim, 20);
        let answered = events.iter().any(|event| {
            matches!(
                event.kind,
                EventKind::Beacon(BeaconEvent::BeaconAnswered { .. })
            )
        });
        called += u32::from(answered);
        let stops = stopped(&events);
        assert!(
            !answered || stops.iter().all(|&(_, crew)| crew != 1),
            "{seed}"
        );
    }
    assert!(called > 0);
}

/// A crew that was at work as a zone came to light does not know of it on the next trip that the
/// same order takes.
#[test]
fn a_crew_that_brings_in_metal_stops_for_what_came_to_light_while_it_gathered() {
    let mut stops = 0;
    for seed in 0..60 {
        let mut rules = super::carry::with_carrying(hiding_rules());
        (rules.falls.first_zones, rules.falls.first_slag) = (12, 24);
        rules.falls.near_pad_percent = 0;
        rules.crews.gather_per_second = 1;
        let mut open = rules.clone();
        open.scouting = None;
        let piles = sim_with(seed, open).snapshot().piles;
        let mut sim = sim_with(seed, rules);
        let pad = sim.snapshot().pad;
        let far = |pile: &PileView| (pile.x - pad.x).pow(2) + (pile.y - pad.y).pow(2);
        let pile = piles.iter().max_by_key(|pile| far(pile)).unwrap();
        let (x, y) = (pile.x, pile.y);
        give(&mut sim, move_crew(1, x, y));
        run(&mut sim, WARNING_AT - 100);
        let pile = pile.id;
        give(&mut sim, Order::Gather { crew: 1, pile });
        run(&mut sim, 101);
        // The others find new ground beside its way home.
        let beside = |x: i32, by: i32| (x + by).clamp(0, MAP_SIZE - 1);
        give(&mut sim, move_crew(2, beside(x, 2000), beside(y, -2000)));
        give(&mut sim, move_crew(3, beside(x, -2000), beside(y, 2000)));
        let known: Vec<u32> = sim.snapshot().zones.iter().map(|zone| zone.zone).collect();
        let mut new: Vec<ZoneView> = Vec::new();
        let mut was = sim.snapshot().crews[0].clone();
        while sim.step() < SALVAGE_AT {
            let events = sim.advance();
            let now = sim.snapshot();
            let crew = now.crews[0].clone();
            if stopped(&events).iter().any(|&(_, id)| id == 1) {
                stops += u32::from(was.task == TaskKind::Deliver);
                break;
            }
            if crew.health == 0 || crew.task == TaskKind::Shelter {
                break;
            }
            for zone in &new {
                let far = |x: i32, y: i32| f64::from(x - zone.x).hypot(f64::from(y - zone.y));
                let edge = danger(zone);
                let enters = far(crew.x, crew.y) < edge - 1.0 && far(was.x, was.y) > edge + 1.0;
                assert!(!enters || !now.zones.contains(zone), "seed {seed}");
            }
            let is_new = |zone: &&ZoneView| !known.contains(&zone.zone) && !new.contains(zone);
            let found: Vec<ZoneView> = now.zones.iter().filter(is_new).cloned().collect();
            new.extend(found);
            was = crew;
        }
    }
    assert!(stops > 0);
}

#[test]
fn a_crew_that_would_stop_in_the_danger_of_another_zone_goes_to_the_shelter() {
    let (mut waited, mut left) = (0, 0);
    for seed in 0..40 {
        let mut rules = hiding_rules();
        (rules.falls.first_zones, rules.falls.first_slag) = (12, 24);
        rules.falls.near_pad_percent = 0;
        let mut sim = sim_with(seed, rules);
        give(&mut sim, Order::SetShelterAlone { on: true });
        run(&mut sim, WARNING_AT);
        give(&mut sim, move_crew(1, 300, 300));
        while sim.step() < FALL_AT {
            let events = sim.advance();
            if stopped(&events).is_empty() {
                continue;
            }
            let now = sim.snapshot();
            let ahead = |zone: &ZoneView| away(&sim, zone) - danger(zone);
            let nearest = now.zones.iter().map(ahead).fold(f64::MAX, f64::min);
            if nearest < -1.0 {
                assert_eq!(now.crews[0].task, TaskKind::Shelter);
                left += 1;
            } else if nearest > 1.0 {
                assert_eq!(now.crews[0].task, TaskKind::Idle);
                waited += 1;
            }
            break;
        }
    }
    assert!(waited > 0 && left > 0, "{waited} {left}");
}
