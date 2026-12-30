use std::collections::BTreeSet;

use super::*;

fn people_rules() -> PeopleRules {
    PeopleRules {
        crew_size: 3,
        most_moments: 3,
        given_names: 40,
        family_names: 40,
        jobs: 20,
        reasons: 12,
        habits: 16,
    }
}

pub fn with_people(mut rules: Rules) -> Rules {
    rules.people = Some(people_rules());
    rules
}

fn people(sim: &Sim) -> Vec<PersonView> {
    sim.snapshot().people.unwrap()
}

/// Every piece of slag hurts every crew this much, and nothing protects them.
fn rules_that_hurt(damage: u32) -> Rules {
    let mut rules = with_people(rules_with_small_slag(1));
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    rules.crews.damage_per_size = damage;
    rules.crews.treatment_cost = 0;
    rules
}

#[test]
fn every_crew_has_three_people_who_share_nothing() {
    for seed in 0..50 {
        let people = people(&sim_with(seed, with_people(rules())));
        let crews: Vec<u32> = people.iter().map(|person| person.crew).collect();
        assert_eq!(crews, [1, 1, 1, 2, 2, 2, 3, 3, 3]);
        let words: [fn(&PersonView) -> u32; 5] = [
            |person| person.given_name,
            |person| person.family_name,
            |person| person.job,
            |person| person.reason,
            |person| person.habit,
        ];
        for word in words {
            let different: BTreeSet<u32> = people.iter().map(word).collect();
            assert_eq!(different.len(), 9, "seed {seed}: {people:?}");
        }
    }
}

#[test]
fn every_word_is_used_sooner_or_later_and_lists_may_run_out() {
    let mut rules = with_people(rules());
    rules.people.as_mut().unwrap().habits = 4;
    let (mut names, mut habits) = (BTreeSet::new(), BTreeSet::new());
    for seed in 0..200 {
        for person in people(&sim_with(seed, rules.clone())) {
            names.insert(person.given_name);
            habits.insert(person.habit);
        }
    }
    assert!(names.into_iter().eq(1..=40));
    assert!(habits.into_iter().eq(1..=4));
}

/// The names must not change the game: the same seed and orders give the same run.
#[test]
fn people_change_no_other_rule() {
    let without = Replay::from_json(CHECK).unwrap();
    let mut with = without.clone();
    with.rules = with_people(with.rules);
    let watch = |replay: &Replay| {
        let mut seen = Vec::new();
        let mut named = 0;
        replay
            .watch(|sim, events| {
                let mut snapshot = sim.snapshot();
                snapshot.people = None;
                let others = events
                    .iter()
                    .filter(|event| !matches!(event.kind, EventKind::People(_)));
                let others: Vec<Event> = others.cloned().collect();
                named += events.len() - others.len();
                seen.push((snapshot, others));
            })
            .unwrap();
        (seen, named)
    };
    let (plain, none) = watch(&without);
    let (same, named) = watch(&with);
    assert!(plain == same);
    assert_eq!(none, 0);
    assert!(named > 0);
}

#[test]
fn the_one_hurt_worst_is_named_after_each_hit_and_remembers_it() {
    let mut sim = sim_with(3, rules_that_hurt(10));
    let events = kinds(run(&mut sim, SALVAGE_AT));
    let mut hits = 0;
    for pair in events.windows(2) {
        let EventKind::CrewHurt { crew, zone, .. } = pair[0] else {
            continue;
        };
        let EventKind::People(PeopleEvent::PersonHurt {
            person,
            crew: theirs,
            zone: same,
            down: false,
            ..
        }) = pair[1]
        else {
            panic!("{pair:?}");
        };
        assert_eq!((theirs, same), (crew, Some(zone)));
        let person = &people(&sim)[person as usize - 1];
        assert_eq!(person.crew, crew);
        assert_eq!(person.moments, [Moment::Hit { fall: 1 }]);
        assert!(!person.hurt_worst);
        hits += 1;
    }
    assert_eq!(hits, 3);
}

#[test]
fn a_second_hit_in_a_fall_names_the_same_person_who_then_went_down_instead() {
    let mut rules = rules_that_hurt(50);
    rules.falls.first_zones = 2;
    rules.falls.first_slag = 2;
    for seed in 0..20 {
        let mut sim = sim_with(seed, rules.clone());
        let mut named = [const { Vec::new() }; 3];
        for kind in kinds(run(&mut sim, SALVAGE_AT)) {
            if let EventKind::People(PeopleEvent::PersonHurt {
                person, crew, down, ..
            }) = kind
            {
                named[crew as usize - 1].push((person, down));
            }
        }
        for (crew, named) in (1..).zip(named) {
            let [(first, false), (second, true)] = named[..] else {
                panic!("{named:?}");
            };
            assert_eq!(first, second);
            // Nothing says that they got up again before they have.
            let person = people(&sim)[first as usize - 1].clone();
            assert!(person.hurt_worst && person.moments.is_empty());

            let mut later = sim.clone();
            run(&mut later, CYCLE - SALVAGE_AT);
            give(&mut later, Order::TreatCrew { crew });
            let person = &people(&later)[first as usize - 1];
            assert!(!person.hurt_worst);
            assert_eq!(person.moments, [Moment::Down { fall: 1 }]);
        }
    }
}

#[test]
fn news_is_spread_over_the_crew_and_the_oldest_hit_makes_room() {
    let mut rules = rules_that_hurt(1);
    rules.falls.count = 6;
    rules.falls.extra_slag = 0;
    rules.falls.extra_zones = 0;
    rules.people.as_mut().unwrap().most_moments = 1;
    let mut sim = sim_with(9, rules);
    run(&mut sim, 3 * CYCLE);
    let falls = |sim: &Sim| -> Vec<Vec<Moment>> {
        let mut all: Vec<Vec<Moment>> = people(sim)
            .into_iter()
            .take(3)
            .map(|person| person.moments)
            .collect();
        all.sort_by_key(|moments| format!("{moments:?}"));
        all
    };
    let hit = |fall| vec![Moment::Hit { fall }];
    assert_eq!(falls(&sim), [hit(1), hit(2), hit(3)]);
    run(&mut sim, CYCLE);
    let after = falls(&sim);
    assert!(after.contains(&hit(4)) && after.len() == 3, "{after:?}");
}

#[test]
fn nobody_is_named_while_people_are_off() {
    let sim = sim(1);
    assert_eq!(sim.snapshot().people, None);
    assert!(
        !sim.save("test", slagfall_sim::Land::Flat)
            .contains("people")
    );
}
