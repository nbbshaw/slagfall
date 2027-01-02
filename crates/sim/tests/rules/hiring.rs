use slagfall_sim::{
    CarryRules, Food, HiringEvent, HiringOrder, HiringRules, Land, Snapshot, TaskKind,
};

use super::*;

/// Slag that harms nobody, metal at once, and prices that are easy to add up.
fn hiring(change: impl Fn(&mut HiringRules)) -> Sim {
    hiring_with(change, |_| {})
}

fn hiring_with(change: impl Fn(&mut HiringRules), edit: impl Fn(&mut Rules)) -> Sim {
    let mut rules = rules_with_small_slag(1);
    rules.falls.count = 6;
    rules.crews.damage_per_size = 0;
    rules.crews.gather_per_second = 5;
    rules.crews.speed_per_second = 4_000;
    rules.pad.health = 10_000;
    rules.shields.start.clear();
    rules.people = Some(PeopleRules {
        crew_size: 3,
        most_moments: 4,
        given_names: 40,
        family_names: 40,
        jobs: 20,
        reasons: 12,
        habits: 16,
    });
    let mut hiring = HiringRules {
        metal_cost: 10,
        metal_cost_rise: 5,
        rare_metal_cost: 0,
        rare_metal_cost_rise: 0,
        rare_metal_cost_before_carrying: 0,
        rare_metal_cost_rise_before_carrying: 0,
        rations_at_start: 0,
        rations_each_calm: 0,
        rations_per_crew: 1,
        ration_metal_cost: 1,
        hungry_work_percent: 50,
        hungry_calms: 1,
        names: vec!["Slate".into()],
    };
    change(&mut hiring);
    rules.hiring = Some(hiring);
    edit(&mut rules);
    let mut sim = sim_with(1, rules);
    // Two piles hold enough, and are close enough to be done long before the warning.
    for _ in 0..2 {
        let pile = sim.snapshot().piles[0].id;
        give(&mut sim, Order::Gather { crew: 1, pile });
        run(&mut sim, 100);
    }
    assert!(sim.snapshot().metal >= 50, "{}", sim.snapshot().metal);
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    sim
}

fn hire(sim: &mut Sim) -> Vec<EventKind> {
    give(sim, Order::Hiring(HiringOrder::HireCrew))
}

fn buy(sim: &mut Sim, amount: u32) -> Vec<EventKind> {
    give(sim, Order::Hiring(HiringOrder::BuyRations { amount }))
}

fn keep_fed(sim: &mut Sim, on: bool) {
    let events = give(sim, Order::Hiring(HiringOrder::KeepCrewsFed { on }));
    assert_eq!(
        events,
        [EventKind::Hiring(HiringEvent::CrewsKeptFed { on })]
    );
}

fn refused(reason: RefusedReason) -> [EventKind; 1] {
    [EventKind::OrderRefused { reason }]
}

fn food(sim: &Sim) -> Vec<Option<Food>> {
    let crews = sim.snapshot().crews;
    crews.iter().map(|crew| crew.food).collect()
}

/// To the first step of the next calm.
fn next_calm(sim: &mut Sim) -> Vec<EventKind> {
    let left = CYCLE - sim.step() % CYCLE;
    kinds(run(sim, left))
}

fn hiring_events(events: Vec<EventKind>) -> Vec<HiringEvent> {
    let kept = events.into_iter().filter_map(|event| match event {
        EventKind::Hiring(event) => Some(event),
        _ => None,
    });
    kept.collect()
}

#[test]
fn a_hired_crew_comes_with_its_own_people_and_takes_orders() {
    let mut sim = hiring(|_| {});
    let before = sim.snapshot();
    let pad = &before.pad;
    let events = hire(&mut sim);
    let hired = HiringEvent::CrewHired {
        crew: 4,
        name: "Slate".into(),
        x: pad.x,
        y: pad.y,
        metal: 10,
        rare_metal: 0,
    };
    assert_eq!(events, [EventKind::Hiring(hired)]);
    let now = sim.snapshot();
    assert_eq!(now.metal, before.metal - 10);
    assert_eq!(now.hiring.unwrap().metal_cost, 15);
    let crew = &now.crews[3];
    assert_eq!((crew.id, crew.health), (4, crew.max_health));
    let people = now.people.unwrap();
    let new = people.iter().filter(|person| person.crew == 4);
    assert!(new.clone().map(|person| person.id).eq(10..=12));
    assert!(new.clone().all(|person| person.moments.is_empty()));
    assert!(matches!(
        give(&mut sim, move_crew(4, pad.x + 1000, pad.y))[..],
        [EventKind::CrewOrdered { crew: 4, .. }]
    ));
}

