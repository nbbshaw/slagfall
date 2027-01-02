use slagfall_sim::{
    BeaconEvent, BeaconOrder, MastKind, MastRules, RealSlag, RoughEvent, RoughRules, ScoutingEvent,
    WeatherKind, ZoneView,
};

use super::buildings::{place, with_buildings};
use super::*;

const NAME: &str = "watch_mast";
const REACH: i32 = 2048;
/// Steps before its slag lands at which a zone shows exactly, anywhere and near a mast.
const USUAL: u32 = 100;
const SOONER: u32 = 300;

/// Every zone starts out rough, and a mast costs hardly anything and is ready after 5 seconds.
pub(super) fn mast_rules() -> Rules {
    let mut rules = with_buildings(rules());
    rules.falls.rough = Some(RoughRules {
        first_fall: 1,
        radius: 1536,
        exact_seconds: USUAL / STEPS_PER_SECOND,
        narrows: None,
    });
    let mut building = rules.buildings.as_ref().unwrap().kinds[0].clone();
    building.name = NAME.into();
    building.price.metal = 1;
    building.build_seconds = 5;
    rules.masts = Some(MastRules {
        masts: vec![MastKind {
            building,
            reach: REACH,
            exact_seconds: SOONER / STEPS_PER_SECOND,
            shows_spot: true,
            shows_size: true,
        }],
    });
    rules.pad.health = 10_000;
    rules.crews.speed_per_second = MAP_SIZE;
    rules.crews.gather_per_second = 40;
    rules
}

/// Goes by the rough area, as the player sees it.
fn is_near(mast: (i32, i32), zone: &ZoneView) -> bool {
    assert!(zone.rough);
    let (dx, dy) = (i64::from(mast.0 - zone.x), i64::from(mast.1 - zone.y));
    dx * dx + dy * dy <= i64::from(REACH).pow(2)
}

/// Each zone that shows exactly in these events, by the event and not by its forecast.
fn exact(events: &[Event]) -> Vec<(u32, ZoneView)> {
    let only = events.iter().filter_map(|event| match &event.kind {
        EventKind::Rough(RoughEvent::ZoneExact(zone)) => Some((event.step, zone.clone())),
        _ => None,
    });
    only.collect()
}

fn mast(sim: &Sim) -> slagfall_sim::BuildingView {
    sim.snapshot().buildings.unwrap().placed[0].clone()
}

fn forecast(events: &[Event], id: u32) -> Option<ZoneView> {
    events.iter().find_map(|event| match &event.kind {
        EventKind::ZoneForecast(zone) if zone.zone == id => Some(zone.clone()),
        _ => None,
    })
}

/// When and where the slag of this zone comes down, and its size.
fn landing(events: &[Event], id: u32) -> Option<(u32, (i32, i32), u32)> {
    events.iter().find_map(|event| match event.kind {
        EventKind::SlagLanded {
            zone, x, y, size, ..
        }
        | EventKind::ShieldHeld {
            zone, x, y, size, ..
        } if zone == id => Some((event.step, (x, y), size)),
        _ => None,
    })
}

/// Without what only a mast tells.
fn plain(mut zone: ZoneView) -> ZoneView {
    assert!(zone.by_mast.take().is_some());
    zone
}

/// Crew 1 gathers enough for a few things, which takes 4 seconds.
fn earn(sim: &mut Sim) {
    // With scouting on, the pile has to be found first.
    let seed = sim.snapshot().seed.parse().unwrap();
    let pile = sim_with(seed, mast_rules()).snapshot().piles[0].clone();
    give(sim, move_crew(1, pile.x, pile.y));
    run(sim, 20);
    give(sim, Order::Gather { crew: 1, pile: 1 });
    run(sim, 20);
    assert!(sim.snapshot().metal >= 10);
}

fn run_to(sim: &mut Sim, step: u32) -> Vec<Event> {
    let left = step - sim.step();
    run(sim, left)
}

/// Puts a mast up outside the pad, and says where its middle is.
pub(super) fn put_up(sim: &mut Sim) -> (i32, i32) {
    if sim.step() == 0 {
        earn(sim);
    }
    give(sim, place(NAME, 9_800, 8_300));
    let mast = mast(sim);
    (mast.x, mast.y)
}

