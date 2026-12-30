//! Simple automatic players, to check that a run can be both won and lost. They cannot say
//! whether it is fun.

use slagfall_planet::Region;
use slagfall_sim::{
    Command, CrewView, Event, EventKind, Order, Outcome, Phase, PileView, Rules, Sim, Snapshot,
    TaskKind,
};

const RULES: &str = include_str!("../../../game/data/fall_loop.json");
const SEEDS: u64 = 100;

#[derive(Clone, Copy, PartialEq)]
enum Player {
    /// Gives no orders at all.
    Absent,
    /// Shelters for every fall, then repairs and gathers.
    Careful,
    /// The same as careful, but shelters only a crew that a forecast piece could hurt.
    Watchful,
    /// The same as careful, but never shelters.
    Bold,
    /// Never shelters or repairs, and always goes for the nearest metal.
    Greedy,
}

struct Run {
    survived: bool,
    pad_health: u32,
    /// What was gathered, less what treating crews cost.
    haul: u32,
    shields: usize,
    downs: usize,
}

fn play(player: Player, seed: u64) -> Run {
    let rules = Rules::from_json(RULES).unwrap();
    let mut sim = Sim::new(seed, rules, Region::flat()).unwrap();
    let mut downs = 0;
    let mut treated = 0;
    loop {
        let now = sim.snapshot();
        if let Some(outcome) = now.outcome {
            return Run {
                survived: outcome == Outcome::Survived,
                pad_health: now.pad.health,
                haul: now.rare_metal_gathered - treated * now.treatment_cost,
                shields: now.shields.len(),
                downs,
            };
        }
        if player != Player::Absent {
            for order in orders(player, &now) {
                let step = now.step;
                let events = sim.command(&Command { step, order });
                assert!(!events.is_empty());
                treated += events.iter().filter(|event| is_treated(event)).count() as u32;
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

fn is_treated(event: &Event) -> bool {
    matches!(event.kind, EventKind::CrewRecovered { rare_metal_paid, .. } if rare_metal_paid > 0)
}

/// Whether a crew, or where it is going, could be hurt by a piece one size larger than
/// forecast. Players start to look 15 seconds before the fall.
fn in_reach(now: &Snapshot, crew: &CrewView) -> bool {
    let soon = now.phase == Phase::Fall || now.step + 150 >= now.phase_ends_at_step;
    soon && now.zones.iter().any(|zone| {
        let one_size = zone.blast_radius / zone.likely_size as i32;
        let reach = i64::from(zone.radius + zone.blast_radius + one_size);
        [(crew.x, crew.y), (crew.target_x, crew.target_y)]
            .iter()
            .any(|(x, y)| {
                let (dx, dy) = (i64::from(zone.x - x), i64::from(zone.y - y));
                dx * dx + dy * dy <= reach * reach
            })
    })
}

fn orders(player: Player, now: &Snapshot) -> Vec<Order> {
    let mut orders = Vec::new();
    if now.metal >= now.shield_metal_cost && now.rare_metal >= now.shield_rare_metal_cost {
        let (x, y) = (now.pad.x, now.pad.y);
        orders.push(Order::BuildShield { x, y });
    }
    for crew in now.crews.iter().filter(|crew| crew.can_be_treated) {
        if now.rare_metal >= now.treatment_cost {
            orders.push(Order::TreatCrew { crew: crew.id });
        }
    }
    let danger = matches!(now.phase, Phase::Warning | Phase::Fall);
    let mut wanted: Vec<&PileView> = now.piles.iter().collect();
    for crew in now.crews.iter().filter(|crew| crew.health > 0) {
        // A watchful player leaves a crew in the shelter until the last piece is down.
        let safe = crew.task == TaskKind::Shelter && !now.zones.is_empty();
        let shelter = match player {
            Player::Careful => danger,
            Player::Watchful => danger && (safe || in_reach(now, crew)),
            _ => false,
        };
        if shelter {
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
        "survived {survived}, on average: pad {}, rare metal {}, shields {}, crews down {}",
        mean(|run| run.pad_health as usize),
        mean(|run| run.haul as usize),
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
fn a_watchful_player_usually_survives() {
    assert!(survivors(Player::Watchful) > 70);
}

#[test]
fn a_bold_player_who_repairs_usually_survives() {
    assert!(survivors(Player::Bold) > 70);
}

#[test]
fn a_player_who_never_repairs_sometimes_survives() {
    assert!((10..90).contains(&survivors(Player::Greedy)));
}
