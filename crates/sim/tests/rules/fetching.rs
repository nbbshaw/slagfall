use super::carry::{carried, with_carrying};
use super::trucks::{build, take, with_trucks};
use super::*;
use slagfall_sim::{CarryEvent, FogRules, WeatherEvent, WeatherRules};

const USUAL: u32 = 30;
const CHEAPER: u32 = 20;
const SPEED: i32 = 400;

/// Crew 1 lies ten seconds east of the pad, and the others stand at the pad. No more slag comes
/// near them.
fn one_down(people: bool, usual: u32) -> Sim {
    one_down_with(people, usual, |_| {})
}

pub(super) fn one_down_with(people: bool, usual: u32, edit: impl FnOnce(&mut Rules)) -> Sim {
    let mut rules = rules_with_small_slag(1);
    rules.crews.speed_per_second = SPEED;
    rules.crews.damage_per_size = 100;
    rules.crews.treatment_cost = usual;
    rules.crews.start.truncate(3);
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    rules.fetching = Some(FetchingRules {
        fetched_treatment_cost: CHEAPER,
        carry_speed_percent: 50,
    });
    if people {
        rules.people = shipped_people();
    }
    edit(&mut rules);
    let mut sim = sim_with(1, rules);
    let pad = sim.snapshot().pad;
    give(&mut sim, move_crew(1, pad.x + 10 * SPEED, pad.y));
    for crew in [2, 3] {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    run(&mut sim, SALVAGE_AT);
    let health: Vec<u32> = sim
        .snapshot()
        .crews
        .iter()
        .map(|crew| crew.health)
        .collect();
    assert_eq!(health, [0, 100, 100]);
    sim
}

fn shipped_people() -> Option<PeopleRules> {
    Some(PeopleRules {
        crew_size: 3,
        most_moments: 3,
        given_names: 40,
        family_names: 40,
        jobs: 20,
        reasons: 12,
        habits: 16,
    })
}

pub(super) fn fetch(crew: u32, other: u32) -> Order {
    Order::Fetching(FetchingOrder::FetchCrew { crew, other })
}

fn fetching(events: Vec<Event>) -> Vec<(u32, FetchingEvent)> {
    let kept = events.into_iter().filter_map(|event| match event.kind {
        EventKind::Fetching(kind) => Some((event.step, kind)),
        _ => None,
    });
    kept.collect()
}

fn refused(reason: RefusedReason) -> Vec<EventKind> {
    vec![EventKind::OrderRefused { reason }]
}

fn price(sim: &Sim, crew: usize) -> Option<u32> {
    sim.snapshot().crews[crew - 1].treatment_cost
}

#[test]
fn a_crew_is_walked_to_then_carried_home_at_half_speed() {
    let mut sim = one_down(false, USUAL);
    let pad = sim.snapshot().pad;
    let x = pad.x + 10 * SPEED;
    let ordered = EventKind::CrewOrdered {
        crew: 2,
        task: TaskKind::Fetch,
        x,
        y: pad.y,
    };
    assert_eq!(give(&mut sim, fetch(2, 1)), [ordered]);

    let there = fetching(run(&mut sim, 100));
    let lifted = FetchingEvent::CrewLifted {
        crew: 2,
        other: 1,
        x,
        y: pad.y,
    };
    assert_eq!(there, [(SALVAGE_AT + 100, lifted)]);

    run(&mut sim, 100);
    let halfway = sim.snapshot().crews;
    assert_eq!(halfway[1].task, TaskKind::Carry);
    for crew in &halfway[..2] {
        assert_eq!((crew.x, crew.y), (pad.x + 5 * SPEED, pad.y), "{crew:?}");
    }
    assert_eq!(halfway[0].home, Some(false));

    let back = fetching(run(&mut sim, 100));
    let home = FetchingEvent::CrewBroughtHome {
        crew: 2,
        other: 1,
        x: pad.x,
        y: pad.y,
        treatment_cost: CHEAPER,
    };
    assert_eq!(back, [(SALVAGE_AT + 300, home)]);
    let after = sim.snapshot().crews;
    assert_eq!(after[0].home, Some(true));
    assert_eq!((after[0].health, after[1].task), (0, TaskKind::Idle));
    assert_eq!(
        give(&mut sim, fetch(3, 1)),
        refused(RefusedReason::AlreadyHome)
    );
}

#[test]
fn a_carrier_is_faster_on_a_road_but_still_slower_than_others() {
    let mut sim = one_down_with(false, USUAL, |rules| {
        rules.crews.walk_around = true;
        rules.roads = Some(RoadRules {
            metal_per_tile: 1,
            speed_percent: 200,
            cut_radius_per_size: 128,
            repair_metal_per_tile: 1,
        });
    });
    let snapshot = sim.snapshot();
    let (pad, pile) = (snapshot.pad, snapshot.piles[0].id);
    give(&mut sim, Order::Gather { crew: 3, pile });
    run(&mut sim, 500);
    // From ten tiles away to the edge of the pad.
    let laid = give(&mut sim, roads::lay(pad.x + 2560, pad.y, pad.x, pad.y));
    assert!(matches!(
        laid[..],
        [EventKind::Roads(RoadEvent::RoadLaid { .. })]
    ));
    give(&mut sim, fetch(2, 1));
    while sim.snapshot().crews[1].task != TaskKind::Carry {
        run(&mut sim, 1);
    }

    let mut paces = Vec::new();
    let mut before = sim.snapshot().crews[1].clone();
    let way = before.route.clone();
    assert!(way.len() > 1, "{way:?}");
    loop {
        run(&mut sim, 10);
        let now = sim.snapshot().crews[1].clone();
        if now.task != TaskKind::Carry {
            break;
        }
        let ahead: Vec<_> = way.iter().filter(|at| at.x < now.x).copied().collect();
        assert_eq!(now.route, ahead, "at {}", now.x);
        paces.push(before.x - now.x);
        before = now;
    }
    // Half of its speed on open ground, and twice that on the road.
    assert_eq!(paces[..3], [SPEED / 2; 3]);
    assert_eq!(paces.iter().max(), Some(&SPEED));
    assert!(paces.iter().filter(|&&pace| pace == SPEED).count() >= 3);
}

#[test]
fn only_a_crew_that_was_home_before_calm_is_cheaper_to_treat() {
    // Leaves at once, or so late that it is home some time after calm began.
    for (wait, cost) in [(0, CHEAPER), (500, USUAL)] {
        let mut sim = one_down(false, USUAL);
        assert_eq!(price(&sim, 1), Some(USUAL));
        run(&mut sim, wait);
        give(&mut sim, fetch(2, 1));
        run(&mut sim, 300);
        assert_eq!(sim.snapshot().crews[0].home, Some(true));
        let events = kinds(run(&mut sim, 300 - wait.min(300)));
        assert_eq!(sim.snapshot().phase, Phase::Calm);
        assert_eq!(price(&sim, 1), Some(cost));
        if wait == 0 {
            let asked = events.iter().find_map(|event| match event {
                EventKind::CrewAwaitsTreatment {
                    rare_metal_cost, ..
                } => Some(*rare_metal_cost),
                _ => None,
            });
            assert_eq!(asked, Some(cost));
        }
    }
}

#[test]
fn a_crew_that_was_home_never_costs_more() {
    let mut sim = one_down(false, CHEAPER - 5);
    give(&mut sim, fetch(2, 1));
    run(&mut sim, CYCLE - SALVAGE_AT);
    assert_eq!(sim.snapshot().crews[0].home, Some(true));
    assert_eq!(price(&sim, 1), Some(CHEAPER - 5));
}

#[test]
fn a_carrier_that_comes_home_while_slag_is_near_goes_to_the_shelter() {
    for on in [false, true] {
        let mut sim = one_down_with(false, USUAL, |_| {});
        give(&mut sim, Order::SetShelterAlone { on });
        // So late that the two are home during the next warning.
        run(&mut sim, CYCLE - SALVAGE_AT + WARNING_AT - 100);
        give(&mut sim, fetch(2, 1));
        let events = kinds(run(&mut sim, 350));
        let snapshot = sim.snapshot();
        assert_eq!(snapshot.phase, Phase::Warning);
        assert_eq!(snapshot.crews[0].home, Some(true));
        let task = if on {
            TaskKind::Shelter
        } else {
            TaskKind::Idle
        };
        assert_eq!(snapshot.crews[1].task, task);
        let finished = events.iter().position(|event| {
            matches!(
                event,
                EventKind::CrewFinished {
                    crew: 2,
                    reason: FinishedReason::BroughtHome,
                    ..
                }
            )
        });
        let next = &events[finished.unwrap() + 1..];
        let seeks = matches!(
            next.first(),
            Some(EventKind::CrewSeeksShelter { crew: 2, .. })
        );
        assert_eq!(seeks, on, "{next:?}");
    }
}

#[test]
fn another_order_puts_the_crew_down_where_it_is() {
    let mut sim = one_down(false, USUAL);
    let pad = sim.snapshot().pad;
    give(&mut sim, fetch(2, 1));
    run(&mut sim, 150);
    // The same order again changes nothing.
    let state = sim.checksum();
    let same = give(&mut sim, fetch(2, 1));
    assert!(
        matches!(
            same[..],
            [EventKind::CrewOrdered {
                crew: 2,
                task: TaskKind::Carry,
                ..
            }]
        ),
        "{same:?}"
    );
    assert_eq!(sim.checksum(), state);
    assert_eq!(
        give(&mut sim, fetch(3, 1)),
        refused(RefusedReason::AlreadyFetched)
    );

    let x = pad.x + 10 * SPEED - 5 * SPEED / 2;
    let put_down = EventKind::Fetching(FetchingEvent::CrewPutDown {
        crew: 2,
        other: 1,
        x,
        y: pad.y,
    });
    let events = give(&mut sim, Order::ShelterCrew { crew: 2 });
    assert_eq!(events[1..], [put_down]);
    run(&mut sim, 20);
    let lying = &sim.snapshot().crews[0];
    assert_eq!((lying.x, lying.home), (x, Some(false)));
    // From there, somebody else can go on.
    assert_eq!(give(&mut sim, fetch(3, 1)).len(), 1);
}

#[test]
fn a_crew_hit_while_carrying_puts_the_other_down() {
    let mut sim = one_down(false, USUAL);
    // Leaves late enough to be on the way back when the second fall begins.
    run(&mut sim, CYCLE + FALL_AT - SALVAGE_AT - 110);
    give(&mut sim, fetch(2, 1));
    let events = kinds(run(&mut sim, SALVAGE_AT - FALL_AT + 110));
    let hit = events.iter().position(|event| {
        matches!(
            event,
            EventKind::CrewHurt {
                crew: 2,
                health: 0,
                ..
            }
        )
    });
    let next = &events[hit.unwrap() + 1];
    assert!(
        matches!(
            next,
            EventKind::Fetching(FetchingEvent::CrewPutDown {
                crew: 2,
                other: 1,
                ..
            })
        ),
        "{next:?}"
    );
    let crews = sim.snapshot().crews;
    assert_eq!((crews[0].x, crews[0].y), (crews[1].x, crews[1].y));
    assert_eq!(crews[1].task, TaskKind::Idle);
}

#[test]
fn a_crew_that_fog_brings_down_puts_the_other_down() {
    let weather = WeatherRules {
        first_fall: 2,
        falls_between: 1,
        chance_percent: 100,
        acid_fog: FogRules {
            crew_damage_per_second: 50,
            crew_warned_at_seconds: 1,
        },
        ..super::weather::rules_with_fog().weather.unwrap()
    };
    let mut sim = one_down_with(true, USUAL, |rules| rules.weather = Some(weather));
    // It has just begun to carry when the fog comes.
    run(&mut sim, CYCLE + WARNING_AT - SALVAGE_AT - 110);
    give(&mut sim, fetch(2, 1));
    let events = kinds(run(&mut sim, 140));
    let down = events.iter().position(|event| {
        matches!(
            event,
            EventKind::Weather(WeatherEvent::FogHurtCrew {
                crew: 2,
                health: 0,
                ..
            })
        )
    });
    let after = &events[down.unwrap() + 1..];
    assert!(
        matches!(
            after[..2],
            [
                EventKind::People(PeopleEvent::PersonHurt {
                    crew: 2,
                    zone: None,
                    ..
                }),
                EventKind::Fetching(FetchingEvent::CrewPutDown {
                    crew: 2,
                    other: 1,
                    ..
                })
            ]
        ),
        "{after:?}"
    );
    let crews = sim.snapshot().crews;
    assert_eq!((crews[0].x, crews[0].y), (crews[1].x, crews[1].y));
}

#[test]
fn whoever_fetches_a_crew_that_is_treated_stops() {
    for (walked, task) in [(50, TaskKind::Fetch), (150, TaskKind::Carry)] {
        let mut sim = one_down(false, 0);
        run(&mut sim, CYCLE - SALVAGE_AT);
        give(&mut sim, fetch(2, 1));
        run(&mut sim, walked);
        let on_the_way = sim.snapshot().crews[1].clone();
        assert_eq!(on_the_way.task, task);
        let events = give(&mut sim, Order::TreatCrew { crew: 1 });
        let stopped = EventKind::CrewFinished {
            crew: 2,
            reason: FinishedReason::NobodyToFetch,
            x: on_the_way.x,
            y: on_the_way.y,
        };
        assert_eq!(events[1..], [stopped]);
        run(&mut sim, 10);
        let crews = sim.snapshot().crews;
        assert_eq!((crews[1].x, crews[1].task), (on_the_way.x, TaskKind::Idle));
        assert_eq!((crews[0].health, crews[0].home), (100, Some(false)));
    }
}

#[test]
fn orders_that_make_no_sense_are_refused() {
    let mut sim = one_down(false, USUAL);
    for (crew, other, reason) in [
        (2, 3, RefusedReason::CrewNotDown),
        (2, 2, RefusedReason::CrewNotDown),
        (1, 1, RefusedReason::CrewDown),
        (2, 9, RefusedReason::NoSuchCrew),
        (9, 1, RefusedReason::NoSuchCrew),
    ] {
        assert_eq!(give(&mut sim, fetch(crew, other)), refused(reason));
    }
}

#[test]
fn nothing_shows_while_fetching_is_off() {
    let mut sim = sim(1);
    assert_eq!(
        give(&mut sim, fetch(1, 2)),
        refused(RefusedReason::NotUnderstood)
    );
    let snapshot = serde_json::to_string(&sim.snapshot()).unwrap();
    assert!(!snapshot.contains("\"home\""));
    assert_eq!(snapshot.matches("treatment_cost").count(), 1);
    assert!(
        !sim.save("test", slagfall_sim::Land::Flat)
            .contains("fetching")
    );
}

#[test]
fn both_sides_remember_a_fetch() {
    let mut sim = one_down(true, USUAL);
    give(&mut sim, fetch(2, 1));
    run(&mut sim, 300);
    let moments = |sim: &Sim, crew: u32| -> Vec<Moment> {
        let people = sim.snapshot().people.unwrap();
        let crew = people.into_iter().filter(|person| person.crew == crew);
        crew.flat_map(|person| person.moments).collect()
    };
    let carried = [Moment::Carried { fall: 1, crew: 2 }];
    assert_eq!(moments(&sim, 1), carried);
    assert_eq!(
        moments(&sim, 2),
        [Moment::CarriedOther { fall: 1, crew: 1 }]
    );
    assert_eq!(moments(&sim, 3), []);
}

#[test]
fn a_carrier_is_done_once_the_other_is_home() {
    let mut sim = one_down(false, USUAL);
    give(&mut sim, fetch(2, 1));
    let events = kinds(run(&mut sim, 300));
    let home = events.iter().position(|event| {
        matches!(
            event,
            EventKind::Fetching(FetchingEvent::CrewBroughtHome { .. })
        )
    });
    assert!(matches!(
        events[home.unwrap() + 1],
        EventKind::CrewFinished {
            crew: 2,
            reason: FinishedReason::BroughtHome,
            ..
        }
    ));
}

#[test]
fn a_driver_is_not_slowed_by_whom_it_carries() {
    let mut sim = one_down_with(false, USUAL, |rules| {
        *rules = with_trucks(rules.clone());
        rules.trucks.as_mut().unwrap().metal_cost = 0;
    });
    give(&mut sim, build());
    give(&mut sim, take(2, 1));
    give(&mut sim, fetch(2, 1));
    let start = sim.step();
    let steps: Vec<u32> = fetching(run(&mut sim, 200))
        .into_iter()
        .map(|(step, _)| step - start)
        .collect();
    // Half as fast again as on foot, there and back. Without the truck, the way back alone
    // takes 200 steps.
    assert_eq!(steps, [67, 134]);
    let now = sim.snapshot();
    assert_eq!(now.crews[0].home, Some(true));
    let truck = &now.trucks.unwrap().placed[0];
    assert_eq!((truck.x, truck.y), (now.pad.x, now.pad.y));
}

#[test]
fn a_driver_hit_while_carrying_puts_the_other_down_and_leaves_the_truck() {
    let mut sim = one_down_with(false, USUAL, |rules| {
        *rules = with_trucks(rules.clone());
        let trucks = rules.trucks.as_mut().unwrap();
        // As fast as on foot, to be on the way for long enough. Slag does not break this one.
        (trucks.metal_cost, trucks.open_speed_percent) = (0, 100);
        trucks.damage_per_size = 0;
    });
    run(&mut sim, CYCLE + FALL_AT - SALVAGE_AT - 30);
    give(&mut sim, build());
    give(&mut sim, take(2, 1));
    give(&mut sim, fetch(2, 1));
    let events = kinds(run(&mut sim, SALVAGE_AT - FALL_AT + 30));
    let at = |wanted: &dyn Fn(&EventKind) -> bool| events.iter().position(wanted);
    let hit = at(&|event| {
        matches!(
            event,
            EventKind::CrewHurt {
                crew: 2,
                health: 0,
                ..
            }
        )
    });
    let put_down = at(&|event| {
        matches!(
            event,
            EventKind::Fetching(FetchingEvent::CrewPutDown {
                crew: 2,
                other: 1,
                ..
            })
        )
    });
    let left = at(&|event| {
        matches!(
            event,
            EventKind::Trucks(TruckEvent::TruckLeft { crew: 2, .. })
        )
    });
    assert!(
        hit.is_some() && hit < put_down && put_down < left,
        "{hit:?} {put_down:?} {left:?}"
    );
    let now = sim.snapshot();
    let truck = &now.trucks.unwrap().placed[0];
    assert_eq!(truck.driver, None);
    for crew in &now.crews[..2] {
        assert_eq!((crew.x, crew.y), (truck.x, truck.y));
    }
    assert_ne!(truck.x, now.pad.x);
}

#[test]
fn a_crew_with_a_load_brings_both_home() {
    let mut sim = one_down_with(false, USUAL, |rules| {
        *rules = with_carrying(rules.clone());
    });
    let pile = sim.snapshot().piles[0].id;
    give(&mut sim, Order::Gather { crew: 2, pile });
    let held = |sim: &Sim| {
        let load = sim.snapshot().crews[1].load.clone().unwrap();
        load.metal + load.rare_metal
    };
    while held(&sim) < 10 {
        sim.advance();
        assert!(sim.step() < SALVAGE_AT + 2000, "crew 2 never gathered");
    }
    let before = sim.snapshot();
    give(&mut sim, fetch(2, 1));
    let events = run(&mut sim, 1500);
    let delivered = carried(&events);
    let [
        (
            step,
            CarryEvent::LoadDelivered {
                crew: 2,
                metal,
                rare_metal,
                ..
            },
        ),
    ] = delivered[..]
    else {
        panic!("one load should come home: {delivered:?}");
    };
    assert_eq!(metal + rare_metal, 10);
    assert_eq!(sim.snapshot().metal, before.metal + metal);
    let home = fetching(events).pop();
    assert!(
        matches!(home, Some((at, FetchingEvent::CrewBroughtHome { crew: 2, other: 1, .. })) if at == step),
        "{home:?}"
    );
}
