//! Scrap: what is left of slag that a shield stops.

use slagfall_sim::{PileView, ScrapEvent};

use super::*;
use crate::waves::until;

/// Shields that stop everything, and harm nobody has to mind.
fn with_scrap(percent: u32) -> Rules {
    let mut rules = rules();
    rules.salvage.scrap_percent = percent;
    rules.shields.health = 10_000;
    rules.pad.health = 10_000;
    rules.crews.damage_per_size = 0;
    rules
}

/// The shield, the heap, where it lies, what this piece added, and the size of the piece.
type Left = (u32, u32, (i32, i32), u32, u32);

fn left(events: &[Event]) -> Vec<Left> {
    let pairs = events.windows(2).filter_map(|pair| {
        let EventKind::ShieldHeld { shield, size, .. } = pair[0].kind else {
            return None;
        };
        let EventKind::Scrap(ScrapEvent::ScrapLeft {
            shield: same,
            pile,
            x,
            y,
            metal,
        }) = pair[1].kind
        else {
            panic!("a shield held, but left no scrap: {pair:?}");
        };
        assert_eq!(shield, same);
        Some((shield, pile, (x, y), metal, size))
    });
    pairs.collect()
}

fn heaps(sim: &Sim) -> Vec<PileView> {
    let piles = sim.snapshot().piles.into_iter();
    piles.filter(|pile| pile.scrap).collect()
}

#[test]
fn slag_that_a_shield_stops_leaves_one_heap_beside_it() {
    let (mut several, mut compared) = (false, 0);
    for seed in 0..20 {
        let mut sim = sim_with(seed, with_scrap(60));
        let events = run(&mut sim, SALVAGE_AT);
        let left = left(&events);
        let (shield, pad) = (&sim.snapshot().shields[0], sim.snapshot().pad);
        let heaps = heaps(&sim);
        assert_eq!(heaps.len(), usize::from(!left.is_empty()), "seed {seed}");
        for &(from, pile, at, metal, size) in &left {
            assert_eq!((from, pile), (shield.id, heaps[0].id));
            assert_eq!(at, (heaps[0].x, heaps[0].y));
            assert_eq!(metal, size * 6);
            // Just outside the shield, on the side of the middle of the pad.
            assert_eq!(at.1, shield.y);
            assert_eq!((at.0 - shield.x).abs(), shield.radius + 128);
            assert_eq!(at.0 > shield.x, shield.x <= pad.x);
        }
        if let [heap] = &heaps[..] {
            let all: u32 = left.iter().map(|one| one.3).sum();
            assert_eq!((heap.metal, heap.rare_metal, heap.heat), (all, 0, 0));
            compared += 1;
        }
        several |= left.len() > 1;
    }
    assert!(several && compared > 5, "{compared}");
}

#[test]
fn without_scrap_a_shield_leaves_nothing() {
    for seed in 0..5 {
        let mut sim = sim_with(seed, with_scrap(0));
        let events = run(&mut sim, SALVAGE_AT);
        let scrap = |event: &Event| matches!(event.kind, EventKind::Scrap(_));
        assert!(!events.iter().any(scrap) && heaps(&sim).is_empty());
    }
}

/// The heap stays where it is, and a shield that stands elsewhere starts one of its own.
#[test]
fn a_shield_that_moved_starts_a_new_heap() {
    let mut rules = with_scrap(60);
    // So that it can stand anywhere near the pad and stop something.
    rules.shields.radius = 3000;
    let mut sim = sim_with(1, rules);
    run(&mut sim, CYCLE);
    let old = heaps(&sim);
    let [first] = &old[..] else {
        panic!("one heap: {old:?}");
    };
    let shield = sim.snapshot().shields[0].clone();
    let order = Order::MoveShield {
        shield: shield.id,
        x: shield.x + 500,
        y: shield.y,
    };
    give(&mut sim, order);
    run(&mut sim, CYCLE);
    let now = heaps(&sim);
    assert_eq!(now.len(), 2, "{now:?}");
    assert_eq!(&now[0], first);
    assert_ne!((now[1].x, now[1].y), (first.x, first.y));
}