#[test]
fn names_start_again_with_a_number() {
    let mut sim = hiring(|rules| rules.metal_cost_rise = 0);
    for _ in 0..5 {
        hire(&mut sim);
    }
    let crews = sim.snapshot().crews;
    let names: Vec<String> = crews.into_iter().map(|crew| crew.name).collect();
    let second = names[..4].iter().map(|name| format!("{name} 2"));
    assert_eq!(names[3], "Slate");
    assert_eq!(names[4..], second.collect::<Vec<_>>());
}

#[test]
fn hiring_and_food_must_be_paid_for_during_calm() {
    let mut sim = hiring(|rules| rules.metal_cost = 10_000);
    assert_eq!(hire(&mut sim), refused(RefusedReason::NotEnoughMetal));
    assert_eq!(buy(&mut sim, 9_000), refused(RefusedReason::NotEnoughMetal));
    // So many that the price would not fit in a number.
    let mut dear = hiring(|rules| rules.ration_metal_cost = 10);
    assert_eq!(
        buy(&mut dear, u32::MAX),
        refused(RefusedReason::NotEnoughMetal)
    );
    assert_eq!(buy(&mut sim, 0), refused(RefusedReason::NotUnderstood));

    let mut rare = hiring(|rules| rules.rare_metal_cost_before_carrying = 10_000);
    assert_eq!(hire(&mut rare), refused(RefusedReason::NotEnoughRareMetal));

    let mut late = hiring(|_| {});
    let until_warning = WARNING_AT - late.step();
    run(&mut late, until_warning);
    assert_eq!(hire(&mut late), refused(RefusedReason::NotCalm));
    assert_eq!(buy(&mut late, 1), refused(RefusedReason::NotCalm));
    // This one is only a setting.
    keep_fed(&mut late, false);
    assert!(!late.snapshot().hiring.unwrap().keeps_fed);
}

#[test]
fn rare_metal_is_part_of_the_price() {
    let mut sim = hiring(|rules| rules.rare_metal_cost_before_carrying = 1);
    // Only slag that has just come down holds any.
    let until_salvage = SALVAGE_AT - sim.step();
    run(&mut sim, until_salvage);
    let piles = sim.snapshot().piles;
    let hot = piles.iter().max_by_key(|pile| pile.rare_metal).unwrap();
    let pile = hot.id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    next_calm(&mut sim);
    let before = sim.snapshot();
    assert!(before.rare_metal > 0);
    hire(&mut sim);
    let now = sim.snapshot();
    assert_eq!(now.crews.len(), 4);
    assert_eq!(now.rare_metal, before.rare_metal - 1);
}

#[test]
fn the_outpost_buys_what_is_missing() {
    let mut sim = hiring(|rules| rules.rations_each_calm = 1);
    hire(&mut sim);
    hire(&mut sim);
    let metal = sim.snapshot().metal;
    let [
        HiringEvent::RationsDelivered {
            amount: 1,
            rations: 1,
        },
        HiringEvent::RationsBought {
            amount: 1,
            metal: 1,
            rations: 2,
        },
        HiringEvent::RationsEaten {
            amount: 2,
            rations: 0,
        },
    ] = hiring_events(next_calm(&mut sim))[..]
    else {
        panic!("one comes and one is bought");
    };
    assert_eq!(sim.snapshot().metal, metal - 1);
    assert_eq!(food(&sim)[3..], [Some(Food::Fed); 2]);
}

