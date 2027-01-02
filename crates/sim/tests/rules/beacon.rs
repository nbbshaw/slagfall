use std::collections::{BTreeMap, BTreeSet};

use slagfall_sim::{
    BeaconCall, BeaconEvent, BeaconOrder, BeaconRules, Land, Snapshot, StandingBeacon, ZoneView,
};

use super::upgrades::{fit, free_upgrades};
use super::*;

const COST: u32 = 40;
const HOLD: u32 = 5;

pub fn rules_with_beacon() -> Rules {
    let mut rules = rules();
    rules.beacon = Some(BeaconRules {
        metal_cost: COST,
        reach: 1500,
        hold: HOLD,
    });
    // Metal close to every crew, so that it can pay.
    rules.salvage.old_piles = 100;
    // Nothing ends a run early.
    rules.pad.health = 10_000;
    rules
}

fn place((x, y): (i32, i32)) -> Order {
    Order::Beacon(BeaconOrder::PlaceBeacon { x, y })
}

fn squared((x, y): (i32, i32), (to_x, to_y): (i32, i32)) -> i64 {
    i64::from(x - to_x).pow(2) + i64::from(y - to_y).pow(2)
}

/// In the warning of the first fall, with enough metal for a beacon and no shield at the pad.
pub fn warned(seed: u64, rules: Rules) -> Sim {
    warned_with(seed, rules, None)
}

/// The same, with a second step fitted to the shield, for nothing.
fn warned_with(seed: u64, rules: Rules, part: Option<&str>) -> Sim {
    let mut sim = sim_with(seed, rules);
    if let Some(part) = part {
        fit(&mut sim, "tuned_dome", 1);
        fit(&mut sim, part, 1);
    }
    for crew in sim.snapshot().crews {
        let far = |pile: &slagfall_sim::PileView| squared((pile.x, pile.y), (crew.x, crew.y));
        let pile = sim.snapshot().piles.into_iter().min_by_key(far).unwrap().id;
        give(
            &mut sim,
            Order::Gather {
                crew: crew.id,
                pile,
            },
        );
    }
    let shield = Order::MoveShield {
        shield: 1,
        x: 0,
        y: 0,
    };
    give(&mut sim, shield);
    run(&mut sim, WARNING_AT);
    assert!(sim.snapshot().metal >= COST);
    sim
}

fn zone_at(now: &Snapshot, index: usize) -> (i32, i32) {
    (now.zones[index].x, now.zones[index].y)
}

fn standing(sim: &Sim) -> Option<StandingBeacon> {
    sim.snapshot().beacon.unwrap().standing
}

/// The rule as `FORMATS.md` gives it to players, worked out apart from the simulation.
fn should_take(zones: &[ZoneView], at: (i32, i32)) -> Vec<u32> {
    let far = |zone: &ZoneView| squared((zone.x, zone.y), at);
    let mut near: Vec<&ZoneView> = zones
        .iter()
        .filter(|zone| far(zone) <= 1500 * 1500)
        .collect();
    near.sort_by_key(|zone| (far(zone), zone.zone));
    let (mut size, mut takes) = (0, Vec::new());
    for zone in near {
        if size + zone.likely_size <= HOLD {
            size += zone.likely_size;
            takes.push(zone.zone);
        }
    }
    takes
}

/// Where each piece came down, by zone.
fn landings(events: &[EventKind]) -> Vec<(u32, i32, i32, u32)> {
    let landing = |event: &EventKind| match *event {
        EventKind::SlagLanded {
            zone, x, y, size, ..
        }
        | EventKind::ShieldHeld {
            zone, x, y, size, ..
        } => Some((zone, x, y, size)),
        _ => None,
    };
    events.iter().filter_map(landing).collect()
}

/// What really comes down in the first fall if nothing is called: the size, by zone.
fn real_sizes(sim: &Sim) -> BTreeMap<u32, u32> {
    let events = kinds(run(&mut sim.clone(), SALVAGE_AT - WARNING_AT));
    let landings = landings(&events).into_iter();
    landings.map(|(zone, .., size)| (zone, size)).collect()
}

