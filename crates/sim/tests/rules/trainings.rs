//! Trainings of the governor. Slag does no harm here unless a test says so.

use super::chains::{chain_rules, chains, rich_on, whole_line};
use super::shapes::shipped_with;
use super::*;
use slagfall_sim::{
    FallKind, GoodsPrice, Pay, QuestionEvent, RoughEvent, RoughRules, Snapshot, Training,
    TrainingEvent, TrainingOrder, TrainingRules, TrainingsView, ZoneView,
};

/// How long before a landing its zone shows exactly.
const EXACT: u32 = 100;
/// How long before it crews are out of there.
const SPARE: u32 = 10;

const BOTH: [Training; 2] = [Training::Rally, Training::EvacuationDrill];

/// Numbers of their own, so that tuning the game never changes what tests expect.
pub(super) fn training_rules() -> TrainingRules {
    let text = content("trainings").replacen("\"on\": false,", "", 1);
    let mut rules: TrainingRules = serde_json::from_str(&text).unwrap();
    rules.first_card_fall = 2;
    (rules.first_aid_course, rules.focus_fire) = (None, None);
    rules.choices = 2;
    rules.metal = 0;
    rules.rare_metal = vec![0, 0, 0];
    let rally = rules.rally.as_mut().unwrap();
    (rally.speed_percent, rally.seconds, rally.rest_seconds) = (200, 10, 3);
    rules.evacuation_drill.as_mut().unwrap().spare_seconds = SPARE / STEPS_PER_SECOND;
    rules
}

/// Free trainings, and zones that start out rough from the first fall on.
pub(super) fn with_trainings(mut rules: Rules) -> Rules {
    rules.trainings = Some(training_rules());
    rules.falls.rough = Some(RoughRules {
        first_fall: 1,
        radius: 1536,
        exact_seconds: EXACT / STEPS_PER_SECOND,
    });
    rules
}

fn harmless() -> Rules {
    let mut rules = with_trainings(rules());
    rules.falls.blast_radius_per_size = 0;
    rules.pad.health = 10_000;
    rules
}

pub(super) fn trainings(sim: &Sim) -> TrainingsView {
    sim.snapshot().trainings.expect("trainings are on")
}

fn train_with(sim: &mut Sim, training: Training, pay: Pay) -> Vec<EventKind> {
    give(
        sim,
        Order::Trainings(TrainingOrder::Train { training, pay }),
    )
}

pub(super) fn train(sim: &mut Sim, training: Training) -> Vec<EventKind> {
    train_with(sim, training, Pay::Metal)
}

pub(super) fn rally(sim: &mut Sim) -> Vec<EventKind> {
    give(sim, Order::Trainings(TrainingOrder::Rally))
}

pub(super) fn refused(reason: RefusedReason) -> Vec<EventKind> {
    vec![EventKind::OrderRefused { reason }]
}

pub(super) fn told(events: &[Event]) -> Vec<TrainingEvent> {
    let only = events.iter().filter_map(|event| match &event.kind {
        EventKind::Trainings(said) => Some(said.clone()),
        _ => None,
    });
    only.collect()
}

pub(super) fn run_to(sim: &mut Sim, step: u32) -> Vec<Event> {
    run(sim, step - sim.step())
}

/// A run in the calm before fall 2, whose governor has just learned this.
pub(super) fn trained(seed: u64, rules: Rules, training: Training) -> Sim {
    let mut sim = sim_with(seed, rules);
    run_to(&mut sim, CYCLE);
    let bought = train(&mut sim, training);
    assert!(
        matches!(
            bought[..],
            [EventKind::Trainings(TrainingEvent::Trained { .. })]
        ),
        "{bought:?}"
    );
    sim
}

pub(super) fn place_of(sim: &Sim, crew: usize) -> (i32, i32) {
    let crew = &sim.snapshot().crews[crew];
    (crew.x, crew.y)
}

#[test]
fn without_the_feature_there_are_none() {
    let mut sim = sim(1);
    assert_eq!(sim.snapshot().trainings, None);
    let off = refused(RefusedReason::SwitchedOff);
    assert_eq!(train(&mut sim, Training::Rally), off);
    assert_eq!(rally(&mut sim), off);
    assert!(told(&run(&mut sim, CYCLE)).is_empty());
}

