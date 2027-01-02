//! Drones that mend belts, guns or walls by themselves.

use std::collections::BTreeSet;

use super::chains::{chains, refused, repair, rules_that_cut, run_to, whole_line};
use super::guns::{gun_at, rules_with_guns};
use super::walls::{raise, walled, with_metal};
use super::*;
use slagfall_sim::{
    BuildingOrder, ChainsView, Land, MenderEvent, MenderHomeReason, MenderJob, MenderOrder,
    MenderRules, MenderView, Mends,
};

/// The shipped ones, but so cheap that the price is no matter, and with nothing kept back.
pub(super) fn with_menders(mut rules: Rules) -> Rules {
    let text = content("menders").replacen("\"on\": false,", "", 1);
    let mut menders: MenderRules = serde_json::from_str(&text).unwrap();
    (menders.metal_cost, menders.metal_floor) = (1, 0);
    menders.ready_seconds = 1;
    rules.menders = Some(menders);
    rules
}

fn change(mut rules: Rules, change: impl Fn(&mut MenderRules)) -> Rules {
    change(rules.menders.as_mut().unwrap());
    rules
}

pub(super) fn buy(job: MenderJob) -> Order {
    Order::Menders(MenderOrder::BuyMender { job })
}

fn set_job(mender: u32, job: Option<MenderJob>) -> Order {
    Order::Menders(MenderOrder::SetMenderJob { mender, job })
}

fn repair_mender(crew: u32, mender: u32) -> Order {
    Order::Menders(MenderOrder::RepairMender { crew, mender })
}

fn told(events: &[Event]) -> Vec<(u32, MenderEvent)> {
    let only = events.iter().filter_map(|event| match &event.kind {
        EventKind::Menders(said) => Some((event.step, said.clone())),
        _ => None,
    });
    only.collect()
}

/// When something was mended, what, and for how much metal.
fn mended(events: &[Event]) -> Vec<(u32, Mends, u32)> {
    let all = told(events).into_iter();
    all.filter_map(|(step, said)| match said {
        MenderEvent::MenderMended { mends, metal, .. } => Some((step, mends, metal)),
        _ => None,
    })
    .collect()
}

fn mender(sim: &Sim, id: u32) -> MenderView {
    let all = sim.snapshot().menders.unwrap().all.into_iter();
    all.into_iter().find(|one| one.id == id).unwrap()
}

fn until_told(sim: &mut Sim, done: impl Fn(&MenderEvent) -> bool) -> Vec<Event> {
    let mut events = Vec::new();
    while !told(&events).iter().any(|(_, said)| done(said)) {
        assert!(events.len() < 9_000 && sim.step() < 9_000, "it never came");
        events.extend(sim.advance());
    }
    events
}