#[test]
fn all_it_calls_lands_at_the_beacon_as_one_piece_and_nothing_is_lost() {
    let (mut most, mut heavier, mut as_heavy_as_it_can_be) = (0, 0, 0);
    for seed in 0..60 {
        let mut sim = warned(seed, rules_with_beacon());
        let before = sim.snapshot();
        let real = real_sizes(&sim);
        let at = zone_at(&before, 0);
        let (x, y) = at;
        let spot = sim.beacon_spot(x, y).unwrap();
        let call = spot.call.clone();

        // The preview is right about the forecast.
        let takes = should_take(&before.zones, at);
        assert_eq!(call.takes, takes);
        let taken = before
            .zones
            .iter()
            .filter(|zone| takes.contains(&zone.zone));
        assert_eq!(call.size, taken.map(|zone| zone.likely_size).sum::<u32>());
        assert_eq!(call.blast_radius, call.size as i32 * 512);
        assert_eq!(call.largest_blast_radius, call.largest_size as i32 * 512);
        assert_eq!((spot.metal, spot.refused), (COST, None));

        // It allows for all that can come, and the beacon says the same once it stands.
        let size: u32 = takes.iter().map(|zone| real[zone]).sum();
        assert!((1..=call.largest_size).contains(&size), "seed {seed}");
        most = most.max(size);
        heavier += u32::from(size > call.size);
        as_heavy_as_it_can_be += u32::from(size > call.size && size == call.largest_size);
        give(&mut sim, place(at));
        assert_eq!(
            standing(&sim),
            Some(StandingBeacon {
                reach: spot.reach,
                x,
                y,
                call: call.clone()
            })
        );

        // As the fall begins, all of it becomes one zone that shows its real size.
        run(&mut sim, FALL_AT - WARNING_AT - 1);
        let (zone, blast_radius) = (takes[0], size as i32 * 512);
        let answered = BeaconEvent::BeaconAnswered {
            x,
            y,
            zone,
            zones: takes.clone(),
            size,
            blast_radius,
        };
        assert_eq!(
            kinds(sim.advance()).last(),
            Some(&EventKind::Beacon(answered)),
            "seed {seed}"
        );
        let falling = sim.snapshot();
        assert_eq!(falling.zones.len(), before.zones.len() + 1 - takes.len());
        let one = ZoneView {
            zone,
            x,
            y,
            radius: 0,
            likely_size: size,
            blast_radius,
            size_unknown: false,
            drifts_to: None,
            rough: false,
            by_mast: None,
            by_check: None,
            lands_at_step: None,
        };
        assert!(falling.zones.contains(&one), "{falling:?}");
        let now = standing(&sim).unwrap().call;
        assert_eq!(
            (now.takes, now.size, now.largest_size),
            (takes.clone(), size, size)
        );

        // Everything else comes down as if there were no beacon.
        let events = kinds(run(&mut sim, SALVAGE_AT - FALL_AT));
        let destroyed = EventKind::Beacon(BeaconEvent::BeaconDestroyed { x, y, zone });
        let index = events.iter().position(|event| *event == destroyed).unwrap();
        assert_eq!(
            landings(&events[index + 1..])[0],
            (zone, x, y, size),
            "seed {seed}"
        );
        let mut landed = BTreeMap::new();
        for (zone, .., size) in landings(&events) {
            assert_eq!(
                landed.insert(zone, size),
                None,
                "seed {seed}: it landed twice"
            );
        }
        assert_eq!(
            landed.values().sum::<u32>(),
            real.values().sum::<u32>(),
            "seed {seed}"
        );
        assert_eq!(landed.remove(&zone), Some(size));
        assert!(
            landed.iter().all(|(zone, size)| real[zone] == *size),
            "seed {seed}"
        );

        // Used up, so the next one must be paid for.
        assert_eq!(standing(&sim), None);
        assert_eq!(sim.beacon_spot(x, y).unwrap().metal, COST);
    }
    assert!(
        most > HOLD && heavier > 0 && as_heavy_as_it_can_be > 0,
        "{most} {heavier} {as_heavy_as_it_can_be}"
    );
}