#[test]
fn zones_near_a_mast_show_exactly_sooner_and_all_others_as_ever() {
    let (mut near, mut far, mut surprises) = (0, 0, 0);
    for seed in 0..40 {
        let mut rules = mast_rules();
        // Nothing can break it here.
        rules.masts.as_mut().unwrap().masts[0].building.health = 10_000;
        let mut without = sim_with(seed, rules.clone());
        let mut sim = sim_with(seed, rules);
        let at = put_up(&mut sim);
        let as_ever = run(&mut without, SALVAGE_AT);
        let told = run_to(&mut sim, SALVAGE_AT);
        let (usual, now) = (exact(&as_ever), exact(&told));
        assert_eq!((usual.len(), now.len()), (4, 4), "told once each");
        for (step, zone) in usual {
            let area = forecast(&told, zone.zone).unwrap();
            assert_eq!(Some(&area), forecast(&as_ever, zone.zone).as_ref());
            let found = now.iter().find(|(_, other)| other.zone == zone.zone);
            let found = found.unwrap().clone();
            if !is_near(at, &area) {
                assert_eq!(found, (step, zone), "seed {seed}");
                far += 1;
                continue;
            }
            let sight = found.1.by_mast.unwrap();
            assert!(sight.mast == 1 && !sight.may_move);
            let lands = step + USUAL;
            let (at, size) = (sight.spot.unwrap(), sight.slag.unwrap().size);
            assert_eq!(
                landing(&told, zone.zone),
                Some((lands, (at.x, at.y), size)),
                "seed {seed}"
            );
            let slag = RealSlag {
                size,
                blast_radius: 512 * size as i32,
                rare_metal: 9 * size,
            };
            assert_eq!(sight.slag, Some(slag));
            surprises += u32::from(size != zone.likely_size);
            assert_eq!(
                (found.0, plain(found.1)),
                (lands - SOONER, zone),
                "seed {seed}"
            );
            near += 1;
        }
    }
    assert!(
        near > 20 && far > 20 && surprises > 5,
        "{near} {far} {surprises}"
    );
}

/// The real place would tell more, so nothing a mast does may follow it.
#[test]
fn the_rough_area_decides_what_a_mast_sees() {
    let mut between = 0;
    for seed in 0..60 {
        let mut sim = sim_with(seed, mast_rules());
        let at = put_up(&mut sim);
        let events = run_to(&mut sim, SALVAGE_AT);
        for (_, zone) in exact(&events) {
            let area = forecast(&events, zone.zone).unwrap();
            let real = ZoneView {
                rough: true,
                ..zone.clone()
            };
            between += u32::from(is_near(at, &real) != is_near(at, &area));
            if !is_near(at, &area) {
                assert_eq!(zone.by_mast, None, "seed {seed}");
            }
        }
    }
    assert!(between > 5, "{between}");
}

#[test]
fn a_zone_that_a_mast_sees_as_the_warning_starts_is_exact_in_the_forecast() {
    let mut seen = 0;
    for seed in 0..20 {
        let mut rules = mast_rules();
        rules.masts.as_mut().unwrap().masts[0].exact_seconds = 1000;
        let mut sim = sim_with(seed, rules.clone());
        let at = put_up(&mut sim);
        let as_ever = run(&mut sim_with(seed, rules), WARNING_AT);
        let events = run_to(&mut sim, WARNING_AT);
        let zones = sim.snapshot().zones;
        for zone in &zones {
            assert_eq!(forecast(&events, zone.zone).as_ref(), Some(zone));
            let area = forecast(&as_ever, zone.zone).unwrap();
            assert_eq!(zone.rough, !is_near(at, &area), "seed {seed}");
            assert_eq!(zone.rough, zone.lands_at_step.is_none());
            seen += u32::from(!zone.rough);
        }
        let later = exact(&run_to(&mut sim, SALVAGE_AT));
        let rough = zones.iter().filter(|zone| zone.rough);
        assert_eq!(later.len(), rough.count(), "the others are not told twice");
        assert!(later.iter().all(|(_, zone)| zone.by_mast.is_none()));
    }
    assert!(seen > 10, "{seen}");
}

#[test]
fn two_masts_over_one_area_do_no_more_than_one() {
    let (mut one, mut two) = (sim_with(5, mast_rules()), sim_with(5, mast_rules()));
    put_up(&mut one);
    put_up(&mut two);
    give(&mut two, place(NAME, 10_056, 8_300));
    assert_eq!(two.snapshot().buildings.unwrap().placed.len(), 2);
    let seen_by_first = |events: &[Event]| {
        let mut exact = exact(events);
        exact.retain(|(_, zone)| zone.by_mast.is_some_and(|sight| sight.mast == 1));
        exact
    };
    let one = seen_by_first(&run_to(&mut one, SALVAGE_AT));
    assert!(!one.is_empty());
    assert_eq!(one, seen_by_first(&run_to(&mut two, SALVAGE_AT)));
}

