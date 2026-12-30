use super::*;
use slagfall_sim::{
    AuditFailure, AuditView, FogRules, OpenQuestion, Question, QuestionEvent, QuestionOrder,
    QuestionsView, StageEvent, StageOrder, StageRules, WeatherEvent, WeatherRules,
};

/// The shipped numbers, switched on, at the pace of the other tests.
fn rules_with_questions() -> Rules {
    let on = Rules::from_files(|name| {
        let text = crate::shipped::content(name);
        if name == "questions" {
            text.replacen("\"on\": false", "\"on\": true", 1)
        } else {
            text
        }
    });
    Rules {
        questions: on.unwrap().questions,
        ..rules()
    }
}

/// Slag that harms nobody, so that only what a test does can fail the audit.
fn harmless(mut rules: Rules) -> Rules {
    rules.falls.blast_radius_per_size = 0;
    rules.pad.radius = 0;
    rules
}

fn answer(question: Question, answer: &str) -> Order {
    Order::Questions(QuestionOrder::AnswerQuestion {
        question,
        answer: answer.into(),
    })
}

fn seen(sim: &Sim) -> QuestionsView {
    sim.snapshot().questions.unwrap()
}

/// To the first moment of the calm before this fall.
fn run_to_calm(sim: &mut Sim, fall: u32) -> Vec<QuestionEvent> {
    let steps = CYCLE * (fall - 1) - sim.step();
    questions(run(sim, steps))
}

fn questions(events: Vec<Event>) -> Vec<QuestionEvent> {
    let kinds = kinds(events).into_iter();
    kinds
        .filter_map(|kind| match kind {
            EventKind::Questions(event) => Some(event),
            _ => None,
        })
        .collect()
}

fn refused(reason: RefusedReason) -> Vec<EventKind> {
    vec![EventKind::OrderRefused { reason }]
}

/// With metal for the stake, and in the calm before fall 4.
fn sim_at_audit(rules: Rules) -> Sim {
    let mut sim = sim_with(1, rules);
    for crew in 1..=3 {
        give(&mut sim, Order::Gather { crew, pile: crew });
    }
    run_to_calm(&mut sim, 4);
    assert!(sim.snapshot().metal >= 60);
    sim
}

fn stake(sim: &mut Sim) {
    let events = give(sim, answer(Question::Audit, "stake"));
    assert!(
        matches!(
            &events[..],
            [EventKind::Questions(QuestionEvent::QuestionAnswered {
                metal_paid: 60,
                ..
            })]
        ),
        "{events:?}"
    );
}

#[test]
fn questions_ship_switched_off_and_leave_no_trace() {
    let mut sim = sim(1);
    assert_eq!(sim.snapshot().questions, None);
    let no_question = refused(RefusedReason::NoSuchQuestion);
    assert_eq!(
        give(&mut sim, answer(Question::Audit, "stake")),
        no_question
    );
    assert!(
        !sim.save("test", slagfall_sim::Land::Flat)
            .contains("question")
    );
}

#[test]
fn a_question_waits_from_the_start_of_calm_to_its_end() {
    let mut sim = sim_with(1, rules_with_questions());
    let asked = QuestionEvent::QuestionAsked {
        question: Question::HouseVote,
        ends_at_step: CYCLE + WARNING_AT,
    };
    assert_eq!(run_to_calm(&mut sim, 2), [asked]);
    assert!(matches!(
        seen(&sim).open,
        Some(OpenQuestion::HouseVote { .. })
    ));

    let lapsed = QuestionEvent::QuestionLapsed {
        question: Question::HouseVote,
    };
    assert_eq!(questions(run(&mut sim, WARNING_AT)), [lapsed]);
    let late = give(&mut sim, answer(Question::HouseVote, "walls_first"));
    assert_eq!(late, refused(RefusedReason::NoSuchQuestion));
    let nothing = QuestionsView {
        open: None,
        house_rule: None,
        audit: None,
    };
    assert_eq!(seen(&sim), nothing);
}

