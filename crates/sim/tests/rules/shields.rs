use super::upgrades::{fit, free_upgrades};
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

/// What became of the shields and the pad as slag of size 1 landed beside `shields` equal ones.
/// They cover only the middle of the pad, and crew 1 stands there too.
fn blasts(shields: usize, health: u32, zones: u32, cost: Option<u32>) -> Vec<EventKind> {
    blasts_with(None, shields, health, zones, cost)
}

/// The same, with this part on the second shield.
fn blasts_with(
    part: Option<&str>,
    shields: usize,
    health: u32,
    zones: u32,
    cost: Option<u32>,
) -> Vec<EventKind> {
    let mut rules = free_upgrades(rules_with_small_slag(zones));
    rules.shields.radius = 0;
    rules.shields.health = health;
    rules.shields.blast_damage_per_size = cost;
    rules.shields.start = vec![rules.shields.start[0].clone(); shields];
    rules.crews.start.truncate(1);
    rules.crews.start[0].x = 0;
    let mut sim = sim_with(1, rules);
    if let Some(part) = part {
        fit(&mut sim, "tuned_dome", 2);
        fit(&mut sim, part, 2);
    }
    let mut events = kinds(run(&mut sim, SALVAGE_AT));
    events.retain(|event| {
        matches!(
            event,
            EventKind::ShieldTookBlast { .. }
                | EventKind::PadDamaged { .. }
                | EventKind::PadSaved { .. }
                | EventKind::CrewHurt { .. }
                | EventKind::CrewSaved { .. }
        )
    });
    events
}

/// The shield and what it lost and has left, for each time one took a blast.
fn tolls(events: &[EventKind]) -> Vec<(u32, u32, u32)> {
    let toll = |event: &EventKind| match *event {
        EventKind::ShieldTookBlast {
            shield,
            damage,
            health,
            ..
        } => Some((shield, damage, health)),
        _ => None,
    };
    events.iter().filter_map(toll).collect()
}

#[test]
fn a_shield_pays_once_for_each_blast_it_stops() {
    let events = blasts(1, 100, 4, Some(15));
    assert_eq!(
        tolls(&events),
        [(1, 15, 85), (1, 15, 70), (1, 15, 55), (1, 15, 40)]
    );
    // It pays first, and then says that it saved the crew and the pad.
    for piece in events.chunks(3) {
        assert!(
            matches!(
                piece,
                [
                    EventKind::ShieldTookBlast { zone: a, .. },
                    EventKind::CrewSaved { zone: b, .. },
                    EventKind::PadSaved { zone: c, .. },
                ] if a == b && b == c
            ),
            "{piece:?}"
        );
    }
}

#[test]
fn the_strongest_shield_pays_for_each_blast() {
    let events = blasts(2, 100, 4, Some(15));
    assert_eq!(
        tolls(&events),
        [(1, 15, 85), (2, 15, 85), (1, 15, 70), (2, 15, 70)]
    );
    // A braced dome halves the cost, so what counts is who has the most left: 85 or 93, 85 or
    // 86, 85 or 79, and 70 or 79.
    let with_part = blasts_with(Some("braced_dome"), 2, 100, 4, Some(15));
    assert_eq!(
        tolls(&with_part),
        [(2, 7, 93), (2, 7, 86), (1, 15, 85), (2, 7, 79)]
    );
}

#[test]
fn a_part_can_save_a_shield_from_a_blast() {
    assert_eq!(tolls(&blasts(2, 15, 1, Some(15))), [(1, 15, 0), (2, 15, 0)]);
    let with_part = blasts_with(Some("braced_dome"), 2, 15, 1, Some(15));
    assert_eq!(tolls(&with_part), [(2, 7, 8)]);
}

#[test]
fn a_blast_costs_a_shield_nothing_if_the_rules_leave_it_out() {
    let events = blasts(1, 1, 4, None);
    assert_eq!(tolls(&events), []);
    let saved = |event: &&EventKind| matches!(event, EventKind::PadSaved { .. });
    assert_eq!(events.iter().filter(saved).count(), 4);
    assert_eq!(shipped_rules().shields.blast_damage_per_size, Some(15));
}