/// A beacon is all that can still move slag. Until it calls, the zone says that it may move, and
/// every spot that does not is where the slag comes down.
#[test]
fn a_mast_is_never_wrong_about_a_spot_without_saying_so() {
    let (mut called, mut stayed) = (0, 0);
    let weather = {
        let gale = RECORDINGS.iter().find(|(name, _)| *name == "gale.json");
        let gale = Replay::from_json(gale.unwrap().1).unwrap().start().unwrap();
        gale.rules().weather.clone().unwrap()
    };
    for seed in 0..60 {
        let mut rules = mast_rules();
        let mast = &mut rules.masts.as_mut().unwrap().masts[0];
        (mast.exact_seconds, mast.building.health) = (1000, 10_000);
        rules.beacon.as_mut().unwrap().metal_cost = 1;
        // The first fall never has weather, so these look at the second.
        let has_gale = seed % 2 == 1;
        let start = if has_gale { CYCLE } else { 0 };
        if has_gale {
            rules.weather = Some(weather.clone());
            let weather = rules.weather.as_mut().unwrap();
            weather.regions.flat = vec![WeatherKind::Gale];
            (weather.first_fall, weather.chance_percent) = (2, 100);
        }
        let mut sim = sim_with(seed, rules);
        put_up(&mut sim);
        run_to(&mut sim, start + WARNING_AT);
        let zones = sim.snapshot().zones;
        assert_eq!(zones.iter().any(|zone| zone.drifts_to.is_some()), has_gale);
        let Some(seen) = zones.iter().find(|zone| zone.by_mast.is_some()) else {
            continue;
        };
        assert!(!seen.by_mast.unwrap().may_move, "no beacon stands yet");
        let (x, y) = (seen.x, seen.y);
        give(&mut sim, Order::Beacon(BeaconOrder::PlaceBeacon { x, y }));
        run(&mut sim, FALL_AT - WARNING_AT - 1);
        let before = sim.snapshot();
        let mut call = before.beacon.unwrap().standing.unwrap().call;
        call.takes.append(&mut call.may_take);
        let events = run(&mut sim, SALVAGE_AT - FALL_AT + 1);
        let taken = events.iter().find_map(|event| match &event.kind {
            EventKind::Beacon(BeaconEvent::BeaconAnswered { zones, .. }) => Some(zones.clone()),
            _ => None,
        });
        let taken = taken.unwrap_or_default();
        for zone in before.zones {
            let Some(sight) = zone.by_mast else {
                continue;
            };
            assert_eq!(sight.may_move, call.takes.contains(&zone.zone));
            if taken.contains(&zone.zone) {
                assert!(sight.may_move, "seed {seed}");
                called += 1;
            } else {
                let (_, at, size) = landing(&events, zone.zone).unwrap();
                let spot = sight.spot.unwrap();
                assert_eq!(((spot.x, spot.y), sight.slag.unwrap().size), (at, size));
                stayed += 1;
            }
        }
    }
    assert!(called > 10 && stayed > 5, "{called} {stayed}");
}

/// What a beacon called is another piece, so nothing the mast said of a zone holds for it.
#[test]
fn what_a_beacon_called_has_nothing_from_a_mast() {
    let mut rules = mast_rules();
    let mast = &mut rules.masts.as_mut().unwrap().masts[0];
    (mast.reach, mast.exact_seconds) = (MAP_SIZE, 1000);
    rules.beacon.as_mut().unwrap().metal_cost = 1;
    let mut sim = sim_with(2, rules);
    put_up(&mut sim);
    run_to(&mut sim, WARNING_AT);
    let zone = sim.snapshot().zones[0].clone();
    let (x, y) = (zone.x, zone.y);
    give(&mut sim, Order::Beacon(BeaconOrder::PlaceBeacon { x, y }));
    run(&mut sim, FALL_AT - WARNING_AT);
    let zones = sim.snapshot().zones;
    let (called, others): (Vec<_>, Vec<_>) = zones.iter().partition(|zone| zone.radius == 0);
    assert!(called.len() == 1 && called[0].by_mast.is_none());
    assert!(others.iter().all(|zone| zone.by_mast.is_some()));
}

