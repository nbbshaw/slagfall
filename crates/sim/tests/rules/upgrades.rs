use super::carry::with_carrying;
use super::chains::{DRILL, SHOP, chain_rules, chains, lay, place, rich};
use super::charges::charge_rules;
use super::*;
use crate::fall_loop::content;
use slagfall_sim::{Changes, Land, Upgrade};

/// The parts of the recording, so that tuning the shipped ones changes no test here.
fn recorded_parts() -> serde_json::Value {
    let recording = include_str!("../upgrades.json");
    let mut recording: serde_json::Value = serde_json::from_str(recording).unwrap();
    recording["rules"]["upgrades"].take()
}

/// Every part for nothing.
pub(super) fn free_upgrades(mut rules: Rules) -> Rules {
    let mut upgrades: UpgradeRules = serde_json::from_value(recorded_parts()).unwrap();
    for part in &mut upgrades.parts {
        (part.metal, part.rare_metal) = (0, 0);
    }
    rules.upgrades = Some(upgrades);
    // On the pad, where parts are fitted.
    for crew in &mut rules.crews.start {
        (crew.x, crew.y) = (0, 0);
    }
    rules
}

/// The shipped ones, switched on and for nothing.
pub(super) fn shipped_parts() -> Option<UpgradeRules> {
    let text = content("upgrades").replacen("\"on\": false,", "", 1);
    let mut upgrades: UpgradeRules = serde_json::from_str(&text).unwrap();
    for part in &mut upgrades.parts {
        (part.on, part.metal, part.rare_metal) = (true, 0, 0);
    }
    Some(upgrades)
}

pub(super) fn fit(sim: &mut Sim, upgrade: &str, id: u32) -> Vec<EventKind> {
    let upgrade = upgrade.to_owned();
    give(
        sim,
        Order::Upgrades(UpgradeOrder::FitUpgrade { upgrade, id }),
    )
}

fn refused(reason: RefusedReason) -> Vec<EventKind> {
    vec![EventKind::OrderRefused { reason }]
}

fn fitted(sim: &Sim) -> Vec<(UpgradeTarget, u32, String)> {
    let all = sim.snapshot().upgrades.unwrap().fitted;
    all.into_iter()
        .map(|one| (one.on, one.id, one.upgrade))
        .collect()
}

#[test]
fn upgrades_are_off_in_the_shipped_game() {
    let mut sim = sim(1);
    assert_eq!(sim.snapshot().upgrades, None);
    let state = sim.checksum();
    assert_eq!(
        fit(&mut sim, "padded_suit", 1),
        refused(RefusedReason::SwitchedOff)
    );
    assert_eq!(sim.checksum(), state);
}

#[test]
fn the_first_step_opens_a_choice_that_can_be_changed_but_not_undone() {
    let mut sim = sim_with(1, free_upgrades(rules()));
    let needs_first = refused(RefusedReason::NeedsFirstStep);
    let already = refused(RefusedReason::AlreadyFitted);
    assert_eq!(fit(&mut sim, "plated_suit", 1), needs_first);
    for upgrade in ["padded_suit", "plated_suit", "runner_frame"] {
        assert_ne!(fit(&mut sim, upgrade, 1), needs_first, "{upgrade}");
        assert_eq!(fit(&mut sim, upgrade, 1), already);
        assert_eq!(fitted(&sim), [(UpgradeTarget::Crew, 1, upgrade.to_owned())]);
    }
    assert_eq!(fit(&mut sim, "padded_suit", 1), already);
    // Another crew, and the shield with the same id, start from nothing.
    assert_eq!(fit(&mut sim, "plated_suit", 2), needs_first);
    assert_eq!(fit(&mut sim, "wide_dome", 1), needs_first);
}

#[test]
fn parts_are_fitted_at_the_pad_in_calm_to_something_that_exists() {
    let mut rules = free_upgrades(rules());
    rules.crews.start[1].x = rules.pad.radius + 1;
    let mut sim = sim_with(1, rules);
    for (upgrade, id, reason) in [
        ("horn", 1, RefusedReason::NoSuchUpgrade),
        ("padded_suit", 9, RefusedReason::NoSuchCrew),
        ("tuned_dome", 9, RefusedReason::NoSuchShield),
        ("padded_suit", 2, RefusedReason::NotAtPad),
    ] {
        assert_eq!(fit(&mut sim, upgrade, id), refused(reason), "{upgrade}");
    }
    run(&mut sim, WARNING_AT);
    for upgrade in ["padded_suit", "tuned_dome"] {
        assert_eq!(
            fit(&mut sim, upgrade, 1),
            refused(RefusedReason::NotCalm),
            "{upgrade}"
        );
    }
}