#[test]
fn a_crew_gathers_a_heap_like_any_cold_metal_and_a_save_keeps_it() {
    let mut sim = sim_with(1, with_scrap(60));
    run(&mut sim, SALVAGE_AT);
    let heap = heaps(&sim).remove(0);
    let (loaded, _) = Sim::load(&sim.save("test", slagfall_sim::Land::Flat)).unwrap();
    assert_eq!(loaded.checksum(), sim.checksum());
    let before = sim.snapshot().metal;
    let order = Order::Gather {
        crew: 1,
        pile: heap.id,
    };
    give(&mut sim, order);
    let events = run(&mut sim, 500);
    let gathered = events.iter().filter_map(|event| match event.kind {
        EventKind::MetalGathered {
            pile,
            metal,
            rare_metal,
            ..
        } if pile == heap.id => Some((metal, rare_metal)),
        _ => None,
    });
    let (metal, rare_metal) = gathered.fold((0, 0), |sum, one| (sum.0 + one.0, sum.1 + one.1));
    assert_eq!((metal, rare_metal), (heap.metal, 0));
    assert_eq!(sim.snapshot().metal, before + heap.metal);
    assert!(heaps(&sim).is_empty());
}

/// On generated land a side can be a cliff, and a building can stand on one.
#[test]
fn a_heap_lies_where_a_crew_can_get_to_it() {
    let (mut heaps_seen, mut elsewhere) = (0, 0);
    for seed in 0..40 {
        let land = slagfall_sim::Land::Generated.region(seed);
        let mut rules = with_scrap(60);
        rules.crews.walk_around = true;
        // Far enough out that some sides are on slopes.
        rules.shields.radius = 4000;
        let mut sim = Sim::new(seed, rules, land).unwrap();
        run(&mut sim, SALVAGE_AT);
        let shield = sim.snapshot().shields[0].clone();
        for heap in heaps(&sim) {
            let order = Order::Gather {
                crew: 1,
                pile: heap.id,
            };
            let events = give(&mut sim, order);
            assert!(
                matches!(events[0], EventKind::CrewOrdered { .. }),
                "seed {seed}: {events:?}"
            );
            heaps_seen += 1;
            elsewhere += u32::from(heap.y != shield.y);
        }
    }
    assert!(heaps_seen > 10 && elsewhere > 0, "{heaps_seen} {elsewhere}");
}

/// The most slag and metal the rules allow. All of it times a hundred would not fit into 32 bits.
#[test]
fn a_save_with_as_much_scrap_as_the_rules_allow_loads() {
    let mut rules = with_scrap(100);
    rules.falls.count = 100;
    (rules.falls.first_zones, rules.falls.extra_zones) = (100, 10);
    (rules.falls.first_slag, rules.falls.extra_slag) = (1000, 100);
    rules.falls.largest_size = 10;
    rules.salvage.metal_per_size = 1000;
    (rules.shields.damage_per_size, rules.pad.damage_per_size) = (0, 0);
    rules.phases.calm_seconds = vec![1];
    let falls = rules.falls.clone();
    let mut sim = sim_with(1, rules);
    let (mut slag, mut compared) = (0_u64, 0);
    for fall in 1..=25 {
        until(&mut sim, |now| {
            now.fall == fall && now.phase == Phase::Salvage
        });
        slag += u64::from(falls.first_slag + falls.extra_slag * (fall - 1));
        let (loaded, _) = Sim::load(&sim.save("test", slagfall_sim::Land::Flat)).unwrap();
        assert_eq!(loaded.checksum(), sim.checksum(), "fall {fall}");
        compared += heaps(&sim).len();
    }
    assert!(compared > 0 && slag * 1000 * 100 > u64::from(u32::MAX));
}
