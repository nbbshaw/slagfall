//! Vents: rare metal far from the pad, for as long as salvage lasts.

use slagfall_planet::{Planet, PlanetSize, RegionKind, RegionPos};
use slagfall_sim::{CarryEvent, Snapshot, VentEvent, VentPlace, VentRules, VentsView};

use super::trucks::{build, take, with_trucks};
use super::*;
use crate::buildings::{place, with_buildings};
use crate::carry::{carried, with_carrying};
use crate::scouting::hiding_rules;
use crate::waves::until;

const RARE: u32 = 20;
const APART: i32 = 10 * 256;

/// Slag that harms nobody, so that every run goes on.
fn with_vents(from_fall: u32) -> Rules {
    let mut rules = with_carrying(with_trucks(rules()));
    rules.crews.walk_around = true;
    rules.pad.health = 10_000;
    rules.crews.damage_per_size = 0;
    rules.phases.salvage_seconds = 60;
    rules.salvage.vents = Some(VentRules {
        count: 2,
        apart: APART,
        from_fall,
        least_distance: 20 * 256,
        most_distance: 25 * 256,
        rare_metal: RARE,
    });
    rules
}

fn canyon(seed: u64, rules: Rules) -> Sim {
    Sim::new(
        seed,
        rules,
        Region::generate(seed, RegionPos { x: 0, y: 0 }),
    )
    .unwrap()
}

fn vents(sim: &Sim) -> VentsView {
    sim.snapshot().vents.unwrap()
}

fn said(events: &[Event]) -> Vec<&VentEvent> {
    let found = events.iter().filter_map(|event| match &event.kind {
        EventKind::Vent(vent) => Some(vent),
        _ => None,
    });
    found.collect()
}

fn start_of(sim: &mut Sim, fall: u32, phase: Phase) -> Vec<Event> {
    until(sim, |now| now.fall == fall && now.phase == phase)
}

fn gather(crew: u32, pile: u32) -> Order {
    Order::Gather { crew, pile }
}

#[test]
fn they_are_known_from_the_start_and_never_move() {
    let tile = |x: i32, y: i32| (x / 256, y / 256);
    for seed in 0..30 {
        let mut sim = canyon(seed, with_vents(2));
        let first = vents(&sim);
        assert_eq!((first.from_fall, first.rare_metal), (2, RARE));
        assert_eq!((first.pile, first.closes_at_step), (None, None));
        let [one, other] = first.places[..] else {
            panic!("seed {seed}: {first:?}");
        };
        assert!(far_from(one, (other.x, other.y)) > APART);
        let now = sim.snapshot();
        for place in [one, other] {
            // No walk is shorter than the straight line.
            assert!(far_from(place, (now.pad.x, now.pad.y)) <= 26 * 256);
            let here = tile(place.x, place.y);
            let mut piles = now.piles.iter();
            assert!(
                piles.all(|pile| tile(pile.x, pile.y) != here),
                "seed {seed}"
            );
        }
        start_of(&mut sim, 3, Phase::Salvage);
        assert_eq!(vents(&sim).places, first.places);
    }
}

fn far_from(place: VentPlace, (x, y): (i32, i32)) -> i32 {
    (place.x - x)
        .pow(2)
        .wrapping_add((place.y - y).pow(2))
        .isqrt()
}

/// Neither always the same one nor each in turn, or a crew could wait at the right one.
#[test]
fn each_fall_opens_one_that_nobody_could_know() {
    let mut orders = std::collections::BTreeSet::new();
    for seed in 0..20 {
        let mut rules = with_vents(1);
        rules.falls.count = 4;
        let mut sim = canyon(seed, rules);
        let places = vents(&sim).places;
        let opened: Vec<usize> = (1..=4)
            .map(|fall| {
                start_of(&mut sim, fall, Phase::Salvage);
                let now = sim.snapshot();
                let open: Vec<_> = now.piles.iter().filter(|pile| pile.vent).collect();
                assert_eq!(open.len(), 1);
                let is_here = |place: &VentPlace| (place.x, place.y) == (open[0].x, open[0].y);
                places.iter().position(is_here).unwrap()
            })
            .collect();
        orders.insert(opened);
    }
    assert!(orders.len() > 8, "{orders:?}");
}