#[test]
fn a_part_must_be_paid_for() {
    let mut rules = free_upgrades(rules());
    let parts = &mut rules.upgrades.as_mut().unwrap().parts;
    parts[0].metal = 1;
    parts[3].rare_metal = 1;
    let mut sim = sim_with(1, rules);
    let state = sim.checksum();
    assert_eq!(
        fit(&mut sim, "tuned_dome", 1),
        refused(RefusedReason::NotEnoughMetal)
    );
    assert_eq!(
        fit(&mut sim, "padded_suit", 1),
        refused(RefusedReason::NotEnoughRareMetal)
    );
    assert_eq!(sim.checksum(), state);

    let pile = sim.snapshot().piles[0].id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    while sim.snapshot().metal == 0 {
        sim.advance();
    }
    let before = sim.snapshot().metal;
    assert!(matches!(
        fit(&mut sim, "tuned_dome", 1)[..],
        [EventKind::Upgrades(UpgradeEvent::UpgradeFitted {
            metal: 1,
            ..
        })]
    ));
    assert_eq!(sim.snapshot().metal, before - 1);
}

#[test]
fn a_crew_that_is_down_gets_no_part_and_paying_for_one_can_free_it() {
    let all_down = |treatment_cost| {
        let mut rules = free_upgrades(rules_where_slag_hits_everything());
        rules.upgrades.as_mut().unwrap().parts[0].rare_metal = 1;
        crews::all_down_with(rules, treatment_cost).0
    };
    let held = all_down(10_000).snapshot().rare_metal;
    assert!(held > 2);

    // After the shield there is exactly enough to treat one crew, and after its part there is not.
    let mut sim = all_down(held - 1);
    assert_eq!(
        fit(&mut sim, "padded_suit", 1),
        refused(RefusedReason::CrewDown)
    );
    let events = give(&mut sim, Order::BuildShield { x: 7, y: 8 });
    assert_eq!(crews::free_returns(&events), 0);
    let events = fit(&mut sim, "tuned_dome", 1);
    assert_eq!(crews::free_returns(&events), 1);
    assert_eq!(sim.snapshot().crews[0].health, 100);
}

/// How far crew 1 gets in 10 seconds, and the health one small piece leaves it.
#[test]
fn a_suit_changes_speed_and_harm() {
    let outcome = |parts: &[&str]| {
        let mut rules = free_upgrades(rules_where_slag_hits_everything());
        rules.shields.radius = 0;
        rules.falls.first_zones = 1;
        rules.falls.first_slag = 1;
        let mut sim = sim_with(1, rules);
        for part in parts {
            fit(&mut sim, part, 1);
        }
        let from = sim.snapshot().crews[0].x;
        give(&mut sim, move_crew(1, 0, 8320));
        run(&mut sim, 100);
        let far = from - sim.snapshot().crews[0].x;
        run(&mut sim, SALVAGE_AT - 100);
        (far, sim.snapshot().crews[0].health)
    };
    assert_eq!(outcome(&[]), (3840, 50));
    assert_eq!(outcome(&["padded_suit"]), (4220, 60));
    assert_eq!(outcome(&["padded_suit", "runner_frame"]), (5760, 50));
    assert_eq!(outcome(&["padded_suit", "plated_suit"]), (3450, 70));
}

/// With the numbers the game ships with: how much slag can hit a healthy crew before it is down.
/// Whoever changes what slag does to crews has to look at the suits as well.
#[test]
fn shipped_suits_let_a_healthy_crew_stand_one_and_two_sizes_more() {
    let text = content("upgrades").replacen("\"on\": false,", "", 1);
    let survives = |parts: &[&str], size: u32| {
        let mut rules = free_upgrades(rules_where_slag_hits_everything());
        let shipped: Rules = fall_loop_rules();
        rules.crews.health = shipped.crews.health;
        rules.crews.damage_per_size = shipped.crews.damage_per_size;
        let mut upgrades: UpgradeRules = serde_json::from_str(&text).unwrap();
        for part in &mut upgrades.parts {
            (part.metal, part.rare_metal) = (0, 0);
        }
        rules.upgrades = Some(upgrades);
        rules.shields.radius = 0;
        rules.falls.first_zones = 1;
        (rules.falls.first_slag, rules.falls.largest_size) = (size, size);
        (rules.falls.extra_zones, rules.falls.extra_slag) = (0, 0);
        let mut sim = sim_with(1, rules);
        for part in parts {
            fit(&mut sim, part, 1);
        }
        give(&mut sim, move_crew(1, 0, 8320));
        run(&mut sim, SALVAGE_AT);
        sim.snapshot().crews[0].health > 0
    };
    for (parts, most) in [
        (&[][..], 1),
        (&["padded_suit"][..], 2),
        (&["padded_suit", "plated_suit"][..], 3),
    ] {
        assert!(survives(parts, most), "{parts:?} against size {most}");
        assert!(!survives(parts, most + 1), "{parts:?} against more");
    }
}

/// It works half as fast again on hot slag.
pub fn add_hot_cutter(rules: &mut Rules) {
    let parts = &mut rules.upgrades.as_mut().unwrap().parts;
    let mut cutter = parts.last().unwrap().clone();
    cutter.name = "hot_cutter".to_owned();
    cutter.changes = slagfall_sim::Changes::Crew {
        speed_percent: 100,
        damage_percent: 100,
        hot_gather_percent: 150,
    };
    parts.push(cutter);
}

