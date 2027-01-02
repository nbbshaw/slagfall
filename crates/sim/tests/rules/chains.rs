use super::scouting::hiding_rules;
use super::*;
use crate::fall_loop::content;
use slagfall_planet::{SiteKind, TilePos};
use slagfall_sim::{Carried, DepositRules, Land, LandGoods, WallRules};

/// The middle of the pad, which stands on tile 32, 32 of flat land.
const PAD: i32 = 32 * 256 + 128;
/// On the nearer deposit, which lies on tile 40, 30.
pub(super) const DRILL: (i32, i32) = (41 * 256, 31 * 256);
/// Between the drill and the pad, on tiles 36 and 37.
pub(super) const SHOP: (i32, i32) = (37 * 256, 31 * 256);

/// The shipped rules with goods and buildings on.
fn shipped_with_goods() -> Rules {
    let rules = Rules::from_files(|name| {
        let text = content(name);
        match name {
            "buildings" | "chains" => text.replace("\"on\": false", "\"on\": true"),
            _ => text,
        }
    });
    rules.unwrap()
}

pub(super) fn chain_rules() -> Rules {
    let mut chains = shipped_with_goods();
    chains.phases = rules_with_small_slag(1).phases;
    // Always in the same places, whatever the land has.
    let fixed = [(120, 2048, -512), (300, -4096, 2560)].map(|(holds, x, y)| DepositRules {
        goods: "sulphur".into(),
        holds,
        x,
        y,
    });
    let all = chains.chains.as_mut().unwrap();
    all.first_price = None;
    all.in_land.clear();
    all.deposits = fixed.into();
    // Cheap enough for the metal of one pile.
    for kind in &mut chains.chains.as_mut().unwrap().kinds {
        kind.building.price.metal = 4;
    }
    chains
}

fn with_moving() -> Rules {
    let mut rules = chain_rules();
    rules.chains.as_mut().unwrap().belts.wait_and_move = true;
    rules
}

/// Crew 1 has gathered 40 metal.
pub(super) fn rich(rules: Rules) -> Sim {
    rich_on(1, rules)
}

pub(super) fn rich_on(seed: u64, rules: Rules) -> Sim {
    rich_with(seed, rules, Carried::default())
}

fn rich_with(seed: u64, mut rules: Rules, carried: Carried) -> Sim {
    rules.crews.speed_per_second = MAP_SIZE;
    rules.crews.gather_per_second = 40;
    let mut sim = Sim::start_with(seed, rules, Region::flat(), carried).unwrap();
    let pile = sim.snapshot().piles[0].id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    while sim.snapshot().metal < 40 {
        sim.advance();
    }
    sim
}

pub(super) fn place(kind: &str, (x, y): (i32, i32)) -> Order {
    let kind = kind.into();
    Order::Buildings(BuildingOrder::PlaceBuilding { kind, x, y })
}

pub(super) fn lay(from: u32, to: Option<u32>) -> Order {
    Order::Chains(ChainOrder::LayBelt {
        from,
        to,
        bend_x: None,
        bend_y: None,
    })
}

pub(super) fn repair(crew: u32, belt: u32) -> Order {
    Order::Chains(ChainOrder::RepairBelt { crew, belt })
}

pub(super) fn remove(belt: u32) -> Order {
    Order::Chains(ChainOrder::RemoveBelt { belt })
}

pub(super) fn refused(reason: RefusedReason) -> Vec<EventKind> {
    vec![EventKind::OrderRefused { reason }]
}

pub(super) fn chains(sim: &Sim) -> ChainsView {
    sim.snapshot().chains.unwrap()
}

pub(super) fn chain_events(events: Vec<Event>) -> Vec<(u32, ChainEvent)> {
    let only = |event: Event| match event.kind {
        EventKind::Chains(kind) => Some((event.step, kind)),
        _ => None,
    };
    events.into_iter().filter_map(only).collect()
}

/// Drill 1 feeds workshop 2 by belt 1, which feeds the pad by belt 2.
pub(super) fn whole_line(rules: Rules) -> Sim {
    whole_line_on(1, rules)
}

pub(super) fn whole_line_on(seed: u64, rules: Rules) -> Sim {
    whole_line_with(seed, rules, Carried::default())
}

pub(super) fn whole_line_with(seed: u64, rules: Rules, carried: Carried) -> Sim {
    let mut sim = rich_with(seed, rules, carried);
    for order in [
        place("sulphur_drill", DRILL),
        place("powder_workshop", SHOP),
        lay(1, Some(2)),
        lay(2, None),
    ] {
        let events = give(&mut sim, order);
        assert!(
            !matches!(events[0], EventKind::OrderRefused { .. }),
            "{events:?}"
        );
    }
    sim
}

/// One piece of slag, which lands near enough to cut every belt.
pub(super) fn rules_that_cut() -> Rules {
    let mut rules = chain_rules();
    rules.falls = rules_with_small_slag(1).falls;
    rules.falls.blast_radius_per_size = 1;
    rules.shields.start.clear();
    rules.chains.as_mut().unwrap().belts.cut_radius_per_size = 10_000;
    rules.falls.near_pad_percent = 100;
    rules
}

pub(super) fn run_to(sim: &mut Sim, step: u32) -> Vec<Event> {
    let steps = step - sim.step();
    run(sim, steps)
}

#[test]
fn chains_ship_switched_off() {
    assert!(content("chains").contains("\"on\": false"));
    let mut sim = sim(1);
    assert_eq!(sim.snapshot().chains, None);
    assert_eq!(sim.belt_route(1, None, None), None);
    assert!(sim.belt_ends(1).is_empty());
    let no_building = refused(RefusedReason::NoSuchBuilding);
    assert_eq!(give(&mut sim, lay(1, None)), no_building);
    let no_belt = refused(RefusedReason::NoSuchBelt);
    assert_eq!(give(&mut sim, remove(1)), no_belt);
    assert_eq!(give(&mut sim, repair(1, 1)), no_belt);
}