#[test]
fn they_stir_then_one_opens_with_salvage_and_closes_with_it() {
    let mut sim = canyon(3, with_vents(2));
    assert_eq!(
        said(&start_of(&mut sim, 1, Phase::Salvage)),
        [] as [&VentEvent; 0]
    );
    let calm = start_of(&mut sim, 2, Phase::Calm);
    let stirs = VentEvent::VentsStir { rare_metal: RARE };
    assert_eq!(said(&calm), [&stirs]);
    for fall in 2..4 {
        let events = start_of(&mut sim, fall, Phase::Salvage);
        let now = sim.snapshot();
        let open = vents(&sim);
        let pile = open.pile.unwrap();
        let view = now.piles.iter().find(|one| one.id == pile).unwrap();
        let (x, y) = (view.x, view.y);
        assert!(open.places.contains(&VentPlace { x, y }));
        assert_eq!(open.closes_at_step, Some(now.phase_ends_at_step));
        let opened = VentEvent::VentOpened {
            pile,
            x,
            y,
            rare_metal: RARE,
            closes_at_step: now.phase_ends_at_step,
        };
        assert_eq!(said(&events), [&opened]);
        assert!(view.vent && !view.scrap && !view.uncovered);
        assert_eq!((view.metal, view.rare_metal, view.heat), (0, RARE, 0));

        let events = start_of(&mut sim, fall + 1, Phase::Calm);
        let closed = VentEvent::VentClosed {
            pile,
            x,
            y,
            rare_metal_lost: RARE,
        };
        assert_eq!(said(&events), [&closed]);
        assert_eq!(vents(&sim).pile, None);
        let gone = |now: &Snapshot| now.piles.iter().all(|one| one.id != pile);
        assert!(gone(&sim.snapshot()));
        assert!(matches!(
            give(&mut sim, gather(1, pile))[..],
            [EventKind::OrderRefused {
                reason: RefusedReason::NoSuchPile
            }]
        ));
    }
}

/// On foot the same crew is too slow for all of it.
#[test]
fn a_crew_takes_home_what_it_has_when_the_vent_closes() {
    let brought = |by_truck: bool| {
        let mut rules = with_vents(1);
        rules.salvage.vents.as_mut().unwrap().rare_metal = 45;
        rules.carry.as_mut().unwrap().truck_load = 45;
        rules.trucks.as_mut().unwrap().metal_cost = 0;
        let mut sim = canyon(3, rules);
        if by_truck {
            give(&mut sim, build());
            give(&mut sim, take(1, 1));
        }
        start_of(&mut sim, 1, Phase::Salvage);
        let pile = vents(&sim).pile.unwrap();
        give(&mut sim, gather(1, pile));
        let mut events = start_of(&mut sim, 2, Phase::Calm);
        let lost: u32 = said(&events)
            .iter()
            .map(|event| match event {
                VentEvent::VentClosed {
                    rare_metal_lost, ..
                } => *rare_metal_lost,
                _ => 0,
            })
            .sum();
        events.extend(start_of(&mut sim, 2, Phase::Warning));
        let home: u32 = carried(&events)
            .iter()
            .map(|(_, event)| match event {
                CarryEvent::LoadDelivered { rare_metal, .. } => *rare_metal,
                _ => 0,
            })
            .sum();
        assert_eq!(home + lost, 45);
        assert_eq!(sim.snapshot().rare_metal, home);
        home
    };
    let (on_foot, by_truck) = (brought(false), brought(true));
    assert!(0 < on_foot && on_foot < by_truck, "{on_foot}, {by_truck}");
}

#[test]
fn an_empty_vent_closes_without_a_word() {
    let mut rules = with_vents(1);
    rules.salvage.vents.as_mut().unwrap().rare_metal = 3;
    let mut sim = canyon(3, rules);
    start_of(&mut sim, 1, Phase::Salvage);
    let pile = vents(&sim).pile.unwrap();
    give(&mut sim, gather(1, pile));
    until(&mut sim, |now| now.piles.iter().all(|one| one.id != pile));
    let empty = vents(&sim);
    assert_eq!((empty.pile, empty.closes_at_step), (None, None));
    assert_eq!(
        said(&start_of(&mut sim, 2, Phase::Calm)),
        [] as [&VentEvent; 0]
    );
}

