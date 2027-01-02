use super::chains::{DRILL, chain_rules, chains, place, refused, rich, run_to, whole_line};
use super::weather::{DUST, rules_with_cold};
use super::*;
use crate::fall_loop::content;
use slagfall_sim::{Food, HiringOrder, HiringRules, Land, LevelOrder, LevelRules, Pay, Specialist};

/// The shipped charges, and slag that does no harm. Crews go to the shelter only when told to,
/// because each that shelters takes a charge.
pub(super) fn charge_rules() -> Rules {
    let mut rules = chain_rules();
    let charges = content("charges").replace("\"on\": false,", "");
    rules.charges = Some(serde_json::from_str(&charges).unwrap());
    rules.falls = rules_with_small_slag(1).falls;
    rules.falls.first_slag = 3;
    rules.falls.largest_size = 3;
    rules.falls.surprise_percent = 0;
    rules.falls.blast_radius_per_size = 1;
    rules.shields.start.clear();
    rules.crews.shelter_after_work = false;
    rules
}

fn line_with_charges() -> Sim {
    whole_line(charge_rules())
}

fn fetch(crew: u32, building: impl Into<Option<u32>>) -> Order {
    Order::Charges(ChargeOrder::FetchCharge {
        crew,
        building: building.into(),
    })
}

fn carriers(sim: &Sim) -> Vec<u32> {
    sim.snapshot().charges.unwrap().crews
}

fn charge_events(events: &[Event]) -> Vec<ChargeEvent> {
    let only = |event: &Event| match &event.kind {
        EventKind::Charges(event) => Some(event.clone()),
        _ => None,
    };
    events.iter().filter_map(only).collect()
}

/// The rare metal that this crew gathered in each second.
fn gathered(events: &[Event], by: u32) -> Vec<u32> {
    let only = |event: &Event| match event.kind {
        EventKind::MetalGathered {
            crew, rare_metal, ..
        } if crew == by => Some(rare_metal),
        _ => None,
    };
    events.iter().filter_map(only).collect()
}

#[test]
fn charges_ship_switched_off() {
    assert!(content("charges").contains("\"on\": false"));
    let mut without = whole_line(chain_rules());
    assert_eq!(without.snapshot().charges, None);
    let off = refused(RefusedReason::SwitchedOff);
    assert_eq!(give(&mut without, fetch(1, 2)), off);
    assert_eq!(give(&mut without, fetch(1, None)), off);
    give(&mut without, Order::ShelterCrew { crew: 2 });
    assert!(charge_events(&run(&mut without, 1000)).is_empty());
    assert_eq!(chains(&without).pad[0].count, 9);
}

