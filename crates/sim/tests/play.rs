//! Simple automatic players, to check that a run can be both won and lost. They cannot say
//! whether it is fun.

use slagfall_planet::Region;
use slagfall_sim::{
    Command, Event, EventKind, Order, Outcome, Phase, PileView, Rules, Sim, Snapshot, TaskKind,
};

const RULES: &str = include_str!("../../../game/data/fall_loop.json");
const SEEDS: u64 = 100;

#[derive(Clone, Copy, PartialEq)]
enum Player {
    /// Gives no orders at all.
    Absent,
    /// Shelters for every fall, then repairs and gathers.
    Careful,
    /// The same as careful, but never shelters.
    Bold,
    /// Never shelters or repairs, and always goes for the nearest metal.
    Greedy,
}

struct Run {
    survived: bool,
    pad_health: u32,
    rare_metal_gathered: u32,
    shields: usize,
    downs: usize,
}

fn play(player: Player, seed: u64) -> Run {
    let rules = Rules::from_json(RULES).unwrap();
    let mut sim = Sim::new(seed, rules, Region::flat()).unwrap();
    let mut downs = 0;
    loop {
        let now = sim.snapshot();
        if let Some(outcome) = now.outcome {
            return Run {
                survived: outcome == Outcome::Survived,
                pad_health: now.pad.health,
                rare_metal_gathered: now.rare_metal_gathered,
                shields: now.shields.len(),
                downs,
            };
        }
        if player != Player::Absent {
            for order in orders(player, &now) {
                let step = now.step;
                let events = sim.command(&Command { step, order });
                assert!(!events.is_empty());
            }
        }
        for _ in 0..10 {
            downs += sim.advance().iter().filter(|event| is_down(event)).count();
        }
    }
}

fn is_down(event: &Event) -> bool {
    matches!(event.kind, EventKind::CrewHurt { health: 0, .. })
}

fn orders(player: Player, now: &Snapshot) -> Vec<Order> {
    let mut orders = Vec::new();
    if now.metal >= now.shield_metal_cost && now.rare_metal >= now.shield_rare_metal_cost {
        let (x, y) = (now.pad.x, now.pad.y);
        orders.push(Order::BuildShield { x, y });
    }
    let danger = matches!(now.phase, Phase::Warning | Phase::Fall);
    let mut wanted: Vec<&PileView> = now.piles.iter().collect();
    for crew in now.crews.iter().filter(|crew| crew.health > 0) {
        if player == Player::Careful && danger {
            orders.push(Order::ShelterCrew { crew: crew.id });
            continue;
        }
        let busy = !matches!(crew.task, TaskKind::Idle | TaskKind::Shelter);
        if player != Player::Greedy && !busy && now.metal > 0 && crew.id == 1 {
            if now.pad.health < now.pad.max_health {
                orders.push(Order::RepairPad { crew: 1 });
                continue;
            }
            if let Some(shield) = now.shields.iter().find(|one| one.health < one.max_health) {
                let shield = shield.id;
                orders.push(Order::RepairShield { crew: 1, shield });
                continue;
            }
        }
        let hot = now.piles.iter().any(|pile| pile.rare_metal > 5);
        if busy && !(hot && crew.task == TaskKind::Gather && now.step.is_multiple_of(100)) {
            continue;
        }
        let distance = |pile: &PileView| {
            let (dx, dy) = (i64::from(pile.x - crew.x), i64::from(pile.y - crew.y));
            (dx * dx + dy * dy).isqrt()
        };
        let best = (0..wanted.len()).min_by_key(|&index| {
            distance(wanted[index]) - 200 * i64::from(wanted[index].rare_metal)
        });
        if let Some(best) = best {
            let pile = wanted.remove(best).id;
            orders.push(Order::Gather {
                crew: crew.id,
                pile,
            });
        }
    }
    orders
}

fn survivors(player: Player) -> usize {
    let runs: Vec<Run> = (0..SEEDS).map(|seed| play(player, seed)).collect();
    let survived = runs.iter().filter(|run| run.survived).count();
    let mean = |value: fn(&Run) -> usize| runs.iter().map(value).sum::<usize>() / runs.len();
    println!(
        "survived {survived}, on average: pad {}, rare metal gathered {}, shields {}, crews down {}",
        mean(|run| run.pad_health as usize),
        mean(|run| run.rare_metal_gathered as usize),
        mean(|run| run.shields),
        mean(|run| run.downs),
    );
    survived
}

#[test]
fn a_player_who_does_nothing_usually_loses() {
    assert!(survivors(Player::Absent) < 30);
}

#[test]
fn a_careful_player_usually_survives() {
    assert!(survivors(Player::Careful) > 70);
}

#[test]
fn a_bold_player_who_repairs_usually_survives() {
    assert!(survivors(Player::Bold) > 70);
}

#[test]
fn a_player_who_never_repairs_sometimes_survives() {
    assert!((10..90).contains(&survivors(Player::Greedy)));
}