#[test]
fn the_chosen_rule_changes_prices_as_the_card_said() {
    for (index, name, shield, treatment) in [
        (0, "walls_first", (45, 20), 45),
        (1, "medicine_first", (75, 40), 15),
    ] {
        let mut sim = sim_with(1, rules_with_questions());
        run_to_calm(&mut sim, 2);
        let Some(OpenQuestion::HouseVote { rules }) = seen(&sim).open else {
            panic!("no vote");
        };
        let card = &rules[index];
        let costs = (card.shield_metal_cost, card.shield_rare_metal_cost);
        assert_eq!((card.answer.as_str(), costs), (name, shield));

        give(&mut sim, answer(Question::HouseVote, name));
        let now = sim.snapshot();
        assert_eq!((now.shield_metal_cost, now.shield_rare_metal_cost), shield);
        assert_eq!(now.treatment_cost, treatment);
        let view = now.questions.unwrap();
        assert_eq!((view.open, view.house_rule.as_deref()), (None, Some(name)));
    }
}

/// Each shield already built makes the next one dearer, on the card as in the shop.
#[test]
fn the_card_counts_the_shields_already_built() {
    let mut rules = harmless(rules_with_questions());
    rules.shields.metal_cost = 1;
    rules.shields.rare_metal_cost = 0;
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    run_to_calm(&mut sim, 2);
    let built = give(&mut sim, Order::BuildShield { x: 9, y: 9 });
    assert!(
        matches!(built[..], [EventKind::ShieldPlaced { .. }]),
        "{built:?}"
    );
    let Some(OpenQuestion::HouseVote { rules }) = seen(&sim).open else {
        panic!("no vote");
    };
    let costs = (rules[0].shield_metal_cost, rules[0].shield_rare_metal_cost);
    assert_eq!(costs, (45 + 60, 20 + 30));
    give(&mut sim, answer(Question::HouseVote, "walls_first"));
    let now = sim.snapshot();
    assert_eq!((now.shield_metal_cost, now.shield_rare_metal_cost), costs);
}

#[test]
fn a_downed_crew_is_announced_at_the_price_of_the_chosen_rule() {
    let mut rules = rules_where_slag_hits_everything();
    rules.questions = rules_with_questions().questions;
    rules.pad.damage_per_size = 0;
    rules.shields.start.clear();
    let mut sim = sim_with(1, rules);
    run_to_calm(&mut sim, 2);
    give(&mut sim, answer(Question::HouseVote, "medicine_first"));
    let prices: Vec<_> = kinds(run(&mut sim, CYCLE))
        .into_iter()
        .filter_map(|kind| match kind {
            EventKind::CrewAwaitsTreatment {
                rare_metal_cost, ..
            } => Some(rare_metal_cost),
            _ => None,
        })
        .collect();
    assert!(!prices.is_empty());
    assert!(prices.iter().all(|&price| price == 15), "{prices:?}");
}

#[test]
fn neither_changes_no_price() {
    let mut sim = sim_with(1, rules_with_questions());
    run_to_calm(&mut sim, 2);
    let before = sim.snapshot();
    give(&mut sim, answer(Question::HouseVote, "neither"));
    let mut after = sim.snapshot();
    assert_eq!(after.questions.as_ref().unwrap().open, None);
    after.questions.clone_from(&before.questions);
    assert_eq!(after, before);
}

#[test]
fn an_answer_that_does_not_fit_leaves_the_question_open() {
    let mut sim = sim_with(1, harmless(rules_with_questions()));
    run_to_calm(&mut sim, 2);
    for (question, text, reason) in [
        (Question::HouseVote, "stake", RefusedReason::NoSuchAnswer),
        (Question::Audit, "stake", RefusedReason::NoSuchQuestion),
    ] {
        assert_eq!(give(&mut sim, answer(question, text)), refused(reason));
    }
    run_to_calm(&mut sim, 4);
    // Nobody gathered anything.
    let poor = give(&mut sim, answer(Question::Audit, "stake"));
    assert_eq!(poor, refused(RefusedReason::NotEnoughMetal));
    assert!(matches!(seen(&sim).open, Some(OpenQuestion::Audit { .. })));
}

/// Dearer treatment must not leave a player whose crews are all down without a way out.
#[test]
fn a_rule_that_makes_treatment_too_dear_brings_a_crew_back() {
    let mut rules = rules_where_slag_hits_everything();
    rules.questions = rules_with_questions().questions;
    rules.pad.damage_per_size = 0;
    rules.shields.start.clear();
    rules.crews.treatment_cost = 0;
    let mut sim = sim_with(1, rules);
    run_to_calm(&mut sim, 2);
    assert!(sim.snapshot().crews.iter().all(|crew| crew.health == 0));
    let events = give(&mut sim, answer(Question::HouseVote, "walls_first"));
    let back = &events[1..];
    assert!(
        matches!(
            back,
            [EventKind::CrewRecovered {
                crew: 1,
                rare_metal_paid: 0,
                ..
            }]
        ),
        "{events:?}"
    );
}