/// Slag stays hot for 60 seconds after it lands. Metal is counted whole, and the extra comes in
/// the second second, so that ordering again and again gains nothing.
#[test]
fn a_hot_cutter_gathers_faster_only_while_the_slag_is_hot() {
    let gathered = |part: Option<&str>| {
        let mut rules = free_upgrades(rules());
        rules.falls.first_zones = 1;
        rules.falls.first_slag = 3;
        rules.crews.speed_per_second = MAP_SIZE;
        rules.crews.damage_per_size = 0;
        rules.shields.radius = 0;
        rules.salvage.metal_per_size = 100;
        add_hot_cutter(&mut rules);
        let mut sim = sim_with(1, rules);
        for part in part.iter().flat_map(|part| ["padded_suit", part]) {
            fit(&mut sim, part, 1);
        }
        run(&mut sim, SALVAGE_AT);
        // From the moment of a new order, in each of four seconds.
        let four_seconds = |sim: &mut Sim, pile: u32| {
            give(sim, Order::Gather { crew: 1, pile });
            let mut metal = Vec::new();
            while metal.len() < 4 {
                metal.extend(sim.advance().iter().filter_map(|event| match event.kind {
                    EventKind::MetalGathered {
                        metal, rare_metal, ..
                    } => Some(metal + rare_metal),
                    _ => None,
                }));
            }
            metal
        };
        let piles = sim.snapshot().piles;
        let slag = piles.iter().find(|pile| pile.size == 3).unwrap().id;
        let old = piles.iter().find(|pile| pile.size == 0).unwrap().id;
        let heat = |sim: &Sim| {
            let mut piles = sim.snapshot().piles.into_iter();
            piles.find(|pile| pile.id == slag).unwrap().heat
        };
        let from_old = four_seconds(&mut sim, old);
        let mut by_heat = Vec::new();
        for wanted in [2, 1, 0] {
            while heat(&sim) > wanted {
                sim.advance();
            }
            by_heat.push(four_seconds(&mut sim, slag));
        }
        (from_old, by_heat)
    };
    let usual = vec![1, 1, 1, 1];
    let faster = vec![1, 2, 1, 2];
    for part in [None, Some("plated_suit")] {
        assert_eq!(gathered(part), (usual.clone(), vec![usual.clone(); 3]));
    }
    let (from_old, by_heat) = gathered(Some("hot_cutter"));
    assert_eq!(from_old, usual);
    assert_eq!(by_heat, [faster.clone(), faster, usual]);
}

#[test]
fn a_hot_cutter_never_overfills_a_crew() {
    let mut rules = with_carrying(free_upgrades(rules()));
    rules.carry.as_mut().unwrap().load = 8;
    rules.falls.first_zones = 1;
    rules.falls.first_slag = 3;
    rules.crews.speed_per_second = MAP_SIZE;
    rules.crews.damage_per_size = 0;
    rules.shields.radius = 0;
    rules.salvage.metal_per_size = 100;
    add_hot_cutter(&mut rules);
    let mut sim = sim_with(1, rules);
    fit(&mut sim, "padded_suit", 1);
    fit(&mut sim, "hot_cutter", 1);
    run(&mut sim, SALVAGE_AT);
    let piles = sim.snapshot().piles;
    let pile = piles.iter().find(|pile| pile.size == 3).unwrap().id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    let mut cut = Vec::new();
    while cut.iter().sum::<u32>() < 8 {
        cut.extend(sim.advance().iter().filter_map(|event| match event.kind {
            EventKind::MetalGathered {
                metal, rare_metal, ..
            } => Some(metal + rare_metal),
            _ => None,
        }));
    }
    assert_eq!(cut, [1, 2, 1, 2, 1, 1]);
    assert_eq!(sim.snapshot().crews[0].task, TaskKind::Deliver);
}

#[test]
fn a_new_speed_does_not_count_for_the_way_already_walked() {
    let mut sim = sim_with(1, free_upgrades(rules()));
    give(&mut sim, move_crew(1, 0, 8320));
    run(&mut sim, 10);
    let before = sim.snapshot().crews[0].x;
    fit(&mut sim, "padded_suit", 1);
    assert_eq!(sim.snapshot().crews[0].x, before);
    run(&mut sim, 10);
    assert_eq!(before - sim.snapshot().crews[0].x, 422);
}