#[test]
fn the_snapshot_says_what_a_blast_costs_a_shield() {
    let cost = |rules| {
        sim_with(1, rules)
            .snapshot()
            .damage_per_size
            .shield_by_blast
    };
    let mut rules = rules();
    assert_eq!(cost(rules.clone()), 0);
    rules.shields.blast_damage_per_size = Some(15);
    assert_eq!(cost(rules), 15);
}

#[test]
fn a_shield_is_not_blamed_for_what_it_never_covered() {
    let mut rules = rules_with_small_slag(1);
    rules.shields.blast_damage_per_size = Some(15);
    rules.shields.health = 15;
    rules.shields.radius = 300;
    rules.crews.start.truncate(2);
    (rules.crews.start[0].x, rules.crews.start[0].y) = (200, 0);
    (rules.crews.start[1].x, rules.crews.start[1].y) = (400, 0);
    let events = kinds(run(&mut sim_with(1, rules), SALVAGE_AT));
    let hurt = |event: &EventKind| match *event {
        EventKind::CrewHurt {
            crew,
            cover,
            shield,
            ..
        } => Some((crew, cover, shield)),
        _ => None,
    };
    let hurt: Vec<_> = events.iter().filter_map(hurt).collect();
    assert_eq!(hurt, [(1, Cover::Failed, Some(1)), (2, Cover::None, None)]);
}

#[test]
fn a_shield_with_too_little_left_breaks_and_lets_the_blast_through() {
    let events = blasts(1, 15, 2, Some(15));
    assert_eq!(tolls(&events), [(1, 15, 0)]);
    let covers: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            EventKind::PadDamaged { cover, shield, .. }
            | EventKind::CrewHurt { cover, shield, .. } => Some((*cover, *shield)),
            _ => None,
        })
        .collect();
    // The crew and then the pad, for each of the two pieces.
    let [failed, broken] = [Cover::Failed, Cover::Broken].map(|cover| (cover, Some(1)));
    assert_eq!(covers, [failed, failed, broken, broken]);
}

/// After it pays for the crew beside the pad, the first shield is the weaker of the two. It
/// must still save the pad, so that a stack of shields does not all pay for one piece.
#[test]
fn one_shield_pays_for_everything_that_it_and_another_cover() {
    let mut rules = rules_with_small_slag(1);
    rules.shields.blast_damage_per_size = Some(15);
    rules.shields.radius = 300;
    rules.shields.start = vec![rules.shields.start[0].clone(); 2];
    rules.crews.start.truncate(1);
    rules.crews.start[0].x = 200;
    let health = rules.shields.health;
    let events = kinds(run(&mut sim_with(1, rules), SALVAGE_AT));
    assert_eq!(tolls(&events), [(1, 15, health - 15)]);
    let saved = |event: &&EventKind| {
        matches!(
            event,
            EventKind::CrewSaved {
                shield: Some(1),
                ..
            } | EventKind::PadSaved { shield: 1, .. }
        )
    };
    assert_eq!(events.iter().filter(saved).count(), 2);
}

#[test]
fn the_next_shield_has_to_stop_a_blast_that_broke_the_first() {
    let events = blasts(2, 15, 1, Some(15));
    assert_eq!(tolls(&events), [(1, 15, 0), (2, 15, 0)]);
    assert!(matches!(
        events.last(),
        Some(EventKind::PadDamaged {
            cover: Cover::Failed,
            shield: Some(1),
            ..
        })
    ));
}

#[test]
fn slag_that_breaks_a_shield_still_costs_the_next_one_its_blast() {
    let mut rules = rules_with_small_slag(1);
    rules.shields.health = 35;
    rules.shields.blast_damage_per_size = Some(15);
    rules.shields.start = vec![rules.shields.start[0].clone(); 2];
    let mut sim = sim_with(1, rules);
    let events = kinds(run(&mut sim, SALVAGE_AT));
    assert!(events.iter().any(|event| matches!(
        event,
        EventKind::ShieldFailed {
            shield: 1,
            damage: 35,
            ..
        }
    )));
    assert_eq!(tolls(&events), [(2, 15, 20)]);
    let end = sim.snapshot();
    assert_eq!(end.pad.health, end.pad.max_health);
}