#[test]
fn a_mast_tells_the_spot_and_the_size_only_if_its_rules_say_so() {
    for (spot, size) in [(true, false), (false, true), (false, false)] {
        let mut rules = mast_rules();
        let mast = &mut rules.masts.as_mut().unwrap().masts[0];
        (mast.reach, mast.exact_seconds) = (MAP_SIZE, 1000);
        (mast.shows_spot, mast.shows_size) = (spot, size);
        let mut sim = sim_with(1, rules);
        put_up(&mut sim);
        run_to(&mut sim, WARNING_AT);
        for zone in sim.snapshot().zones {
            let sight = zone.by_mast.unwrap();
            assert_eq!((sight.spot.is_some(), sight.slag.is_some()), (spot, size));
        }
    }
}

#[test]
fn a_mast_finished_late_shows_zones_at_once_and_what_it_showed_stays() {
    let mut shown = 0;
    for seed in 0..20 {
        let mut rules = mast_rules();
        rules.masts.as_mut().unwrap().masts[0].exact_seconds = 1000;
        let mut sim = sim_with(seed, rules);
        earn(&mut sim);
        run_to(&mut sim, WARNING_AT + 20);
        put_up(&mut sim);
        // It is of no use until it is finished.
        assert!(exact(&run(&mut sim, 49)).is_empty());
        assert!(sim.snapshot().zones.iter().all(|zone| zone.rough));
        let now = exact(&sim.advance());
        shown += now.len();
        give(
            &mut sim,
            Order::Buildings(BuildingOrder::RemoveBuilding { building: 1 }),
        );
        for _ in 0..50 {
            assert!(exact(&sim.advance()).is_empty());
            let zones = sim.snapshot().zones;
            for (_, zone) in &now {
                assert!(zones.contains(zone), "seed {seed}");
            }
            assert_eq!(zones.iter().filter(|zone| !zone.rough).count(), now.len());
        }
    }
    assert!(shown > 10, "{shown}");
}

#[test]
fn a_broken_mast_shows_nothing_until_it_is_repaired() {
    let mut rules = mast_rules();
    rules.masts.as_mut().unwrap().masts[0].building.health = 1;
    rules.masts.as_mut().unwrap().masts[0].reach = MAP_SIZE;
    rules.falls.blast_radius_per_size = MAP_SIZE;
    rules.shields.start.clear();
    rules.crews.health = 10_000;
    rules.crews.gather_per_second = 40;
    let mut sim = sim_with(1, rules);
    put_up(&mut sim);
    run_to(&mut sim, SALVAGE_AT);
    assert_eq!(mast(&sim).health, 0);
    let told = exact(&run(&mut sim, CYCLE));
    assert_eq!(told.len(), 5);
    assert!(
        told.iter()
            .all(|(step, zone)| zone.lands_at_step == Some(step + USUAL))
    );

    // Repaired in the calm, it sees again.
    let repair = BuildingOrder::RepairBuilding {
        crew: 1,
        building: 1,
    };
    give(&mut sim, Order::Buildings(repair));
    run(&mut sim, 50);
    assert!(mast(&sim).health > 0);
    let told = exact(&run(&mut sim, CYCLE - 600));
    assert!(
        told.iter()
            .any(|(step, zone)| zone.lands_at_step == Some(step + SOONER))
    );
}

/// Crews see little, so that many zones stay hidden.
fn scouting_rules() -> ScoutingRules {
    ScoutingRules {
        pad_sight: 5,
        crew_sight: CrewSight {
            glass_desert: 3,
            slag_sea: 3,
            fungus_forest: 3,
            polar_ice: 3,
            canyon: 3,
            megastructure: 3,
            caves: 3,
        },
        building_sight: 2,
        goal_percent: 60,
        stops_for_slag: true,
    }
}