#[test]
fn the_crews_hired_last_go_hungry_and_then_rest_until_they_eat() {
    let mut sim = hiring(|rules| rules.rations_at_start = 2);
    keep_fed(&mut sim, false);
    hire(&mut sim);
    let view = sim.snapshot().hiring.unwrap();
    assert_eq!(view.eaten_each_calm, 1);
    assert_eq!(view.calms_left, Some(2));
    assert_eq!(view.calms_left_with_one_more, Some(1));
    hire(&mut sim);
    // Enough for one calm. As it begins, both are told of the next.
    let short: Vec<u32> = hiring_events(next_calm(&mut sim))
        .iter()
        .filter_map(|event| match event {
            HiringEvent::FoodRunsOut { crew, .. } => Some(*crew),
            _ => None,
        })
        .collect();
    assert_eq!(short, [4, 5]);
    assert_eq!(buy(&mut sim, 1).len(), 1);
    let runs_out = |sim: &Sim| {
        let crews = sim.snapshot().crews;
        crews
            .iter()
            .map(|crew| crew.food_runs_out)
            .collect::<Vec<_>>()
    };
    assert_eq!(runs_out(&sim), [None, None, None, Some(false), Some(true)]);

    next_calm(&mut sim);
    let (fed, hungry, resting) = (Some(Food::Fed), Some(Food::Hungry), Some(Food::Resting));
    assert_eq!(food(&sim), [None, None, None, fed, hungry]);
    let pad = sim.snapshot().pad;
    let out = |crew| move_crew(crew, pad.x + 2_000, pad.y);
    assert!(matches!(
        give(&mut sim, out(5))[..],
        [EventKind::CrewOrdered { crew: 5, .. }]
    ));

    next_calm(&mut sim);
    assert_eq!(food(&sim)[3..], [hungry, resting]);
    assert_eq!(give(&mut sim, out(5)), refused(RefusedReason::CrewResting));
    run(&mut sim, 50);
    let crew = sim.snapshot().crews.remove(4);
    assert_eq!((crew.x, crew.y), (pad.x, pad.y));
    assert_eq!(crew.task, TaskKind::Shelter);

    // The one hired first eats first, and both are ready at once.
    let events = hiring_events(buy(&mut sim, 1));
    assert!(matches!(
        events[..],
        [
            HiringEvent::RationsBought { .. },
            HiringEvent::RationsEaten { amount: 1, .. },
            HiringEvent::CrewFoodChanged {
                crew: 4,
                food: Food::Fed,
                ..
            }
        ]
    ));
    buy(&mut sim, 1);
    assert_eq!(food(&sim)[3..], [fed, fed]);
    assert!(matches!(
        give(&mut sim, out(5))[..],
        [EventKind::CrewOrdered { crew: 5, .. }]
    ));
}