#[test]
fn a_passed_audit_pays_the_rare_metal_of_one_shield() {
    let mut sim = sim_at_audit(harmless(rules_with_questions()));
    let build = Order::BuildShield { x: 9, y: 9 };
    stake(&mut sim);
    let running = Some(AuditView::Running {
        first_fall: 4,
        last_fall: 5,
    });
    assert_eq!(seen(&sim).audit, running);

    assert_eq!(run_to_calm(&mut sim, 5), []);
    assert_eq!(run_to_calm(&mut sim, 6), [QuestionEvent::AuditPassed]);
    let before = sim.snapshot();
    assert_eq!(seen(&sim).audit, Some(AuditView::PrizeWaiting));
    assert_eq!(
        (before.shield_metal_cost, before.shield_rare_metal_cost),
        (60, 0)
    );

    let events = give(&mut sim, build);
    assert!(
        matches!(events[..], [EventKind::ShieldPlaced { .. }]),
        "{events:?}"
    );
    let after = sim.snapshot();
    assert_eq!(after.rare_metal, before.rare_metal);
    // The next one has its usual price again.
    assert_eq!(after.shield_rare_metal_cost, 60);
    assert_eq!(seen(&sim).audit, None);
}

/// A crew that steps out for a moment as the fall begins does not count.
#[test]
fn someone_must_stay_outside_through_the_whole_fall() {
    let mut sim = sim_at_audit(harmless(rules_with_questions()));
    stake(&mut sim);
    for crew in 1..=2 {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    // The third crew is still on its way in as the fall begins.
    let steps = FALL_AT - 1;
    assert_eq!(questions(run(&mut sim, steps)), []);
    let pad = sim.snapshot().pad;
    give(&mut sim, move_crew(3, pad.x, pad.y));
    run(&mut sim, 1);
    give(&mut sim, Order::ShelterCrew { crew: 3 });
    let failed = QuestionEvent::AuditFailed {
        reason: AuditFailure::NobodyOutside,
        crew: None,
        shield: None,
    };
    assert_eq!(questions(run(&mut sim, SALVAGE_AT - FALL_AT)), [failed]);
    assert_eq!(seen(&sim).audit, None);
}

/// Crews that finish their work take shelter by themselves. The last one outside must not, or
/// the player would lose the stake without an order.
#[test]
fn the_last_crew_outside_waits_when_its_work_is_done() {
    let mut rules = harmless(rules_with_questions());
    assert!(rules.crews.shelter_after_work);
    rules.crews.gather_per_second = 100;
    rules.crews.speed_per_second = MAP_SIZE;
    let mut sim = sim_at_audit(rules);
    stake(&mut sim);
    run(&mut sim, WARNING_AT);
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    let tasks = |sim: &Sim| {
        let crews = sim.snapshot().crews;
        [crews[0].task, crews[1].task, crews[2].task]
    };
    for (crew, expected) in [(2, TaskKind::Shelter), (3, TaskKind::Idle)] {
        give(
            &mut sim,
            Order::Gather {
                crew,
                pile: 2 + crew,
            },
        );
        let events = kinds(run(&mut sim, 5 * STEPS_PER_SECOND));
        let finished = |event: &EventKind| matches!(event, EventKind::CrewFinished { .. });
        assert!(events.iter().any(finished), "{events:?}");
        assert_eq!(tasks(&sim)[crew as usize - 1], expected);
    }
    let steps = SALVAGE_AT - WARNING_AT - 2 * 5 * STEPS_PER_SECOND;
    assert_eq!(questions(run(&mut sim, steps)), []);
    assert!(seen(&sim).audit.is_some());
}

/// Every piece reaches everything, so the first one of the fall does the harm.
#[test]
fn harm_fails_the_audit_at_once_and_says_why() {
    type Change = fn(&mut Rules);
    let failures: [(Change, _, _, _); 5] = [
        (|_| {}, AuditFailure::PadHurt, None, None),
        (
            |rules| {
                rules.pad.damage_per_size = 0;
                rules.crews.damage_per_size = 10_000;
            },
            AuditFailure::CrewDown,
            Some(1),
            None,
        ),
        // Each piece comes down on the shield.
        (
            |rules| rules.shields.radius = MAP_SIZE,
            AuditFailure::ShieldFailed,
            None,
            Some(1),
        ),
        // Each piece lands beside the shield, which breaks as it takes the blast.
        (
            |rules| rules.shields.blast_damage_per_size = Some(10_000),
            AuditFailure::ShieldFailed,
            None,
            Some(1),
        ),
        // The same, and crews beside the shield go down in that step. The shield is named.
        (
            |rules| {
                rules.shields.blast_damage_per_size = Some(10_000);
                rules.crews.damage_per_size = 10_000;
            },
            AuditFailure::ShieldFailed,
            None,
            Some(1),
        ),
    ];
    for (change, reason, crew, shield) in failures {
        let mut rules = rules_with_questions();
        rules.falls.blast_radius_per_size = MAP_SIZE;
        rules.pad.health = 10_000;
        rules.pad.damage_per_size = u32::from(shield.is_none());
        rules.crews.damage_per_size = 0;
        rules.crews.treatment_cost = 0;
        // The shield is built after the falls that do not count.
        rules.shields.start.clear();
        rules.shields.health = 1;
        rules.shields.metal_cost = 1;
        rules.shields.rare_metal_cost = 0;
        change(&mut rules);
        let harms_crews = rules.crews.damage_per_size > 0;
        let mut sim = sim_at_audit(rules);
        for crew in 1..=3 {
            give(&mut sim, Order::TreatCrew { crew });
        }
        if shield.is_some() {
            let pad = sim.snapshot().pad;
            give(&mut sim, Order::BuildShield { x: pad.x, y: pad.y });
        }
        stake(&mut sim);

        let events = run(&mut sim, SALVAGE_AT);
        let failed = |event: &Event| matches!(event.kind, EventKind::Questions(_));
        let first = events
            .iter()
            .find(|event| {
                let kind = &event.kind;
                matches!(
                    kind,
                    EventKind::SlagLanded { .. } | EventKind::ShieldFailed { .. }
                )
            })
            .unwrap();
        let answer = events.iter().find(|event| failed(event)).unwrap();
        if shield.is_some() {
            let down = events.iter().any(|event| {
                event.step == answer.step
                    && matches!(event.kind, EventKind::CrewHurt { health: 0, .. })
            });
            assert_eq!(down, harms_crews);
        }
        assert_eq!(answer.step, first.step, "{reason:?}");
        assert_eq!(
            questions(events),
            [QuestionEvent::AuditFailed {
                reason,
                crew,
                shield,
            }]
        );
    }
}

/// Weather acts after slag has landed, and what it does counts as much.
#[test]
fn a_crew_that_fog_puts_down_fails_the_audit_at_once() {
    let mut rules = harmless(rules_with_questions());
    rules.shields.start.clear();
    rules.weather = Some(WeatherRules {
        first_fall: 4,
        falls_between: 1,
        chance_percent: 100,
        acid_fog: FogRules {
            crew_damage_per_second: 2,
            crew_warned_at_seconds: 5,
        },
    });
    // It lasts through the warning, and gives out during the fall.
    rules.crews.health = 100;
    let mut sim = sim_at_audit(rules);
    stake(&mut sim);
    let events = run(&mut sim, SALVAGE_AT);
    let is_down = |event: &&Event| {
        matches!(
            event.kind,
            EventKind::Weather(WeatherEvent::FogHurtCrew { health: 0, .. })
        )
    };
    let down = events.iter().find(is_down).unwrap().step;
    let failed = events
        .iter()
        .find(|event| {
            matches!(
                event.kind,
                EventKind::Questions(QuestionEvent::AuditFailed {
                    reason: AuditFailure::CrewDown,
                    crew: Some(1),
                    shield: None,
                })
            )
        })
        .unwrap();
    assert_eq!(failed.step, down);
}

/// Everything is seen, so the region is ready to be secured in the first step.
fn with_stages(falls_to_call: u32) -> Rules {
    let mut rules = harmless(rules_with_questions());
    rules.stages = Some(StageRules {
        falls_to_call,
        last_fall: 12,
    });
    rules
}

fn call_proving_fall(sim: &mut Sim) -> Vec<EventKind> {
    let mut events = give(sim, Order::Stages(StageOrder::CallProvingFall));
    assert!(matches!(
        events.remove(0),
        EventKind::Stages(StageEvent::ProvingFallCalled { .. })
    ));
    events
}

/// The audit is over after fall 5, so its prize needs a fall 6.
#[test]
fn the_audit_is_offered_only_if_a_fall_comes_after_it() {
    for (falls_to_call, offered) in [(5, false), (6, true)] {
        let mut sim = sim_with(1, with_stages(falls_to_call));
        run_to_calm(&mut sim, 3);
        let asked = !run_to_calm(&mut sim, 4).is_empty();
        assert_eq!(asked, offered);
        assert_eq!(seen(&sim).open.is_some(), offered);
    }
}

/// The region is not secure yet, but could be before the calm ends, and then ends too soon.
#[test]
fn the_audit_is_not_offered_if_securing_the_region_could_cut_it_short() {
    for (falls_to_call, offered) in [(2, false), (3, true)] {
        let mut rules = with_stages(falls_to_call);
        let scouting = crate::shipped::content("scouting").replacen("\"on\": false,", "", 1);
        rules.scouting = serde_json::from_str(&scouting).unwrap();
        let mut sim = sim_with(1, rules);
        run_to_calm(&mut sim, 3);
        let asked = !run_to_calm(&mut sim, 4).is_empty();
        assert_eq!(sim.snapshot().stages.unwrap().prove_by, None);
        assert_eq!(asked, offered);
    }
}

#[test]
fn calling_the_proving_fall_ends_an_audit_that_can_no_longer_pay() {
    let failed = [EventKind::Questions(QuestionEvent::AuditFailed {
        reason: AuditFailure::RunEndsFirst,
        crew: None,
        shield: None,
    })];
    let lapsed = [EventKind::Questions(QuestionEvent::QuestionLapsed {
        question: Question::Audit,
    })];

    let mut open = sim_at_audit(with_stages(8));
    assert_eq!(call_proving_fall(&mut open), lapsed);
    assert_eq!(seen(&open).open, None);
    let late = give(&mut open, answer(Question::Audit, "stake"));
    assert_eq!(late, refused(RefusedReason::NoSuchQuestion));

    let mut running = sim_at_audit(with_stages(8));
    stake(&mut running);
    let metal = running.snapshot().metal;
    assert_eq!(call_proving_fall(&mut running), failed);
    assert_eq!(seen(&running).audit, None);
    assert_eq!(running.snapshot().metal, metal);
    // The same call again says nothing more about it.
    assert!(call_proving_fall(&mut running).is_empty());
}

#[test]
fn calling_the_proving_fall_leaves_the_vote_and_a_won_prize_alone() {
    let mut vote = sim_with(1, with_stages(8));
    run_to_calm(&mut vote, 2);
    assert!(call_proving_fall(&mut vote).is_empty());
    assert!(seen(&vote).open.is_some());

    let mut rules = with_stages(8);
    rules.crews.health = 10_000;
    let mut won = sim_at_audit(rules);
    stake(&mut won);
    give(&mut won, move_crew(1, 1000, 1000));
    assert_eq!(run_to_calm(&mut won, 6), [QuestionEvent::AuditPassed]);
    assert!(call_proving_fall(&mut won).is_empty());
    assert_eq!(seen(&won).audit, Some(AuditView::PrizeWaiting));
}

#[test]
fn a_proving_fall_that_comes_by_itself_is_told_before_the_question() {
    let mut sim = sim_with(1, with_stages(2));
    let events = kinds(run(&mut sim, CYCLE));
    let told = events.iter().position(|event| {
        matches!(
            event,
            EventKind::Stages(StageEvent::ProvingFallCalled { fall: 2, .. })
        )
    });
    let asked = events.iter().position(|event| {
        matches!(
            event,
            EventKind::Questions(QuestionEvent::QuestionAsked { .. })
        )
    });
    assert!(told.unwrap() < asked.unwrap());
}

/// The numbers for falls say how long a run without stages is.
#[test]
fn questions_may_come_in_every_fall_that_stages_allow() {
    let start = |last_fall| {
        let mut rules = with_stages(8);
        rules.falls.count = 3;
        rules.stages.as_mut().unwrap().last_fall = last_fall;
        Sim::new(1, rules, Region::flat())
    };
    assert!(start(6).is_ok());
    assert!(start(5).unwrap_err().starts_with("questions.json: "));
}
