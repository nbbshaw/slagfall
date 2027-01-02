use std::collections::BTreeSet;

use slagfall_sim::{
    BeltView, Land, MenderJob, Settled, SettledEventKind, SplitRules, SplitStop, Spot, StoreEvent,
};

use super::chains::{
    DRILL, SHOP, chain_events, chain_events_of, chain_rules, chains, lay, place, refused, remove,
    repair, rich, rich_on, rules_that_cut, run_to,
};
use super::menders::{buy, with_menders};
use super::settled::settling_rules;
use super::stores::{FAR, STORE, accept, fetch, slag_breaks, told, with_charges, with_stores};
use super::*;
use crate::fall_loop::content;

/// A second workshop, below the first.
const SECOND: (i32, i32) = (37 * 256, 36 * 256);
/// The place that the first belt goes through.
const BEND: (i32, i32) = (39 * 256 + 128, 41 * 256 + 128);

fn with_splits(mut rules: Rules) -> Rules {
    let text = content("splits").replace("\"on\": false,", "");
    rules.splits = Some(serde_json::from_str(&text).unwrap());
    // Enough for a belt that goes a long way round.
    rules.chains.as_mut().unwrap().belts.tiles_per_metal = 4;
    rules
}

fn split(belt: u32, (x, y): (i32, i32), to: Option<u32>) -> Order {
    Order::Chains(ChainOrder::SplitBelt {
        belt,
        x,
        y,
        to,
        bend_x: None,
        bend_y: None,
    })
}

/// Drill 1 feeds workshop 2 by belt 1, which goes a long way round. Workshop 3 has no belt yet.
fn before_the_split(mut sim: Sim) -> Sim {
    for order in [
        place("sulphur_drill", DRILL),
        place("powder_workshop", SHOP),
        place("powder_workshop", SECOND),
        Order::Chains(ChainOrder::LayBelt {
            from: 1,
            to: Some(2),
            bend_x: Some(BEND.0),
            bend_y: Some(BEND.1),
        }),
    ] {
        let events = give(&mut sim, order);
        assert!(
            !matches!(events[0], EventKind::OrderRefused { .. }),
            "{events:?}"
        );
    }
    sim
}

/// Belt 2 leaves belt 1 at the bend and feeds workshop 3.
fn split_line(sim: Sim) -> Sim {
    let mut sim = before_the_split(sim);
    let laid = chain_events_of(give(&mut sim, split(1, BEND, Some(3))));
    let is_laid = matches!(
        laid[0],
        ChainEvent::BeltLaid {
            belt: 2,
            from: 1,
            to: Some(3),
            ..
        }
    );
    assert!(is_laid, "{laid:?}");
    sim
}

fn belt(sim: &Sim, id: u32) -> BeltView {
    let belts = chains(sim).belts;
    belts.into_iter().find(|belt| belt.id == id).unwrap()
}

/// Every tile of a belt between its ends, in order.
fn tiles(belt: &BeltView) -> Vec<(i32, i32)> {
    let mut tiles = vec![(belt.route[0].x, belt.route[0].y)];
    for corner in &belt.route[1..] {
        while let (x, y) = *tiles.last().unwrap()
            && (x, y) != (corner.x, corner.y)
        {
            let step = |from: i32, to: i32| from + (to - from).signum() * 256;
            tiles.push((step(x, corner.x), step(y, corner.y)));
        }
    }
    tiles[1..tiles.len() - 1].to_vec()
}

#[test]
fn splits_ship_switched_off() {
    assert!(content("splits").contains("\"on\": false"));
    assert_eq!(shipped_rules().splits, None);
    let mut sim = before_the_split(rich(chain_rules()));
    let off = refused(RefusedReason::SwitchedOff);
    assert_eq!(give(&mut sim, split(1, BEND, Some(3))), off);
    assert_eq!(give(&mut sim, first(1, true)), off);
    assert_eq!(sim.split_route(1, BEND, Some(3), None), None);
    let view = serde_json::to_string(&chains(&sim)).unwrap();
    assert!(!view.contains("split"), "{view}");
    assert!(!sim.save("test", Land::Flat).contains("split"));
}

#[test]
fn a_split_needs_belts() {
    let mut rules = with_splits(chain_rules());
    rules.chains = None;
    let error = Sim::new(1, rules, Region::flat()).unwrap_err();
    assert_eq!(error, "splits.json: chains.json must be on too");
}

#[test]
fn both_ways_of_a_split_get_the_same() {
    let mut sim = split_line(rich(with_splits(chain_rules())));
    let (first, second) = (belt(&sim, 1), belt(&sim, 2));
    let at = second.split.unwrap();
    assert_eq!((at.belt, at.x, at.y), (1, BEND.0, BEND.1));
    assert_eq!(second.route[0], Spot { x: at.x, y: at.y });
    assert!(tiles(&first).contains(&BEND));
    assert_eq!(first.split, None);
    run(&mut sim, 400);
    // The drill digs 720 in an hour.
    assert_eq!(belt(&sim, 1).goods_an_hour, 360);
    assert_eq!(belt(&sim, 2).goods_an_hour, 360);
}

/// Belts that leave one after another make no difference: each end counts once.
#[test]
fn every_end_gets_the_same_however_the_belts_split() {
    let mut rules = with_splits(chain_rules());
    rules.chains.as_mut().unwrap().kinds[0].work.holds = 9;
    let mut sim = split_line(rich(rules));
    give(&mut sim, place("powder_workshop", (33 * 256, 42 * 256)));
    let middle = belt(&sim, 2);
    let on_second = tiles(&middle)[middle.tiles as usize / 2];
    give(&mut sim, split(2, on_second, Some(4)));
    assert_eq!(belt(&sim, 3).split.unwrap().belt, 2);
    run(&mut sim, 400);
    for id in 1..=3 {
        assert_eq!(belt(&sim, id).goods_an_hour, 240, "{id}");
    }
}