/// The preview must not tell the player what really comes. So two forecasts that look the same
/// must give the same preview.
#[test]
fn the_preview_gives_nothing_away() {
    for seed in 0..20 {
        let expected = |surprise_percent| {
            let mut rules = rules_with_beacon();
            rules.falls.surprise_percent = surprise_percent;
            let sim = warned(seed, rules);
            let now = sim.snapshot();
            let (x, y) = zone_at(&now, 0);
            (real_sizes(&sim), sim.beacon_spot(x, y).unwrap().call)
        };
        let (rare, common) = (expected(1), expected(100));
        if rare.1.takes == common.1.takes && rare.1.size == common.1.size {
            assert_eq!(rare.1.largest_size, common.1.largest_size, "seed {seed}");
        }
        let certain = expected(0).1;
        assert_eq!(certain.size, certain.largest_size);
    }
}

/// With one piece whose size is certain, the warning is exactly right.
#[test]
fn it_warns_when_the_slag_would_get_through_to_the_pad() {
    let mut seen = BTreeSet::new();
    let mut by_part: BTreeMap<_, Vec<bool>> = BTreeMap::new();
    for part in [None, Some("wide_dome"), Some("braced_dome")] {
        for blast_damage in [None, Some(15), Some(40)] {
            for size in 1..=3 {
                let mut rules = free_upgrades(rules_with_beacon());
                rules.falls.first_zones = 1;
                rules.falls.first_slag = size;
                rules.falls.surprise_percent = 0;
                rules.beacon.as_mut().unwrap().reach = MAP_SIZE;
                // Less than size 3 takes from a plain shield, and more than from a braced one.
                rules.shields.health = 80;
                rules.shields.blast_damage_per_size = blast_damage;
                let ready = warned_with(1, rules, part);
                let pad = ready.snapshot().pad;
                // On the pad, at the edge of a shield there, beyond it, and out of reach.
                for beacon in [0, 900, 1200, 2000, 5000] {
                    for shield in [None, Some(0), Some(700), Some(-700)] {
                        let what = format!("{part:?} {blast_damage:?} {size} {beacon} {shield:?}");
                        let mut sim = ready.clone();
                        if let Some(offset) = shield {
                            let (x, y) = (pad.x + offset, pad.y);
                            give(&mut sim, Order::MoveShield { shield: 1, x, y });
                        }
                        let spot = sim.beacon_spot(pad.x + beacon, pad.y).unwrap();
                        let warned = spot.call.would_hurt_pad;
                        give(&mut sim, place((pad.x + beacon, pad.y)));
                        let events = kinds(run(&mut sim, SALVAGE_AT - WARNING_AT));
                        let hurt = events
                            .iter()
                            .any(|event| matches!(event, EventKind::PadDamaged { .. }));
                        assert_eq!(warned, hurt, "{what}");
                        seen.insert((shield.is_some(), hurt));
                        by_part.entry(part).or_default().push(hurt);
                    }
                }
            }
        }
    }
    assert_eq!(seen.len(), 4, "{seen:?}");
    let answers: BTreeSet<_> = by_part.values().collect();
    assert_eq!(answers.len(), 3, "each part must matter somewhere");
}