#[test]
fn numbers_out_of_range_are_refused() {
    for (from, to, named) in [
        ("_fall\": 2", "_fall\": 1", "first_card_fall is 1"),
        ("\"choices\": 2", "\"choices\": 0", "choices is 0"),
        ("[10, 20, 30]", "[]", "length of rare_metal"),
        ("\"powder\"", "\"tea\"", "the pad does not keep tea"),
        (
            "\"count\": 15",
            "\"count\": 21",
            "count of instead_of_metal",
        ),
        ("_percent\": 200", "_percent\": 99", "rally speed_percent"),
        ("\"seconds\": 15", "\"seconds\": 0", "rally seconds"),
        (
            "health_percent\": 50",
            "health_percent\": 0",
            "health_percent",
        ),
        (
            "health_percent\": 50",
            "health_percent\": 101",
            "health_percent",
        ),
        (
            "spare_seconds\": 1",
            "spare_seconds\": 11",
            "drill spare_seconds",
        ),
        (
            "reach_percent\": 125",
            "reach_percent\": 99",
            "focus reach_percent",
        ),
        (
            "reach_percent\": 125",
            "reach_percent\": 1001",
            "focus reach_percent",
        ),
    ] {
        assert!(content("trainings").contains(from), "no {from}");
        let error = Rules::from_files(|name| match name {
            "chains" => shipped::shipped_content(name),
            "buildings" => shipped::shipped_content(name),
            "falls" => content(name).replacen("\"on\": false", "\"on\": true", 1),
            "trainings" => content(name)
                .replacen("\"on\": false", "\"on\": true", 1)
                .replacen(from, to, 1),
            _ => content(name),
        })
        .unwrap_err();
        assert!(error.starts_with("trainings.json: "), "{error}");
        assert!(error.contains(named), "{error}");
    }
}

#[test]
fn each_calm_brings_a_card_until_the_governor_has_all() {
    let mut sim = sim_with(1, harmless());
    assert_eq!(trainings(&sim).card, []);
    assert!(told(&run_to(&mut sim, CYCLE - 1)).is_empty());
    let offered = |card: &[Training]| TrainingEvent::TrainingOffered {
        card: card.to_vec(),
    };
    assert_eq!(told(&run(&mut sim, 1)), [offered(&BOTH)]);
    assert_eq!(trainings(&sim).card, BOTH);
    // It goes with the calm.
    run(&mut sim, WARNING_AT);
    assert_eq!(trainings(&sim).card, []);
    let answer = train(&mut sim, Training::Rally);
    assert_eq!(answer, refused(RefusedReason::NotCalm));
    assert_eq!(told(&run_to(&mut sim, 2 * CYCLE)), [offered(&BOTH)]);
    train(&mut sim, Training::EvacuationDrill);
    // One for each card.
    assert_eq!(trainings(&sim).card, []);
    let answer = train(&mut sim, Training::Rally);
    assert_eq!(answer, refused(RefusedReason::NotOnCard));
    let events = told(&run_to(&mut sim, 3 * CYCLE));
    assert_eq!(events.last(), Some(&offered(&[Training::Rally])));
    train(&mut sim, Training::Rally);
    let taken = [Training::EvacuationDrill, Training::Rally];
    assert_eq!(trainings(&sim).taken, taken);
    let events = told(&run_to(&mut sim, 4 * CYCLE));
    let more = |event: &TrainingEvent| matches!(event, TrainingEvent::TrainingOffered { .. });
    assert!(!events.iter().any(more), "{events:?}");
}

#[test]
fn a_card_with_fewer_places_is_drawn_from_the_seed() {
    let card = |seed| {
        let mut rules = harmless();
        rules.trainings.as_mut().unwrap().choices = 1;
        let mut sim = sim_with(seed, rules);
        run_to(&mut sim, CYCLE);
        trainings(&sim).card
    };
    let cards: Vec<_> = (0..20).map(card).collect();
    for one in BOTH {
        assert!(cards.contains(&vec![one]), "never {one:?}");
    }
    assert_eq!(card(3), cards[3]);
}

#[test]
fn a_run_has_no_more_trainings_than_prices() {
    let mut rules = harmless();
    rules.trainings.as_mut().unwrap().rare_metal = vec![0];
    let mut sim = trained(1, rules, Training::Rally);
    let view = trainings(&sim);
    assert_eq!((view.most, view.rare_metal_cost), (1, None));
    let answer = train(&mut sim, Training::EvacuationDrill);
    assert_eq!(answer, refused(RefusedReason::TooManyTrainings));
    assert!(told(&run_to(&mut sim, 2 * CYCLE)).is_empty());
}