/// The preview must say the same as the order, and neither may change anything.
#[test]
fn a_bad_split_is_refused_with_the_reason() {
    let mut rules = with_splits(chain_rules());
    rules.splits = Some(SplitRules { metal: 1000 });
    let mut sim = before_the_split(rich(rules));
    for (id, at, to, reason) in [
        (9, BEND, Some(3), RefusedReason::NoSuchBelt),
        (1, BEND, Some(9), RefusedReason::NoSuchBuilding),
        (1, BEND, None, RefusedReason::WrongGoods),
        (1, BEND, Some(1), RefusedReason::WrongGoods),
        (1, (-1, 0), Some(3), RefusedReason::OutsideMap),
        (1, BEND, Some(3), RefusedReason::NotEnoughMetal),
    ] {
        let before = sim.checksum();
        let route = sim.split_route(id, at, to, None).unwrap();
        assert_eq!(route.refused, Some(reason));
        assert_eq!(give(&mut sim, split(id, at, to)), refused(reason));
        assert_eq!(before, sim.checksum());
    }
    let step = sim.step();
    let fields = r#""belt":1,"x":9,"y":9"#;
    for fields in [
        fields.to_owned(),
        format!(r#"{fields},"to":3,"bend_y":9"#),
        r#""belt":1,"to":3"#.to_owned(),
    ] {
        let events = sim.command_json(&format!(
            r#"{{"step":{step},"type":"split_belt",{fields}}}"#
        ));
        assert_eq!(kinds(events), refused(RefusedReason::NotUnderstood));
    }
    run_to(&mut sim, FALL_AT + 1);
    let not_now = refused(RefusedReason::NotNow);
    assert_eq!(give(&mut sim, split(1, BEND, Some(3))), not_now);
}

/// A belt between buildings that touch has no tile to leave from.
#[test]
fn a_belt_without_tiles_cannot_split() {
    let mut sim = rich(with_splits(chain_rules()));
    give(&mut sim, place("sulphur_drill", DRILL));
    give(&mut sim, place("powder_workshop", (39 * 256, 31 * 256)));
    give(&mut sim, place("powder_workshop", SECOND));
    give(&mut sim, lay(1, Some(2)));
    let no_route = refused(RefusedReason::NoRoute);
    assert_eq!(give(&mut sim, split(1, DRILL, Some(3))), no_route);
}

#[test]
fn a_split_costs_its_belt_and_what_the_rules_say() {
    let mut rules = with_splits(chain_rules());
    rules.splits = Some(SplitRules { metal: 3 });
    let mut sim = before_the_split(rich(rules));
    let before = sim.snapshot().metal;
    let route = sim.split_route(1, BEND, Some(3), None).unwrap();
    assert_eq!(route.refused, None);
    assert_eq!(route.metal, route.tiles.div_ceil(4) + 3);
    assert_eq!(chains(&sim).split_metal, Some(3));
    give(&mut sim, split(1, BEND, Some(3)));
    assert_eq!(sim.snapshot().metal, before - route.metal);
    assert_eq!(belt(&sim, 2).tiles, route.tiles);
    assert_eq!(belt(&sim, 2).route, route.route);
}

/// Nothing is lost when a way takes nothing, and the player hears of it once.
#[test]
fn a_full_way_leaves_its_goods_to_the_other() {
    let mut rules = with_splits(chain_rules());
    // The second workshop has no belt, so it fills up. The first brings powder to the pad.
    for kind in &mut rules.chains.as_mut().unwrap().kinds {
        kind.work.holds = 4;
    }
    let mut sim = split_line(rich(rules));
    give(&mut sim, lay(2, None));
    let events = chain_events(run(&mut sim, 1600));
    let passed: Vec<_> = (events.iter())
        .filter_map(|(_, event)| match *event {
            ChainEvent::BeltPassedBy { belt, why, .. } => Some((belt, why)),
            _ => None,
        })
        .collect();
    assert_eq!(passed, [(2, SplitStop::Full)]);
    assert_eq!(belt(&sim, 2).goods_an_hour, 0);
    assert_eq!(belt(&sim, 1).goods_an_hour, 720, "all that the drill digs");
}

fn first(belt: u32, on: bool) -> Order {
    Order::Chains(ChainOrder::SetBeltFirst { belt, on })
}

fn hourly(sim: &Sim) -> Vec<u32> {
    let belts = chains(sim).belts;
    belts.iter().map(|belt| belt.goods_an_hour).collect()
}

/// The first takes all that the drill digs, until its workshop is full.
#[test]
fn one_way_of_a_split_can_come_first() {
    let mut rules = with_splits(chain_rules());
    for kind in &mut rules.chains.as_mut().unwrap().kinds {
        kind.work.holds = 4;
    }
    let mut sim = split_line(rich(rules));
    give(&mut sim, lay(2, None));
    run(&mut sim, 150);
    assert_eq!(hourly(&sim)[..2], [360, 360]);
    let set = chain_events_of(give(&mut sim, first(2, true)));
    assert_eq!(set, [ChainEvent::BeltFirstSet { belt: 2, on: true }]);
    assert_eq!(hourly(&sim)[..2], [0, 720]);
    assert_eq!([1, 2].map(|id| belt(&sim, id).first), [false, true]);
    let (loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    assert_eq!(loaded, sim);
    // No powder leaves the second workshop, so in the end the first gets everything.
    let events = chain_events(run(&mut sim, 1600));
    assert_eq!(hourly(&sim)[..2], [720, 0]);
    let passed = |event: &(u32, ChainEvent)| match event.1 {
        ChainEvent::BeltPassedBy { belt, why, .. } => Some((belt, why)),
        _ => None,
    };
    let passed: Vec<_> = events.iter().filter_map(passed).collect();
    assert_eq!(
        passed,
        [(2, SplitStop::Full)],
        "waiting its turn is no news"
    );
}

/// The first workshop is soon full, and then takes less than one in an hour. That shows as 0, but
/// it still gets some.
#[test]
fn a_thin_flow_is_not_taken_for_a_full_end() {
    let mut rules = with_splits(chain_rules());
    let work = &mut rules.chains.as_mut().unwrap().kinds[1].work;
    (work.batch_seconds, work.holds, work.takes[0].count) = (3600, 5, 1);
    let mut sim = split_line(rich(rules));
    give(&mut sim, first(1, true));
    let mut thin = 0;
    for _ in 0..1500 {
        let events = chain_events(sim.advance());
        let told =
            |(_, event): &(u32, ChainEvent)| matches!(event, ChainEvent::BeltPassedBy { .. });
        assert!(!events.iter().any(told), "{}: {events:?}", sim.step());
        thin += u32::from(matches!(hourly(&sim)[..], [0, other] if other > 0));
    }
    assert!(thin > 0);
}

#[test]
fn only_one_belt_from_a_building_comes_first() {
    let mut sim = split_line(rich(with_splits(chain_rules())));
    run(&mut sim, 150);
    give(&mut sim, first(1, true));
    give(&mut sim, first(2, true));
    assert_eq!(hourly(&sim), [0, 720]);
    // The other one is not first anyway.
    give(&mut sim, first(1, false));
    assert_eq!(hourly(&sim), [0, 720]);
    give(&mut sim, first(2, false));
    assert_eq!(hourly(&sim), [360, 360]);
    let nothing = refused(RefusedReason::NoSuchBelt);
    assert_eq!(give(&mut sim, first(9, true)), nothing);
    give(&mut sim, first(1, true));
    give(&mut sim, remove(1));
    assert!(!belt(&sim, 2).first);
    assert_eq!(hourly(&sim), [720]);
}

/// It needs no split: here each belt goes its own way from the drill.
#[test]
fn any_belt_from_a_building_can_come_first() {
    let mut sim = before_the_split(rich(with_splits(chain_rules())));
    accept(&mut sim, lay(1, Some(3)));
    run(&mut sim, 400);
    assert!(chains(&sim).belts.iter().all(|belt| belt.split.is_none()));
    assert_eq!(hourly(&sim), [360, 360]);
    let set = chain_events_of(give(&mut sim, first(2, true)));
    assert_eq!(set, [ChainEvent::BeltFirstSet { belt: 2, on: true }]);
    assert_eq!(hourly(&sim), [0, 720]);
    let (mut loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    assert_eq!(loaded, sim);
    give(&mut loaded, first(2, false));
    assert_eq!(hourly(&loaded), [360, 360]);
    give(&mut sim, remove(2));
    assert_eq!(hourly(&sim), [720]);
}

#[test]
fn a_way_to_a_building_that_is_not_finished_waits() {
    let mut rules = with_splits(chain_rules());
    rules.chains.as_mut().unwrap().kinds[1]
        .building
        .build_seconds = 60;
    let mut sim = rich(rules);
    give(&mut sim, place("powder_workshop", SHOP));
    run(&mut sim, 1100);
    for order in [
        place("sulphur_drill", DRILL),
        place("powder_workshop", SECOND),
        lay(2, Some(1)),
        split(1, (39 * 256, 31 * 256), Some(3)),
    ] {
        let events = give(&mut sim, order);
        assert!(
            !matches!(events[0], EventKind::OrderRefused { .. }),
            "{events:?}"
        );
    }
    let events = chain_events(run(&mut sim, 200));
    let why = SplitStop::OutOfUse;
    let waits = |event: &(u32, ChainEvent)| matches!(event.1, ChainEvent::BeltPassedBy { belt: 2, why: other, .. } if other == why);
    assert_eq!(events.iter().filter(|event| waits(event)).count(), 1);
}

/// What is cut before the split stops both, and what is cut behind it only one.
#[test]
fn a_cut_stops_what_lies_behind_it() {
    let mut seen = BTreeSet::new();
    let mut shared_only = 0;
    for seed in 1..=400 {
        let mut rules = with_splits(rules_that_cut());
        // Not too wide, or every hit would cut both.
        let reach = [150, 300, 600][seed as usize % 3];
        rules.chains.as_mut().unwrap().belts.cut_radius_per_size = reach;
        let mut sim = before_the_split(rich_on(seed, rules));
        let line = tiles(&belt(&sim, 1));
        // Slag lands near the pad, and so near the end of the line.
        let at = if seed % 2 == 0 {
            BEND
        } else {
            line[line.len() - 3]
        };
        give(&mut sim, split(1, at, Some(3)));
        let events = chain_events(run_to(&mut sim, SALVAGE_AT + 1));
        let (first, second) = (belt(&sim, 1), belt(&sim, 2));
        let place = |at: (i32, i32)| line.iter().position(|&tile| tile == at).unwrap();
        let before = first
            .cuts
            .iter()
            .any(|cut| place((cut.x, cut.y)) <= place(at));
        let stops = [!first.cuts.is_empty(), before || !second.cuts.is_empty()];
        for (view, stops) in [&first, &second].into_iter().zip(stops) {
            assert_eq!(view.goods_an_hour == 0, stops, "seed {seed}: {view:?}");
        }
        let passed = events.iter().filter_map(|(_, event)| match *event {
            ChainEvent::BeltPassedBy { belt, why, .. } => Some((belt, why)),
            _ => None,
        });
        let expected = match stops {
            [true, false] => vec![(1, SplitStop::Cut)],
            [false, true] => vec![(2, SplitStop::Cut)],
            _ => Vec::new(),
        };
        assert_eq!(passed.collect::<Vec<_>>(), expected, "seed {seed}");
        seen.insert((stops, before));
        let behind = first
            .cuts
            .iter()
            .any(|cut| place((cut.x, cut.y)) > place(at));
        assert!(!behind || first.refund == 0, "seed {seed}");
        assert!(behind || at != BEND || first.refund > 0, "seed {seed}");
        if before {
            // The way up to the split keeps its cuts, whoever it belongs to.
            let mut left = sim.clone();
            give(&mut left, remove(1));
            let shared = |cut: &&Spot| place((cut.x, cut.y)) <= place(at);
            let cuts = first.cuts.iter().filter(shared).chain(&second.cuts);
            let cuts: Vec<Spot> = cuts.copied().collect();
            assert_eq!(belt(&left, 2).cuts, cuts, "seed {seed}");
            if second.cuts.is_empty() && !behind {
                shared_only += 1;
            }
        }
        if before && second.cuts.is_empty() {
            let nothing = refused(RefusedReason::NothingToRepair);
            assert_eq!(give(&mut sim, repair(2, 2)), nothing);
            give(&mut sim, repair(2, 1));
            run(&mut sim, 200);
            assert!(belt(&sim, 1).goods_an_hour > 0 && belt(&sim, 2).goods_an_hour > 0);
        }
    }
    assert!(shared_only > 0);
    for (stops, before) in [
        ([true, true], true),
        ([true, false], false),
        ([false, true], false),
        ([false, false], false),
    ] {
        assert!(seen.contains(&(stops, before)), "{stops:?} in {seen:?}");
    }
}

/// The split itself belongs to the way that both share.
#[test]
fn a_cut_exactly_on_the_split_stops_both() {
    let mut most = 0;
    for seed in 1..=100 {
        let mut rules = with_splits(rules_that_cut());
        rules.chains.as_mut().unwrap().belts.cut_radius_per_size = 150;
        let before = before_the_split(rich_on(seed, rules));
        let mut without = before.clone();
        run_to(&mut without, SALVAGE_AT + 1);
        let cuts = belt(&without, 1).cuts;
        let [Spot { x, y }] = cuts[..] else {
            continue;
        };
        let mut sim = before;
        give(&mut sim, split(1, (x, y), Some(3)));
        let whole = belt(&sim, 1).refund;
        let events = chain_events(run_to(&mut sim, SALVAGE_AT + 1));
        if belt(&sim, 1).cuts != cuts || !belt(&sim, 2).cuts.is_empty() {
            continue;
        }
        assert_eq!(hourly(&sim), [0, 0], "seed {seed}");
        assert_eq!(passed(&events), [], "seed {seed}");
        assert_eq!(belt(&sim, 1).refund, whole, "the rest of it is whole");
        most = most.max(whole);
        // It goes along with the way.
        give(&mut sim, remove(1));
        assert_eq!(belt(&sim, 2).cuts, cuts, "seed {seed}");
        give(&mut sim, repair(2, 2));
        run(&mut sim, 200);
        assert!(hourly(&sim)[0] > 0, "seed {seed}");
    }
    assert!(most > 0);
}

fn passed(events: &[(u32, ChainEvent)]) -> Vec<(u32, SplitStop)> {
    let only = |event: &(u32, ChainEvent)| match event.1 {
        ChainEvent::BeltPassedBy { belt, why, .. } => Some((belt, why)),
        _ => None,
    };
    events.iter().filter_map(only).collect()
}

/// A belt from this workshop to the pad, by way of this place.
fn lay_to_pad(from: u32, (x, y): (i32, i32)) -> Order {
    Order::Chains(ChainOrder::LayBelt {
        from,
        to: None,
        bend_x: Some(x),
        bend_y: Some(y),
    })
}

/// It takes its share until it is full, and again as soon as a crew has taken something out.
#[test]
fn a_split_can_end_at_a_storehouse() {
    let mut sim = rich(with_splits(with_stores(with_charges(chain_rules()))));
    for order in [
        place("sulphur_drill", DRILL),
        place("powder_workshop", SHOP),
        place(STORE, FAR),
        lay(1, Some(2)),
        lay_to_pad(2, BEND),
        split(2, BEND, Some(3)),
    ] {
        accept(&mut sim, order);
    }
    let counts = |sim: &Sim| {
        let chains = chains(sim);
        [
            chains.pad[0].count,
            chains.stores.unwrap()[0].stocks[0].count,
        ]
    };
    let mut both = false;
    let mut events = Vec::new();
    while counts(&sim) != [20, 10] {
        let [pad, store] = counts(&sim);
        assert!(store == 10 || pad.abs_diff(store) <= 1, "{pad} and {store}");
        both |= belt(&sim, 2).goods_an_hour > 0
            && belt(&sim, 2).goods_an_hour == belt(&sim, 3).goods_an_hour;
        events.extend(run(&mut sim, 1));
        assert!(sim.outcome().is_none());
    }
    assert!(both);
    assert_eq!(passed(&chain_events(events)), [(3, SplitStop::Full)]);

    accept(&mut sim, fetch(2, 3));
    let mut events = run(&mut sim, 5);
    assert_eq!(counts(&sim), [20, 5]);
    events.extend(run(&mut sim, 20));
    assert!(belt(&sim, 3).goods_an_hour > 0);
    assert_eq!(belt(&sim, 2).goods_an_hour, 0);
    assert_eq!(passed(&chain_events(events)), [(2, SplitStop::Full)]);
}

#[test]
fn a_way_that_fills_up_again_is_told_again() {
    let mut rules = with_splits(with_stores(with_charges(chain_rules())));
    rules.chains.as_mut().unwrap().pad.holds = 1000;
    let mut sim = rich(rules);
    for order in [
        place("sulphur_drill", DRILL),
        place("powder_workshop", SHOP),
        place(STORE, FAR),
        lay(1, Some(2)),
        lay_to_pad(2, BEND),
        split(2, BEND, Some(3)),
    ] {
        accept(&mut sim, order);
    }
    let in_store = |sim: &Sim| chains(sim).stores.unwrap()[0].stocks[0].count;
    for crew in [2, 3] {
        let mut events = Vec::new();
        while in_store(&sim) < 10 || belt(&sim, 3).goods_an_hour > 0 {
            events.extend(run(&mut sim, 1));
            assert!(sim.outcome().is_none());
        }
        events.extend(run(&mut sim, 20));
        assert_eq!(passed(&chain_events(events)), [(3, SplitStop::Full)]);
        accept(&mut sim, fetch(crew, 3));
        while in_store(&sim) == 10 {
            sim.advance();
        }
    }
}

/// The explosion cuts the belt to the pad exactly at the split, next to the storehouse. That stops
/// the other one too, which has no tile of its own.
#[test]
fn an_exploding_storehouse_cuts_the_way_that_a_split_shares() {
    let at = (FAR.0 - 2 * 256 + 128, FAR.1 + 128);
    let mut rules = with_splits(with_stores(chain_rules()));
    rules.stores.as_mut().unwrap().explosion.radius = 1_024;
    let (sim, events) = slag_breaks(rules, |sim| {
        for order in [
            place("sulphur_drill", DRILL),
            place("powder_workshop", (42 * 256, 42 * 256)),
            lay(4, Some(5)),
            lay_to_pad(5, at),
            split(4, at, Some(3)),
        ] {
            accept(sim, order);
        }
    });
    let cut: Vec<_> = told(&events)
        .into_iter()
        .filter_map(|said| match said {
            StoreEvent::ExplosionCutBelt { belt, x, y, .. } if belt > 3 => Some((belt, (x, y))),
            _ => None,
        })
        .collect();
    assert_eq!(cut, [(4, at)]);
    assert_eq!(belt(&sim, 5).cuts, []);
    for id in [4, 5] {
        assert_eq!(belt(&sim, id).goods_an_hour, 0);
    }
    // Loading refuses a belt that carries goods over a cut.
    let saved = sim.save("test", Land::Flat);
    assert!(Sim::load(&saved).is_ok());
}

/// Two belts to one workshop divide its share, and the other workshop gets as much as it.
#[test]
fn a_building_counts_once_however_many_belts_reach_it() {
    let mut sim = split_line(rich(with_splits(chain_rules())));
    let on_first = tiles(&belt(&sim, 1))[3];
    give(&mut sim, split(1, on_first, Some(3)));
    run(&mut sim, 400);
    assert_eq!(hourly(&sim), [360, 180, 180]);
    // What the first of them cannot bring, the other does.
    give(&mut sim, remove(2));
    assert_eq!(hourly(&sim), [360, 360]);
}

#[test]
fn a_split_goes_through_its_bend() {
    let mut sim = before_the_split(rich(with_splits(chain_rules())));
    let on_first = tiles(&belt(&sim, 1))[3];
    let bend = (35 * 256 + 128, 40 * 256 + 128);
    let route = sim.split_route(1, on_first, Some(3), Some(bend)).unwrap();
    assert_eq!(route.refused, None);
    give(
        &mut sim,
        Order::Chains(ChainOrder::SplitBelt {
            belt: 1,
            x: on_first.0,
            y: on_first.1,
            to: Some(3),
            bend_x: Some(bend.0),
            bend_y: Some(bend.1),
        }),
    );
    let laid = belt(&sim, 2);
    assert_eq!(laid.route, route.route);
    assert!(tiles(&laid).contains(&bend));
}

/// The arm that leaves last is not finished, so it must not take over from the one that runs.
#[test]
fn taking_up_a_belt_never_stops_another_that_runs() {
    let mut sim = before_the_split(rich(with_splits(chain_rules())));
    let line = tiles(&belt(&sim, 1));
    let (early, late) = (line[line.len() / 4], line[line.len() * 3 / 4]);
    give(&mut sim, split(1, early, Some(3)));
    run(&mut sim, 400);
    give(&mut sim, split(1, late, Some(3)));
    let (trunk, last) = (tiles(&belt(&sim, 1)), tiles(&belt(&sim, 3)));
    assert!(belt(&sim, 3).ready_at_step > sim.step() + 1);
    give(&mut sim, remove(1));
    assert_eq!(hourly(&sim), [720, 0]);
    let (second, third) = (belt(&sim, 2), belt(&sim, 3));
    assert_eq!(second.split, None);
    let leaves = third.split.unwrap();
    assert_eq!((leaves.belt, (leaves.x, leaves.y)), (2, early));
    let place = |at| trunk.iter().position(|&tile| tile == at).unwrap();
    let way = [&trunk[place(early) + 1..=place(late)], &last].concat();
    assert_eq!(tiles(&third), way);
    let (loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    assert_eq!(loaded, sim);
    let wait = third.ready_at_step - sim.step();
    assert!(chain_events(run(&mut sim, wait)).len() == 1);
    assert_eq!(hourly(&sim), [360, 360]);
}

/// The way that an arm takes over is as far as it was, and no further.
#[test]
fn an_arm_waits_for_the_rest_of_a_belt_that_was_not_finished() {
    let mut sim = before_the_split(rich(with_splits(chain_rules())));
    let line = tiles(&belt(&sim, 1));
    give(&mut sim, split(1, line[line.len() - 2], Some(2)));
    let (trunk, arm) = (belt(&sim, 1), belt(&sim, 2));
    assert!(arm.ready_at_step < trunk.ready_at_step);
    give(&mut sim, remove(1));
    let now = belt(&sim, 2);
    assert!(arm.ready_at_step < now.ready_at_step && now.ready_at_step <= trunk.ready_at_step);
    let wait = now.ready_at_step - sim.step();
    run(&mut sim, wait - 1);
    assert_eq!(hourly(&sim), [0]);
    run(&mut sim, 1);
    assert!(hourly(&sim)[0] > 0);
}

/// Nobody waits for the far end of a belt that is gone.
#[test]
fn an_arm_never_waits_longer_than_laying_all_of_it_takes() {
    let mut sim = before_the_split(rich(with_splits(chain_rules())));
    let near = tiles(&belt(&sim, 1))[0];
    give(&mut sim, split(1, near, Some(3)));
    let trunk = belt(&sim, 1);
    assert!(belt(&sim, 2).ready_at_step < trunk.ready_at_step);
    give(&mut sim, remove(1));
    let now = belt(&sim, 2);
    assert!(now.ready_at_step < trunk.ready_at_step);
    let wait = now.ready_at_step - sim.step();
    run(&mut sim, wait + 100);
    assert!(hourly(&sim)[0] > 0);
}

/// Shortly after the fall, with a cut before the split and no other.
fn cut_before_the_split(rules: Rules) -> Sim {
    let mut rules = with_splits(rules);
    rules.chains.as_mut().unwrap().belts.cut_radius_per_size = 150;
    let found = (1..=400).find_map(|seed| {
        let mut sim = before_the_split(rich_on(seed, rules.clone()));
        let line = tiles(&belt(&sim, 1));
        let at = line[line.len() - 3];
        give(&mut sim, split(1, at, Some(3)));
        run_to(&mut sim, SALVAGE_AT + 1);
        let place = |at| line.iter().position(|&tile| tile == at).unwrap();
        let cuts = belt(&sim, 1).cuts;
        let is_right = belt(&sim, 2).cuts.is_empty()
            && !cuts.is_empty()
            && cuts.iter().all(|cut| place((cut.x, cut.y)) < place(at));
        is_right.then_some(sim)
    });
    let sim = found.unwrap();
    assert_eq!(hourly(&sim), [0, 0]);
    sim
}

#[test]
fn a_mender_opens_both_ways_of_a_split() {
    let rules = with_menders(rules_that_cut());
    let mend = rules.chains.as_ref().unwrap().belts.mend_metal;
    let mut sim = cut_before_the_split(rules);
    let (cuts, metal) = (belt(&sim, 1).cuts.len() as u32, sim.snapshot().metal);
    for crew in 1..=3 {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    accept(&mut sim, buy(MenderJob::Belts));
    // The belt that it flies to is taken up, and the cut goes on to the other one.
    let mut without = sim.clone();
    while without.snapshot().menders.unwrap().all.is_empty() {
        without.advance();
    }
    run(&mut without, 3);
    accept(&mut without, remove(1));
    assert!(!belt(&without, 2).cuts.is_empty(), "it has the cut now");
    for (sim, ways) in [(&mut sim, 2), (&mut without, 1)] {
        while hourly(sim).contains(&0) {
            sim.advance();
            assert!(sim.outcome().is_none());
        }
        assert_eq!(hourly(sim).len(), ways);
        assert!(chains(sim).belts.iter().all(|belt| belt.cuts.is_empty()));
    }
    assert_eq!(sim.snapshot().metal, metal - 1 - cuts * mend);
}

/// Only the way behind the split leads on to the pad.
#[test]
fn a_settled_region_mends_the_way_that_a_split_shares() {
    let mut rules = with_splits(settling_rules());
    rules.shields.start.clear();
    rules.chains.as_mut().unwrap().belts.cut_radius_per_size = 300;
    let found = (1..=400).find_map(|seed| {
        let mut sim = split_line(rich_on(seed, rules.clone()));
        give(&mut sim, lay(3, None));
        while sim.outcome().is_none() {
            sim.advance();
        }
        let line = tiles(&belt(&sim, 1));
        let place = |at| line.iter().position(|&tile| tile == at);
        let shared = |cut: &Spot| place((cut.x, cut.y)) <= place(BEND);
        let [Spot { x, y }] = belt(&sim, 1).cuts[..] else {
            return None;
        };
        let is_right = shared(&Spot { x, y })
            && belt(&sim, 2).cuts.is_empty()
            && belt(&sim, 3).cuts.is_empty();
        if !is_right {
            return None;
        }
        let mut region = sim.settle().unwrap();
        assert_eq!(region.cut_belts(), [1]);
        let begins = region.step() + 100;
        region.expect_fall(2, begins).unwrap();
        region.advance_to(begins + 2000);
        // The fall may have cut more than can be mended after it.
        region.cut_belts().is_empty().then_some(region)
    });
    let mut region = found.unwrap();
    let before = region.goods_on_pad("powder");
    region.advance_to(region.step() + 6000);
    // More than the drill and the workshop had left.
    let more = region.goods_on_pad("powder") - before;
    assert!(more > 25, "{more}");
}

/// The two arms share a stretch that is paid back with the second of them.
#[test]
fn a_building_says_what_all_its_belts_give_back() {
    let mut rules = with_splits(chain_rules());
    rules.chains.as_mut().unwrap().belts.tiles_per_metal = 2;
    let mut sim = before_the_split(rich(rules));
    let on_first = tiles(&belt(&sim, 1))[3];
    give(&mut sim, split(1, BEND, Some(3)));
    give(&mut sim, split(1, on_first, Some(3)));
    run(&mut sim, 400);
    let all = chains(&sim);
    let refunds = all.belt_refunds.unwrap();
    assert_eq!(
        refunds.iter().map(|one| one.building).collect::<Vec<_>>(),
        [1, 2, 3]
    );
    for one in &refunds {
        let mut sim = sim.clone();
        let snapshot = sim.snapshot();
        let placed = snapshot.buildings.unwrap().placed;
        let own = placed.iter().find(|all| all.id == one.building).unwrap();
        let building = one.building;
        give(
            &mut sim,
            Order::Buildings(BuildingOrder::RemoveBuilding { building }),
        );
        let paid = sim.snapshot().metal - snapshot.metal;
        assert_eq!(paid, own.refund + one.metal, "building {building}");
    }
    let apart: u32 = all.belts.iter().map(|belt| belt.refund).sum();
    assert!(refunds[0].metal > apart, "{} and {apart}", refunds[0].metal);
}

#[test]
fn an_arm_of_an_unfinished_belt_is_no_news() {
    let mut sim = before_the_split(rich(with_splits(chain_rules())));
    run(&mut sim, 400);
    let line = tiles(&belt(&sim, 1));
    give(&mut sim, split(1, line[line.len() / 4], Some(3)));
    let second = tiles(&belt(&sim, 2));
    give(&mut sim, split(2, second[second.len() - 2], Some(3)));
    assert!(belt(&sim, 3).ready_at_step < belt(&sim, 2).ready_at_step);
    let events = chain_events(run(&mut sim, 100));
    assert_eq!(passed(&events), []);
    assert!(hourly(&sim).iter().all(|&count| count > 0));
}

/// It is still full when the goods on the other way move again.
#[test]
fn a_full_way_is_told_once_although_the_other_stops_too() {
    let mut rules = with_splits(chain_rules());
    for kind in &mut rules.chains.as_mut().unwrap().kinds {
        kind.work.holds = 4;
    }
    let mut sim = split_line(rich(rules));
    give(&mut sim, lay(2, None));
    let events = chain_events(run(&mut sim, 1600));
    assert_eq!(passed(&events), [(2, SplitStop::Full)]);
    give(&mut sim, remove(3));
    let mut events = chain_events(run(&mut sim, 1600));
    assert_eq!(hourly(&sim), [0, 0]);
    give(&mut sim, lay(2, None));
    events.extend(chain_events(run(&mut sim, 200)));
    assert!(hourly(&sim)[0] > 0);
    assert_eq!(passed(&events), []);
}

/// Whichever goes first, the other still has its whole way and the player never gains.
#[test]
fn taking_up_one_belt_leaves_the_other_its_way() {
    for (first, second) in [(1, 2), (2, 1)] {
        let mut rules = with_splits(chain_rules());
        rules.splits = Some(SplitRules { metal: 1 });
        let percent = rules.buildings.as_ref().unwrap().refund_percent;
        let mut sim = split_line(rich(rules));
        run(&mut sim, 400);
        let (gone, stays) = (belt(&sim, first), belt(&sim, second));
        let way = |sim: &Sim| {
            let (trunk, branch) = (tiles(&belt(sim, 1)), tiles(&belt(sim, 2)));
            let split = trunk.iter().position(|&tile| tile == BEND).unwrap();
            [&trunk[..=split], &branch].concat()
        };
        let whole = if second == 2 {
            way(&sim)
        } else {
            tiles(&stays)
        };

        let paid = (gone.tiles.div_ceil(4) + stays.tiles.div_ceil(4) + 1) as i64;
        let metal = i64::from(sim.snapshot().metal);
        let events = chain_events_of(give(&mut sim, remove(first)));
        let [ChainEvent::BeltRemoved { metal: back, .. }] = events[..] else {
            panic!("{events:?}");
        };
        assert_eq!(back, gone.refund);
        // What both are worth together, without what is still there.
        let worth = |tiles: u32| tiles.div_ceil(4).max(1);
        let stays_worth = worth(belt(&sim, second).tiles);
        let all = worth(gone.tiles) + worth(stays.tiles) + 1;
        assert_eq!(back, (all - stays_worth) * percent / 100);
        let now = belt(&sim, second);
        assert_eq!(now.split, None);
        assert_eq!(tiles(&now), whole);
        assert_eq!(now.goods_an_hour, 720, "it has the drill to itself");
        let (loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
        assert_eq!(loaded, sim);
        give(&mut sim, remove(second));
        assert!(i64::from(sim.snapshot().metal) - metal <= paid);
        assert!(chains(&sim).belts.is_empty());
    }
}

/// Three ways, of which the one in the middle goes: the others keep the same tiles.
#[test]
fn a_belt_that_goes_hands_its_other_splits_on() {
    let mut sim = before_the_split(rich(with_splits(chain_rules())));
    let line = tiles(&belt(&sim, 1));
    let (early, late) = (line[line.len() / 4], line[line.len() / 2]);
    give(&mut sim, split(1, early, Some(3)));
    give(&mut sim, split(1, late, Some(3)));
    let on_last = tiles(&belt(&sim, 3))[0];
    give(&mut sim, split(3, on_last, Some(2)));
    let ways = |sim: &Sim| [2, 3, 4].map(|id| belt(sim, id).split.map(|split| (split.x, split.y)));
    assert_eq!(ways(&sim), [Some(early), Some(late), Some(on_last)]);
    run(&mut sim, 200);
    give(&mut sim, remove(1));
    assert_eq!(ways(&sim), [Some(early), None, Some(on_last)]);
    assert_eq!(belt(&sim, 2).split.unwrap().belt, 3);
    let (loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    assert_eq!(loaded, sim);
    run(&mut sim, 400);
    // Two of them reach the same workshop.
    assert_eq!(hourly(&sim), [180, 180, 360]);
    // All of them start at the drill.
    give(
        &mut sim,
        Order::Buildings(BuildingOrder::RemoveBuilding { building: 1 }),
    );
    assert!(chains(&sim).belts.is_empty());
}

#[test]
fn a_building_that_goes_leaves_the_other_way_open() {
    let mut sim = split_line(rich(with_splits(chain_rules())));
    give(
        &mut sim,
        Order::Buildings(BuildingOrder::RemoveBuilding { building: 2 }),
    );
    run(&mut sim, 400);
    let left = chains(&sim).belts;
    assert_eq!(left.len(), 1);
    assert_eq!((left[0].id, left[0].goods_an_hour), (2, 720));
}

/// Looking at a settled region never changes what it earns, and its belts are cut and mended
/// with their splits.
#[test]
fn a_settled_region_keeps_its_splits() {
    let mut cuts = 0;
    for seed in 1..=10 {
        let mut rules = with_splits(settling_rules());
        rules.chains.as_mut().unwrap().belts.cut_radius_per_size = 600;
        let mut sim = split_line(rich_on(seed, rules));
        give(&mut sim, lay(2, None));
        give(&mut sim, lay(3, None));
        while sim.outcome().is_none() {
            sim.advance();
        }
        let mut at_once = sim.settle().unwrap();
        let mut step_by_step = at_once.clone();
        for fall in 2..8 {
            let begins = at_once.step() + 1000;
            at_once.expect_fall(fall, begins).unwrap();
            step_by_step.expect_fall(fall, begins).unwrap();
            let events = at_once.advance_to(begins + 500);
            let mut others = Vec::new();
            while step_by_step.step() < begins + 500 {
                others.extend(step_by_step.advance_to(step_by_step.step() + 1));
            }
            assert_eq!(events, others);
            assert_eq!(at_once, step_by_step, "seed {seed}");
            let is_cut = |kind: &SettledEventKind| matches!(kind, SettledEventKind::BeltCut { .. });
            cuts += events.iter().filter(|event| is_cut(&event.kind)).count();
            let saved = at_once.save("test", Land::Flat);
            assert!(saved.contains("\"split\":{"), "seed {seed}");
            assert_eq!(Settled::load(&saved).unwrap().0, at_once);
        }
    }
    assert!(cuts > 10, "{cuts}");
}

/// Moving the first belt would take the shared way from the other one.
#[test]
fn a_belt_that_others_leave_stays_where_it_is() {
    let mut rules = with_splits(chain_rules());
    rules.chains.as_mut().unwrap().belts.wait_and_move = true;
    let mut sim = split_line(rich(rules));
    let preview = sim.belt_route(1, Some(2), None).unwrap();
    assert_eq!(
        (preview.moves, preview.refused),
        (Some(1), Some(RefusedReason::BeltSplits))
    );
    let before = sim.checksum();
    assert_eq!(
        give(&mut sim, lay(1, Some(2))),
        refused(RefusedReason::BeltSplits)
    );
    assert_eq!(before, sim.checksum());
    // The other one has no start of its own to move, and a second belt beside either of them could
    // never move.
    let route = sim.belt_route(1, Some(3), None).unwrap();
    let same_belt = Some(RefusedReason::SameBelt);
    assert_eq!((route.moves, route.refused), (None, same_belt));
    let route = sim.split_route(1, BEND, Some(2), None).unwrap();
    assert_eq!((route.moves, route.refused), (None, same_belt));
    // No belt leaves in the salvage, because one that waits may still move.
    let mut later = Sim::load(&sim.save("test", Land::Flat)).unwrap().0;
    while later.snapshot().phase != Phase::Salvage {
        later.advance();
    }
    let not_now = Some(RefusedReason::NotNow);
    let route = later.split_route(1, BEND, Some(3), None).unwrap();
    assert_eq!(route.refused, not_now);
    give(&mut sim, remove(1));
    // The second is a whole belt now.
    let moved = chain_events_of(give(&mut sim, lay(1, Some(3))));
    assert!(
        matches!(moved[0], ChainEvent::BeltMoved { belt: 2, .. }),
        "{moved:?}"
    );
}