#[test]
fn a_dome_changes_reach_and_harm_and_is_set_up_again() {
    // Two pieces of slag of size 1, which the first shield stops wherever they land.
    let outcome = |parts: &[&str]| {
        let mut rules = free_upgrades(rules_with_small_slag(2));
        rules.shields.damage_per_size = 20;
        rules.shields.radius = 10_000;
        let mut sim = sim_with(1, rules);
        for part in parts {
            let step = sim.step();
            let events = fit(&mut sim, part, 1);
            let ready = step + shipped_rules().shields.setup_seconds * STEPS_PER_SECOND;
            assert!(
                matches!(events[..], [EventKind::Upgrades(UpgradeEvent::UpgradeFitted {
                    ready_at_step, ..
                })] if ready_at_step == ready),
                "{events:?}"
            );
            assert_eq!(sim.snapshot().shields[0].ready_at_step, ready);
        }
        run(&mut sim, SALVAGE_AT);
        let shield = sim.snapshot().shields[0].clone();
        (shield.radius, shield.health)
    };
    assert_eq!(outcome(&[]), (10_000, 60));
    assert_eq!(outcome(&["tuned_dome"]), (11_500, 68));
    assert_eq!(outcome(&["tuned_dome", "wide_dome"]), (15_000, 60));
    assert_eq!(outcome(&["tuned_dome", "braced_dome"]), (10_000, 80));
}

/// Each shield protects as far as its own part lets it, and no further.
#[test]
fn only_the_upgraded_shield_reaches_further() {
    let saved = |part: bool| {
        let mut rules = free_upgrades(rules_where_slag_hits_everything());
        rules.pad.health = 10_000;
        rules.shields.radius = 1000;
        rules.shields.health = 10_000;
        rules.shields.start[0].x = 1100;
        let mut sim = sim_with(1, rules);
        if part {
            fit(&mut sim, "tuned_dome", 1);
        }
        let events = kinds(run(&mut sim, SALVAGE_AT));
        let saved = |event: &EventKind| matches!(event, EventKind::PadSaved { shield: 1, .. });
        events.iter().any(saved)
    };
    assert_eq!([false, true].map(saved), [false, true]);
}

/// Two shields side by side, the second with these parts. Says which one each piece of slag of
/// size 1 hit, and whether it held. A hit costs 30 with no part and 15 with a braced dome.
fn hits(health: u32, zones: u32, parts: &[&str]) -> Vec<(u32, bool)> {
    let mut rules = free_upgrades(rules_with_small_slag(zones));
    rules.shields.damage_per_size = 30;
    rules.shields.health = health;
    rules.shields.start = vec![rules.shields.start[0].clone(); 2];
    let mut sim = sim_with(1, rules);
    for part in parts {
        fit(&mut sim, part, 2);
    }
    let events = kinds(run(&mut sim, SALVAGE_AT));
    let hit = |event: &EventKind| match *event {
        EventKind::ShieldHeld { shield, .. } => Some((shield, true)),
        EventKind::ShieldFailed { shield, .. } => Some((shield, false)),
        _ => None,
    };
    events.iter().filter_map(hit).collect()
}

#[test]
fn slag_hits_the_shield_that_has_the_most_left_afterwards() {
    let braced = ["tuned_dome", "braced_dome"];
    assert_eq!(hits(30, 1, &[]), [(1, false)]);
    assert_eq!(hits(30, 1, &braced), [(2, true)]);
    // Left over by a hit on each: 70 or 85, 70 or 70, 40 or 70, and 40 or 55.
    assert_eq!(
        hits(100, 4, &braced),
        [(2, true), (1, true), (2, true), (2, true)]
    );
}

/// Two pieces land beside a shield that reaches the pad only with its part. The first breaks it.
#[test]
fn a_broken_shield_is_blamed_as_far_as_its_own_part_reached() {
    let covers = |part: bool| {
        let mut rules = free_upgrades(rules_with_small_slag(2));
        rules.shields.radius = 1000;
        rules.shields.health = 12;
        rules.shields.blast_damage_per_size = Some(15);
        rules.shields.start[0].x = 1100;
        let mut sim = sim_with(1, rules);
        if part {
            fit(&mut sim, "tuned_dome", 1);
        }
        let events = kinds(run(&mut sim, SALVAGE_AT));
        let cover = |event: &EventKind| match *event {
            EventKind::PadDamaged { cover, shield, .. } => Some((cover, shield)),
            _ => None,
        };
        events.iter().filter_map(cover).collect::<Vec<_>>()
    };
    assert_eq!(covers(false), [(Cover::None, None); 2]);
    assert_eq!(
        covers(true),
        [(Cover::Failed, Some(1)), (Cover::Broken, Some(1))]
    );
}

#[test]
fn the_snapshot_says_what_each_part_does() {
    let mut rules = free_upgrades(rules());
    rules.shields.blast_damage_per_size = Some(15);
    let sim = sim_with(1, rules);
    let UpgradesView {
        parts,
        crew_speed_per_second,
        ..
    } = sim.snapshot().upgrades.unwrap();
    assert_eq!(crew_speed_per_second, 384);
    let first = |on| parts.iter().find(|part| part.on == on).unwrap();
    let dome = first(UpgradeTarget::Shield);
    assert_eq!(
        (dome.radius, dome.speed_per_second, dome.damage_per_size),
        (Some(1177), None, Some(24))
    );
    let suit = first(UpgradeTarget::Crew);
    assert_eq!(
        (suit.radius, suit.speed_per_second, suit.damage_per_size),
        (None, Some(422), Some(40))
    );
    assert_eq!(
        (dome.hot_gather_percent, suit.hot_gather_percent),
        (None, Some(100))
    );
    assert_eq!(
        (dome.blast_damage_per_size, suit.blast_damage_per_size),
        (Some(12), None)
    );
}