/// Nobody would be told when to run.
#[test]
fn the_drill_is_on_no_card_while_zones_are_exact_from_the_start() {
    let mut rules = harmless();
    rules.falls.rough = None;
    let mut sim = sim_with(1, rules);
    run_to(&mut sim, CYCLE);
    assert_eq!(trainings(&sim).card, [Training::Rally]);
}

#[test]
fn a_calm_with_a_question_has_no_card() {
    let mut rules = harmless();
    let on = |name: &str| match name {
        "questions" => content(name).replacen("\"on\": false", "\"on\": true", 1),
        _ => content(name),
    };
    rules.questions = Rules::from_files(on).unwrap().questions;
    let mut sim = sim_with(1, rules);
    let (mut asked, mut offered) = (0, 0);
    while sim.outcome().is_none() {
        let events = sim.advance();
        let asks = events.iter().any(|event| {
            matches!(
                event.kind,
                EventKind::Questions(QuestionEvent::QuestionAsked { .. })
            )
        });
        let offers = told(&events)
            .iter()
            .any(|event| matches!(event, TrainingEvent::TrainingOffered { .. }));
        assert!(!(asks && offers));
        assert!(!asks || trainings(&sim).card.is_empty());
        asked += u32::from(asks);
        offered += u32::from(offers);
    }
    assert!(asked > 0 && offered > 0, "{asked} {offered}");
}

#[test]
fn a_training_costs_metal_and_rare_metal() {
    let mut rules = harmless();
    rules.crews.speed_per_second = MAP_SIZE;
    rules.crews.gather_per_second = 100;
    let prices = rules.trainings.as_mut().unwrap();
    (prices.metal, prices.rare_metal) = (30, vec![4, 7]);
    let mut sim = sim_with(1, rules);
    run_to(&mut sim, CYCLE);
    let view = trainings(&sim);
    assert_eq!((view.metal_cost, view.rare_metal_cost), (30, Some(4)));
    let answer = train(&mut sim, Training::Rally);
    assert_eq!(answer, refused(RefusedReason::NotEnoughMetal));
    let old = sim.snapshot().piles;
    let old = old.iter().find(|pile| pile.rare_metal == 0).unwrap().id;
    give(&mut sim, Order::Gather { crew: 1, pile: old });
    while sim.snapshot().metal < 30 {
        sim.advance();
    }
    let answer = train(&mut sim, Training::Rally);
    assert_eq!(answer, refused(RefusedReason::NotEnoughRareMetal));
    // Hot slag from the next fall has some.
    run_to(&mut sim, CYCLE + SALVAGE_AT);
    let hot = sim.snapshot().piles;
    for (crew, pile) in (1..).zip(hot.iter().filter(|pile| pile.rare_metal > 0).take(3)) {
        give(
            &mut sim,
            Order::Gather {
                crew,
                pile: pile.id,
            },
        );
    }
    run_to(&mut sim, 2 * CYCLE);
    let before = sim.snapshot();
    assert!(before.rare_metal >= 4, "{}", before.rare_metal);
    let bought = TrainingEvent::Trained {
        training: Training::Rally,
        x: before.pad.x,
        y: before.pad.y,
        metal: 30,
        rare_metal: 4,
        goods: None,
    };
    let answer = train(&mut sim, Training::Rally);
    assert_eq!(answer, [EventKind::Trainings(bought)]);
    let after = sim.snapshot();
    assert_eq!(after.metal, before.metal - 30);
    assert_eq!(after.rare_metal, before.rare_metal - 4);
    assert_eq!(trainings(&sim).rare_metal_cost, Some(7));
}