/// Masts tell where zones are, and not that there is one.
#[test]
fn a_mast_says_nothing_of_a_zone_that_scouting_hides() {
    let (mut hidden, mut told) = (0, 0);
    for seed in 0..40 {
        let mut rules = mast_rules();
        let mast = &mut rules.masts.as_mut().unwrap().masts[0];
        (mast.reach, mast.exact_seconds) = (MAP_SIZE, 1000);
        rules.scouting = Some(scouting_rules());
        let mut sim = sim_with(seed, rules);
        earn(&mut sim);
        give(&mut sim, place(NAME, 9_216, 8_300));
        assert_eq!(sim.snapshot().buildings.unwrap().placed.len(), 1);
        let events = run_to(&mut sim, WARNING_AT);
        let zones = sim.snapshot().zones;
        let forecast = |event: &&Event| matches!(event.kind, EventKind::ZoneForecast(_));
        assert_eq!(events.iter().filter(forecast).count(), zones.len());
        assert!(zones.iter().all(|zone| !zone.rough));
        assert!(exact(&events).is_empty());
        told += zones.len();
        hidden += 4 - zones.len();
    }
    assert!(hidden > 10 && told > 10, "{hidden} {told}");
}

#[test]
fn falls_with_exact_zones_are_the_same_with_a_mast() {
    let start = || {
        let mut rules = mast_rules();
        rules.falls.rough.as_mut().unwrap().first_fall = 2;
        sim_with(3, rules)
    };
    let (mut plain, mut sim) = (start(), start());
    put_up(&mut sim);
    run(&mut plain, WARNING_AT);
    run_to(&mut sim, WARNING_AT);
    assert!(sim.snapshot().zones.iter().all(|zone| !zone.rough));
    assert_eq!(plain.snapshot().zones, sim.snapshot().zones);
    assert!(exact(&run_to(&mut sim, SALVAGE_AT)).is_empty());
}

#[test]
fn the_snapshot_says_what_a_mast_can_do() {
    let kinds = sim_with(1, mast_rules())
        .snapshot()
        .buildings
        .unwrap()
        .kinds;
    let masts: Vec<_> = kinds.iter().filter(|kind| kind.mast.is_some()).collect();
    assert_eq!(masts.len(), 1);
    assert_eq!(masts[0].kind, NAME);
    let text = serde_json::to_value(masts[0]).unwrap();
    assert_eq!(
        text["mast"],
        serde_json::json!({
            "reach": REACH,
            "exact_seconds": SOONER / STEPS_PER_SECOND,
            "shows_spot": true,
            "shows_size": true,
        })
    );
}

#[test]
fn the_shipped_mast_needs_rough_zones_and_buildings() {
    let with = |rough: bool, buildings: bool| {
        Rules::from_files(|name| {
            let mut file: serde_json::Value = serde_json::from_str(&content(name)).unwrap();
            match name {
                "falls" => file["rough"]["on"] = rough.into(),
                "buildings" => file["on"] = buildings.into(),
                "masts" => file["on"] = true.into(),
                _ => {}
            }
            file.to_string()
        })
    };
    assert!(with(true, true).unwrap().masts.is_some());
    for (rough, buildings, named) in [(false, true, "rough"), (true, false, "buildings.json")] {
        let error = with(rough, buildings).unwrap_err();
        assert!(error.starts_with("masts.json: "), "{error}");
        assert!(error.contains(named), "{error}");
    }
}

#[test]
fn a_mast_shares_its_name_with_no_other_building() {
    for (name, kept) in [
        ("watch_mast", true),
        ("power_generator", false),
        ("ground_gun", false),
        ("powder_workshop", false),
    ] {
        let rules = Rules::from_files(|file| {
            let mut text: serde_json::Value = serde_json::from_str(&content(file)).unwrap();
            match file {
                "falls" => text["rough"]["on"] = true.into(),
                "buildings" | "chains" | "power" | "waves" | "guns" => text["on"] = true.into(),
                "masts" => {
                    text["on"] = true.into();
                    text["masts"][0]["building"]["name"] = name.into();
                }
                _ => {}
            }
            text.to_string()
        });
        match rules {
            Ok(_) => assert!(kept, "{name}"),
            Err(why) => assert!(!kept && why.contains("given twice"), "{name}: {why}"),
        }
    }
}