#[test]
fn a_drill_moves_onto_a_deposit_and_needs_one() {
    let mut sim = rich(chain_rules());
    let no_deposit = RefusedReason::NoDeposit;
    let spot = sim.building_spot("sulphur_drill", SHOP.0, SHOP.1).unwrap();
    assert_eq!(spot.refused, Some(no_deposit));
    assert_eq!(
        give(&mut sim, place("sulphur_drill", SHOP)),
        refused(no_deposit)
    );
    // One tile off in both directions still covers it.
    let near = (DRILL.0 - 256, DRILL.1 - 256);
    let spot = sim.building_spot("sulphur_drill", near.0, near.1).unwrap();
    assert_eq!((spot.x, spot.y, spot.refused), (DRILL.0, DRILL.1, None));
    give(&mut sim, place("sulphur_drill", near));
    let view = chains(&sim);
    assert_eq!(view.deposits[0].building, Some(1));
    assert_eq!(view.works[0].state, WorkState::OutOfUse);
    let taken = refused(RefusedReason::TileTaken);
    assert_eq!(give(&mut sim, place("sulphur_drill", near)), taken);
    // Without a belt it fills up and stops.
    run(&mut sim, 700);
    let view = chains(&sim);
    assert_eq!(view.works[0].stocks[0].count, 10);
    assert_eq!(view.works[0].state, WorkState::Stopped);
    assert_eq!(view.works[0].lacks, None);
    assert_eq!(view.deposits[0].left, 110);
}

/// The deposit lies on tile 40, 30. A drill begins there, unless that way is taken.
#[test]
fn a_drill_makes_way_for_what_stands_beside_its_deposit() {
    let mut sim = rich(chain_rules());
    give(&mut sim, place("powder_workshop", (42 * 256, 31 * 256)));
    let spot = sim
        .building_spot("sulphur_drill", DRILL.0, DRILL.1)
        .unwrap();
    assert_eq!((spot.x, spot.y, spot.refused), (40 * 256, 31 * 256, None));
    let placed = give(&mut sim, place("sulphur_drill", DRILL));
    assert!(!matches!(placed[0], EventKind::OrderRefused { .. }));
    let drill = &sim.snapshot().buildings.unwrap().placed[1];
    assert_eq!((drill.tile_x, drill.tile_y), (39, 30));
}

#[test]
fn a_whole_line_brings_powder_to_the_pad() {
    let mut sim = whole_line(chain_rules());
    assert_eq!(sim.belt_ends(1), [Some(2)]);
    assert_eq!(sim.belt_ends(2), [None]);
    let start = sim.step();
    // Two tiles and one tile, both at four a second.
    let view = chains(&sim);
    assert_eq!(view.belts[0].tiles, 2);
    assert_eq!(view.belts[1].tiles, 1);
    assert_eq!(view.belts[0].ready_at_step, start + 5);
    assert_eq!(sim.snapshot().metal, 40 - 4 - 4 - 1 - 1);
    let ready = chain_events(run(&mut sim, 60));
    assert_eq!(ready.len(), 2);
    assert!(matches!(ready[0], (step, ChainEvent::BeltReady { belt: 2, .. }) if step == start + 3));
    // Building takes 5 seconds, and then 2 sulphur make 1 powder every 10 seconds.
    run(&mut sim, 990);
    let view = chains(&sim);
    assert_eq!(view.pad[0].count, 10);
    assert_eq!(view.deposits[0].left, 100);
    assert_eq!(view.works[0].state, WorkState::Working);
    assert_eq!(view.works[1].state, WorkState::Slow);
    assert_eq!(view.works[1].lacks.as_deref(), Some("sulphur"));
    assert_eq!(view.belts[1].goods_an_hour, 360);
    assert_eq!(
        view.belts[1].goods_a_fall, 29,
        "290 seconds from calm to calm"
    );
}

/// The number for a line doesn't jump with what happens to lie in the stores.
#[test]
fn a_line_tells_what_it_brings_in_the_long_run() {
    let slowest = |view: &ChainsView| {
        let works = view.works.iter().filter(|work| work.slowest);
        let belts = view.belts.iter().filter(|belt| belt.slowest);
        (
            works.map(|work| work.building).collect::<Vec<_>>(),
            belts.map(|belt| belt.id).collect::<Vec<_>>(),
        )
    };
    let mut rules = chain_rules();
    rules.chains.as_mut().unwrap().pad.holds = 12;
    let mut sim = rich(rules.clone());
    give(&mut sim, place("sulphur_drill", DRILL));
    give(&mut sim, place("powder_workshop", SHOP));
    give(&mut sim, lay(1, Some(2)));
    run(&mut sim, 1200);
    let view = chains(&sim);
    assert_eq!(view.works[1].stocks[1].count, 10, "the workshop is full");
    assert_eq!(slowest(&view), (vec![], vec![]), "no line reaches the pad");
    give(&mut sim, lay(2, None));
    assert_eq!(chains(&sim).belts[1].goods_a_fall, 0, "not laid yet");
    run(&mut sim, 10);
    let view = chains(&sim);
    assert_eq!(view.belts[1].goods_an_hour, 3600, "its store drains");
    assert_eq!(
        (view.belts[0].goods_a_fall, view.belts[1].goods_a_fall),
        (57, 29)
    );
    assert_eq!(slowest(&view), (vec![1], vec![]));
    run(&mut sim, 500);
    let view = chains(&sim);
    assert_eq!((view.pad[0].count, view.belts[1].goods_an_hour), (12, 0));
    assert_eq!(view.belts[1].goods_a_fall, 29, "a full pad hides nothing");
    assert_eq!(slowest(&view), (vec![1], vec![]));

    rules.chains.as_mut().unwrap().belts.goods_a_minute = 4;
    let mut sim = whole_line(rules.clone());
    run(&mut sim, 60);
    let view = chains(&sim);
    assert_eq!(view.belts[1].goods_a_fall, 10, "four sulphur a minute");
    assert_eq!(slowest(&view), (vec![], vec![1]));

    let work = |rules: &mut Rules, name: &str, seconds: u32| {
        let kinds = &mut rules.chains.as_mut().unwrap().kinds;
        let kind = kinds.iter_mut().find(|kind| kind.building.name == name);
        kind.unwrap().work.batch_seconds = seconds;
    };
    rules.chains.as_mut().unwrap().belts.goods_a_minute = 60;
    work(&mut rules, "powder_workshop", 20);
    let mut sim = whole_line(rules);
    run(&mut sim, 60);
    let view = chains(&sim);
    assert_eq!(view.belts[1].goods_a_fall, 14, "a batch every 20 seconds");
    assert_eq!(view.belts[0].goods_a_fall, 29, "the drill waits for it");
    assert_eq!(slowest(&view), (vec![2], vec![]));
}