#[test]
fn goods_can_take_the_place_of_the_metal_only() {
    let rules = |rare_metal| {
        let mut rules = with_trainings(chain_rules());
        rules.falls.blast_radius_per_size = 0;
        rules.shields.start.clear();
        let prices = rules.trainings.as_mut().unwrap();
        (prices.metal, prices.rare_metal) = (1_000, vec![rare_metal]);
        prices.instead_of_metal = Some(GoodsPrice {
            goods: "powder".into(),
            count: 6,
        });
        rules
    };
    let pay = |sim: &mut Sim| train_with(sim, Training::Rally, Pay::Goods);

    let mut none = rich_on(1, rules(0));
    run_to(&mut none, CYCLE);
    assert_eq!(pay(&mut none), refused(RefusedReason::NotEnoughGoods));

    let mut dear = whole_line(rules(9_999));
    run_to(&mut dear, CYCLE);
    let powder = chains(&dear).pad[0].count;
    assert_eq!(pay(&mut dear), refused(RefusedReason::NotEnoughRareMetal));
    assert_eq!(chains(&dear).pad[0].count, powder, "nothing was taken");

    let mut sim = whole_line(rules(0));
    run_to(&mut sim, CYCLE);
    let (powder, metal) = (chains(&sim).pad[0].count, sim.snapshot().metal);
    assert!(powder >= 6, "{powder}");
    let bought = pay(&mut sim);
    let [
        EventKind::Trainings(TrainingEvent::Trained {
            metal: 0, goods, ..
        }),
    ] = &bought[..]
    else {
        panic!("{bought:?}");
    };
    assert_eq!(goods.as_ref().unwrap().count, 6);
    assert_eq!(chains(&sim).pad[0].count, powder - 6);
    assert_eq!(sim.snapshot().metal, metal);

    // A run without goods does not offer it.
    let mut without = sim_with(1, harmless());
    run_to(&mut without, CYCLE);
    assert_eq!(trainings(&without).instead_of_metal, None);
}

#[test]
fn a_rally_needs_the_training_and_comes_once_a_fall() {
    let mut sim = sim_with(1, harmless());
    run_to(&mut sim, FALL_AT);
    assert_eq!(rally(&mut sim), refused(RefusedReason::NotTrained));

    let mut sim = trained(1, harmless(), Training::Rally);
    let ready = |sim: &Sim| trainings(sim).rally.unwrap().ready;
    assert!(!ready(&sim));
    assert_eq!(rally(&mut sim), refused(RefusedReason::NoRallyInCalm));
    run_to(&mut sim, CYCLE + WARNING_AT);
    assert!(ready(&sim));
    let now = sim.snapshot();
    let called = TrainingEvent::Rallied {
        x: now.pad.x,
        y: now.pad.y,
        ends_at_step: now.step + 100,
        rested_at_step: now.step + 130,
    };
    assert_eq!(rally(&mut sim), [EventKind::Trainings(called)]);
    assert!(!ready(&sim));
    let view = trainings(&sim).rally.unwrap();
    assert_eq!(view.ends_at_step, Some(now.step + 100));
    assert_eq!(view.rested_at_step, Some(now.step + 130));
    assert!(told(&run(&mut sim, 99)).is_empty());
    let over = TrainingEvent::RallyOver {
        rested_at_step: now.step + 130,
    };
    assert_eq!(told(&run(&mut sim, 1)), [over]);
    assert_eq!(trainings(&sim).rally.unwrap().ends_at_step, None);
    assert!(told(&run(&mut sim, 29)).is_empty());
    assert_eq!(told(&run(&mut sim, 1)), [TrainingEvent::CrewsRested]);
    assert_eq!(trainings(&sim).rally.unwrap().rested_at_step, None);
    assert_eq!(rally(&mut sim), refused(RefusedReason::AlreadyRallied));
    // The next fall has one again.
    run_to(&mut sim, 2 * CYCLE + WARNING_AT);
    assert!(ready(&sim));
}

/// Fast for ten seconds, still for three, and then as usual.
#[test]
fn a_rally_changes_how_crews_walk_and_nothing_else() {
    for around in [false, true] {
        let mut rules = harmless();
        rules.crews.walk_around = around;
        rules.crews.speed_per_second = 200;
        let mut sim = trained(1, rules, Training::Rally);
        run_to(&mut sim, CYCLE + WARNING_AT);
        give(&mut sim, move_crew(1, 100, 8_192));
        // The others stay where they are.
        let (start, others) = (place_of(&sim, 0), [place_of(&sim, 1), place_of(&sim, 2)]);
        let gone = |sim: &Sim| {
            let at = place_of(sim, 0);
            f64::from(at.0 - start.0).hypot(f64::from(at.1 - start.1)) as i32
        };
        run(&mut sim, 20);
        assert!((399..=401).contains(&gone(&sim)), "{}", gone(&sim));
        rally(&mut sim);
        for (steps, length) in [
            (50, 2_400),
            (50, 4_400),
            (29, 4_400),
            (1, 4_400),
            (20, 4_800),
        ] {
            run(&mut sim, steps);
            assert!((gone(&sim) - length).abs() <= 3, "{} {length}", gone(&sim));
        }
        assert_eq!([place_of(&sim, 1), place_of(&sim, 2)], others);
    }
}