#[test]
fn masts_out_of_range_are_refused() {
    let refusal = |change: fn(&mut MastKind)| {
        let mut rules = mast_rules();
        change(&mut rules.masts.as_mut().unwrap().masts[0]);
        Sim::new(1, rules, Region::flat()).err()
    };
    assert_eq!(refusal(|_| {}), None);
    // No sooner than without a mast would be no use.
    let error = refusal(|mast| mast.exact_seconds = USUAL / STEPS_PER_SECOND);
    assert!(error.unwrap().contains("exact_seconds"));
    assert!(refusal(|mast| mast.reach = 0).unwrap().contains("reach"));
    let twice = refusal(|mast| mast.building.name = "shed".into());
    assert!(twice.unwrap().contains("given twice"));
    assert_eq!(refusal(|mast| mast.reach = MAP_SIZE), None);
    let error = refusal(|mast| mast.reach = MAP_SIZE + 1);
    assert!(error.unwrap().contains("reach"));
    assert_eq!(refusal(|mast| mast.exact_seconds = 1001), None);
    let error = refusal(|mast| mast.exact_seconds = 1002);
    assert!(error.unwrap().contains("exact_seconds"));
    let mut same = mast_rules();
    let masts = &mut same.masts.as_mut().unwrap().masts;
    masts.push(masts[0].clone());
    let error = Sim::new(1, same, Region::flat()).err();
    assert!(error.unwrap().contains("given twice"));
    let mut none = mast_rules();
    none.masts.as_mut().unwrap().masts.clear();
    assert!(Sim::new(1, none, Region::flat()).is_err());
}

/// The same as when a zone becomes exact by itself, only sooner.
#[test]
fn a_crew_in_a_zone_that_a_mast_makes_exact_is_warned() {
    let mut warned = 0;
    for seed in 0..20 {
        let mut rules = mast_rules();
        rules.masts.as_mut().unwrap().masts[0].reach = MAP_SIZE;
        rules.crews.health = 10_000;
        rules.shields.start.clear();
        let mut sim = sim_with(seed, rules);
        put_up(&mut sim);
        run_to(&mut sim, WARNING_AT + 10);
        let area = sim.snapshot().zones[0].clone();
        give(&mut sim, move_crew(2, area.x, area.y));
        let events = run_to(&mut sim, SALVAGE_AT);
        for (index, event) in events.iter().enumerate() {
            let EventKind::Rough(RoughEvent::ZoneExact(zone)) = &event.kind else {
                continue;
            };
            assert!(zone.by_mast.is_some());
            let reach = i64::from(zone.radius + zone.blast_radius);
            let (dx, dy) = (i64::from(zone.x - area.x), i64::from(zone.y - area.y));
            let after = events[index + 1..]
                .iter()
                .map_while(|event| match event.kind {
                    EventKind::Rough(RoughEvent::CrewInZone {
                        crew,
                        zone,
                        lands_at_step,
                        ..
                    }) => Some((crew, zone, lands_at_step)),
                    _ => None,
                });
            let told = after.filter(|(crew, ..)| *crew == 2).collect::<Vec<_>>();
            if dx * dx + dy * dy <= reach * reach {
                assert_eq!(told, [(2, zone.zone, event.step + SOONER)], "seed {seed}");
                warned += 1;
            } else {
                assert!(told.is_empty(), "seed {seed}");
            }
        }
    }
    assert!(warned > 10, "{warned}");
}

#[test]
fn a_hidden_zone_that_a_mast_makes_exact_stays_untold() {
    let mut hidden = 0;
    for seed in 0..40 {
        let mut rules = mast_rules();
        rules.masts.as_mut().unwrap().masts[0].reach = MAP_SIZE;
        rules.scouting = Some(scouting_rules());
        let mut sim = sim_with(seed, rules);
        earn(&mut sim);
        give(&mut sim, place(NAME, 9_216, 8_300));
        run_to(&mut sim, WARNING_AT);
        while sim.step() < SALVAGE_AT {
            let events = sim.advance();
            let shown = sim.snapshot().zones;
            for (_, zone) in exact(&events) {
                assert!(shown.contains(&zone), "seed {seed}");
            }
            for event in &events {
                if let EventKind::Rough(RoughEvent::CrewInZone { zone, .. }) = event.kind {
                    assert!(shown.iter().any(|shown| shown.zone == zone), "seed {seed}");
                }
                if let EventKind::Scouting(ScoutingEvent::SlagLandedUnseen { .. }) = event.kind {
                    hidden += 1;
                }
            }
        }
    }
    assert!(hidden > 10, "{hidden}");
}