/// The whole line from a drill to the pad, with one cut in each belt, as the salvage begins.
fn cut_line(rules: Rules) -> Sim {
    let mut sim = whole_line(rules);
    run_to(&mut sim, SALVAGE_AT);
    let cuts = |view: &ChainsView| view.belts.iter().map(|one| one.cuts.len()).sum::<usize>();
    assert_eq!(cuts(&chains(&sim)), 2);
    for crew in 1..=3 {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    sim
}

/// A gun with half of its health, as the salvage begins. The one piece of slag hits everything.
fn hurt_gun() -> Sim {
    let mut rules = with_menders(rules_with_guns());
    let small = rules_with_small_slag(1);
    (rules.phases, rules.falls) = (small.phases, small.falls);
    rules.shields.start.clear();
    (rules.pad.health, rules.crews.health) = (10_000, 10_000);
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    while sim.snapshot().metal < 40 {
        sim.advance();
    }
    let pad = sim.snapshot().pad;
    gun_at(&mut sim, (pad.x + 1500, pad.y));
    run_to(&mut sim, SALVAGE_AT);
    assert_eq!(gun_health(&sim), 20);
    sim
}

fn gun_health(sim: &Sim) -> u32 {
    sim.snapshot().buildings.unwrap().placed[0].health
}

#[test]
fn menders_ship_switched_off() {
    assert!(content("menders").contains("\"on\": false"));
    let mut sim = sim(1);
    assert_eq!(sim.snapshot().menders, None);
    let off = refused(RefusedReason::SwitchedOff);
    assert_eq!(give(&mut sim, buy(MenderJob::Walls)), off);
    assert_eq!(give(&mut sim, set_job(1, None)), off);
    assert_eq!(give(&mut sim, repair_mender(1, 1)), off);
}

#[test]
fn the_shipped_numbers_match_the_brief() {
    let on = |name: &str| content(name).replacen("\"on\": false", "\"on\": true", 1);
    let rules = Rules::from_files(|name| match name {
        "menders" => on(name),
        _ => content(name),
    });
    let menders = rules.unwrap().menders.unwrap();
    assert_eq!((menders.metal_cost, menders.metal_floor), (60, 30));
    assert_eq!((menders.health, menders.damage_per_size), (30, 30));
    assert_eq!((menders.most, menders.seconds_per_crew_second), (2, 2));
}

#[test]
fn numbers_that_make_no_sense_are_refused() {
    for (number, value) in [
        ("seconds_per_crew_second", 0),
        ("speed_per_second", 0),
        ("most", 21),
        ("health", 0),
    ] {
        let files = |name: &str| {
            let text = content(name);
            if name != "menders" {
                return text;
            }
            let mut all: serde_json::Value = serde_json::from_str(&text).unwrap();
            all["on"] = true.into();
            all[number] = value.into();
            all.to_string()
        };
        let error = Rules::from_files(files).unwrap_err().to_string();
        assert!(error.contains(number), "{error}");
    }
}

#[test]
fn a_mender_is_paid_for_and_comes_later() {
    let mut rules = change(with_menders(walled()), |menders| {
        (menders.metal_cost, menders.ready_seconds) = (30, 10);
    });
    rules.chains = None;
    let mut sim = with_metal(rules);
    let metal = sim.snapshot().metal;
    let step = sim.step();
    let belts = give(&mut sim, buy(MenderJob::Belts));
    assert_eq!(belts, refused(RefusedReason::SwitchedOff), "no belts here");
    let bought = give(&mut sim, buy(MenderJob::Walls));
    let EventKind::Menders(MenderEvent::MenderBought { ready_at_step, .. }) = bought[0] else {
        panic!("{bought:?}");
    };
    assert_eq!(ready_at_step, step + 100);
    let now = sim.snapshot();
    assert_eq!(now.metal, metal - 30);
    assert_eq!(now.menders.unwrap().on_order.len(), 1);
    let events = told(&run(&mut sim, 100));
    assert_eq!(events.len(), 1, "it has nothing to do: {events:?}");
    assert_eq!(events[0].0, ready_at_step);
    assert!(mender(&sim, 1).sheltered);

    assert!(!matches!(
        give(&mut sim, buy(MenderJob::Walls))[0],
        EventKind::OrderRefused { .. }
    ));
    let third = give(&mut sim, buy(MenderJob::Walls));
    assert_eq!(third, refused(RefusedReason::TooManyMenders));
    let nobody = refused(RefusedReason::NoSuchMender);
    assert_eq!(give(&mut sim, set_job(2, None)), nobody, "still on order");
    assert_eq!(give(&mut sim, repair_mender(1, 9)), nobody);
    let whole = refused(RefusedReason::NothingToRepair);
    assert_eq!(give(&mut sim, repair_mender(1, 1)), whole);
}

#[test]
fn a_mender_without_enough_metal_to_buy_is_refused() {
    let rules = change(with_menders(walled()), |menders| menders.metal_cost = 999);
    let mut sim = with_metal(rules);
    let poor = refused(RefusedReason::NotEnoughMetal);
    assert_eq!(give(&mut sim, buy(MenderJob::Walls)), poor);
}

#[test]
fn a_mender_mends_every_cut_at_half_the_speed_of_a_crew_for_the_same_metal() {
    let mut sim = cut_line(with_menders(rules_that_cut()));
    let price = sim.rules().chains.as_ref().unwrap().belts.clone();
    let metal = sim.snapshot().metal;
    give(&mut sim, buy(MenderJob::Belts));
    let events = until_told(&mut sim, |said| {
        matches!(said, MenderEvent::MenderGoesHome { .. })
    });
    let done = mended(&events);
    assert_eq!(done.len(), 2);
    assert_eq!(sim.snapshot().metal, metal - 1 - 2 * price.mend_metal);
    assert!(chains(&sim).belts.iter().all(|belt| belt.cuts.is_empty()));
    // The flight takes time too, so what counts is from when it got there.
    let mut sim = cut_line(with_menders(rules_that_cut()));
    give(&mut sim, buy(MenderJob::Belts));
    let mut worked = 0;
    while chains(&sim).belts.iter().all(|belt| !belt.cuts.is_empty()) {
        sim.advance();
        let all = sim.snapshot().menders.unwrap().all;
        worked += u32::from(
            all.iter()
                .any(|one| one.mends.is_some() && (one.x, one.y) == (one.target_x, one.target_y)),
        );
    }
    assert_eq!(worked, 2 * price.mend_seconds * STEPS_PER_SECOND);
}

#[test]
fn a_mender_repairs_a_gun_at_half_the_speed_of_a_crew_for_the_same_metal() {
    let mut sim = hurt_gun();
    let now = sim.snapshot();
    give(&mut sim, buy(MenderJob::Guns));
    let events = until_told(&mut sim, |said| {
        matches!(said, MenderEvent::MenderGoesHome { .. })
    });
    let done = mended(&events);
    let turns = 20 / now.repair_health_per_second;
    assert_eq!(done.len() as u32, turns);
    assert!(done.windows(2).all(|two| two[1].0 - two[0].0 == 20));
    assert_eq!(gun_health(&sim), 40);
    let paid = 1 + turns * now.repair_metal_per_second;
    assert_eq!(sim.snapshot().metal, now.metal - paid);
    let crew = |event: &Event| matches!(event.kind, EventKind::CrewOrdered { .. });
    assert!(!events.iter().any(crew));
}

/// Side 0 is raised and crumbles after the fall, and side 1 was never raised.
#[test]
fn a_mender_mends_a_wall_that_stands_and_raises_none() {
    let mut rules = with_menders(walled());
    rules.crews.speed_per_second = MAP_SIZE;
    rules.falls = rules_with_small_slag(1).falls;
    rules.falls.blast_radius_per_size = 1;
    let mut sim = with_metal(rules);
    give(&mut sim, raise(1, 0));
    give(&mut sim, buy(MenderJob::Walls));
    let step = sim.step();
    let events = run(&mut sim, WARNING_AT - step);
    assert_eq!(mended(&events), [], "a crew was at the only one");
    run(&mut sim, SALVAGE_AT - WARNING_AT);
    run(&mut sim, CYCLE - SALVAGE_AT);
    let health = |sim: &Sim, side: usize| sim.snapshot().walls.unwrap().sides[side].health;
    let metal = sim.snapshot().metal;
    let events = run(&mut sim, 700);
    let done = mended(&events);
    assert!(!done.is_empty());
    assert!(done.iter().all(|&(_, mends, _)| mends == Mends::Wall(0)));
    assert!(done.windows(2).all(|two| two[1].0 - two[0].0 == 20));
    let crews =
        |event: &Event| matches!(event.kind, EventKind::Walls(WallEvent::WallRaised { .. }));
    assert!(!events.iter().any(crews));
    let now = sim.snapshot();
    let paid: u32 = done.iter().map(|one| one.2).sum();
    assert_eq!(now.metal, metal - paid);
    assert_eq!(health(&sim, 0), 60);
    assert_eq!(health(&sim, 1), 0);
}

/// A wall that crumbles, and no slag near enough to build from.
#[test]
fn a_mender_keeps_to_the_metal_floor_at_a_wall_too() {
    let spent = |floor: u32| {
        let mut rules = change(with_menders(walled()), |menders| {
            menders.metal_floor = floor;
        });
        rules.crews.speed_per_second = MAP_SIZE;
        rules.falls = rules_with_small_slag(1).falls;
        rules.falls.blast_radius_per_size = 1;
        rules.walls.as_mut().unwrap().slag_reach = 0;
        let mut sim = with_metal(rules);
        give(&mut sim, raise(1, 0));
        give(&mut sim, buy(MenderJob::Walls));
        run_to(&mut sim, CYCLE);
        let metal = sim.snapshot().metal;
        let done = mended(&run(&mut sim, 400));
        assert!(done.iter().all(|&(_, mends, _)| mends == Mends::Wall(0)));
        (metal, metal - sim.snapshot().metal, done.len())
    };
    let (metal, used, turns) = spent(0);
    assert!(used > 2 && turns > 2);
    assert_eq!(spent(metal - 2), (metal, 2, 2));
    assert_eq!(spent(metal), (metal, 0, 0));
}

#[test]
fn a_mender_stops_at_the_metal_floor_and_says_so_once() {
    let rules = change(with_menders(rules_that_cut()), |menders| {
        menders.metal_floor = 999;
    });
    let mut sim = cut_line(rules);
    give(&mut sim, buy(MenderJob::Belts));
    let metal = sim.snapshot().metal;
    let events = run(&mut sim, 300);
    let lacks = |said: &MenderEvent| matches!(said, MenderEvent::MenderLacksMetal { .. });
    let times = told(&events).iter().filter(|(_, said)| lacks(said)).count();
    assert_eq!((times, mended(&events).len()), (1, 0));
    assert_eq!(sim.snapshot().metal, metal);
    assert!(mender(&sim, 1).lacks_metal);
    assert!(mender(&sim, 1).mends.is_some(), "it waits there");
}

#[test]
fn a_mender_spends_down_to_the_floor_and_no_further() {
    for (above, turns) in [(0, 0), (1, 1), (3, 3)] {
        let mut sim = hurt_gun();
        let each = sim.snapshot().repair_metal_per_second;
        let floor = sim.snapshot().metal - 1 - above * each;
        let rules = change(sim.rules().clone(), |menders| menders.metal_floor = floor);
        // The same run again, because rules never change in one.
        sim = {
            let mut again = sim_with(1, rules);
            give(&mut again, Order::Gather { crew: 1, pile: 1 });
            while again.snapshot().metal < 40 {
                again.advance();
            }
            let pad = again.snapshot().pad;
            gun_at(&mut again, (pad.x + 1500, pad.y));
            run_to(&mut again, SALVAGE_AT);
            again
        };
        give(&mut sim, buy(MenderJob::Guns));
        let events = run(&mut sim, 400);
        assert_eq!(mended(&events).len(), turns);
        assert_eq!(sim.snapshot().metal, floor);
    }
}

#[test]
fn a_mender_leaves_what_a_crew_mends() {
    let mut sim = cut_line(with_menders(rules_that_cut()));
    give(&mut sim, repair(1, 1));
    give(&mut sim, repair(2, 2));
    give(&mut sim, buy(MenderJob::Belts));
    let events = run(&mut sim, 20);
    let ready = told(&events);
    assert!(
        matches!(ready[..], [(_, MenderEvent::MenderReady { .. })]),
        "{ready:?}"
    );
    // A crew that is sent takes over from it.
    let mut sim = cut_line(with_menders(rules_that_cut()));
    give(&mut sim, buy(MenderJob::Belts));
    until_told(&mut sim, |said| {
        matches!(said, MenderEvent::MenderSetsOff { .. })
    });
    let Some(Mends::Belt(first)) = mender(&sim, 1).mends else {
        panic!("it mends a belt");
    };
    give(&mut sim, repair(1, first));
    assert_eq!(mender(&sim, 1).mends, None);
    sim.advance();
    assert_eq!(mender(&sim, 1).mends, Some(Mends::Belt(3 - first)));
}

#[test]
fn a_mender_leaves_a_gun_that_a_crew_repairs() {
    let mut sim = hurt_gun();
    give(
        &mut sim,
        Order::Buildings(BuildingOrder::RepairBuilding {
            crew: 1,
            building: 1,
        }),
    );
    give(&mut sim, buy(MenderJob::Guns));
    let events = run(&mut sim, 200);
    assert_eq!(gun_health(&sim), 40);
    let ready = told(&events);
    assert!(
        matches!(ready[..], [(_, MenderEvent::MenderReady { .. })]),
        "{ready:?}"
    );
}

#[test]
fn a_mender_goes_to_the_nearest_place_first_and_flies_straight_there() {
    let mut sim = cut_line(with_menders(rules_that_cut()));
    let pad = sim.snapshot().pad;
    let far = |x: i32, y: i32| f64::from(x - pad.x).hypot(f64::from(y - pad.y));
    let cuts = chains(&sim).belts;
    let mut cuts: Vec<f64> = (cuts.iter().flat_map(|belt| &belt.cuts))
        .map(|cut| far(cut.x, cut.y))
        .collect();
    cuts.sort_by(f64::total_cmp);
    assert!(cuts[1] - cuts[0] > 100.0, "{cuts:?}");
    give(&mut sim, buy(MenderJob::Belts));
    until_told(&mut sim, |said| {
        matches!(said, MenderEvent::MenderSetsOff { .. })
    });
    let MenderView {
        target_x, target_y, ..
    } = mender(&sim, 1);
    assert!((far(target_x, target_y) - cuts[0]).abs() < 1.0);
    let left = sim.step();
    while (mender(&sim, 1).x, mender(&sim, 1).y) != (target_x, target_y) {
        sim.advance();
        assert!(sim.step() < left + 1_000);
    }
    let speed = f64::from(sim.rules().menders.as_ref().unwrap().speed_per_second);
    let steps = cuts[0] * f64::from(STEPS_PER_SECOND) / speed;
    assert!((f64::from(sim.step() - left) - steps).abs() <= 1.0);
}

#[test]
fn two_menders_share_the_work() {
    let mut sim = cut_line(with_menders(rules_that_cut()));
    give(&mut sim, buy(MenderJob::Belts));
    give(&mut sim, buy(MenderJob::Belts));
    run(&mut sim, 12);
    let both = [
        mender(&sim, 1).mends.unwrap(),
        mender(&sim, 2).mends.unwrap(),
    ];
    assert_ne!(both[0], both[1]);
}

#[test]
fn a_new_job_takes_a_mender_away_and_none_calls_it_home() {
    let mut sim = cut_line(with_menders(rules_that_cut()));
    give(&mut sim, buy(MenderJob::Belts));
    run(&mut sim, 15);
    assert!(mender(&sim, 1).mends.is_some());
    let answer = give(&mut sim, set_job(1, None));
    assert!(matches!(
        answer[..],
        [EventKind::Menders(MenderEvent::MenderJobSet {
            job: None,
            ..
        })]
    ));
    let events = told(&run(&mut sim, 100));
    assert!(
        matches!(
            events[..],
            [(
                _,
                MenderEvent::MenderGoesHome {
                    reason: MenderHomeReason::NoJob,
                    ..
                }
            )]
        ),
        "{events:?}"
    );
    assert!(mender(&sim, 1).sheltered);
    give(&mut sim, set_job(1, Some(MenderJob::Belts)));
    sim.advance();
    assert!(mender(&sim, 1).mends.is_some());
}

/// The floor keeps it out at the belt until the next warning.
#[test]
fn a_mender_shelters_from_slag_and_goes_out_again() {
    let rules = change(with_menders(rules_that_cut()), |menders| {
        menders.metal_floor = 999;
    });
    let mut sim = cut_line(rules);
    give(&mut sim, buy(MenderJob::Belts));
    let warning = CYCLE + WARNING_AT;
    let before = warning - sim.step() - 1;
    run(&mut sim, before);
    assert!(!mender(&sim, 1).sheltered);
    let events = told(&run(&mut sim, SALVAGE_AT - WARNING_AT + 2));
    let reason = MenderHomeReason::Slag;
    assert!(
        matches!(events[0], (step, MenderEvent::MenderGoesHome { reason: why, .. })
            if step <= warning + 1 && why == reason),
        "{events:?}"
    );
    let hurt = |said: &MenderEvent| matches!(said, MenderEvent::MenderHurt { .. });
    assert!(!events.iter().any(|(_, said)| hurt(said)));
    let (step, last) = events.last().unwrap();
    assert!(matches!(last, MenderEvent::MenderSetsOff { .. }));
    assert!(*step >= CYCLE + SALVAGE_AT - 1, "{step}");
}

/// Slag comes down on everything, and harms little but menders. They never have enough metal.
fn slag_everywhere(shelters: bool) -> Rules {
    let mut rules = change(with_menders(rules_that_cut()), |menders| {
        menders.metal_floor = 999;
        menders.shelters_from_slag = shelters;
    });
    rules.crews.health = 10_000;
    rules.pad.health = 10_000;
    rules.falls.blast_radius_per_size = MAP_SIZE;
    for kind in &mut rules.chains.as_mut().unwrap().kinds {
        kind.building.health = 10_000;
    }
    rules
}

/// One that stays out, and is knocked down.
fn knocked_down() -> (Sim, Vec<Event>) {
    let mut sim = cut_line(slag_everywhere(false));
    give(&mut sim, buy(MenderJob::Belts));
    let events = until_told(&mut sim, |said| {
        matches!(said, MenderEvent::MenderHurt { .. })
    });
    (sim, events)
}

#[test]
fn slag_knocks_a_mender_down_and_a_crew_gets_it_up_again() {
    let (mut sim, events) = knocked_down();
    let all = told(&events);
    let (_, MenderEvent::MenderHurt { damage, health, .. }) = all.last().unwrap() else {
        panic!("{all:?}");
    };
    assert_eq!((*damage, *health), (30, 0));
    let down = mender(&sim, 1);
    assert!(down.down && down.mends.is_none() && !down.sheltered);
    let to_calm = 2 * CYCLE - sim.step();
    let quiet = told(&run(&mut sim, to_calm));
    assert_eq!(quiet, [], "it lies there, and no more slag harms it");
    assert_eq!((mender(&sim, 1).x, mender(&sim, 1).y), (down.x, down.y));

    let now = sim.snapshot();
    let ordered = give(&mut sim, repair_mender(1, 1));
    assert!(matches!(
        ordered[0],
        EventKind::CrewOrdered {
            task: TaskKind::RepairMender,
            ..
        }
    ));
    let events = until_told(&mut sim, |said| {
        matches!(said, MenderEvent::MenderRepaired { health: 30, .. })
    });
    let turns = 30_u32.div_ceil(now.repair_health_per_second);
    let paid = turns * now.repair_metal_per_second;
    assert_eq!(sim.snapshot().metal, now.metal - paid);
    let repaired = |event: &Event| {
        matches!(
            event.kind,
            EventKind::CrewFinished {
                crew: 1,
                reason: FinishedReason::Repaired,
                ..
            }
        )
    };
    assert!(events.iter().any(repaired));
    let up = mender(&sim, 1);
    assert!(!up.down && up.health == 30);
    run(&mut sim, 1);
    assert!(mender(&sim, 1).mends.is_some(), "it is back at work");
}

#[test]
fn slag_does_nothing_to_a_mender_in_the_shelter() {
    let mut sim = cut_line(slag_everywhere(true));
    give(&mut sim, buy(MenderJob::Belts));
    let events = until_told(&mut sim, |said| {
        matches!(
            said,
            MenderEvent::MenderHurt { .. } | MenderEvent::MenderSaved { .. }
        )
    });
    let all = told(&events);
    let (_, last) = all.last().unwrap();
    let why = SavedReason::Shelter;
    assert!(
        matches!(last, MenderEvent::MenderSaved { reason, .. } if *reason == why),
        "{last:?}"
    );
}

#[test]
fn a_hurt_mender_gets_its_health_back_at_home() {
    let rules = change(slag_everywhere(false), |menders| {
        (menders.health, menders.damage_per_size) = (1_000, 10);
    });
    let mut sim = cut_line(rules);
    give(&mut sim, buy(MenderJob::Belts));
    until_told(&mut sim, |said| {
        matches!(said, MenderEvent::MenderHurt { .. })
    });
    run_to(&mut sim, CYCLE + SALVAGE_AT);
    assert!(mender(&sim, 1).health < 1_000);
    give(&mut sim, set_job(1, None));
    while !mender(&sim, 1).sheltered {
        assert!(mender(&sim, 1).health < 1_000, "not on the way");
        sim.advance();
        assert!(sim.step() < 2 * CYCLE);
    }
    assert_eq!(mender(&sim, 1).health, 1_000);
}

#[test]
fn a_mender_that_flies_again_ends_every_repair_and_says_where_it_goes() {
    let (mut sim, _) = knocked_down();
    run_to(&mut sim, CYCLE + SALVAGE_AT);
    give(&mut sim, set_job(1, None));
    give(&mut sim, repair_mender(1, 1));
    until_told(&mut sim, |said| {
        matches!(said, MenderEvent::MenderRepaired { .. })
    });
    // This one is still on its way when the first is done.
    give(&mut sim, repair_mender(2, 1));
    let events = until_told(&mut sim, |said| {
        matches!(said, MenderEvent::MenderRepaired { health: 30, .. })
    });
    let crews = sim.snapshot().crews;
    assert!(crews.iter().all(|crew| crew.task != TaskKind::RepairMender));
    let ended = |event: &&Event| {
        let reason = FinishedReason::Repaired;
        matches!(event.kind, EventKind::CrewFinished { reason: why, .. } if why == reason)
    };
    assert_eq!(events.iter().filter(ended).count(), 2);
    let all = told(&events);
    let (_, last) = all.last().unwrap();
    let why = MenderHomeReason::NoJob;
    assert!(
        matches!(last, MenderEvent::MenderGoesHome { reason, .. } if *reason == why),
        "{last:?}"
    );
}

#[test]
fn a_shield_covers_a_mender() {
    let mut rules = change(with_menders(rules_that_cut()), |menders| {
        menders.metal_floor = 999;
        menders.shelters_from_slag = false;
    });
    // It is bought only after the first fall, which cuts the belts.
    (rules.shields.metal_cost, rules.shields.rare_metal_cost) = (1, 0);
    (rules.shields.radius, rules.shields.health) = (1_500, 10_000);
    rules.falls.near_pad_percent = 0;
    rules.falls.blast_radius_per_size = MAP_SIZE;
    rules.crews.health = 10_000;
    for kind in &mut rules.chains.as_mut().unwrap().kinds {
        kind.building.health = 10_000;
    }
    let mut sim = whole_line(rules);
    run_to(&mut sim, CYCLE);
    give(&mut sim, buy(MenderJob::Belts));
    run(&mut sim, 200);
    let MenderView { x, y, mends, .. } = mender(&sim, 1);
    assert!(mends.is_some());
    give(&mut sim, Order::BuildShield { x, y });
    let events = until_told(&mut sim, |said| {
        matches!(
            said,
            MenderEvent::MenderHurt { .. } | MenderEvent::MenderSaved { .. }
        )
    });
    let all = told(&events);
    let (_, last) = all.last().unwrap();
    let reason = SavedReason::Shield;
    assert!(
        matches!(last, MenderEvent::MenderSaved { reason: why, shield: Some(1), .. } if *why == reason),
        "{last:?}"
    );
}

/// A run that was saved at any moment goes on exactly as the one that was not.
#[test]
fn a_saved_run_with_menders_goes_on_the_same() {
    let (mut sim, _) = knocked_down();
    give(&mut sim, repair_mender(1, 1));
    for _ in 0..20 {
        let mut twin = Sim::load(&sim.save("test", Land::Flat)).unwrap().0;
        assert_eq!(twin.snapshot(), sim.snapshot());
        assert_eq!(run(&mut twin, 25), run(&mut sim, 25));
        assert_eq!(twin.checksum(), sim.checksum());
    }
}

/// Nothing is said, counted or kept of them while they are off, and only a flag otherwise.
#[test]
fn menders_that_are_on_but_not_bought_change_nothing_else() {
    let (mut with, mut without) = (
        cut_line(with_menders(rules_that_cut())),
        cut_line(rules_that_cut()),
    );
    let first = run(&mut with, 1_000);
    assert_eq!(first, run(&mut without, 1_000));
    let kinds: BTreeSet<bool> = (first.iter())
        .map(|event| matches!(event.kind, EventKind::Menders(_)))
        .collect();
    assert!(!kinds.contains(&true));
}