/// Nothing else of a run may move because of them.
#[test]
fn the_slag_of_every_fall_stays_the_same() {
    let landed = |rules: Rules| {
        let mut sim = canyon(5, rules);
        let events: Vec<Event> = (1..=3)
            .flat_map(|fall| start_of(&mut sim, fall, Phase::Salvage))
            .collect();
        let places = events.iter().filter_map(|event| match event.kind {
            EventKind::SlagLanded { x, y, size, .. } => Some((x, y, size)),
            _ => None,
        });
        places.collect::<Vec<_>>()
    };
    let mut without = with_vents(1);
    without.salvage.vents = None;
    assert_eq!(landed(with_vents(1)), landed(without));
}

#[test]
fn no_building_goes_on_one() {
    let mut sim = canyon(3, with_buildings(with_vents(2)));
    for VentPlace { x, y } in vents(&sim).places {
        let answer = give(&mut sim, place("shed", x, y));
        assert!(matches!(
            answer[..],
            [EventKind::OrderRefused {
                reason: RefusedReason::TileTaken
            }]
        ));
    }
}

#[test]
fn the_player_knows_them_before_a_crew_has_been_there() {
    let mut rules = with_vents(1);
    rules.scouting = hiding_rules().scouting;
    let mut sim = canyon(3, rules);
    for VentPlace { x, y } in vents(&sim).places {
        let seen = |x: i32, y: i32| sim.seen()[(y / 256 * 64 + x / 256) as usize] == 1;
        assert!(seen(x, y));
        let around = [(-256, 0), (256, 0), (0, -256), (0, 256)];
        assert!(around.iter().any(|(dx, dy)| !seen(x + dx, y + dy)));
    }
    start_of(&mut sim, 1, Phase::Salvage);
    let open = vents(&sim).pile.unwrap();
    assert!(sim.snapshot().piles.iter().any(|pile| pile.id == open));
}

#[test]
fn land_without_room_for_them_has_none() {
    let mut rules = with_vents(1);
    let far = rules.salvage.vents.as_mut().unwrap();
    (far.least_distance, far.most_distance) = (1_000_000, 1_000_001);
    let mut sim = canyon(3, rules);
    assert_eq!(sim.snapshot().vents, None);
    assert_eq!(
        said(&start_of(&mut sim, 1, Phase::Salvage)),
        [] as [&VentEvent; 0]
    );
}

/// Between its islands there is no road to drive on.
#[test]
fn slag_seas_have_none() {
    let mut rules = with_vents(1);
    let wide = rules.salvage.vents.as_mut().unwrap();
    (wide.least_distance, wide.apart) = (1_024, 256);
    let of = |planet: &Planet| {
        let mut regions = planet.size().regions();
        regions.find(|&at| planet.kind(at) == Some(RegionKind::SlagSea))
    };
    let mut planets = (0..).map(|seed| Planet::new(seed, PlanetSize::Small));
    let sea = planets
        .find_map(|planet| planet.region(of(&planet)?))
        .unwrap();
    assert_eq!(Sim::new(3, rules, sea).unwrap().snapshot().vents, None);
}

#[test]
fn rules_that_do_not_fit_are_refused() {
    let refused = |change: fn(&mut Rules), why: &str| {
        let mut rules = with_vents(2);
        change(&mut rules);
        let error = Sim::new(1, rules, Region::flat()).unwrap_err();
        assert!(error.contains(why), "{error}");
    };
    fn far(rules: &mut Rules) -> &mut VentRules {
        rules.salvage.vents.as_mut().unwrap()
    }
    refused(|rules| far(rules).from_fall = 0, "from_fall");
    refused(|rules| far(rules).least_distance = -1, "least_distance");
    refused(|rules| far(rules).most_distance = 5_120, "most_distance");
    refused(|rules| far(rules).rare_metal = 0, "rare_metal");
    refused(|rules| far(rules).count = 0, "count");
    refused(|rules| far(rules).apart = 0, "apart");
    refused(|rules| rules.carry = None, "carrying");
    refused(
        |rules| rules.carry.as_mut().unwrap().from_fall = 3,
        "carrying",
    );
    refused(
        |rules| {
            rules.roads = None;
            rules.trucks = None;
            rules.crews.walk_around = false;
        },
        "walk_around",
    );
}