#[test]
fn an_order_during_the_rest_waits_for_its_end() {
    let mut sim = trained(1, harmless(), Training::Rally);
    run_to(&mut sim, CYCLE + WARNING_AT);
    rally(&mut sim);
    run(&mut sim, 105);
    let start = place_of(&sim, 0);
    give(&mut sim, move_crew(1, 8_192, 8_192));
    run(&mut sim, 25);
    assert_eq!(place_of(&sim, 0), start);
    run(&mut sim, 5);
    assert_ne!(place_of(&sim, 0), start);
}

#[test]
fn a_rally_does_not_speed_up_work() {
    let gathered = |rallies: bool| {
        let mut rules = harmless();
        rules.crews.gather_per_second = 1;
        rules.crews.speed_per_second = MAP_SIZE;
        let mut sim = trained(1, rules, Training::Rally);
        run_to(&mut sim, CYCLE + WARNING_AT);
        give(&mut sim, Order::Gather { crew: 1, pile: 1 });
        run(&mut sim, 50);
        if rallies {
            rally(&mut sim);
        }
        let before = sim.snapshot().metal;
        run(&mut sim, 130);
        sim.snapshot().metal - before
    };
    assert_eq!(gathered(true), gathered(false));
    assert!(gathered(true) > 0);
}

fn within(one: (i32, i32), other: (i32, i32), reach: i32) -> bool {
    let (dx, dy) = (i64::from(one.0 - other.0), i64::from(one.1 - other.1));
    dx * dx + dy * dy <= i64::from(reach).pow(2)
}

/// Whether slag of the likely size could hurt somebody there.
pub(super) fn reaches(zone: &ZoneView, at: (i32, i32)) -> bool {
    within((zone.x, zone.y), at, zone.radius + zone.blast_radius)
}

pub(super) fn is_covered(now: &Snapshot, at: (i32, i32)) -> bool {
    now.shields.iter().any(|shield| {
        shield.health > 0
            && shield.ready_at_step <= now.step
            && within((shield.x, shield.y), at, shield.radius)
    })
}

/// Crews that stand in the open all around the pad, for the whole fall.
pub(super) fn drilled(seed: u64, speed: i32) -> Sim {
    let mut rules = with_trainings(rules());
    rules.crews.speed_per_second = speed;
    rules.pad.health = 10_000;
    rules.crews.health = 10_000;
    let mut sim = trained(seed, rules, Training::EvacuationDrill);
    give(&mut sim, move_crew(1, 9_700, 8_192));
    give(&mut sim, move_crew(2, 8_192, 6_700));
    give(&mut sim, move_crew(3, 6_900, 9_000));
    sim
}