/// Before a fall the player may want the powder for something else.
#[test]
fn sheltering_crews_pick_up_a_charge_each_once_the_fall_begins() {
    let mut sim = line_with_charges();
    for crew in [2, 3] {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    assert!(charge_events(&run_to(&mut sim, FALL_AT)).is_empty());
    let powder = chains(&sim).pad[0].count;
    assert!(powder >= 10, "{powder}");
    let taken = charge_events(&run(&mut sim, 1));
    assert!(matches!(
        taken[..],
        [
            ChargeEvent::ChargeTaken {
                crew: 2,
                building: None,
                ..
            },
            ChargeEvent::ChargeTaken {
                crew: 3,
                building: None,
                ..
            },
        ]
    ));
    assert_eq!(chains(&sim).pad[0].count, powder - 10);
    let more = charge_events(&run_to(&mut sim, SALVAGE_AT));
    assert!(more.is_empty(), "nobody takes a second one");
    let crew = &sim.snapshot().crews[1];
    assert_eq!(crew.task, TaskKind::Shelter, "it stays in the shelter");
}

#[test]
fn a_crew_that_shelters_in_the_salvage_takes_one_too() {
    let mut sim = line_with_charges();
    run_to(&mut sim, SALVAGE_AT);
    assert!(carriers(&sim).is_empty());
    give(&mut sim, Order::ShelterCrew { crew: 2 });
    run(&mut sim, 20);
    assert_eq!(sim.snapshot().phase, Phase::Salvage);
    assert_eq!(carriers(&sim), [2]);
}

/// Neither a fall nor the salvage gives a sheltering crew one, but an order does.
#[test]
fn crews_can_leave_the_powder_alone_until_they_are_sent() {
    let mut rules = charge_rules();
    rules.charges.as_mut().unwrap().only_ordered = true;
    let mut sim = whole_line(rules);
    for crew in 1..=3 {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    let mut events = run_to(&mut sim, SALVAGE_AT);
    events.extend(run(&mut sim, 50));
    assert_eq!(sim.snapshot().phase, Phase::Salvage);
    assert!(charge_events(&events).is_empty());
    let powder = chains(&sim).pad[0].count;
    give(&mut sim, fetch(2, None));
    run(&mut sim, 1);
    assert_eq!(carriers(&sim), [2]);
    assert!(chains(&sim).pad[0].count < powder);
}

/// Saves from before the switch must still fit the rules of the game.
#[test]
fn the_switch_for_orders_only_is_not_saved_while_it_is_off() {
    let mut rules = charge_rules();
    assert!(!rules.charges.as_ref().unwrap().only_ordered);
    let save = |rules: &Rules| whole_line(rules.clone()).save("test", Land::Flat);
    assert!(!save(&rules).contains("only_ordered"));
    rules.charges.as_mut().unwrap().only_ordered = true;
    let text = save(&rules);
    assert!(text.contains("\"only_ordered\":true"));
    let (loaded, _) = Sim::load(&text).unwrap();
    assert_eq!(loaded.rules().charges, rules.charges);
}

/// The workshop makes one powder from two sulphur.
#[test]
fn the_ground_says_how_much_powder_it_still_gives() {
    let mut sim = rich(charge_rules());
    let in_ground = |sim: &Sim| sim.snapshot().charges.unwrap().in_ground;
    assert_eq!(in_ground(&sim), None, "no drill yet");
    give(&mut sim, place("sulphur_drill", DRILL));
    assert_eq!(in_ground(&sim), Some(60));
    run(&mut sim, 600);
    let left = chains(&sim).deposits[0].left;
    assert!(left < 120);
    assert_eq!(in_ground(&sim), Some(left / 2));
}

/// There is enough for one charge only, and the crew that shelters comes first in the list.
#[test]
fn a_crew_that_was_sent_comes_before_one_that_shelters() {
    let mut rules = charge_rules();
    rules.charges.as_mut().unwrap().goods_each = 10;
    let mut sim = whole_line(rules);
    let pad = sim.snapshot().pad;
    give(&mut sim, Order::ShelterCrew { crew: 2 });
    give(
        &mut sim,
        Order::MoveCrew {
            crew: 3,
            x: pad.x,
            y: pad.y,
        },
    );
    run_to(&mut sim, FALL_AT);
    let powder = chains(&sim).pad[0].count;
    assert!((10..20).contains(&powder), "{powder}");
    give(&mut sim, fetch(3, None));
    run(&mut sim, 1);
    assert_eq!(carriers(&sim), [3]);
}

#[test]
fn a_crew_has_no_charge_before_it_is_there() {
    let mut sim = line_with_charges();
    let away = Order::MoveCrew {
        crew: 2,
        x: 9,
        y: 9,
    };
    give(&mut sim, away);
    run_to(&mut sim, WARNING_AT);
    assert!(chains(&sim).pad[0].count >= 5);
    give(&mut sim, fetch(2, None));
    let arrived = |events: &[Event]| {
        let there = |event: &Event| matches!(event.kind, EventKind::CrewArrived { crew: 2, .. });
        events.iter().any(there)
    };
    for step in 0.. {
        let events = run(&mut sim, 1);
        if arrived(&events) {
            assert!(step > 2, "it was there at once");
            break;
        }
        assert!(carriers(&sim).is_empty(), "step {step} of the walk");
    }
    run(&mut sim, 1);
    assert_eq!(carriers(&sim), [2]);
}

#[test]
fn a_crew_that_goes_down_keeps_its_charge() {
    let mut rules = charge_rules();
    rules.falls.blast_radius_per_size = MAP_SIZE;
    rules.crews.damage_per_size = 100;
    rules.pad.damage_per_size = 0;
    let mut sim = whole_line(rules);
    give(&mut sim, fetch(2, None));
    run_to(&mut sim, SALVAGE_AT);
    assert_eq!(sim.snapshot().crews[1].health, 0);
    assert_eq!(carriers(&sim), [2]);
}

#[test]
fn a_crew_sent_to_the_pad_gets_a_charge_at_any_time() {
    let mut sim = line_with_charges();
    give(&mut sim, fetch(2, None));
    let events = run_to(&mut sim, WARNING_AT);
    assert!(matches!(
        charge_events(&events)[..],
        [ChargeEvent::ChargeTaken {
            crew: 2,
            building: None,
            ..
        }]
    ));
    assert_eq!(sim.snapshot().crews[1].task, TaskKind::Idle);
    let step = sim.step();
    let text = format!(r#"{{"step":{step},"type":"fetch_charge","crew":3}}"#);
    let not_understood = refused(RefusedReason::NotUnderstood);
    assert_eq!(kinds(sim.command_json(&text)), not_understood);
}

#[test]
fn a_crew_waits_at_a_workshop_for_its_charge() {
    let mut sim = line_with_charges();
    // Without the belt to the pad the powder stays in the workshop.
    give(&mut sim, Order::Chains(ChainOrder::RemoveBelt { belt: 2 }));
    give(&mut sim, fetch(2, 2));
    let events = run(&mut sim, 700);
    let taken = charge_events(&events);
    let [
        ChargeEvent::ChargeTaken {
            crew: 2,
            building: Some(2),
            x,
            y,
        },
    ] = taken[..]
    else {
        panic!("{taken:?}");
    };
    assert_eq!((x, y), super::chains::SHOP);
    let finished = events.iter().any(|event| {
        let reason = FinishedReason::ChargeTaken;
        matches!(event.kind, EventKind::CrewFinished { crew: 2, reason: why, .. } if why == reason)
    });
    assert!(finished);
    assert_eq!(sim.snapshot().crews[1].task, TaskKind::Idle);
    let has_one = refused(RefusedReason::HasCharge);
    assert_eq!(give(&mut sim, fetch(2, 2)), has_one);
}

/// The crew waits there all the while, and the powder stays inside.
#[test]
fn a_workshop_hands_out_no_charge_while_it_is_upgraded() {
    let mut rules = charge_rules();
    let upgrades = content("upgrades").replacen("\"on\": false,", "", 1);
    let mut upgrades: UpgradeRules = serde_json::from_str(&upgrades).unwrap();
    for part in &mut upgrades.parts {
        (part.metal, part.rare_metal) = (0, 0);
    }
    rules.upgrades = Some(upgrades);
    let each = rules.charges.as_ref().unwrap().goods_each;
    let mut sim = whole_line(rules);
    give(&mut sim, Order::Chains(ChainOrder::RemoveBelt { belt: 2 }));
    give(
        &mut sim,
        move_crew(2, super::chains::SHOP.0, super::chains::SHOP.1),
    );
    let powder = |sim: &Sim| {
        let mut works = chains(sim).works.into_iter();
        let shop = works.find(|work| work.building == 2).unwrap();
        let mut stocks = shop.stocks.into_iter();
        stocks.find(|stock| stock.goods == "powder").unwrap().count
    };
    while powder(&sim) < each {
        run(&mut sim, 1);
    }
    let held = powder(&sim);
    let order = UpgradeOrder::FitUpgrade {
        upgrade: "tuned_mill".into(),
        id: 2,
    };
    let fitted = give(&mut sim, Order::Upgrades(order));
    let EventKind::Upgrades(UpgradeEvent::UpgradeFitted { ready_at_step, .. }) = fitted[0] else {
        panic!("{fitted:?}");
    };
    give(&mut sim, fetch(2, 2));
    while sim.step() + 1 < ready_at_step {
        assert!(charge_events(&run(&mut sim, 1)).is_empty());
        assert_eq!(powder(&sim), held);
    }
    assert!(carriers(&sim).is_empty());
    run(&mut sim, 2);
    assert_eq!(carriers(&sim), [2]);
}

#[test]
fn a_crew_stops_waiting_when_the_workshop_goes() {
    let mut sim = line_with_charges();
    give(&mut sim, fetch(2, 2));
    run(&mut sim, 20);
    let order = Order::Buildings(BuildingOrder::RemoveBuilding { building: 2 });
    let events = give(&mut sim, order);
    let stopped = events.iter().any(|event| {
        let reason = FinishedReason::BuildingRemoved;
        matches!(event, EventKind::CrewFinished { crew: 2, reason: why, .. } if *why == reason)
    });
    assert!(stopped, "{events:?}");
}

#[test]
fn a_fetch_that_makes_no_sense_is_refused() {
    let mut sim = line_with_charges();
    for (order, reason) in [
        (fetch(2, 9), RefusedReason::NoSuchBuilding),
        (fetch(2, 1), RefusedReason::WrongGoods),
        (fetch(9, 2), RefusedReason::NoSuchCrew),
    ] {
        let before = sim.checksum();
        assert_eq!(give(&mut sim, order), refused(reason));
        assert_eq!(before, sim.checksum());
    }
}

/// Crew 2 has a charge and crew 3 has none. Both go to the same hot pile.
#[test]
fn a_charge_empties_one_hot_pile_faster_for_the_crew_that_used_it() {
    let mut rules = charge_rules();
    rules.salvage.rare_metal_per_size = vec![1000, 900, 800];
    let mut sim = whole_line(rules);
    give(&mut sim, fetch(2, None));
    run_to(&mut sim, WARNING_AT);
    assert_eq!(carriers(&sim), [2]);

    // Old metal is not worth a charge.
    let old = sim.snapshot().piles[0].id;
    give(&mut sim, Order::Gather { crew: 2, pile: old });
    assert!(charge_events(&run(&mut sim, 20)).is_empty());
    give(
        &mut sim,
        Order::MoveCrew {
            crew: 2,
            x: 9,
            y: 9,
        },
    );

    run_to(&mut sim, SALVAGE_AT);
    let hot = sim.snapshot().piles.last().unwrap().id;
    for crew in [2, 3] {
        give(&mut sim, Order::Gather { crew, pile: hot });
    }
    let events = run(&mut sim, 60);
    let used = charge_events(&events);
    assert!(matches!(
        used[..],
        [ChargeEvent::ChargeUsed { crew: 2, pile, .. }] if pile == hot
    ));
    assert!(carriers(&sim).is_empty());
    let (with, without) = (gathered(&events, 2), gathered(&events, 3));
    assert!(with.len() > 2 && with.iter().all(|metal| *metal == 160));
    assert!(without.len() > 2 && without.iter().all(|metal| *metal == 40));

    // The pile is still open after the crew has been away.
    give(
        &mut sim,
        Order::MoveCrew {
            crew: 2,
            x: 9,
            y: 9,
        },
    );
    run(&mut sim, 20);
    give(&mut sim, Order::Gather { crew: 2, pile: hot });
    let again = gathered(&run(&mut sim, 40), 2);
    assert!(!again.is_empty() && again.iter().all(|metal| *metal == 160));
}

#[test]
fn a_pile_with_just_enough_rare_metal_is_worth_a_charge() {
    let try_with = |least: u32| {
        let mut rules = charge_rules();
        rules.charges.as_mut().unwrap().least_rare_metal = least;
        let mut sim = whole_line(rules);
        give(&mut sim, fetch(2, None));
        run_to(&mut sim, SALVAGE_AT);
        let pile = sim.snapshot().piles.last().unwrap().clone();
        give(
            &mut sim,
            Order::Gather {
                crew: 2,
                pile: pile.id,
            },
        );
        run(&mut sim, 60);
        (pile.rare_metal, carriers(&sim).is_empty())
    };
    let (holds, _) = try_with(1);
    assert!(holds > 1);
    assert_eq!(try_with(holds), (holds, true));
    assert_eq!(try_with(holds + 1), (holds, false));
}

/// A cold snap already lets every crew gather faster. A charge multiplies that.
#[test]
fn a_charge_and_a_cold_snap_work_together() {
    let mut rules = charge_rules();
    rules.salvage.rare_metal_per_size = vec![1000, 900, 800];
    rules.weather = rules_with_cold().weather;
    rules.weather.as_mut().unwrap().first_fall = 2;
    let mut sim = whole_line(rules);
    give(&mut sim, fetch(2, None));
    run_to(&mut sim, CYCLE + SALVAGE_AT);
    let pile = sim.snapshot().piles.last().unwrap().clone();
    assert!(pile.cracked);
    for crew in [2, 3] {
        give(
            &mut sim,
            Order::Gather {
                crew,
                pile: pile.id,
            },
        );
    }
    let events = run(&mut sim, 60);
    let (with, without) = (gathered(&events, 2), gathered(&events, 3));
    assert_eq!((with[0], without[0]), (3 * 160, 3 * 40));
}

/// Dust only keeps slag hot for longer, so a charge does there what it does elsewhere.
#[test]
fn a_charge_works_as_usual_on_dusty_slag() {
    let mut rules = charge_rules();
    rules.salvage.rare_metal_per_size = vec![1000, 900, 800];
    rules.weather = rules_with_cold().weather;
    let weather = rules.weather.as_mut().unwrap();
    weather.first_fall = 2;
    weather.regions.flat = vec![DUST];
    let mut sim = whole_line(rules);
    give(&mut sim, fetch(2, None));
    run_to(&mut sim, CYCLE + SALVAGE_AT);
    let pile = sim.snapshot().piles.last().unwrap().clone();
    assert!(pile.dusted);
    let gather = Order::Gather {
        crew: 2,
        pile: pile.id,
    };
    give(&mut sim, gather);
    let with = gathered(&run(&mut sim, 60), 2);
    assert!(with.len() > 2 && with.iter().all(|metal| *metal == 160));
}

/// Four times as fast for the charge, and half as fast again for the cutter.
#[test]
fn a_charge_counts_on_top_of_a_hot_cutter() {
    let mut rules = super::upgrades::free_upgrades(charge_rules());
    super::upgrades::add_hot_cutter(&mut rules);
    rules.salvage.rare_metal_per_size = vec![1000, 900, 800];
    let mut sim = whole_line(rules);
    for part in ["padded_suit", "hot_cutter"] {
        super::upgrades::fit(&mut sim, part, 2);
    }
    give(&mut sim, fetch(2, None));
    run_to(&mut sim, SALVAGE_AT);
    let pile = sim.snapshot().piles.last().unwrap().id;
    give(&mut sim, Order::Gather { crew: 2, pile });
    let with = gathered(&run(&mut sim, 60), 2);
    assert!(with.len() > 2 && with.iter().all(|metal| *metal == 240));
}

/// A crew remembers the pile it blew open, also once a wall has used up what was left of it.
#[test]
fn a_wall_can_use_up_a_pile_that_a_charge_opened() {
    let mut rules = charge_rules();
    let walls = content("walls").replace("\"on\": false,", "");
    let mut walls: slagfall_sim::WallRules = serde_json::from_str(&walls).unwrap();
    walls.health_per_slag_metal = 1;
    walls.metal_per_second = 10;
    rules.walls = Some(walls);
    rules.falls.near_pad_percent = 100;
    // The charge takes 160 of the 207 in slag of size 3.
    rules.salvage.metal_per_size = 60;
    let mut sim = whole_line(rules);
    give(&mut sim, fetch(2, None));
    run_to(&mut sim, SALVAGE_AT);
    let opened = sim.snapshot().piles.last().unwrap().id;
    give(
        &mut sim,
        Order::Gather {
            crew: 2,
            pile: opened,
        },
    );
    while carriers(&sim) == [2] {
        sim.advance();
    }
    give(&mut sim, Order::ShelterCrew { crew: 2 });
    run_to(&mut sim, CYCLE);
    let sides = sim.snapshot().walls.unwrap().sides;
    let side = sides.iter().find(|wall| wall.slag == Some(opened));
    let side = side.expect("the slag is cold and near").side;
    give(
        &mut sim,
        Order::Walls(WallOrder::RaiseWall { crew: 1, side }),
    );
    let is_there = |sim: &Sim| sim.snapshot().piles.iter().any(|pile| pile.id == opened);
    let mut seconds = 0;
    while is_there(&sim) {
        run(&mut sim, STEPS_PER_SECOND);
        seconds += 1;
        assert!(seconds < 60, "the wall leaves the slag alone");
    }
    let gone = refused(RefusedReason::NoSuchPile);
    let gather = Order::Gather {
        crew: 2,
        pile: opened,
    };
    assert_eq!(give(&mut sim, gather), gone);
    let (mut again, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    assert_eq!(run(&mut again, 300), run(&mut sim, 300));
}

#[test]
fn bad_charge_numbers_are_named() {
    let try_with = |change: fn(&mut Rules)| {
        let mut rules = charge_rules();
        change(&mut rules);
        Sim::new(1, rules, Region::flat()).unwrap_err()
    };
    for (error, named) in [
        (try_with(|r| r.chains = None), "chains.json"),
        (
            try_with(|r| r.charges.as_mut().unwrap().goods = "sulphur".into()),
            "the pad does not keep sulphur",
        ),
        // It would fit at the pad, but not in the workshop.
        (
            try_with(|r| r.charges.as_mut().unwrap().goods_each = 11),
            "goods_each",
        ),
        (
            try_with(|r| r.charges.as_mut().unwrap().goods_each = 0),
            "goods_each",
        ),
        (
            try_with(|r| r.charges.as_mut().unwrap().gather_times = 0),
            "gather_times",
        ),
        (
            try_with(|r| r.charges.as_mut().unwrap().gather_times = 101),
            "gather_times",
        ),
        (
            try_with(|r| r.charges.as_mut().unwrap().least_rare_metal = 0),
            "least_rare_metal",
        ),
        (
            try_with(|r| r.charges.as_mut().unwrap().least_rare_metal = 10_001),
            "least_rare_metal",
        ),
    ] {
        assert!(error.starts_with("charges.json: "), "{error}");
        assert!(error.contains(named), "{error}");
    }
}

/// Crew 4 is hired, eats when it can and waits in the shelter.
fn with_a_hired_crew(change: impl Fn(&mut HiringRules)) -> Sim {
    let mut rules = charge_rules();
    let hiring = content("hiring").replace("\"on\": false,", "");
    let mut hiring: HiringRules = serde_json::from_str(&hiring).unwrap();
    hiring.metal_cost = 1;
    hiring.rare_metal_cost = 0;
    hiring.rare_metal_cost_before_carrying = 0;
    change(&mut hiring);
    rules.hiring = Some(hiring);
    let mut sim = whole_line(rules);
    let events = give(&mut sim, Order::Hiring(HiringOrder::HireCrew));
    assert!(matches!(events[0], EventKind::Hiring(_)), "{events:?}");
    give(&mut sim, Order::ShelterCrew { crew: 4 });
    sim
}

#[test]
fn a_hired_crew_carries_a_charge_like_any_other() {
    let mut sim = with_a_hired_crew(|_| {});
    run_to(&mut sim, SALVAGE_AT);
    assert_eq!(carriers(&sim), [4]);
    let save = sim.save("test", Land::Flat);
    assert_eq!(Sim::load(&save).unwrap().0, sim);
}

#[test]
fn a_crew_that_rests_until_it_eats_leaves_charges_to_the_others() {
    for (rations, takes) in [(1, vec![4]), (0, Vec::new())] {
        // The first calm without food is already too much.
        let mut sim = with_a_hired_crew(|rules| {
            rules.rations_at_start = rations;
            rules.hungry_calms = 0;
        });
        let not_fed = HiringOrder::KeepCrewsFed { on: false };
        give(&mut sim, Order::Hiring(not_fed));
        // It stays outside for the first fall, so it has no charge yet.
        let pad = sim.snapshot().pad;
        give(&mut sim, move_crew(4, pad.x + 2_000, pad.y));
        run_to(&mut sim, CYCLE);
        assert!(carriers(&sim).is_empty());
        let resting = sim.snapshot().crews[3].food == Some(Food::Resting);
        assert_eq!(resting, takes.is_empty());
        if !resting {
            give(&mut sim, Order::ShelterCrew { crew: 4 });
        }
        run_to(&mut sim, CYCLE + SALVAGE_AT);
        assert_eq!(sim.snapshot().crews[3].task, TaskKind::Shelter);
        assert_eq!(carriers(&sim), takes);
    }
}

/// At one percent of 40 metal a second, the first whole piece comes in the third second.
#[test]
fn a_slow_crew_uses_its_charge_only_when_it_gathers() {
    let mut rules = charge_rules();
    rules.salvage.rare_metal_per_size = vec![1000, 900, 800];
    let levels = content("levels").replace("\"on\": false,", "");
    let mut levels: LevelRules = serde_json::from_str(&levels).unwrap();
    levels.goods_discount = None;
    levels.prices[0].metal = 1;
    levels.builder.gather_percent = 1;
    rules.levels = Some(levels);
    let mut sim = whole_line(rules);
    let specialist = Specialist::Builder;
    let events = give(
        &mut sim,
        Order::Levels(LevelOrder::BuyLevel {
            specialist,
            pay: Pay::Metal,
        }),
    );
    assert!(matches!(events[0], EventKind::Levels(_)), "{events:?}");
    give(&mut sim, fetch(4, None));
    run_to(&mut sim, WARNING_AT);
    assert_eq!(carriers(&sim), [4]);
    run_to(&mut sim, SALVAGE_AT);
    let pile = sim.snapshot().piles.last().unwrap().id;
    give(&mut sim, Order::Gather { crew: 4, pile });
    let events = run(&mut sim, 200);
    let step = |wanted: fn(&EventKind) -> bool| {
        events
            .iter()
            .find(|event| wanted(&event.kind))
            .unwrap()
            .step
    };
    let arrived = step(|kind| matches!(kind, EventKind::CrewArrived { crew: 4, .. }));
    let used = step(|kind| matches!(kind, EventKind::Charges(ChargeEvent::ChargeUsed { .. })));
    let gathered = step(|kind| matches!(kind, EventKind::MetalGathered { crew: 4, .. }));
    assert_eq!((used - arrived, gathered - arrived), (30, 30));
}
