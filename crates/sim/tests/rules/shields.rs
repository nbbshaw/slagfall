use super::*;

#[test]
fn a_shield_that_holds_saves_everything_but_uses_up_the_slag() {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.radius = MAP_SIZE;
    rules.shields.health = 10_000;
    let mut sim = sim_with(1, rules);
    let piles = sim.snapshot().piles;
    run(&mut sim, SALVAGE_AT);
    let after = sim.snapshot();
    assert_eq!(after.shields[0].health, 10_000 - 8 * 30);
    assert_eq!(after.pad.health, after.pad.max_health);
    assert!(after.crews.iter().all(|crew| crew.health == 100));
    assert_eq!(after.piles, piles);
}

/// Players must be able to say why they lost something.
#[test]
fn damage_says_whether_a_shield_was_missing_broken_or_late() {
    let causes = |radius: i32, move_it: bool| {
        let mut rules = rules_where_slag_hits_everything();
        rules.shields.radius = radius;
        rules.shields.health = 1;
        rules.shields.setup_seconds = 3600;
        rules.pad.health = 10_000;
        rules.crews.health = 10_000;
        let mut sim = sim_with(1, rules);
        if move_it {
            let order = Order::MoveShield {
                shield: 1,
                x: 9,
                y: 9,
            };
            give(&mut sim, order);
        }
        let mut pad = Vec::new();
        let mut crew = Vec::new();
        for event in run(&mut sim, SALVAGE_AT) {
            match event.kind {
                EventKind::PadDamaged { cover, shield, .. } => pad.push((cover, shield)),
                EventKind::CrewHurt {
                    crew: 1,
                    cover,
                    shield,
                    ..
                } => crew.push((cover, shield)),
                _ => {}
            }
        }
        assert_eq!(pad, crew);
        pad
    };
    let none = (Cover::None, None);
    let [broken, setting_up, failed] =
        [Cover::Broken, Cover::SettingUp, Cover::Failed].map(|cover| (cover, Some(1)));
    assert_eq!(causes(MAP_SIZE, false), [failed, broken, broken, broken]);
    assert_eq!(causes(MAP_SIZE, true), [setting_up; 4]);
    assert_eq!(causes(0, true), [none; 4]);
}

/// The design lead's rule: a full shield stops any one piece.
#[test]
fn a_full_shield_holds_the_largest_slag_once() {
    let rules = rules();
    let worst = rules.falls.largest_size * rules.shields.damage_per_size;
    assert!(rules.shields.health > worst && rules.shields.health <= 2 * worst);
}

#[test]
fn each_shield_costs_more_and_protects_only_once_set_up() {
    let mut rules = rules();
    rules.shields.metal_cost = 10;
    rules.shields.rare_metal_cost = 0;
    let first = rules.shields.start[0].clone();
    rules.shields.start = vec![first; 3];
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    run(&mut sim, WARNING_AT - 1);
    let before = sim.snapshot();
    // The shields that were there from the start do not raise the price.
    assert_eq!((before.metal, before.shield_metal_cost), (40, 10));
    let step = sim.step();
    assert_eq!(
        give(&mut sim, Order::BuildShield { x: 7, y: 8 }),
        [EventKind::ShieldPlaced {
            shield: 4,
            x: 7,
            y: 8,
            ready_at_step: step + 150
        }]
    );
    let after = sim.snapshot();
    assert_eq!((after.metal, after.shield_metal_cost), (30, 70));
    let events = run(&mut sim, 150);
    assert!(events.contains(&Event {
        step: step + 150,
        kind: EventKind::ShieldReady {
            shield: 4,
            x: 7,
            y: 8
        }
    }));
}

#[test]
fn a_hit_equal_to_what_a_shield_has_left_breaks_it() {
    let mut rules = rules_with_small_slag(4);
    rules.shields.health = 70;
    let mut sim = sim_with(1, rules);
    let hits: Vec<_> = kinds(run(&mut sim, SALVAGE_AT))
        .into_iter()
        .filter_map(|kind| match kind {
            EventKind::ShieldHeld { health, .. } => Some(("held", health)),
            EventKind::ShieldFailed { damage, .. } => Some(("failed", damage)),
            _ => None,
        })
        .collect();
    assert_eq!(hits, [("held", 35), ("failed", 35)]);
}