#[test]
fn the_drill_takes_each_crew_out_as_late_as_it_can() {
    let (mut left, mut just_in_time, mut covered) = (0, 0, 0);
    for seed in 0..40 {
        let mut sim = drilled(seed, 384);
        let mut lands = Vec::new();
        let mut drilled_crews = Vec::new();
        // Where each one that left must be by when.
        let mut on_their_way: Vec<(u32, (i32, i32), u32)> = Vec::new();
        while sim.snapshot().phase != Phase::Salvage {
            let before = sim.snapshot();
            let events = sim.advance();
            let now = sim.snapshot();
            let mut fresh = Vec::new();
            for event in &events {
                if let EventKind::Rough(RoughEvent::ZoneExact(view)) = &event.kind {
                    lands.push((view.zone, now.step + EXACT));
                    fresh.push(view.zone);
                }
            }
            let lands_at = |zone: u32| {
                let mut all = lands.iter();
                all.find(|(id, _)| *id == zone).map(|(_, step)| *step)
            };
            let exact: Vec<&ZoneView> = now.zones.iter().filter(|zone| !zone.rough).collect();
            for event in told(&events) {
                let TrainingEvent::CrewEvacuated { crew, zone, x, y } = event else {
                    continue;
                };
                assert!(!drilled_crews.contains(&crew), "seed {seed}: twice");
                drilled_crews.push(crew);
                left += 1;
                let at = before.crews.iter().find(|one| one.id == crew).unwrap();
                let at = (at.x, at.y);
                let view = exact.iter().find(|one| one.zone == zone).unwrap();
                assert!(reaches(view, at) && !is_covered(&now, at), "seed {seed}");
                for other in &exact {
                    assert!(!reaches(other, (x, y)), "seed {seed}: into {other:?}");
                }
                let is = now.crews.iter().find(|one| one.id == crew).unwrap();
                assert_eq!((is.target_x, is.target_y), (x, y));
                assert_eq!(is.task, TaskKind::Move);
                // A zone that has just shown can leave it less time, or make its way longer.
                if fresh.is_empty() {
                    on_their_way.push((crew, (x, y), lands_at(zone).unwrap()));
                }
            }
            on_their_way.retain(|&(crew, to, by)| {
                let is = now.crews.iter().find(|one| one.id == crew).unwrap();
                if (is.x, is.y) != to {
                    assert!(now.step < by, "seed {seed}: crew {crew} is too late");
                    return true;
                }
                let spare = by - now.step;
                assert!(
                    (9..=SPARE).contains(&spare),
                    "seed {seed}: {spare} too early"
                );
                just_in_time += 1;
                false
            });
            // Nobody is left behind.
            for zone in before
                .zones
                .iter()
                .filter(|zone| lands_at(zone.zone) == Some(now.step))
            {
                for crew in &now.crews {
                    let at = (crew.x, crew.y);
                    let hit = reaches(zone, at);
                    covered += u32::from(hit && is_covered(&before, at));
                    let left_behind =
                        hit && !is_covered(&before, at) && !drilled_crews.contains(&crew.id);
                    assert!(!left_behind, "seed {seed}: crew {}", crew.id);
                }
            }
            assert_eq!(trainings(&sim).drilled.as_ref(), Some(&drilled_crews));
        }
        // They stay where they went.
        let places = [0, 1, 2].map(|crew| place_of(&sim, crew));
        run(&mut sim, 200);
        assert_eq!(places, [0, 1, 2].map(|crew| place_of(&sim, crew)));
        // The next fall begins anew.
        run_to(&mut sim, 2 * CYCLE);
        assert_eq!(trainings(&sim).drilled, Some(vec![]));
    }
    assert!(
        left > 30 && just_in_time > 20 && covered > 0,
        "{left} {just_in_time} {covered}"
    );
}