/// Both shields have the same health, but only the one with the brace holds, against slag that
/// lands on them and against a blast from beside them.
#[test]
fn it_counts_on_the_shield_that_has_the_most_left() {
    let mut rules = free_upgrades(rules_with_beacon());
    rules.falls.first_zones = 1;
    rules.falls.first_slag = 1;
    rules.falls.surprise_percent = 0;
    let beacon = rules.beacon.as_mut().unwrap();
    (beacon.reach, beacon.metal_cost) = (MAP_SIZE, 1);
    rules.crews.speed_per_second = MAP_SIZE;
    rules.shields.start.truncate(1);
    rules.shields.start.push(rules.shields.start[0].clone());
    rules.shields.health = rules.shields.damage_per_size;
    rules.shields.blast_damage_per_size = Some(rules.shields.damage_per_size);
    let pad = sim_with(1, rules.clone()).snapshot().pad;
    let hurts_pad = |braced: bool, beside: i32| {
        let mut sim = sim_with(1, rules.clone());
        for part in ["tuned_dome", "braced_dome"].iter().filter(|_| braced) {
            fit(&mut sim, part, 2);
        }
        give(&mut sim, Order::Gather { crew: 1, pile: 1 });
        run(&mut sim, WARNING_AT);
        let spot = sim.beacon_spot(pad.x + beside, pad.y).unwrap();
        give(&mut sim, place((pad.x + beside, pad.y)));
        let events = kinds(run(&mut sim, SALVAGE_AT - WARNING_AT));
        let hurt = |event: &EventKind| matches!(event, EventKind::PadDamaged { .. });
        assert_eq!(spot.call.would_hurt_pad, events.iter().any(hurt));
        spot.call.would_hurt_pad
    };
    for beside in [0, 1100] {
        assert!(hurts_pad(false, beside), "{beside}");
        assert!(!hurts_pad(true, beside), "{beside}");
    }
}

#[test]
fn a_second_order_moves_it_free() {
    let mut sim = warned(1, rules_with_beacon());
    let metal = sim.snapshot().metal;
    for ((x, y), metal_paid) in [((100, 100), COST), ((200, 300), 0), ((200, 300), 0)] {
        assert_eq!(sim.beacon_spot(x, y).unwrap().metal, metal_paid);
        let placed = BeaconEvent::BeaconPlaced { x, y, metal_paid };
        assert_eq!(give(&mut sim, place((x, y))), [EventKind::Beacon(placed)]);
        assert_eq!(sim.snapshot().metal, metal - COST);
        let beacon = standing(&sim).unwrap();
        assert_eq!((beacon.x, beacon.y), (x, y));
    }
}

/// Slag only moves between pieces, so a piece can only grow if one that was not called shrinks.
#[test]
fn the_largest_size_counts_only_slag_that_can_still_come_from_elsewhere() {
    let mut held_back = 0;
    for seed in 0..60 {
        let mut rules = rules_with_beacon();
        let largest = rules.falls.largest_size;
        let beacon = rules.beacon.as_mut().unwrap();
        (beacon.reach, beacon.hold) = (MAP_SIZE, 7);
        let sim = warned(seed, rules);
        let now = sim.snapshot();
        for index in 0..now.zones.len() {
            let (x, y) = zone_at(&now, index);
            let call = sim.beacon_spot(x, y).unwrap().call;
            let (called, left): (Vec<&ZoneView>, Vec<&ZoneView>) = now
                .zones
                .iter()
                .partition(|zone| call.takes.contains(&zone.zone));
            let grow = called.iter().filter(|zone| zone.likely_size < largest);
            let shrink = left.iter().filter(|zone| zone.likely_size > 1);
            let (grow, shrink) = (grow.count(), shrink.count());
            assert_eq!(call.largest_size, call.size + grow.min(shrink) as u32);
            held_back += u32::from(shrink < grow);
        }
    }
    assert!(held_back > 0);
}

#[test]
fn of_two_zones_as_near_as_each_other_the_lower_number_goes_first() {
    let mut ties = 0;
    for seed in 0..60 {
        let sim = warned(seed, rules_with_beacon());
        let zones = sim.snapshot().zones;
        for (index, one) in zones.iter().enumerate() {
            for other in &zones[index + 1..] {
                // Places on the line where both are as far away.
                let (dx, dy) = (other.x - one.x, other.y - one.y);
                let (middle_x, middle_y) = ((one.x + other.x) / 2, (one.y + other.y) / 2);
                let near = (-700..=700).filter(|_| dy != 0);
                let spots = near.map(|step| (middle_x + step, middle_y - step * dx / dy));
                let tie = spots
                    .filter(|&(x, y)| (0..MAP_SIZE).contains(&x) && (0..MAP_SIZE).contains(&y))
                    .find(|&at| {
                        let far = squared((one.x, one.y), at);
                        far == squared((other.x, other.y), at) && far <= 1500 * 1500
                    });
                let Some(at) = tie else { continue };
                let takes = sim.beacon_spot(at.0, at.1).unwrap().call.takes;
                assert_eq!(takes, should_take(&zones, at));
                let place = |zone| takes.iter().position(|taken| *taken == zone);
                if let (Some(first), Some(second)) = (place(one.zone), place(other.zone)) {
                    assert!((one.zone < other.zone) == (first < second));
                    ties += 1;
                }
            }
        }
    }
    assert!(ties > 0);
}