/// A drill that is done sets no pace, so the other one is the one to help.
#[test]
fn with_two_drills_the_one_that_still_digs_is_slowest() {
    let mut rules = chain_rules();
    rules.chains.as_mut().unwrap().deposits[0].holds = 3;
    let mut sim = whole_line(rules);
    let other = (PAD - 4096, PAD + 2560);
    for order in [place("sulphur_drill", other), lay(3, Some(2))] {
        let events = give(&mut sim, order);
        assert!(
            !matches!(events[0], EventKind::OrderRefused { .. }),
            "{events:?}"
        );
    }
    run(&mut sim, 400);
    let view = chains(&sim);
    assert_eq!(view.works[0].state, WorkState::Empty);
    assert_eq!(view.belts[1].goods_a_fall, 29, "one drill is left");
    let works = view.works.iter().filter(|work| work.slowest);
    assert_eq!(works.map(|work| work.building).collect::<Vec<_>>(), [3]);
}

/// The preview must say the same as the order, and neither may change anything.
#[test]
fn a_bad_belt_is_refused_with_the_reason() {
    let mut sim = rich(chain_rules());
    give(&mut sim, place("sulphur_drill", DRILL));
    give(&mut sim, place("powder_workshop", SHOP));
    for (from, to, bend, reason) in [
        (9, None, None, RefusedReason::NoSuchBuilding),
        (1, Some(9), None, RefusedReason::NoSuchBuilding),
        (1, None, None, RefusedReason::WrongGoods),
        (1, Some(1), None, RefusedReason::WrongGoods),
        (2, Some(1), None, RefusedReason::WrongGoods),
        (1, Some(2), Some((-1, 0)), RefusedReason::OutsideMap),
        // The pad stands there.
        (1, Some(2), Some((PAD, PAD)), RefusedReason::NoRoute),
    ] {
        let before = sim.checksum();
        let route = sim.belt_route(from, to, bend).unwrap();
        assert_eq!(route.refused, Some(reason), "{from} to {to:?}");
        assert!(route.route.is_empty());
        let order = Order::Chains(ChainOrder::LayBelt {
            from,
            to,
            bend_x: bend.map(|(x, _)| x),
            bend_y: bend.map(|(_, y)| y),
        });
        assert_eq!(give(&mut sim, order), refused(reason));
        assert_eq!(before, sim.checksum());
    }
    let step = sim.step();
    for fields in [r#""from":1"#, r#""from":1,"to":2,"bend_x":9"#] {
        let events = sim.command_json(&format!(r#"{{"step":{step},"type":"lay_belt",{fields}}}"#));
        assert_eq!(kinds(events), refused(RefusedReason::NotUnderstood));
    }
}

#[test]
fn a_bend_moves_the_route_and_its_price() {
    let mut sim = rich(chain_rules());
    give(&mut sim, place("sulphur_drill", DRILL));
    give(&mut sim, place("powder_workshop", SHOP));
    let straight = sim.belt_route(1, Some(2), None).unwrap();
    assert_eq!(
        (straight.tiles, straight.metal, straight.route.len()),
        (2, 1, 2)
    );
    let bent = sim
        .belt_route(1, Some(2), Some((39 * 256, 40 * 256)))
        .unwrap();
    assert!(bent.tiles > 15 && bent.metal == bent.tiles.div_ceil(2));
    assert_eq!(bent.refused, None);
    for pair in bent.route.windows(2) {
        assert!(pair[0].x == pair[1].x || pair[0].y == pair[1].y);
    }
    // Nothing can be built on a belt, but another belt may cross it.
    give(&mut sim, lay(1, Some(2)));
    let on_it = (39 * 256, 31 * 256);
    let taken = refused(RefusedReason::TileTaken);
    assert_eq!(give(&mut sim, place("powder_workshop", on_it)), taken);
    assert_eq!(sim.belt_route(1, Some(2), None).unwrap().refused, None);
}

#[test]
fn a_belt_goes_round_other_buildings() {
    let mut sim = rich(chain_rules());
    give(&mut sim, place("sulphur_drill", DRILL));
    give(&mut sim, place("powder_workshop", SHOP));
    assert_eq!(sim.belt_route(1, Some(2), None).unwrap().tiles, 2);
    // It fills the gap between them.
    give(&mut sim, place("powder_workshop", (39 * 256, 31 * 256)));
    let round = sim.belt_route(1, Some(2), None).unwrap();
    assert_eq!(round.refused, None);
    assert!(round.tiles > 2, "{round:?}");
}

/// It has no tiles, so there is nothing to wait for.
#[test]
fn a_belt_between_buildings_that_touch_is_ready_at_once() {
    let mut sim = rich(chain_rules());
    give(&mut sim, place("sulphur_drill", DRILL));
    give(&mut sim, place("powder_workshop", (39 * 256, 31 * 256)));
    let events = chain_events_of(give(&mut sim, lay(1, Some(2))));
    assert!(matches!(
        events[..],
        [
            ChainEvent::BeltLaid { belt: 1, .. },
            ChainEvent::BeltReady { belt: 1, .. }
        ]
    ));
    assert_eq!(chains(&sim).belts[0].tiles, 0);
    assert!(chain_events(run(&mut sim, 60)).is_empty());
    assert!(chains(&sim).belts[0].goods_an_hour > 0);
}

fn bent(from: u32, to: Option<u32>, (x, y): (i32, i32)) -> Order {
    Order::Chains(ChainOrder::LayBelt {
        from,
        to,
        bend_x: Some(x),
        bend_y: Some(y),
    })
}

/// A tile to the side of both belts of the whole line.
const ASIDE: (i32, i32) = (DRILL.0 + 1024, DRILL.1 + 1024);

#[test]
fn belts_are_laid_only_before_a_fall() {
    let mut sim = whole_line(chain_rules());
    give(&mut sim, remove(2));
    run_to(&mut sim, WARNING_AT + 1);
    assert_eq!(sim.belt_route(2, None, None).unwrap().refused, None);
    for step in [FALL_AT + 1, SALVAGE_AT + 1] {
        run_to(&mut sim, step);
        let route = sim.belt_route(2, None, None).unwrap();
        assert_eq!(route.refused, Some(RefusedReason::NotNow));
        assert!(!route.route.is_empty(), "the route still shows");
        let not_now = refused(RefusedReason::NotNow);
        assert_eq!(give(&mut sim, lay(2, None)), not_now);
    }
}

/// Or it could get out of the way of slag, and would stop in the salvage.
#[test]
fn a_laid_belt_moves_only_in_the_calm() {
    let mut sim = whole_line(with_moving());
    let preview = |sim: &Sim| sim.belt_route(1, Some(2), Some(ASIDE)).unwrap();
    assert_eq!(preview(&sim).refused, None);
    for step in [WARNING_AT + 1, FALL_AT + 1, SALVAGE_AT + 1] {
        run_to(&mut sim, step);
        assert_eq!(preview(&sim).refused, Some(RefusedReason::NotNow));
        let not_now = refused(RefusedReason::NotNow);
        assert_eq!(give(&mut sim, bent(1, Some(2), ASIDE)), not_now);
    }
}

#[test]
fn changing_a_belt_that_waits_costs_nothing() {
    let mut sim = whole_line(with_moving());
    give(&mut sim, remove(1));
    give(&mut sim, remove(2));
    run_to(&mut sim, SALVAGE_AT + 1);
    let metal = sim.snapshot().metal;
    give(&mut sim, bent(1, Some(2), ASIDE));
    let long = metal - sim.snapshot().metal;
    let preview = sim.belt_route(1, Some(2), None).unwrap();
    let events = chain_events_of(give(&mut sim, lay(1, Some(2))));
    let [
        ChainEvent::BeltMoved {
            belt: 3,
            metal: 0,
            refund,
            ..
        },
    ] = events[..]
    else {
        panic!("{events:?}");
    };
    let short = metal - sim.snapshot().metal;
    assert_eq!((long - short, preview.refund), (refund, refund));
    assert!(short < long);
    give(&mut sim, bent(1, Some(2), ASIDE));
    assert_eq!(metal - sim.snapshot().metal, long);
    give(&mut sim, lay(1, Some(2)));
    give(&mut sim, remove(3));
    assert_eq!(sim.snapshot().metal, metal);

    // It goes with a building at its end.
    give(&mut sim, lay(1, Some(2)));
    let building = sim.snapshot().buildings.unwrap().placed[1].refund;
    give(
        &mut sim,
        Order::Buildings(BuildingOrder::RemoveBuilding { building: 2 }),
    );
    assert!(chains(&sim).belts.is_empty());
    assert_eq!(sim.snapshot().metal, metal + building);
}

#[test]
fn a_belt_ordered_in_the_salvage_is_laid_as_the_calm_begins() {
    let mut sim = whole_line(with_moving());
    give(&mut sim, remove(1));
    give(&mut sim, remove(2));
    run_to(&mut sim, SALVAGE_AT + 1);
    let metal = sim.snapshot().metal;
    give(&mut sim, lay(1, Some(2)));
    give(&mut sim, lay(2, None));
    let paid = metal - sim.snapshot().metal;
    assert!(paid > 0, "it is paid for at once");
    let view = chains(&sim);
    assert!(view.belts.iter().all(|belt| belt.waits));
    assert_eq!(view.belts.iter().map(|belt| belt.refund).sum::<u32>(), paid);

    // Until it is laid, changing one's mind costs nothing.
    give(&mut sim, remove(4));
    give(&mut sim, lay(2, None));
    assert_eq!(metal - sim.snapshot().metal, paid);
    let (copy, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    assert_eq!(chains(&copy), chains(&sim));

    let calm_at = sim.snapshot().phase_ends_at_step;
    let expected = chains(&sim).belts[0].ready_at_step;
    let early = chain_events(run_to(&mut sim, calm_at - 1));
    assert!(
        !early
            .iter()
            .any(|(_, event)| matches!(event, ChainEvent::BeltReady { .. }))
    );
    assert_eq!(chains(&sim).belts[0].goods_an_hour, 0);
    let events = chain_events(run_to(&mut sim, expected + 1));
    let ready = |id: u32| {
        let found = events.iter().filter(
            |(_, event)| matches!(event, ChainEvent::BeltReady { belt, .. } if *belt == id),
        );
        found.map(|(step, _)| *step).collect::<Vec<_>>()
    };
    assert_eq!(ready(3), [expected]);
    assert!(expected > calm_at);
    let view = chains(&sim);
    assert!(view.belts.iter().all(|belt| !belt.waits));
    assert!(view.belts[0].goods_an_hour > 0);
}

#[test]
fn nothing_is_laid_after_the_last_fall() {
    let mut rules = with_moving();
    rules.falls.count = 1;
    let mut sim = whole_line(rules);
    give(&mut sim, remove(2));
    run_to(&mut sim, SALVAGE_AT + 1);
    assert_eq!(give(&mut sim, lay(2, None)), refused(RefusedReason::NotNow));
}

#[test]
fn a_belt_between_the_same_ends_moves() {
    let mut sim = whole_line(with_moving());
    run(&mut sim, 60);
    let old = chains(&sim).belts[0].clone();
    assert_eq!(
        give(&mut sim, lay(1, Some(2))),
        refused(RefusedReason::SameBelt)
    );
    let preview = sim.belt_route(1, Some(2), Some(ASIDE)).unwrap();
    assert_eq!((preview.refused, preview.moves), (None, Some(1)));
    assert!(preview.tiles > old.tiles && preview.metal > 0);

    let metal = sim.snapshot().metal;
    let events = chain_events_of(give(&mut sim, bent(1, Some(2), ASIDE)));
    assert!(
        matches!(events[..], [ChainEvent::BeltMoved { belt: 1, .. }]),
        "{events:?}"
    );
    assert_eq!(
        metal - sim.snapshot().metal,
        preview.metal,
        "only the rest is paid"
    );
    let view = chains(&sim);
    assert_eq!(
        (view.belts.len(), &view.belts[0].route),
        (2, &preview.route)
    );
    assert_eq!(view.belts[0].goods_an_hour, 0, "it is being laid");
    run(&mut sim, 200);
    assert!(chains(&sim).belts[0].goods_an_hour > 0);

    // Back again is free, and gives nothing back.
    let metal = sim.snapshot().metal;
    give(&mut sim, lay(1, Some(2)));
    assert_eq!(chains(&sim).belts[0].route, old.route);
    assert_eq!(sim.snapshot().metal, metal);
    Sim::load(&sim.save("test", Land::Flat)).unwrap();
}

#[test]
fn a_cut_belt_is_mended_before_it_moves() {
    let mut sim = whole_line({
        let mut rules = rules_that_cut();
        rules.chains.as_mut().unwrap().belts.wait_and_move = true;
        rules
    });
    run_to(&mut sim, SALVAGE_AT);
    let calm_at = sim.snapshot().phase_ends_at_step;
    run_to(&mut sim, calm_at + 1);
    assert!(!chains(&sim).belts[0].cuts.is_empty());
    assert_eq!(
        give(&mut sim, bent(1, Some(2), ASIDE)),
        refused(RefusedReason::BeltIsCut)
    );
}

#[test]
fn a_direct_hit_cuts_a_belt_until_a_crew_mends_it() {
    let mut sim = whole_line(rules_that_cut());
    assert_eq!(
        give(&mut sim, repair(2, 1)),
        refused(RefusedReason::NothingToRepair)
    );
    let events = chain_events(run_to(&mut sim, SALVAGE_AT));
    let is_cut = |event: &&(u32, ChainEvent)| matches!(event.1, ChainEvent::BeltCut { .. });
    assert_eq!(events.iter().filter(is_cut).count(), 2);
    let view = chains(&sim);
    assert_eq!(view.belts[0].cuts.len(), 1, "one hit cuts one place");
    assert_eq!(view.belts[0].goods_an_hour, 0);
    let metal = sim.snapshot().metal;

    give(&mut sim, repair(2, 1));
    let events = run(&mut sim, 40);
    let mended = chain_events(events.clone());
    assert!(matches!(
        mended[0].1,
        ChainEvent::BeltMended {
            belt: 1,
            crew: 2,
            cuts: 0,
            ..
        }
    ));
    let finished = events.iter().any(|event| {
        matches!(
            event.kind,
            EventKind::CrewFinished {
                crew: 2,
                reason: FinishedReason::Repaired,
                ..
            }
        )
    });
    assert!(finished);
    assert_eq!(sim.snapshot().metal, metal - 2);
    let view = chains(&sim);
    assert!(view.belts[0].cuts.is_empty() && view.belts[0].goods_an_hour > 0);
    assert_eq!(view.belts[1].cuts.len(), 1);

    // A cut belt gives nothing back.
    let removed = chain_events_of(give(&mut sim, remove(2)));
    assert!(matches!(
        removed[0],
        ChainEvent::BeltRemoved {
            belt: 2,
            metal: 0,
            ..
        }
    ));
}

pub(super) fn chain_events_of(events: Vec<EventKind>) -> Vec<ChainEvent> {
    let only = |event| match event {
        EventKind::Chains(event) => Some(event),
        _ => None,
    };
    events.into_iter().filter_map(only).collect()
}

#[test]
fn a_crew_goes_from_cut_to_cut() {
    let mut rules = rules_that_cut();
    rules.falls.first_zones = 5;
    rules.falls.first_slag = 5;
    let chain = rules.chains.as_mut().unwrap();
    chain.belts.cut_radius_per_size = 1500;
    let mut sim = rich(rules);
    give(&mut sim, place("sulphur_drill", DRILL));
    give(&mut sim, place("powder_workshop", SHOP));
    // All round the pad, so that several pieces hit it in different places.
    let round = Order::Chains(ChainOrder::LayBelt {
        from: 2,
        to: None,
        bend_x: Some(PAD),
        bend_y: Some(PAD + 1024),
    });
    give(&mut sim, round);
    run_to(&mut sim, SALVAGE_AT);
    let cuts = chains(&sim).belts[0].cuts.len() as u32;
    assert!(cuts > 1, "{cuts}");
    give(&mut sim, repair(2, 1));
    let events = chain_events(run(&mut sim, 60 * cuts));
    let left: Vec<u32> = (events.iter())
        .filter_map(|(_, event)| match event {
            ChainEvent::BeltMended { cuts, .. } => Some(*cuts),
            _ => None,
        })
        .collect();
    assert_eq!(left, (0..cuts).rev().collect::<Vec<_>>());
}

#[test]
fn a_shield_that_holds_keeps_belts_whole() {
    let mut rules = rules_that_cut();
    rules.shields = chain_rules().shields;
    rules.shields.radius = MAP_SIZE;
    rules.shields.health = 10_000;
    let mut sim = whole_line(rules);
    run_to(&mut sim, SALVAGE_AT);
    assert!(chains(&sim).belts.iter().all(|belt| belt.cuts.is_empty()));
}

/// The slag lands outside the shield, but the place where it would cut a belt is inside.
#[test]
fn a_shield_over_the_cut_saves_the_belt() {
    let mut open = whole_line(rules_that_cut());
    let events = run_to(&mut open, SALVAGE_AT);
    let lands_at = events.iter().find_map(|event| match event.kind {
        EventKind::SlagLanded { x, y, .. } => Some((x, y)),
        _ => None,
    });
    let (x, y) = lands_at.unwrap();
    let cut = chains(&open).belts[0].cuts[0];

    let mut rules = rules_that_cut();
    rules.shields.radius = 100;
    rules.shields.health = 10_000;
    let apart = i64::from(x - cut.x).pow(2) + i64::from(y - cut.y).pow(2);
    assert!(apart > 100 * 100);
    let start = &chain_rules().shields.start[0];
    let mut over_the_cut = start.clone();
    (over_the_cut.x, over_the_cut.y) = (cut.x - PAD, cut.y - PAD);
    rules.shields.start = vec![over_the_cut];
    let mut sim = whole_line(rules);
    run_to(&mut sim, SALVAGE_AT);
    let belts = chains(&sim).belts;
    assert!(belts[0].cuts.is_empty());
    assert_eq!(belts[1].cuts.len(), 1, "it is not under the shield");
}

/// The slag lands outside the ring, and the whole line lies inside.
#[test]
fn a_wall_that_holds_keeps_belts_whole() {
    let cuts = |walled: bool| {
        let mut rules = rules_that_cut();
        rules.falls.near_pad_percent = 0;
        let text = content("walls").replace("\"on\": false,", "");
        let mut numbers: WallRules = serde_json::from_str(&text).unwrap();
        (numbers.health, numbers.health_per_metal) = (10_000, 10_000);
        numbers.distance = 2600;
        rules.walls = Some(numbers);
        let mut sim = whole_line(rules);
        for side in (0..8).filter(|_| walled) {
            for _ in 0..2 {
                let raise = WallOrder::RaiseWall { crew: 2, side };
                give(&mut sim, Order::Walls(raise));
                run(&mut sim, 25);
            }
        }
        run_to(&mut sim, SALVAGE_AT);
        let belts = chains(&sim).belts;
        belts.iter().map(|belt| belt.cuts.len()).sum::<usize>()
    };
    assert_eq!((cuts(false), cuts(true)), (2, 0));
}

/// The ring is so wide that the slag lands inside it.
#[test]
fn a_trapped_blast_cuts_belts_no_further_away() {
    let cuts = |reach: i32, trapped_sizes: u32| {
        let mut rules = rules_that_cut();
        rules.chains.as_mut().unwrap().belts.cut_radius_per_size = reach;
        let text = content("walls").replace("\"on\": false,", "");
        let mut numbers: WallRules = serde_json::from_str(&text).unwrap();
        numbers.health_per_metal = 60;
        numbers.distance = MAP_SIZE / 4;
        numbers.trapped_sizes = trapped_sizes;
        rules.walls = Some(numbers);
        let mut sim = whole_line(rules);
        for side in [0, 0, 4, 4] {
            give(
                &mut sim,
                Order::Walls(WallOrder::RaiseWall { crew: 2, side }),
            );
            run(&mut sim, 25);
        }
        let events = run_to(&mut sim, SALVAGE_AT);
        let trapped = events
            .iter()
            .any(|event| matches!(event.kind, EventKind::Walls(WallEvent::BlastTrapped { .. })));
        assert_eq!(trapped, trapped_sizes > 0);
        let belts = chains(&sim).belts;
        belts.iter().map(|belt| belt.cuts.len()).sum::<usize>()
    };
    let reaches = [100, 200, 400, 800, 1600, 3200];
    let plain = reaches.map(|reach| cuts(reach, 0));
    assert_eq!(reaches.map(|reach| cuts(reach, 9)), plain);
    assert!(plain[0] == 0 && plain[5] > 0, "{plain:?}");
}

#[test]
fn a_broken_building_stands_still_and_keeps_its_goods() {
    let mut rules = chain_rules();
    rules.falls = rules_with_small_slag(1).falls;
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    rules.crews.damage_per_size = 0;
    rules.chains.as_mut().unwrap().kinds[1]
        .building
        .damage_per_size = 100;
    let mut sim = whole_line(rules);
    run_to(&mut sim, FALL_AT);
    while chains(&sim).works[1].state != WorkState::OutOfUse {
        sim.advance();
    }
    let kept = chains(&sim).works[1].stocks.clone();
    run(&mut sim, 100);
    assert_eq!(chains(&sim).works[1].stocks, kept);
    let order = Order::Buildings(BuildingOrder::RepairBuilding {
        crew: 2,
        building: 2,
    });
    give(&mut sim, order);
    run(&mut sim, 20);
    assert_ne!(chains(&sim).works[1].state, WorkState::OutOfUse);
}

#[test]
fn removing_a_building_takes_its_belts() {
    let mut sim = whole_line(chain_rules());
    let order = Order::Buildings(BuildingOrder::RemoveBuilding { building: 2 });
    let gone = chain_events_of(give(&mut sim, order));
    assert_eq!(gone.len(), 2);
    assert!(chains(&sim).belts.is_empty());
    assert_eq!(chains(&sim).works.len(), 1);
}

#[test]
fn a_deposit_runs_dry_once_and_stays_so() {
    let mut rules = chain_rules();
    rules.chains.as_mut().unwrap().deposits[0].holds = 12;
    let mut sim = whole_line(rules);
    run(&mut sim, 300);
    // What the first drill left waits for the next.
    let left = chains(&sim).deposits[0].left;
    assert!(left > 0 && left < 12);
    give(
        &mut sim,
        Order::Buildings(BuildingOrder::RemoveBuilding { building: 1 }),
    );
    assert_eq!(chains(&sim).deposits[0].left, left);
    assert_eq!(chains(&sim).deposits[0].building, None);
    give(&mut sim, place("sulphur_drill", DRILL));
    give(&mut sim, lay(3, Some(2)));
    let events = chain_events(run(&mut sim, 900));
    let empty = |event: &&(u32, ChainEvent)| {
        matches!(event.1, ChainEvent::DepositEmpty { building: 3, .. })
    };
    assert_eq!(events.iter().filter(empty).count(), 1);
    let view = chains(&sim);
    assert_eq!(view.deposits[0].left, 0);
    assert_eq!(view.works[1].state, WorkState::Empty);
    assert_eq!(view.pad[0].count, 6);

    // A new drill on the old hole is no news.
    let order = Order::Buildings(BuildingOrder::RemoveBuilding { building: 3 });
    give(&mut sim, order);
    let placed = give(&mut sim, place("sulphur_drill", DRILL));
    assert!(!matches!(placed[0], EventKind::OrderRefused { .. }));
    let empty = |event: &(u32, ChainEvent)| matches!(event.1, ChainEvent::DepositEmpty { .. });
    assert!(!chain_events(run(&mut sim, 100)).iter().any(empty));
}

/// With scouting on, nothing gives away what lies on ground that nobody has seen.
#[test]
fn deposits_and_belts_keep_to_seen_ground() {
    let mut rules = chain_rules();
    rules.scouting = hiding_rules().scouting;
    // So many that some lie on seen ground.
    rules.salvage.old_piles = 100;
    let mut sim = rich(rules);
    assert!(chains(&sim).deposits.is_empty());
    let spot = sim.building_spot("sulphur_drill", DRILL.0, DRILL.1);
    assert_eq!(spot.unwrap().refused, Some(RefusedReason::NotSeen));
    let not_seen = refused(RefusedReason::NotSeen);
    assert_eq!(give(&mut sim, place("sulphur_drill", DRILL)), not_seen);

    let (x, y) = DRILL;
    give(&mut sim, Order::MoveCrew { crew: 2, x, y });
    run(&mut sim, 20);
    let known = chains(&sim).deposits;
    assert_eq!(known.iter().map(|one| one.id).collect::<Vec<_>>(), [1]);
    give(&mut sim, place("sulphur_drill", DRILL));
    give(&mut sim, place("powder_workshop", SHOP));
    let route = sim.belt_route(1, Some(2), Some((99, 99))).unwrap();
    assert_eq!(route.refused, Some(RefusedReason::NotSeen));
    assert_eq!(sim.belt_route(1, Some(2), None).unwrap().refused, None);
}

/// The only way anyone has seen to the deposit far from the pad is a long one.
#[test]
fn a_belt_keeps_to_ground_that_has_been_seen() {
    let (x, y) = (PAD - 4096, PAD + 2560);
    let route = |scouting| {
        let mut rules = chain_rules();
        rules.scouting = scouting;
        // So many that some lie on seen ground.
        rules.salvage.old_piles = 100;
        let mut sim = rich(rules);
        for (x, y) in [(PAD, PAD + 6144), (x, PAD + 6144), (x, y)] {
            give(&mut sim, Order::MoveCrew { crew: 2, x, y });
            run(&mut sim, 20);
        }
        give(&mut sim, place("sulphur_drill", (x, y)));
        give(&mut sim, place("powder_workshop", SHOP));
        let route = sim.belt_route(1, Some(2), None).unwrap();
        assert!(!route.route.is_empty());
        (sim, route)
    };
    let (_, short) = route(None);
    let (sim, long) = route(hiding_rules().scouting);
    assert!(long.tiles > short.tiles + 10, "{long:?}");
    let seen = sim.seen();
    for ends in long.route.windows(2) {
        let [a, b] = [ends[0], ends[1]].map(|at| (at.x / 256, at.y / 256));
        for y in a.1.min(b.1)..=a.1.max(b.1) {
            for x in a.0.min(b.0)..=a.0.max(b.0) {
                assert_eq!(seen[(y * 64 + x) as usize], 1, "tile {x}, {y}");
            }
        }
    }
}

#[test]
fn a_zone_that_could_cut_a_belt_is_shown_at_once() {
    let mut rules = rules_that_cut();
    rules.scouting = hiding_rules().scouting;
    // So many that some lie on seen ground.
    rules.salvage.old_piles = 100;
    rules.falls.near_pad_percent = 0;
    rules.falls.first_zones = 5;
    rules.falls.first_slag = 5;
    let mut sim = rich(rules);
    give(&mut sim, place("powder_workshop", SHOP));
    let hidden = |sim: &Sim| sim.snapshot().scouting.unwrap().hidden_zones;
    run_to(&mut sim, WARNING_AT + 1);
    assert!(hidden(&sim) > 0);
    give(&mut sim, lay(1, None));
    assert_eq!(hidden(&sim), 0);
}

/// The shipped deposits, with everything so cheap that the first metal pays for it.
fn land_rules() -> Rules {
    let mut rules = shipped_with_goods();
    let all = rules.chains.as_mut().unwrap();
    assert!(all.deposits.is_empty());
    all.first_price = None;
    for kind in &mut all.kinds {
        kind.building.price.metal = 1;
    }
    all.belts.tiles_per_metal = 1000;
    all.pad.goods.push("sulphur".into());
    rules
}

/// The difference in height between the four tiles from this one on.
fn rise(region: &Region, (x, y): (i32, i32)) -> i32 {
    let tiles = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)];
    let heights = tiles.map(|(x, y)| {
        let (x, y) = (x as usize, y as usize);
        i32::from(region.tile(TilePos { x, y }).unwrap().height)
    });
    heights.iter().max().unwrap() - heights.iter().min().unwrap()
}

/// Puts a drill on every deposit. Gives the run, and how many of them stand where nothing else
/// could.
fn drill_everywhere(seed: u64, region: &Region) -> (Sim, u32) {
    let rules = land_rules();
    let mut sim = Sim::new(seed, rules.clone(), region.clone()).unwrap();
    let about = format!("{:?}, seed {seed}", region.kind());
    let sites = region.sites(seed).into_iter();
    let sites = sites.filter(|site| site.kind == SiteKind::Sulphur);
    let wanted = sites.map(|site| {
        let middle = |tile: usize| tile as i32 * 256 + 128;
        let holds = 120 * u32::from(site.richness) / 100;
        (middle(site.at.x), middle(site.at.y), holds)
    });
    let deposits = chains(&sim).deposits;
    let found = deposits.iter().map(|one| (one.x, one.y, one.held));
    assert!(found.eq(wanted), "{about}: {deposits:?}");

    // A new run finds the same, with the game's rules or with those of this run.
    assert!(sim.plays_by(&rules));
    let again = Sim::new(seed, sim.rules().clone(), region.clone()).unwrap();
    assert_eq!(again.rules(), sim.rules());

    let pile = sim.snapshot().piles[0].id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    while sim.snapshot().metal < 10 {
        sim.advance();
    }
    let mut steep = 0;
    for (number, one) in (1..).zip(&deposits) {
        let placed = give(&mut sim, place("sulphur_drill", (one.x, one.y)));
        let refused = matches!(placed[0], EventKind::OrderRefused { .. });
        assert!(!refused, "{about}, {one:?}: {placed:?}");
        let placed = sim.snapshot().buildings.unwrap().placed;
        let drill = placed.last().unwrap();
        // Each way to cover the deposit begins at one of these.
        let ways = [(0, 0), (1, 0), (0, 1), (1, 1)];
        let ways = ways.map(|(x, y)| (one.x / 256 - x, one.y / 256 - y));
        let first = (drill.tile_x, drill.tile_y);
        assert!(ways.contains(&first), "{about}, {one:?}: {drill:?}");
        let here = rise(region, first);
        let level = ways.map(|way| rise(region, way));
        assert_eq!(Some(&here), level.iter().min(), "{about}, {one:?}");
        steep += u32::from(here > rules.buildings.as_ref().unwrap().steepest);
        let route = sim.belt_route(number, None, None).unwrap();
        assert_eq!(route.refused, None, "{about}, {one:?}");
    }
    (sim, steep)
}

#[test]
fn drills_dig_where_the_land_has_their_goods() {
    let mut met = [0; 6];
    for seed in 1..40 {
        let planet = Planet::new(seed, PlanetSize::Tiny);
        for at in planet.size().regions() {
            let region = planet.region(at).unwrap();
            let count = &mut met[region.kind() as usize];
            if *count == 5 {
                continue;
            }
            *count += 1;
            let (sim, _) = drill_everywhere(seed, &region);
            let has_none = matches!(
                region.kind(),
                RegionKind::PolarIce | RegionKind::FungusForest
            );
            assert_eq!(chains(&sim).deposits.is_empty(), has_none);
        }
    }
    assert_eq!(met, [5; 6]);
}

/// Their deposits leave them no choice, so drills hold on where nothing else could stand.
#[test]
fn a_drill_on_a_steep_slope_can_be_saved() {
    let (mut drills, mut steep) = (0, 0);
    for seed in 1..=60 {
        let land = Land::Generated;
        let (sim, on_slopes) = drill_everywhere(seed, &land.region(seed));
        steep += on_slopes;
        drills += chains(&sim).works.len();
        let (loaded, _) = Sim::load(&sim.save("test", land)).unwrap();
        assert_eq!(loaded, sim);
    }
    assert!(drills > 100 && steep > 0, "{drills} {steep}");
}

#[test]
fn bad_chain_numbers_are_named() {
    let try_with = |change: fn(&mut Rules)| {
        let mut rules = chain_rules();
        change(&mut rules);
        Sim::new(1, rules, Region::flat()).unwrap_err()
    };
    for (error, named) in [
        (try_with(|r| r.buildings = None), "buildings.json"),
        (
            try_with(|r| r.chains.as_mut().unwrap().goods.reverse()),
            "sulphur must come before powder",
        ),
        (
            try_with(|r| r.chains.as_mut().unwrap().pad.goods.push("tea".into())),
            "no goods called tea",
        ),
        (
            try_with(|r| r.chains.as_mut().unwrap().belts.tiles_per_metal = 0),
            "tiles_per_metal",
        ),
        (
            try_with(|r| r.chains.as_mut().unwrap().kinds[1].work.holds = 1),
            "powder_workshop: takes",
        ),
        (
            try_with(|r| {
                let deposits = &mut r.chains.as_mut().unwrap().deposits;
                (deposits[1].x, deposits[1].y) = (deposits[0].x + 511, deposits[0].y - 511);
            }),
            "sulphur_drill: two deposits",
        ),
        (
            try_with(|r| {
                let chains = r.chains.as_mut().unwrap();
                chains.kinds[1].building.name = "sulphur_drill".into();
            }),
            "twice",
        ),
        (try_with(|r| add_land(r, "tea", 1)), "no goods called tea"),
        (
            try_with(|r| add_land(r, "powder", 1)),
            "no land has sites of powder",
        ),
        (try_with(|r| add_land(r, "sulphur", 0)), "holds in in_land"),
        (
            try_with(|r| {
                add_land(r, "sulphur", 1);
                add_land(r, "sulphur", 1);
            }),
            "in_land has sulphur twice",
        ),
        (
            try_with(|r| {
                add_land(r, "sulphur", 1);
                r.chains.as_mut().unwrap().kinds[0].building.width = 4;
            }),
            "sulphur_drill: a drill for in_land",
        ),
    ] {
        assert!(error.starts_with("chains.json: "), "{error}");
        assert!(error.contains(named), "{error}");
    }
}

fn add_land(rules: &mut Rules, goods: &str, holds: u32) {
    let goods = goods.into();
    let land = &mut rules.chains.as_mut().unwrap().in_land;
    land.push(LandGoods { goods, holds });
}

/// Both went to the same cut. The one that comes too late has nothing left to do, and its task must
/// not hold on to a place on the old way.
#[test]
fn a_belt_that_moves_ends_the_way_to_its_old_cut() {
    let mut ended = 0;
    for delay in (0..80).step_by(4) {
        let mut rules = rules_that_cut();
        rules.chains.as_mut().unwrap().belts.wait_and_move = true;
        let mut sim = whole_line(rules);
        run_to(&mut sim, SALVAGE_AT);
        let calm_at = sim.snapshot().phase_ends_at_step;
        run_to(&mut sim, calm_at + 1);
        give(&mut sim, repair(1, 1));
        run(&mut sim, delay);
        give(&mut sim, repair(2, 1));
        while !chains(&sim).belts[0].cuts.is_empty() {
            sim.advance();
        }
        let told = give(&mut sim, bent(1, Some(2), ASIDE));
        let moved =
            |kind: &EventKind| matches!(kind, EventKind::Chains(ChainEvent::BeltMoved { .. }));
        assert!(moved(&told[0]), "{told:?}");
        ended += told.len() - 1;
        let crews = sim.snapshot().crews;
        assert!(crews.iter().all(|crew| crew.task != TaskKind::RepairBelt));
        let loaded = Sim::load(&sim.save("test", Land::Flat)).unwrap().0;
        assert_eq!(loaded.checksum(), sim.checksum());
    }
    assert!(ended > 0, "nobody was still on the way");
}
