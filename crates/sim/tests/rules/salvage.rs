use super::*;

#[test]
fn gathering_empties_a_pile_one_second_at_a_time() {
    let mut sim = sim(1);
    let pile = sim.snapshot().piles[0].clone();
    give(
        &mut sim,
        Order::Gather {
            crew: 1,
            pile: pile.id,
        },
    );
    give(
        &mut sim,
        Order::Gather {
            crew: 2,
            pile: pile.id,
        },
    );
    let events = run(&mut sim, WARNING_AT - 1);
    let gathered: u32 = events
        .iter()
        .map(|event| match event.kind {
            EventKind::MetalGathered { metal, .. } => metal,
            _ => 0,
        })
        .sum();
    assert_eq!((pile.metal, pile.heat_percent), (40, 0));
    assert_eq!((gathered, sim.snapshot().metal), (40, 40));
    let finished = events
        .iter()
        .filter(|event| {
            let reason = FinishedReason::PileEmpty;
            matches!(event.kind, EventKind::CrewFinished { reason: why, .. } if why == reason)
        })
        .count();
    assert_eq!(finished, 2, "both crews are told");
    assert!(sim.snapshot().piles.iter().all(|other| other.id != pile.id));
}

#[test]
fn slag_loses_its_rare_metal_in_steps_and_keeps_the_rest() {
    let mut rules = rules();
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    let mut sim = sim_with(1, rules);
    let events = run(&mut sim, FALL_AT + 300);
    let (landed, pile, size) = events
        .iter()
        .find_map(|event| match event.kind {
            EventKind::SlagLanded { pile, size, .. } => Some((event.step, pile, size)),
            _ => None,
        })
        .unwrap();
    let mut drops = Vec::new();
    for event in events.into_iter().chain(run(&mut sim, 600)) {
        if let EventKind::SlagCooled {
            pile: which,
            heat,
            rare_metal,
            rare_metal_lost,
            ..
        } = event.kind
            && which == pile
        {
            assert_eq!(rare_metal_lost, 3 * size);
            drops.push((event.step - landed, heat, rare_metal));
        }
    }
    assert_eq!(drops, [(200, 2, 6 * size), (400, 1, 3 * size), (600, 0, 0)]);
    let piles = sim.snapshot().piles;
    let cold = piles.iter().find(|other| other.id == pile).unwrap();
    assert_eq!((cold.heat, cold.heat_percent), (0, 0));
    assert_eq!((cold.rare_metal, cold.metal), (0, size * 10));
    assert_eq!(
        (cold.cools_at_step, cold.rare_metal_after_cooling),
        (None, 0)
    );
}

/// Crews gather some of it along the way, so the promise has to hold for part of a pile too.
#[test]
fn the_snapshot_says_when_slag_next_cools_and_what_will_be_left() {
    let mut rules = rules();
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    rules.crews.damage_per_size = 0;
    let mut sim = sim_with(1, rules);
    run(&mut sim, FALL_AT);
    let mut drops = 0;
    while sim.step() < CYCLE {
        let before = sim.snapshot();
        for event in sim.advance() {
            if let EventKind::SlagCooled {
                pile, rare_metal, ..
            } = event.kind
            {
                let pile = before.piles.iter().find(|other| other.id == pile).unwrap();
                assert_eq!(pile.cools_at_step, Some(event.step));
                assert_eq!(pile.rare_metal_after_cooling, rare_metal);
                drops += 1;
            }
        }
        let now = sim.snapshot();
        assert!(
            now.piles
                .iter()
                .all(|pile| pile.cools_at_step.is_none_or(|step| step > now.step))
        );
        if let Some(pile) = now.piles.iter().rfind(|pile| pile.rare_metal > 0) {
            let pile = pile.id;
            give(&mut sim, Order::Gather { crew: 1, pile });
        }
    }
    assert!(drops > 8, "{drops}");
}

/// Losing the pad ends a step early, which once let slag due to cool on that step stay hot.
#[test]
fn slag_never_holds_more_than_its_heat_allows() {
    // Quick cooling makes the two fall on the same step in several of these runs.
    let mut rules = rules();
    rules.salvage.cooling_step_seconds = 1;
    for seed in 0..100 {
        let mut sim = sim_with(seed, rules.clone());
        while sim.outcome().is_none() {
            sim.advance();
        }
        for pile in sim.snapshot().piles {
            assert_eq!(
                pile.cools_at_step, None,
                "nothing cools once the run is over"
            );
            assert_eq!(pile.rare_metal_after_cooling, pile.rare_metal);
            assert!(pile.rare_metal <= 3 * pile.heat * pile.size, "seed {seed}");
        }
    }
}

#[test]
fn fresh_slag_is_at_full_heat() {
    let mut rules = rules();
    rules.shields.start.clear();
    let mut sim = sim_with(1, rules);
    loop {
        let events = kinds(sim.advance());
        if events
            .iter()
            .any(|kind| matches!(kind, EventKind::SlagLanded { .. }))
        {
            break;
        }
    }
    let pile = sim.snapshot().piles.pop().unwrap();
    assert_eq!((pile.heat, pile.heat_percent), (3, 100));
    assert_eq!(pile.rare_metal, pile.size * 9);
}

/// What one crew gathers from hot slag each second, until the pile is empty.
fn seconds_at_slag(percent: u32) -> Vec<(u32, u32)> {
    let mut rules = rules();
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    rules.crews.damage_per_size = 0;
    rules.salvage.cooling_step_seconds = 3600;
    rules.salvage.metal_beside_rare_percent = percent;
    let mut sim = sim_with(1, rules);
    run(&mut sim, SALVAGE_AT);
    let pile = sim.snapshot().piles.into_iter().find(|pile| pile.size == 1);
    let pile = pile.unwrap();
    assert_eq!((pile.metal, pile.rare_metal), (10, 9));
    let order = Order::Gather {
        crew: 1,
        pile: pile.id,
    };
    give(&mut sim, order);
    let events = run(&mut sim, CYCLE);
    let gathered = events.iter().filter_map(|event| match event.kind {
        EventKind::MetalGathered {
            metal, rare_metal, ..
        } => Some((metal, rare_metal)),
        _ => None,
    });
    let gathered: Vec<_> = gathered.collect();
    let sum = gathered
        .iter()
        .fold((0, 0), |sum, one| (sum.0 + one.0, sum.1 + one.1));
    assert_eq!(sum, (10, 9), "the pile gives no more than it holds");
    gathered
}

#[test]
fn metal_beside_rare_metal_comes_on_top_and_rare_metal_as_fast_as_ever() {
    let plain = seconds_at_slag(0);
    let (half, full) = (seconds_at_slag(50), seconds_at_slag(100));
    let rare = |seconds: &[(u32, u32)]| seconds.iter().take_while(|one| one.1 > 0).count();
    assert_eq!((rare(&plain), rare(&half), rare(&full)), (9, 9, 9));
    assert!(plain[..8].iter().all(|one| one.0 == 0));
    assert!(full[..8].iter().all(|one| *one == (1, 1)));
    let beside: u32 = half[..9].iter().map(|one| one.0).sum();
    assert_eq!(beside, 4, "half of nine, rounded down");
    assert_eq!((plain.len(), half.len(), full.len()), (19, 15, 10));
}
