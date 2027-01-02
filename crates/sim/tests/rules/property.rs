//! Lost property: a packed gun from the last outpost lies far out.

use super::guns::{gun, move_gun, set_up};
use super::lasting::{start, to_the_end, with_lasting};
use super::*;
use crate::shipped::shipped_rules;
use slagfall_sim::{
    BuildingEvent, BuildingOrder, Carried, GunEvent, Land, LastingEvent, LastingUpgrade,
    PropertyView, ScoutingEvent, UNITS_PER_TILE,
};

/// Close enough to be fetched before the first fall.
fn property_rules() -> Rules {
    let mut rules = with_guns(with_lasting(rules()));
    rules.salvage.old_piles = 0;
    rules.crews.speed_per_second = 4_000;
    rules
}

pub(super) fn with_guns(mut rules: Rules) -> Rules {
    let shipped = shipped_rules();
    (rules.buildings, rules.guns) = (shipped.buildings, shipped.guns);
    // Guns need something to shoot at, but not in this test.
    rules.waves = shipped.waves;
    rules.waves.as_mut().unwrap().first_fall = 100;
    // Nothing makes powder here.
    rules.guns.as_mut().unwrap().powder = None;
    rules
}

fn having_it() -> Carried {
    Carried {
        run: Some(1),
        upgrades: [(LastingUpgrade::LostProperty, 1)].into(),
        ..Carried::default()
    }
}

fn left(sim: &Sim) -> Option<PropertyView> {
    sim.snapshot().lasting.unwrap().lost_property
}

fn placed(sim: &Sim) -> Vec<u32> {
    let placed = sim.snapshot().buildings.unwrap().placed;
    placed.iter().map(|building| building.id).collect()
}

fn told(events: &[Event]) -> Vec<LastingEvent> {
    let only = events.iter().filter_map(|event| match &event.kind {
        EventKind::Lasting(said) => Some(said.clone()),
        _ => None,
    });
    only.collect()
}

fn removed(events: &[Event]) -> Option<u32> {
    events.iter().find_map(|event| match event.kind {
        EventKind::Buildings(BuildingEvent::BuildingRemoved { metal, .. }) => Some(metal),
        _ => None,
    })
}

#[test]
fn it_lies_far_out_where_a_crew_can_fetch_it() {
    for seed in 0..60 {
        let mut rules = with_guns(with_lasting(rules()));
        rules.crews.walk_around = true;
        let land = Land::Generated.region(seed);
        let plain = Sim::new(seed, rules.clone(), land.clone()).unwrap();
        let mut sim = Sim::start_with(seed, rules, land, having_it()).unwrap();
        let property = left(&sim).unwrap();
        let now = sim.snapshot();
        let (dx, dy) = (property.x - now.pad.x, property.y - now.pad.y);
        let least = 12 * UNITS_PER_TILE;
        assert!(dx * dx + dy * dy >= least * least, "seed {seed}");
        let lies = &now.buildings.as_ref().unwrap().placed[0];
        assert_eq!((lies.id, lies.x, lies.y), (1, property.x, property.y));
        assert_eq!((property.building, lies.refund), (1, 0));
        assert_eq!(lies.health, lies.max_health);
        // Nothing else lies anywhere else for it.
        let before = plain.snapshot();
        assert_eq!((now.piles, now.metal), (before.piles, before.metal));

        // Somewhere beside the outpost.
        let mut spots = (-6..6).flat_map(|x| (-6..6).map(move |y| (x, y)));
        let spot = spots.find_map(|(x, y)| {
            let at = (now.pad.x + x * 256, now.pad.y + y * 256);
            let spot = sim.move_spot(1, at.0, at.1)?;
            spot.refused.is_none().then_some(at)
        });
        let answer = give(&mut sim, move_gun(1, 1, spot.unwrap()));
        assert!(
            matches!(answer[0], EventKind::CrewOrdered { .. }),
            "seed {seed}: {answer:?}"
        );
    }
}