/// Any zone of a shower may bring the huge piece, so crews leave all of them as if it did.
#[test]
fn the_drill_takes_every_zone_of_a_shower_for_the_huge_one() {
    const HUGE: u32 = 4;
    let (mut left, mut only_for_the_huge_one, mut saved, mut stayed) = (0, 0, 0, 0);
    for seed in 0..120 {
        let mut rules = with_trainings(rules());
        let mut shapes = shipped_with("shapes").shapes.unwrap();
        shapes.kinds = vec![FallKind::Shower];
        shapes.shower_large_size = HUGE;
        rules.shapes = Some(shapes);
        rules.crews.speed_per_second = 384;
        rules.pad.health = 10_000;
        rules.crews.health = 10_000;
        rules.shields.start.clear();
        let blast = rules.falls.blast_radius_per_size;
        let mut sim = trained(seed, rules, Training::EvacuationDrill);
        give(&mut sim, move_crew(1, 9_700, 8_192));
        give(&mut sim, move_crew(2, 8_192, 6_700));
        give(&mut sim, move_crew(3, 6_900, 9_000));
        let mut drilled = Vec::new();
        while sim.snapshot().phase != Phase::Salvage {
            let before = sim.snapshot();
            let hidden = before.next_fall.as_ref().and_then(|news| news.hidden_size);
            let reach = |zone: &ZoneView| {
                let more = hidden.map_or(0, |size| size - zone.likely_size) as i32;
                zone.radius + zone.blast_radius + more * blast
            };
            let events = sim.advance();
            let now = sim.snapshot();
            for event in told(&events) {
                let TrainingEvent::CrewEvacuated { crew, zone, x, y } = event else {
                    continue;
                };
                drilled.push(crew);
                left += 1;
                let exact = || now.zones.iter().filter(|zone| !zone.rough);
                for other in exact() {
                    let is_out = !within((other.x, other.y), (x, y), reach(other));
                    assert!(is_out, "seed {seed}: into {other:?}");
                }
                let at = before.crews.iter().find(|one| one.id == crew).unwrap();
                let from = exact().find(|one| one.zone == zone).unwrap();
                let only_for_huge = !reaches(from, (at.x, at.y));
                assert!(
                    !only_for_huge || hidden.is_some(),
                    "seed {seed}: it is down"
                );
                only_for_the_huge_one += u32::from(only_for_huge);
            }
            for zone in &before.zones {
                if now.zones.iter().any(|one| one.zone == zone.zone) {
                    continue;
                }
                let landed_huge = events.iter().any(
                    |event| matches!(event.kind, EventKind::SlagLanded { size, .. } if size == HUGE),
                );
                for crew in &now.crews {
                    let at = (crew.x, crew.y);
                    let is_in = within((zone.x, zone.y), at, reach(zone));
                    assert!(
                        !is_in || drilled.contains(&crew.id),
                        "seed {seed}: crew {} is left behind",
                        crew.id
                    );
                }
                saved += u32::from(landed_huge && !drilled.is_empty());
                // Once the huge piece is down, nobody leaves for the sake of it.
                let for_huge = reach(zone) + (HUGE - zone.likely_size) as i32 * blast;
                let stays = now.crews.iter().any(|crew| {
                    let in_reach = |reach| within((zone.x, zone.y), (crew.x, crew.y), reach);
                    !drilled.contains(&crew.id) && in_reach(for_huge) && !in_reach(reach(zone))
                });
                stayed += u32::from(hidden.is_none() && stays);
            }
        }
    }
    assert!(
        left > 30 && only_for_the_huge_one > 10 && saved > 10 && stayed > 2,
        "{left} {only_for_the_huge_one} {saved} {stayed}"
    );
}

/// Two seeds differ only in what is hidden until the landing, so crews must do the same.
#[test]
fn the_drill_gives_nothing_hidden_away() {
    let mut surprised = 0;
    for seed in 0..40 {
        let moves = |surprise: u32| {
            let mut sim = {
                let mut rules = with_trainings(rules());
                rules.pad.health = 10_000;
                rules.crews.health = 10_000;
                rules.falls.surprise_percent = surprise;
                rules.shields.start.clear();
                trained(seed, rules, Training::EvacuationDrill)
            };
            give(&mut sim, move_crew(1, 9_700, 8_192));
            give(&mut sim, move_crew(2, 8_192, 6_700));
            let events = run_to(&mut sim, CYCLE + SALVAGE_AT);
            let sizes: Vec<u32> = events
                .iter()
                .filter_map(|event| match event.kind {
                    EventKind::SlagLanded { size, .. } => Some(size),
                    _ => None,
                })
                .collect();
            (told(&events), sizes)
        };
        let (calm, wild) = (moves(0), moves(100));
        assert_eq!(calm.0, wild.0, "seed {seed}");
        surprised += u32::from(calm.1 != wild.1);
    }
    assert!(surprised > 10, "{surprised}");
}

#[test]
fn crews_on_their_way_to_the_shelter_go_on() {
    for seed in 0..20 {
        // So slow that they are still outside when slag lands.
        let mut sim = drilled(seed, 60);
        run_to(&mut sim, CYCLE + FALL_AT - 1);
        for crew in 1..=3 {
            give(&mut sim, Order::ShelterCrew { crew });
        }
        let events = told(&run_to(&mut sim, CYCLE + SALVAGE_AT));
        assert!(events.is_empty(), "seed {seed}: {events:?}");
    }
}

#[test]
fn a_governor_keeps_trainings_after_the_end() {
    let mut rules = with_trainings(rules_where_slag_hits_everything());
    rules.shields.start.clear();
    rules.pad.health = 1_000;
    let mut sim = sim_with(1, rules);
    run_to(&mut sim, CYCLE);
    train(&mut sim, Training::Rally);
    while sim.outcome().is_none() {
        sim.advance();
    }
    let view = trainings(&sim);
    assert_eq!(view.taken, [Training::Rally]);
    assert!(!view.rally.unwrap().ready);
}
