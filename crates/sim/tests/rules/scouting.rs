use slagfall_sim::{CrewSight, ScoutingEvent, ScoutingRules};

use super::*;

/// Short sight, so that most of the map is hidden.
fn hiding_rules() -> Rules {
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
        goal_percent: 60,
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
    assert!(with(|rules| rules.goal_percent = 101).contains("goal_percent"));
}