#[test]
fn the_shipped_parts_offer_a_first_step_and_then_a_choice() {
    let mut rules = fall_loop_rules();
    let text = content("upgrades").replacen("\"on\": false,", "", 1);
    rules.upgrades = Some(serde_json::from_str(&text).unwrap());
    let parts = sim_with(1, rules).snapshot().upgrades.unwrap().parts;
    let first = |on| parts.iter().find(|part| part.on == on).unwrap();
    // A first step and then parts to choose from, for each.
    for (on, choices) in [(UpgradeTarget::Shield, 2), (UpgradeTarget::Crew, 3)] {
        let first = first(on);
        assert_eq!(first.needs, None);
        let choice = parts
            .iter()
            .filter(|part| part.on == on && part.needs.as_ref() == Some(&first.upgrade));
        assert_eq!(choice.count(), choices);
    }
}

/// Drills, workshops and beacons, with the shipped parts for nothing. Crew 1 is rich.
fn rich_with_works(change: impl FnOnce(&mut Rules)) -> Sim {
    let mut rules = chain_rules();
    let text = content("upgrades").replacen("\"on\": false,", "", 1);
    let mut upgrades: UpgradeRules = serde_json::from_str(&text).unwrap();
    for part in &mut upgrades.parts {
        (part.metal, part.rare_metal) = (0, 0);
    }
    rules.upgrades = Some(upgrades);
    change(&mut rules);
    rich(rules)
}

/// Long enough to build or upgrade either of them.
const BUILT: u32 = 5 * STEPS_PER_SECOND;

fn is_fitted(events: &[EventKind]) -> bool {
    matches!(
        events[0],
        EventKind::Upgrades(UpgradeEvent::UpgradeFitted { .. })
    )
}

#[test]
fn drills_and_workshops_work_faster_with_an_upgrade() {
    let dug_in_half_a_minute = |parts: &[&str]| {
        let mut sim = rich_with_works(|rules| {
            rules.chains.as_mut().unwrap().kinds[0].work.holds = 100;
        });
        give(&mut sim, place("sulphur_drill", DRILL));
        run(&mut sim, BUILT);
        for part in parts {
            assert!(is_fitted(&fit(&mut sim, part, 1)), "{part}");
            run(&mut sim, BUILT);
        }
        let before = chains(&sim).deposits[0].left;
        run(&mut sim, 30 * STEPS_PER_SECOND);
        before - chains(&sim).deposits[0].left
    };
    let usual = dug_in_half_a_minute(&[]);
    assert_eq!(usual, 6);
    assert!((7..=8).contains(&dug_in_half_a_minute(&["tuned_drill"])));
    let twice = dug_in_half_a_minute(&["tuned_drill", "rapid_drill"]);
    assert!((11..=12).contains(&twice), "{twice}");
}

/// Half the sulphur makes as much powder, and what lies in the ground lasts twice as long.
#[test]
fn a_sparing_mill_uses_half_the_sulphur() {
    let made_from_forty = |parts: &[&str]| {
        let mut sim = rich_with_works(|rules| {
            let chains = rules.chains.as_mut().unwrap();
            chains.deposits[0].holds = 40;
            chains.pad.holds = 100;
        });
        give(&mut sim, place("powder_workshop", SHOP));
        run(&mut sim, BUILT);
        for part in parts {
            assert!(is_fitted(&fit(&mut sim, part, 1)), "{part}");
            run(&mut sim, BUILT);
        }
        for order in [place("sulphur_drill", DRILL), lay(2, Some(1)), lay(1, None)] {
            let events = give(&mut sim, order);
            assert!(
                !matches!(events[0], EventKind::OrderRefused { .. }),
                "{events:?}"
            );
        }
        run(&mut sim, 400 * STEPS_PER_SECOND);
        chains(&sim).pad[0].count
    };
    assert_eq!(made_from_forty(&[]), 20);
    assert_eq!(made_from_forty(&["tuned_mill", "twin_mill"]), 20);
    assert_eq!(made_from_forty(&["tuned_mill", "sparing_mill"]), 40);
}