#[test]
fn a_beacon_that_calls_nothing_stays_for_the_next_fall() {
    let mut rules = rules_with_beacon();
    rules.beacon.as_mut().unwrap().reach = 1;
    let mut sim = warned(1, rules);
    let count = sim.snapshot().zones.len();
    give(&mut sim, place((0, 0)));
    let events = kinds(run(&mut sim, SALVAGE_AT - WARNING_AT));
    let unanswered = EventKind::Beacon(BeaconEvent::BeaconUnanswered { x: 0, y: 0 });
    assert_eq!(
        events.iter().filter(|event| **event == unanswered).count(),
        1
    );
    assert_eq!(landings(&events).len(), count);
    let beacon = standing(&sim).unwrap();
    assert_eq!((beacon.x, beacon.y), (0, 0));

    let events = kinds(run(&mut sim, CYCLE));
    assert!(
        events.contains(&unanswered),
        "it must call again in the next fall"
    );
}

#[test]
fn it_can_be_placed_in_calm_before_there_is_a_forecast() {
    let mut rules = rules_with_beacon();
    rules.beacon.as_mut().unwrap().reach = MAP_SIZE;
    let mut sim = sim_with(1, rules);
    let pile = sim.snapshot().piles[0].clone();
    give(
        &mut sim,
        Order::Gather {
            crew: 1,
            pile: pile.id,
        },
    );
    run(&mut sim, WARNING_AT - 1);
    let nothing = BeaconCall::default();
    assert_eq!(sim.beacon_spot(0, 0).unwrap().call, nothing);
    give(&mut sim, place((0, 0)));
    assert_eq!(standing(&sim).unwrap().call, nothing);
    sim.advance();
    assert!(!standing(&sim).unwrap().call.takes.is_empty());
}

#[test]
fn it_is_refused_when_it_cannot_be_placed() {
    let refused = |sim: &mut Sim, at: (i32, i32), reason| {
        let before = sim.checksum();
        assert_eq!(give(sim, place(at)), [EventKind::OrderRefused { reason }]);
        assert_eq!(sim.checksum(), before);
        if let Some(spot) = sim.beacon_spot(at.0, at.1) {
            assert_eq!(spot.refused, Some(reason));
        }
    };
    let mut without = rules();
    without.beacon = None;
    let mut off = sim_with(1, without);
    refused(&mut off, (0, 0), RefusedReason::SwitchedOff);
    assert_eq!(off.beacon_spot(0, 0), None);
    assert_eq!(off.snapshot().beacon, None);

    let mut poor = sim_with(1, rules_with_beacon());
    refused(&mut poor, (0, 0), RefusedReason::NotEnoughMetal);
    refused(&mut poor, (-1, 0), RefusedReason::OutsideMap);
    refused(&mut poor, (i32::MIN, i32::MAX), RefusedReason::OutsideMap);

    let mut late = warned(1, rules_with_beacon());
    let at = zone_at(&late.snapshot(), 0);
    give(&mut late, place(at));
    run(&mut late, FALL_AT - WARNING_AT);
    refused(&mut late, (0, 0), RefusedReason::TooLate);
    run(&mut late, SALVAGE_AT - FALL_AT);
    refused(&mut late, (0, 0), RefusedReason::TooLate);

    let mut fragile = rules_where_slag_hits_everything();
    fragile.beacon = rules_with_beacon().beacon;
    fragile.shields.start.clear();
    fragile.pad.health = 1;
    let mut over = sim_with(1, fragile);
    run(&mut over, SALVAGE_AT);
    assert_eq!(over.outcome(), Some(Outcome::PadLost));
    refused(&mut over, (0, 0), RefusedReason::RunOver);
}

