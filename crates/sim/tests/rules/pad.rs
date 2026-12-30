use super::*;

#[test]
fn losing_the_pad_ends_the_run_at_once() {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.radius = 0;
    rules.pad.health = 1;
    let mut sim = sim_with(1, rules);
    let away = Order::MoveShield {
        shield: 1,
        x: 0,
        y: 0,
    };
    give(&mut sim, away);
    let events = run(&mut sim, CYCLE);
    let [.., hit, ended] = &events[..] else {
        panic!("{events:?}");
    };
    assert!(matches!(hit.kind, EventKind::PadDamaged { health: 0, .. }));
    assert!(matches!(
        ended.kind,
        EventKind::RunEnded {
            outcome: Outcome::PadLost,
            fall: 1,
            ..
        }
    ));
    assert_eq!(hit.step, ended.step);
}

/// With 100 pieces in 9 steps, many land together.
#[test]
fn nothing_more_lands_once_the_pad_is_lost() {
    let mut rules = rules_with_small_slag(100);
    rules.phases.fall_seconds = 1;
    rules.shields.start.clear();
    rules.pad.health = 1;
    let mut sim = sim_with(1, rules);
    let events = run(&mut sim, SALVAGE_AT);
    let landed = events
        .iter()
        .filter(|event| matches!(event.kind, EventKind::SlagLanded { .. }))
        .count();
    assert_eq!(landed, 1);
    let last = &events.last().unwrap().kind;
    assert!(matches!(last, EventKind::RunEnded { .. }));
}