/// The player reads how much powder is left in the ground.
#[test]
fn the_ground_gives_twice_as_much_to_a_sparing_mill() {
    let mut sim = rich_with_works(|rules| rules.charges = charge_rules().charges);
    for order in [
        place("powder_workshop", SHOP),
        place("sulphur_drill", DRILL),
    ] {
        give(&mut sim, order);
    }
    run(&mut sim, BUILT);
    let in_ground = |sim: &Sim| sim.snapshot().charges.unwrap().in_ground;
    let left = |sim: &Sim| chains(sim).deposits[0].left;
    assert_eq!(in_ground(&sim), Some(left(&sim) / 2));
    for part in ["tuned_mill", "sparing_mill"] {
        assert!(is_fitted(&fit(&mut sim, part, 1)), "{part}");
        run(&mut sim, BUILT);
    }
    assert_eq!(in_ground(&sim), Some(left(&sim)));
}

#[test]
fn a_building_is_out_of_use_while_it_is_upgraded_and_keeps_what_it_holds() {
    let mut sim = rich_with_works(|_| {});
    give(&mut sim, place("sulphur_drill", DRILL));
    assert_eq!(
        fit(&mut sim, "tuned_drill", 1),
        refused(RefusedReason::OutOfUse),
        "it is not finished"
    );
    run(&mut sim, BUILT + 20 * STEPS_PER_SECOND);
    let held = chains(&sim).works[0].stocks.clone();
    assert!(held[0].count > 0);
    for (upgrade, id, why) in [
        ("tuned_mill", 1, RefusedReason::NoSuchUpgrade),
        ("tuned_drill", 9, RefusedReason::NoSuchBuilding),
        ("rapid_drill", 1, RefusedReason::NeedsFirstStep),
    ] {
        assert_eq!(fit(&mut sim, upgrade, id), refused(why), "{upgrade}");
    }

    let step = sim.step();
    assert!(is_fitted(&fit(&mut sim, "tuned_drill", 1)));
    assert_eq!(
        sim.snapshot().buildings.unwrap().placed[0].ready_at_step,
        step + BUILT
    );
    let events = kinds(run(&mut sim, BUILT - 1));
    assert_eq!(chains(&sim).works[0].state, WorkState::OutOfUse);
    assert_eq!(chains(&sim).works[0].stocks, held);
    assert!(!events.iter().any(is_ready));
    let events = kinds(run(&mut sim, 1));
    assert!(events.iter().any(is_ready));
    assert_eq!(chains(&sim).works[0].state, WorkState::Working);

    let saved = Sim::load(&sim.save("test", Land::Flat)).unwrap().0;
    assert_eq!(saved.checksum(), sim.checksum());
    let remove = BuildingOrder::RemoveBuilding { building: 1 };
    give(&mut sim, Order::Buildings(remove));
    assert_eq!(fitted(&sim), []);
}

fn is_ready(event: &EventKind) -> bool {
    matches!(
        event,
        EventKind::Buildings(BuildingEvent::BuildingReady { .. })
    )
}

#[test]
fn an_armored_drill_loses_half_as_much_to_slag() {
    let lost = |parts: &[&str]| {
        let mut sim = rich_with_works(|rules| {
            rules.falls = rules_with_small_slag(1).falls;
            rules.falls.blast_radius_per_size = MAP_SIZE;
            rules.shields.start.clear();
        });
        give(&mut sim, place("sulphur_drill", DRILL));
        run(&mut sim, BUILT);
        for part in parts {
            assert!(is_fitted(&fit(&mut sim, part, 1)), "{part}");
            run(&mut sim, BUILT);
        }
        while sim.snapshot().phase != Phase::Salvage {
            sim.advance();
        }
        let building = sim.snapshot().buildings.unwrap().placed[0].clone();
        building.max_health - building.health
    };
    let usual = lost(&["tuned_drill"]);
    assert!(usual > 0);
    assert_eq!(usual, lost(&[]));
    assert_eq!(2 * lost(&["tuned_drill", "armored_drill"]), usual);
}

/// The magnet as it was first made: a workshop sells it, and it also lets a beacon hold more.
fn sold_at_a_workshop(rules: &mut Rules) {
    rules.beacon.as_mut().unwrap().reach = 1500;
    let parts = &mut rules.upgrades.as_mut().unwrap().parts;
    let magnet = parts.iter_mut().find(|part| part.name == "magnet_beacon");
    magnet.unwrap().changes = Changes::Beacon {
        bought_at: Some("powder_workshop".into()),
        reach_percent: 150,
        extra_hold: 1,
    };
}