#[test]
fn a_crew_fetches_it_and_sets_it_up_like_a_bought_one() {
    let mut sim = start(4, property_rules(), having_it());
    let property = left(&sim).unwrap();
    give(&mut sim, move_gun(2, 1, (9_800, 8_300)));
    let events = run(&mut sim, 240);
    let fetched = LastingEvent::LostPropertyFetched {
        crew: 2,
        building: 1,
        x: property.x,
        y: property.y,
    };
    assert_eq!(told(&events), [fetched]);
    let is_set_up = |event: &Event| {
        matches!(
            event.kind,
            EventKind::Guns(GunEvent::BuildingSetUp {
                building: 1,
                crew: 2,
                ..
            })
        )
    };
    assert!(events.iter().any(is_set_up));
    assert_eq!(left(&sim), None);
    let now = sim.snapshot().buildings.unwrap();
    let gun = &now.placed[0];
    assert!((gun.x - 9_800).abs() <= 128 && (gun.y - 8_300).abs() <= 128);
    // It is worth what any other gun is.
    assert_eq!(gun.refund, now.kinds[0].price.metal / 2);

    let (loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    assert_eq!(loaded, sim);
}

#[test]
fn setting_it_up_on_the_spot_counts_as_fetching_it() {
    let mut sim = start(4, property_rules(), having_it());
    give(&mut sim, set_up(1, 1));
    let events = run(&mut sim, 240);
    assert_eq!(told(&events).len(), 1);
    assert_eq!(left(&sim), None);
    assert_eq!(gun(&sim, 1).setup_steps_left, 0);
}

#[test]
fn nobody_gets_metal_for_what_they_have_not_fetched() {
    let mut sim = start(4, property_rules(), having_it());
    let metal = sim.snapshot().metal;
    let take_down = Order::Buildings(BuildingOrder::RemoveBuilding { building: 1 });
    give(&mut sim, take_down);
    assert_eq!(sim.snapshot().metal, metal);
    assert_eq!((left(&sim), placed(&sim)), (None, vec![]));
    // It is gone for good.
    assert!(told(&to_the_end(&mut sim)).is_empty());
    let (loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    assert_eq!(loaded, sim);
}

#[test]
fn slag_destroys_it_unless_a_shield_covers_it() {
    let mut rules = property_rules();
    rules.falls.blast_radius_per_size = MAP_SIZE;
    rules.pad.damage_per_size = 0;
    let mut sim = start(4, rules.clone(), having_it());
    let events = run(&mut sim, SALVAGE_AT);
    let said = told(&events);
    assert!(
        matches!(
            said[..],
            [LastingEvent::LostPropertyDestroyed { building: 1, .. }]
        ),
        "{said:?}"
    );
    assert_eq!(removed(&events), Some(0));
    assert_eq!((left(&sim), placed(&sim)), (None, vec![]));
    let refused = EventKind::OrderRefused {
        reason: RefusedReason::NoSuchBuilding,
    };
    assert_eq!(give(&mut sim, move_gun(1, 1, (9_800, 8_300))), [refused]);

    rules.shields.radius = MAP_SIZE;
    rules.shields.health = 10_000;
    rules.shields.start = serde_json::from_str(r#"[{"x": 1000, "y": 0}]"#).unwrap();
    let mut sim = start(4, rules.clone(), having_it());
    assert!(told(&run(&mut sim, CYCLE)).is_empty());
    assert!(left(&sim).is_some());

    // Once it is fetched, it is only damaged, as any gun.
    rules.shields.start.clear();
    let mut sim = start(4, rules, having_it());
    give(&mut sim, move_gun(1, 1, (9_800, 8_300)));
    let events = run(&mut sim, CYCLE);
    assert_eq!(told(&events).len(), 1);
    assert_eq!(placed(&sim), [1]);
}

#[test]
fn it_goes_away_after_the_second_fall_unless_it_is_fetched() {
    let mut rules = property_rules();
    rules.pad.damage_per_size = 0;
    rules.falls.blast_radius_per_size = 1;
    let mut sim = start(4, rules.clone(), having_it());
    let property = left(&sim).unwrap();
    assert_eq!(property.gone_after_fall, 2);
    run(&mut sim, 2 * CYCLE - 1);
    assert_eq!(left(&sim), Some(property.clone()));
    // A crew on its way there stops, as with any building that is gone.
    give(&mut sim, move_gun(1, 1, (9_800, 8_300)));
    let events = sim.advance();
    assert!(matches!(events[0].kind, EventKind::PhaseStarted { .. }));
    let expired = LastingEvent::LostPropertyExpired {
        building: 1,
        x: property.x,
        y: property.y,
    };
    assert_eq!(events[1].kind, EventKind::Lasting(expired));
    assert_eq!(removed(&events), Some(0));
    assert!(events.iter().any(|event| matches!(
        event.kind,
        EventKind::CrewFinished {
            crew: 1,
            reason: FinishedReason::BuildingRemoved,
            ..
        }
    )));
    assert!(told(&to_the_end(&mut sim)).is_empty());
    assert_eq!((left(&sim), placed(&sim)), (None, vec![]));

    // What a crew has fetched stays.
    let mut sim = start(4, rules, having_it());
    give(&mut sim, move_gun(1, 1, (9_800, 8_300)));
    assert_eq!(told(&to_the_end(&mut sim)).len(), 1);
    assert_eq!(placed(&sim), [1]);
}

#[test]
fn a_hidden_zone_that_could_reach_it_is_shown() {
    let (mut destroyed, mut unseen) = (0, 0);
    for seed in 0..60 {
        let mut rules = with_guns(with_lasting(super::scouting::hiding_rules()));
        rules.pad.damage_per_size = 0;
        rules.falls.near_pad_percent = 0;
        let mut sim = start(seed, rules, having_it());
        let mut shown = Vec::new();
        for event in run(&mut sim, 2 * CYCLE) {
            match event.kind {
                EventKind::PhaseStarted {
                    phase: Phase::Warning,
                    ..
                } => shown.clear(),
                EventKind::ZoneForecast(zone) => shown.push(zone.zone),
                EventKind::Scouting(ScoutingEvent::SlagLandedUnseen { .. }) => unseen += 1,
                EventKind::Lasting(LastingEvent::LostPropertyDestroyed { zone, .. }) => {
                    assert!(shown.contains(&zone), "seed {seed}");
                    destroyed += 1;
                }
                _ => {}
            }
        }
    }
    assert!(destroyed > 2 && unseen > 100, "{destroyed} and {unseen}");
}

#[test]
fn without_guns_nothing_lies_there() {
    let mut rules = property_rules();
    rules.guns = None;
    let sim = start(4, rules, having_it());
    assert_eq!((left(&sim), placed(&sim)), (None, vec![]));
}