/// The blast and the metal of one large piece, not of the pieces it was made of.
#[test]
fn a_shield_and_the_ground_meet_one_large_piece() {
    let mut rules = rules_with_beacon();
    rules.falls.surprise_percent = 0;
    let mut sim = warned(0, rules.clone());
    let (at, size) = (0..30)
        .find_map(|seed| {
            sim = warned(seed, rules.clone());
            let now = sim.snapshot();
            let at = (0..now.zones.len()).map(|index| zone_at(&now, index));
            at.map(|at| (at, sim.beacon_spot(at.0, at.1).unwrap().call.size))
                .find(|(_, size)| *size == HOLD)
        })
        .expect("some beacon can call as much as it holds");
    let mut shielded = sim.clone();
    give(
        &mut shielded,
        Order::MoveShield {
            shield: 1,
            x: at.0,
            y: at.1,
        },
    );

    give(&mut sim, place(at));
    let last = sim.snapshot().piles.last().unwrap().id;
    let events = kinds(run(&mut sim, SALVAGE_AT - WARNING_AT));
    let of =
        |event: &&EventKind| matches!(event, EventKind::SlagLanded { size, .. } if *size == HOLD);
    let Some(EventKind::SlagLanded { pile, .. }) = events.iter().find(of) else {
        panic!("{events:?}");
    };
    assert!(*pile > last);
    let pile = sim
        .snapshot()
        .piles
        .into_iter()
        .find(|other| other.id == *pile)
        .unwrap();
    assert_eq!((pile.size, pile.metal), (size, size * 10));

    // 5 times 30 is more than a whole shield has.
    give(&mut shielded, place(at));
    let events = kinds(run(&mut shielded, SALVAGE_AT - WARNING_AT));
    let broke =
        |event: &EventKind| matches!(event, EventKind::ShieldFailed { size, .. } if *size == HOLD);
    assert!(events.iter().any(broke), "{events:?}");
}

#[test]
fn a_run_with_a_beacon_goes_on_the_same_after_loading() {
    let mut sim = warned(1, rules_with_beacon());
    let reload = |sim: &Sim| Sim::load(&sim.save("test", Land::Flat)).unwrap().0;
    let at = zone_at(&sim.snapshot(), 0);
    give(&mut sim, place(at));
    // Standing, calling, landed and gone.
    while sim.step() < SALVAGE_AT + 10 {
        assert_eq!(reload(&sim), sim, "step {}", sim.step());
        sim.advance();
    }
}

/// Two pieces can come down on the same step. If the first ends the run, the second never lands,
/// and the beacon that called it is still there.
#[test]
fn a_run_that_ends_before_the_beacon_is_hit_can_be_saved() {
    let mut left_standing = 0;
    for seed in 0..200 {
        let mut rules = rules_where_slag_hits_everything();
        rules.beacon = rules_with_beacon().beacon;
        rules.salvage.old_piles = 100;
        rules.pad.health = 1;
        rules.phases.fall_seconds = 1;
        let mut sim = warned(seed, rules);
        let now = sim.snapshot();
        give(
            &mut sim,
            place(zone_at(&now, seed as usize % now.zones.len())),
        );
        run(&mut sim, FALL_AT - WARNING_AT);
        let falling = standing(&sim).unwrap();
        while sim.outcome().is_none() {
            sim.advance();
        }
        // It still says what it called, although that slag is gone.
        if let Some(beacon) = standing(&sim) {
            left_standing += 1;
            assert_eq!(beacon, falling, "seed {seed}");
        }
        let saved = sim.save("test", Land::Flat);
        assert_eq!(Sim::load(&saved).unwrap().0, sim, "seed {seed}");
    }
    assert!(left_standing > 0);
}