#[test]
fn a_magnet_is_bought_once_at_the_outpost() {
    let mut sim = rich_with_works(|_| {});
    let beacon = |sim: &Sim| {
        let now = sim.snapshot().beacon.unwrap();
        assert_eq!(now.reach, sim.beacon_spot(8320, 8320).unwrap().reach);
        (now.reach, now.hold)
    };
    assert_eq!(beacon(&sim), (1000, 3));
    let refusal = refused(RefusedReason::NoSuchBuilding);
    assert_eq!(fit(&mut sim, "magnet_beacon", 1), refusal);
    let parts = sim.snapshot().upgrades.unwrap().parts;
    let part = parts.iter().find(|part| part.on == UpgradeTarget::Beacon);
    let part = part.unwrap();
    assert_eq!((part.reach, part.hold), (Some(1500), Some(3)));
    assert_eq!(part.kind, None);
    let pad = sim.snapshot().pad;
    let events = fit(&mut sim, "magnet_beacon", 0);
    assert!(matches!(
        events[0],
        EventKind::Upgrades(UpgradeEvent::UpgradeFitted { id: 0, x, y, .. }) if (x, y) == (pad.x, pad.y)
    ));
    assert_eq!(beacon(&sim), (1500, 3));
    assert_eq!(
        fit(&mut sim, "magnet_beacon", 0),
        refused(RefusedReason::AlreadyFitted)
    );
    let saved = Sim::load(&sim.save("test", Land::Flat)).unwrap().0;
    assert_eq!(saved.checksum(), sim.checksum());
    while sim.snapshot().phase != Phase::Warning {
        sim.advance();
    }
    assert_eq!(beacon(&sim), (1500, 3));
}

#[test]
fn a_magnet_from_a_workshop_helps_every_beacon() {
    let mut sim = rich_with_works(sold_at_a_workshop);
    give(&mut sim, place("powder_workshop", SHOP));
    run(&mut sim, BUILT);
    let beacon = |sim: &Sim| {
        let preview = sim.beacon_spot(8320, 8320).unwrap().reach;
        let now = sim.snapshot().beacon.unwrap();
        assert_eq!(now.reach, preview);
        (preview, now.hold)
    };
    assert_eq!(beacon(&sim), (1500, 3));
    assert!(is_fitted(&fit(&mut sim, "magnet_beacon", 1)));
    assert_eq!(beacon(&sim), (2250, 4));
    assert_eq!(
        fitted(&sim),
        [(UpgradeTarget::Beacon, 0, "magnet_beacon".to_owned())]
    );
    assert_eq!(chains(&sim).works[0].state, WorkState::Stopped);
    give(&mut sim, place("powder_workshop", (SHOP.0, SHOP.1 + 1024)));
    run(&mut sim, BUILT);
    assert_eq!(
        fit(&mut sim, "magnet_beacon", 2),
        refused(RefusedReason::AlreadyFitted)
    );
    for building in [1, 2] {
        let remove = BuildingOrder::RemoveBuilding { building };
        give(&mut sim, Order::Buildings(remove));
    }
    assert_eq!(beacon(&sim), (2250, 4));
    let saved = Sim::load(&sim.save("test", Land::Flat)).unwrap().0;
    assert_eq!(saved.checksum(), sim.checksum());
}

/// Four small pieces near the beacon: one more is called with the magnet.
#[test]
fn a_beacon_with_a_magnet_calls_more_slag() {
    let called = |magnet: bool| {
        let mut sim = rich_with_works(|rules| {
            sold_at_a_workshop(rules);
            (rules.falls.first_zones, rules.falls.first_slag) = (20, 20);
        });
        give(&mut sim, place("powder_workshop", SHOP));
        run(&mut sim, BUILT);
        if magnet {
            assert!(is_fitted(&fit(&mut sim, "magnet_beacon", 1)));
        }
        while sim.snapshot().phase != Phase::Warning {
            sim.advance();
        }
        sim.beacon_spot(8320, 8320).unwrap().call.size
    };
    assert_eq!((called(false), called(true)), (3, 4));
}

#[test]
fn parts_for_buildings_are_offered_only_with_the_building() {
    let offered = |change: fn(&mut Rules)| {
        let sim = rich_with_works(change);
        let parts = sim.snapshot().upgrades.unwrap().parts;
        let on = |on| parts.iter().filter(|part| part.on == on).count();
        (on(UpgradeTarget::Building), on(UpgradeTarget::Beacon))
    };
    assert_eq!(offered(|_| {}), (6, 1));
    assert_eq!(offered(|rules| rules.beacon = None), (6, 0));
    let switch_off = |rules: &mut Rules| {
        let parts = &mut rules.upgrades.as_mut().unwrap().parts;
        parts.iter_mut().for_each(|part| part.on = false);
    };
    assert_eq!(offered(switch_off), (0, 0));
    // The outpost sells the magnet, so it needs no workshop.
    assert_eq!(offered(|rules| rules.chains = None), (0, 1));
    let at_a_workshop = |rules: &mut Rules| {
        sold_at_a_workshop(rules);
        rules.chains = None;
    };
    assert_eq!(offered(at_a_workshop), (0, 0));

    let mut rules = chain_rules();
    rules.upgrades = Some(
        serde_json::from_value(serde_json::json!({"parts": [{
            "name": "horn", "metal": 1, "rare_metal": 0,
            "changes": {"building": {"kind": "shed", "work_percent": 1, "damage_percent": 1}}
        }]}))
        .unwrap(),
    );
    let error = Sim::new(1, rules, Region::flat()).unwrap_err();
    assert!(error.contains("horn is for shed"), "{error}");
}