/// What a beacon may take depends on every zone the player knows, also those found in this step.
#[test]
fn a_zone_that_scouting_uncovers_says_at_once_whether_it_may_move() {
    let (mut may_move, mut together) = (0, 0);
    for seed in 0..200 {
        let mut rules = mast_rules();
        let mast = &mut rules.masts.as_mut().unwrap().masts[0];
        (mast.reach, mast.exact_seconds) = (MAP_SIZE, 1000);
        let mut scouting = scouting_rules();
        // Far enough to find several zones at once now and then.
        scouting.crew_sight.glass_desert = 8;
        rules.scouting = Some(scouting);
        rules.falls.first_zones = 12;
        rules.falls.first_slag = 12;
        let beacon = rules.beacon.as_mut().unwrap();
        (beacon.metal_cost, beacon.reach, beacon.hold) = (1, MAP_SIZE, 6 + seed as u32 % 6);
        let mut sim = sim_with(seed, rules);
        earn(&mut sim);
        give(&mut sim, place(NAME, 9_216, 8_300));
        run_to(&mut sim, WARNING_AT);
        // What comes to light is often just about the last that it can hold.
        let (x, y) = (10_200, 8_900);
        give(&mut sim, Order::Beacon(BeaconOrder::PlaceBeacon { x, y }));
        assert!(sim.snapshot().beacon.unwrap().standing.is_some());
        for (crew, x, y) in [(1, 15_000, 9_000), (2, 14_000, 4_000), (3, 14_000, 14_000)] {
            give(&mut sim, move_crew(crew, x, y));
        }
        while sim.step() < FALL_AT - 1 {
            let events = sim.advance();
            let now = sim.snapshot().zones;
            let found = now
                .iter()
                .filter_map(|zone| Some((forecast(&events, zone.zone)?, zone)));
            let mut new = 0;
            for (told, zone) in found {
                assert_eq!(&told, zone, "seed {seed}");
                may_move += u32::from(told.by_mast.unwrap().may_move);
                new += 1;
            }
            together += u32::from(new > 1);
        }
    }
    assert!(may_move > 10 && together > 3, "{may_move} {together}");
}

#[test]
fn nothing_may_move_once_the_fall_has_begun() {
    let (mut before, mut after) = (0, 0);
    for seed in 0..20 {
        let mut rules = mast_rules();
        let mast = &mut rules.masts.as_mut().unwrap().masts[0];
        (mast.reach, mast.exact_seconds) = (MAP_SIZE, 1000);
        // It is always in reach of more than it can hold.
        let beacon = rules.beacon.as_mut().unwrap();
        (beacon.metal_cost, beacon.reach, beacon.hold) = (1, MAP_SIZE, 2);
        let mut sim = sim_with(seed, rules);
        put_up(&mut sim);
        run_to(&mut sim, WARNING_AT);
        let (x, y) = (8_900, 8_900);
        give(&mut sim, Order::Beacon(BeaconOrder::PlaceBeacon { x, y }));
        let sights = |sim: &Sim| {
            let zones = sim.snapshot().zones.into_iter();
            zones.filter_map(|zone| zone.by_mast).collect::<Vec<_>>()
        };
        run_to(&mut sim, FALL_AT - 1);
        before += sights(&sim).iter().filter(|sight| sight.may_move).count();
        sim.advance();
        let left = sights(&sim);
        assert!(left.iter().all(|sight| !sight.may_move), "seed {seed}");
        after += left.len();
    }
    assert!(before > 10 && after > 10, "{before} {after}");
}

#[test]
fn a_mast_sees_as_far_as_its_reach_and_no_further() {
    for seed in 0..10 {
        let seen = |reach: i32| {
            let mut rules = mast_rules();
            let mast = &mut rules.masts.as_mut().unwrap().masts[0];
            (mast.reach, mast.exact_seconds) = (reach, 1000);
            let mut sim = sim_with(seed, rules);
            let at = put_up(&mut sim);
            run_to(&mut sim, WARNING_AT);
            (at, sim.snapshot().zones)
        };
        let (at, areas) = seen(1);
        let area = areas.iter().find(|zone| zone.rough).unwrap();
        let (dx, dy) = (i64::from(at.0 - area.x), i64::from(at.1 - area.y));
        let squared = dx * dx + dy * dy;
        let enough = (1..=MAP_SIZE).find(|&reach| i64::from(reach).pow(2) >= squared);
        let is_rough = |reach: i32| {
            let zones = seen(reach).1;
            zones
                .iter()
                .find(|zone| zone.zone == area.zone)
                .unwrap()
                .rough
        };
        let enough = enough.unwrap();
        assert!(!is_rough(enough) && is_rough(enough - 1), "seed {seed}");
    }
}