#[test]
fn the_strongest_shield_takes_each_hit() {
    let mut rules = rules_with_small_slag(4);
    let second = rules.shields.start[0].clone();
    rules.shields.start.push(second);
    let mut sim = sim_with(1, rules);
    let hit: Vec<_> = kinds(run(&mut sim, SALVAGE_AT))
        .into_iter()
        .filter_map(|kind| match kind {
            EventKind::ShieldHeld { shield, .. } => Some(shield),
            _ => None,
        })
        .collect();
    assert_eq!(hit, [1, 2, 1, 2]);
}

#[test]
fn a_shield_protects_from_the_step_it_is_ready_and_not_before() {
    let mut rules = rules_with_small_slag(4);
    rules.shields.setup_seconds = 1;
    let first_hit = |moved_on: Option<u32>| {
        let mut sim = sim_with(1, rules.clone());
        loop {
            if moved_on == Some(sim.step()) {
                give(
                    &mut sim,
                    Order::MoveShield {
                        shield: 1,
                        x: 7,
                        y: 7,
                    },
                );
            }
            for event in sim.advance() {
                match event.kind {
                    EventKind::ShieldHeld { .. } => return (event.step, true),
                    EventKind::SlagLanded { .. } => return (event.step, false),
                    _ => {}
                }
            }
        }
    };
    let (step, _) = first_hit(None);
    assert_eq!(first_hit(Some(step - 10)), (step, true));
    assert_eq!(first_hit(Some(step - 9)), (step, false));
}

#[test]
fn repeating_a_shield_order_does_not_start_its_setup_again() {
    let mut sim = sim(1);
    let order = Order::MoveShield {
        shield: 1,
        x: 5,
        y: 5,
    };
    let first = give(&mut sim, order.clone());
    run(&mut sim, 149);
    assert_eq!(give(&mut sim, order), first);
    let ready = EventKind::ShieldReady {
        shield: 1,
        x: 5,
        y: 5,
    };
    assert_eq!(kinds(sim.advance()), [ready]);
}

/// The shield covers only the middle of the pad, so no slag hits it, but every blast reaches
/// the pad.
#[test]
fn a_shield_that_saves_something_from_a_blast_says_so() {
    let mut rules = rules();
    rules.shields.radius = 0;
    rules.falls.blast_radius_per_size = MAP_SIZE;
    rules.crews.start[0].x = 0;
    let mut sim = sim_with(1, rules);
    let before = sim.snapshot();
    let events = kinds(run(&mut sim, SALVAGE_AT));
    let (x, y) = (before.pad.x, before.pad.y);
    let mut saved = (0, 0);
    for event in &events {
        match *event {
            EventKind::PadSaved {
                shield: 1,
                x: at_x,
                y: at_y,
                ..
            } if (at_x, at_y) == (x, y) => saved.0 += 1,
            EventKind::CrewSaved {
                crew: 1,
                reason: SavedReason::Shield,
                shield: Some(1),
                ..
            } => saved.1 += 1,
            _ => {}
        }
    }
    assert_eq!(saved, (4, 4));
    assert_eq!(sim.snapshot().pad, before.pad);
}

#[test]
fn a_broken_shield_that_moves_does_not_say_it_is_ready() {
    let mut rules = rules_where_slag_hits_everything();
    rules.pad.damage_per_size = 0;
    rules.shields.health = 1;
    rules.shields.radius = MAP_SIZE;
    let mut sim = sim_with(1, rules);
    run(&mut sim, SALVAGE_AT);
    assert_eq!(sim.snapshot().shields[0].health, 0);
    give(
        &mut sim,
        Order::MoveShield {
            shield: 1,
            x: 5,
            y: 5,
        },
    );
    let events = kinds(run(&mut sim, 200));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, EventKind::ShieldReady { .. })),
        "a broken shield protects nothing: {events:?}"
    );
}