#[test]
fn parts_for_guns_and_fighters_need_them() {
    let offered = |rules: Rules| {
        let parts = sim_with(1, rules).snapshot().upgrades.unwrap().parts;
        let fighters = parts
            .iter()
            .filter(|part| part.on == UpgradeTarget::Fighter);
        let guns = (parts.iter()).filter(|part| part.kind.as_deref() == Some("ground_gun"));
        (guns.count(), fighters.count())
    };
    let with = |mut rules: Rules| {
        rules.upgrades = shipped_parts();
        rules
    };
    assert_eq!(offered(with(rules())), (0, 0));
    assert_eq!(offered(with(guns::rules_with_guns())), (3, 0));
    assert_eq!(offered(with(fighters::rules_with_fighters())), (0, 3));

    // Without guns nothing says that a building is none.
    let mut shed = with(buildings::with_buildings(rules()));
    let kind = shed.buildings.as_ref().unwrap().kinds[0].name.clone();
    for part in &mut shed.upgrades.as_mut().unwrap().parts {
        if let Changes::Gun { kind: of, .. } = &mut part.changes {
            of.clone_from(&kind);
        }
    }
    let parts = sim_with(1, shed).snapshot().upgrades.unwrap().parts;
    assert!(parts.iter().all(|part| part.kind.as_ref() != Some(&kind)));

    let mut other = with(guns::rules_with_guns());
    let gun = &mut other.guns.as_mut().unwrap().guns[0];
    gun.building.name = "slingshot".into();
    let error = Sim::new(1, other, Region::flat()).unwrap_err();
    assert!(
        error.contains("heavy_barrel is for ground_gun, which guns.json"),
        "{error}"
    );
}

#[test]
fn parts_that_are_off_change_no_run() {
    let mut rules = rules();
    rules.upgrades = shipped_parts();
    rules.upgrades.as_mut().unwrap().parts[1].on = false;
    let sim = sim_with(1, rules.clone());
    let plays_by = |change: fn(&mut Vec<Upgrade>)| {
        let mut other = rules.clone();
        change(&mut other.upgrades.as_mut().unwrap().parts);
        sim.plays_by(&other)
    };
    assert!(plays_by(|_| {}));
    assert!(plays_by(|parts| parts[1].metal += 1));
    assert!(plays_by(|parts| drop(parts.remove(1))));
    assert!(!plays_by(|parts| parts[1].on = true));
    assert!(!plays_by(|parts| parts[0].on = false));
    assert!(!plays_by(|parts| parts[0].metal += 1));
}

#[test]
fn shares_of_guns_and_fighters_are_in_range() {
    for (part, share, lowest) in [
        ("gun", "shot_percent", 1),
        ("gun", "reach_percent", 1),
        ("gun", "health_percent", 100),
        ("fighter", "reach_percent", 1),
        ("fighter", "health_percent", 100),
    ] {
        let read = |number: i32| {
            Rules::from_files(|name| match name {
                "upgrades" => {
                    let mut file: serde_json::Value = serde_json::from_str(&content(name)).unwrap();
                    let parts = file["parts"].as_array_mut().unwrap();
                    let mut changes = parts
                        .iter_mut()
                        .filter_map(|one| one["changes"].get_mut(part));
                    let found = changes.next().unwrap();
                    found[share] = number.into();
                    file["on"] = true.into();
                    file.to_string()
                }
                _ => content(name),
            })
        };
        for right in [lowest, 1000] {
            assert_eq!(read(right).err(), None, "{part} {share}");
        }
        for wrong in [lowest - 1, 1001] {
            let error = read(wrong).unwrap_err();
            assert!(error.contains(share), "{error}");
        }
    }
}

#[test]
fn parts_that_make_no_sense_are_refused() {
    for (from, to, named) in [
        ("\"tuned_dome\"", "\"Tuned dome\"", "small letters"),
        ("\"wide_dome\"", "\"tuned_dome\"", "given twice"),
        ("\"needs\":\"tuned_dome\"", "\"needs\":\"horn\"", "horn"),
        (
            "\"needs\":\"tuned_dome\"",
            "\"needs\":\"padded_suit\"",
            "padded_suit",
        ),
        (
            "\"radius_percent\":115",
            "\"radius_percent\":0",
            "radius_percent",
        ),
        (
            "\"damage_percent\":80",
            "\"damage_percent\":1001",
            "damage_percent",
        ),
        (
            "\"speed_percent\":110",
            "\"speed_percent\":110,\"hot_gather_percent\":99",
            "hot_gather_percent",
        ),
        ("\"shield\"", "\"ship\"", "ship"),
    ] {
        let error = Rules::from_files(|name| match name {
            "upgrades" => {
                let text = recorded_parts().to_string();
                assert!(text.contains(from), "{from} in {text}");
                text.replacen('{', "{\"on\":true,", 1).replacen(from, to, 1)
            }
            _ => content(name),
        })
        .unwrap_err();
        assert!(error.starts_with("upgrades.json: "), "{error}");
        assert!(error.contains(named), "{error}");
    }
}