#[test]
fn a_hungry_crew_works_at_half_speed_but_walks_as_fast() {
    let mut sim = hiring(|_| {});
    keep_fed(&mut sim, false);
    hire(&mut sim);
    next_calm(&mut sim);
    assert_eq!(food(&sim)[3], Some(Food::Hungry));
    let snapshot = sim.snapshot();
    let largest = snapshot.piles.iter().max_by_key(|pile| pile.metal);
    let pile = largest.unwrap().id;
    // Crew 1 and crew 4 set off from the pad together.
    for crew in [1, 4] {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    run(&mut sim, 50);
    for crew in [1, 4] {
        give(&mut sim, Order::Gather { crew, pile });
    }
    let events = kinds(run(&mut sim, 100));
    let arrived = events.iter().filter(|event| {
        matches!(
            event,
            EventKind::CrewArrived {
                task: TaskKind::Gather,
                ..
            }
        )
    });
    assert_eq!(arrived.count(), 2);
    // The pile runs out after eight goes, so count four seconds of work.
    let turns = events.iter().filter_map(|event| match event {
        EventKind::MetalGathered { crew, .. } => Some(*crew),
        _ => None,
    });
    let turns: Vec<u32> = turns.take(6).collect();
    assert_eq!(turns, [1, 1, 4, 1, 1, 4]);
}

#[test]
fn nothing_shows_while_hiring_is_off() {
    let mut sim = sim(1);
    for order in [
        HiringOrder::HireCrew,
        HiringOrder::BuyRations { amount: 1 },
        HiringOrder::KeepCrewsFed { on: true },
    ] {
        assert_eq!(
            give(&mut sim, Order::Hiring(order)),
            refused(RefusedReason::NotUnderstood)
        );
    }
    let snapshot = serde_json::to_string(&sim.snapshot()).unwrap();
    assert!(!snapshot.contains("food") && !snapshot.contains("hiring"));
    assert!(
        !sim.save("test", slagfall_sim::Land::Flat)
            .contains("hiring")
    );
}

#[test]
fn a_hungry_crew_needs_twice_as_long_at_a_machine_site() {
    for (fed, seconds) in [(true, 5), (false, 10)] {
        let mut sim = hiring_with(
            |_| {},
            |rules| {
                rules.machines = Some(MachineRules {
                    break_seconds: 5,
                    ..machines::machine_rules()
                });
            },
        );
        keep_fed(&mut sim, fed);
        hire(&mut sim);
        next_calm(&mut sim);
        let site = sim.snapshot().sites.unwrap()[0].id;
        give(
            &mut sim,
            Order::Machines(MachineOrder::BreakSite { crew: 4, site }),
        );
        let events = run(&mut sim, 300);
        let step_of = |wanted: &dyn Fn(&EventKind) -> bool| {
            let found = events.iter().find(|event| wanted(&event.kind));
            found.expect("it happens").step
        };
        let arrived = step_of(&|kind| matches!(kind, EventKind::CrewArrived { crew: 4, .. }));
        let broken =
            step_of(&|kind| matches!(kind, EventKind::Machines(MachineEvent::SiteBroken { .. })));
        assert_eq!(broken - arrived, seconds * STEPS_PER_SECOND);
        let first_news = events.iter().find_map(|event| match event.kind {
            EventKind::Machines(MachineEvent::SiteWorked { seconds_left, .. }) => {
                Some((event.step, seconds_left))
            }
            _ => None,
        });
        let (step, left) = first_news.unwrap();
        assert_eq!(
            left * STEPS_PER_SECOND,
            broken - step,
            "the time that is really left"
        );
    }
}

#[test]
fn a_hired_crew_that_goes_to_rest_brings_its_load_home() {
    let carrying = |rules: &mut Rules| {
        // Room for a whole pile, so nobody walks twice.
        rules.carry = Some(CarryRules {
            from_fall: 2,
            load: 1_000,
            loaded_speed_percent: 100,
            truck_load: 1_000,
            trucks_fill_up: false,
        });
    };
    let mut sim = hiring_with(|_| {}, carrying);
    keep_fed(&mut sim, false);
    hire(&mut sim);
    let metal_of_hired = |sim: &Sim| sim.snapshot().crews[3].load.as_ref().map(|load| load.metal);
    next_calm(&mut sim);
    assert_eq!(metal_of_hired(&sim), Some(0));

    // Hungry in this calm, and resting from the next. It has picked something up by then.
    assert_eq!(sim.snapshot().crews[3].food, Some(Food::Hungry));
    let calm = sim.snapshot().fall;
    while metal_of_hired(&sim) == Some(0) {
        assert_eq!(sim.snapshot().fall, calm);
        if sim.snapshot().crews[3].task == TaskKind::Idle {
            let pile = sim.snapshot().piles[0].id;
            give(&mut sim, Order::Gather { crew: 4, pile });
        }
        sim.advance();
    }
    let save = sim.save("test", Land::Flat);
    assert_eq!(Sim::load(&save).unwrap().0, sim);
    // It stays out there with its load until it has to rest. Then it takes the load along.
    let far = sim.snapshot().pad.x + 2_000;
    let y = sim.snapshot().pad.y;
    give(&mut sim, move_crew(4, far, y));
    let left = CYCLE - sim.step() % CYCLE;
    run(&mut sim, left - 1);
    let load = metal_of_hired(&sim).unwrap();
    let before = sim.snapshot().metal;
    assert!(load > 0);
    run(&mut sim, 200);
    let now = sim.snapshot();
    assert_eq!(now.crews[3].food, Some(Food::Resting));
    assert_eq!(now.crews[3].task, TaskKind::Shelter);
    assert_eq!(metal_of_hired(&sim), Some(0));
    assert_eq!(now.metal, before + load);
}

#[test]
fn a_crew_costs_less_rare_metal_once_metal_has_to_be_carried_home() {
    let price = |rules: &mut HiringRules| {
        rules.rare_metal_cost = 30;
        rules.rare_metal_cost_before_carrying = 45;
    };
    let carrying = |rules: &mut Rules| {
        rules.carry = Some(CarryRules {
            from_fall: 2,
            load: 30,
            loaded_speed_percent: 50,
            truck_load: 90,
            trucks_fill_up: false,
        });
    };
    let cost = |sim: &Sim| sim.snapshot().hiring.unwrap().rare_metal_cost;
    let mut sim = hiring_with(price, carrying);
    assert_eq!(cost(&sim), 45);
    next_calm(&mut sim);
    assert_eq!(cost(&sim), 30);

    // Without carrying it stays as it is.
    let mut sim = hiring(price);
    next_calm(&mut sim);
    assert_eq!(cost(&sim), 45);
}

#[test]
fn each_further_crew_costs_more_rare_metal() {
    let mut sim = hiring(|rules| {
        rules.rare_metal_cost_before_carrying = 0;
        rules.rare_metal_cost_rise_before_carrying = 7;
    });
    hire(&mut sim);
    assert_eq!(sim.snapshot().hiring.unwrap().rare_metal_cost, 7);

    let mut sim = hiring_with(
        |rules| {
            rules.rare_metal_cost_rise = 5;
            rules.rare_metal_cost_rise_before_carrying = 7;
        },
        |rules| {
            rules.carry = Some(CarryRules {
                from_fall: 2,
                load: 30,
                loaded_speed_percent: 50,
                truck_load: 90,
                trucks_fill_up: false,
            });
        },
    );
    hire(&mut sim);
    next_calm(&mut sim);
    assert_eq!(sim.snapshot().hiring.unwrap().rare_metal_cost, 5);
}

#[test]
fn a_delivery_counts_as_food_for_the_next_calm() {
    let mut sim = hiring(|rules| rules.rations_each_calm = 1);
    keep_fed(&mut sim, false);
    hire(&mut sim);
    hire(&mut sim);
    let runs_out = |sim: &Sim| {
        let crews = sim.snapshot().crews;
        [crews[3].food_runs_out, crews[4].food_runs_out]
    };
    assert_eq!(runs_out(&sim), [Some(false), Some(true)]);
    next_calm(&mut sim);
    assert_eq!(food(&sim)[3..], [Some(Food::Fed), Some(Food::Hungry)]);
}

#[test]
fn a_crew_hired_without_food_for_it_says_so_at_once() {
    for (rations, warned) in [(0, true), (1, false)] {
        let mut sim = hiring(|rules| rules.rations_at_start = rations);
        keep_fed(&mut sim, false);
        let events = hiring_events(hire(&mut sim));
        let runs_out =
            |event: &HiringEvent| matches!(event, HiringEvent::FoodRunsOut { crew: 4, .. });
        assert_eq!(events.iter().any(runs_out), warned, "{rations} rations");
    }
}

#[test]
fn a_crew_that_rested_in_an_attack_can_leave_the_shelter_twice() {
    // Machines that nobody can beat come through fall 3, and stay for the calm after it.
    let mut waves = super::waves::rules_with_waves().waves.unwrap();
    waves.idle_crews_defend = true;
    waves.through_a_fall_every = 1;
    waves.longest_wait_seconds = 0;
    waves.crew_hits_for_per_second = 1;
    (waves.marcher.health, waves.marcher.speed_per_second) = (10_000, 5_000);
    waves.marcher.crew_damage_per_second = 0;
    let mut sim = hiring_with(
        |rules| rules.hungry_calms = 2,
        |rules| rules.waves = Some(waves.clone()),
    );
    hire(&mut sim);
    keep_fed(&mut sim, false);
    give(&mut sim, Order::ShelterCrew { crew: 4 });
    let goes = |now: &Snapshot| now.crews[3].task == TaskKind::Defend;
    super::waves::until(&mut sim, goes);
    assert_eq!(
        (sim.snapshot().fall, sim.snapshot().phase),
        (3, Phase::Salvage)
    );
    super::waves::until(&mut sim, |now| now.crews[3].food == Some(Food::Resting));
    super::waves::until(&mut sim, |now| now.crews[3].task == TaskKind::Shelter);
    run(&mut sim, 5);
    buy(&mut sim, 1);
    super::waves::until(&mut sim, goes);
    assert_eq!(sim.snapshot().fall, 4, "the same wave is still here");
    super::waves::loads(&sim);
}
