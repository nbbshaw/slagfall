//! What the rules promise, one file for each feature. What several files use is here.

#[path = "../fall_loop/mod.rs"]
mod fall_loop;
#[path = "../shipped/mod.rs"]
mod shipped;

mod beacon;
mod blueprints;
mod buildings;
mod burrowers;
mod carry;
mod chains;
mod charges;
mod cheap_line;
mod checked;
mod climber;
mod clock;
mod content;
mod crews;
mod danger;
mod enemy_kinds;
mod falls;
mod familiar;
mod fetching;
mod fighters;
mod first_aid;
mod focus_fire;
mod foreman_school;
mod guns;
mod handover;
mod hiring;
mod hive;
mod lasting;
mod lengths;
mod levels;
mod lobbers;
mod loss;
mod machines;
mod masts;
mod menders;
mod mines;
mod mortars;
mod pad;
mod people;
mod power;
mod questions;
mod rams;
mod roads;
mod roofback;
mod rough;
mod salvage;
mod scouting;
mod scrap;
mod settled;
mod shapes;
mod shields;
mod splits;
mod stages;
mod stores;
mod trainings;
mod trainings_and_others;
mod trucks;
mod uncovered;
mod upgrades;
mod vents;
mod walls;
mod waves;
mod ways;
mod weather;

use fall_loop::{content, fall_loop_rules};
use shipped::shipped_rules;
use slagfall_planet::{Ground, Planet, PlanetSize, Region, RegionId, RegionKind, RegionPos};
use slagfall_sim::{
    BuildingEvent, BuildingKind, BuildingOrder, BuildingRules, CalmPercent, CalmView, ChainEvent,
    ChainOrder, ChainsView, ChargeEvent, ChargeOrder, Command, Cover, CrewSight, Event, EventKind,
    FetchingEvent, FetchingOrder, FetchingRules, FinishedReason, GriefReason, LossEvent, LossOrder,
    LossRules, MAP_SIZE, MachineEvent, MachineOrder, MachineRules, MemorialView, Moment, Order,
    Outcome, PeopleEvent, PeopleRules, PersonView, Phase, PhaseRules, Price, RECORDINGS,
    RefusedReason, Replay, RoadEvent, RoadOrder, RoadPlan, RoadRules, Rules, STEPS_PER_SECOND,
    SavedReason, ScoutingRules, Sim, SiteRules, SiteState, SiteView, TaskKind, TruckEvent,
    TruckOrder, TruckRules, TruckView, UpgradeEvent, UpgradeOrder, UpgradeRules, UpgradeTarget,
    UpgradesView, WallEvent, WallOrder, WorkState, platform_check,
};

const CHECK: &str = include_str!("../platform_check.json");

/// Steps in one whole cycle, and in the parts of it, with `rules()`.
const CYCLE: u32 = 2850;
const WARNING_AT: u32 = 1500;
const FALL_AT: u32 = 1950;
const SALVAGE_AT: u32 = 2250;

/// The shipped rules with a pace and a weight of slag of their own, because these tests count
/// steps and harm, and those numbers of the game change often. The tests in `play.rs` and
/// `random_play.rs` use the shipped ones.
fn rules() -> Rules {
    let mut rules = fall_loop_rules();
    rules.phases = PhaseRules {
        calm_seconds: vec![150],
        calm_percent: CalmPercent {
            flat: 100,
            glass_desert: 100,
            slag_sea: 100,
            fungus_forest: 100,
            polar_ice: 100,
            canyon: 100,
            megastructure: 100,
        },
        hard_fall_seconds: 0,
        shortest_calm_seconds: 1,
        warning_seconds: 45,
        fall_seconds: 30,
        salvage_seconds: 60,
    };
    rules.crews.damage_per_size = 50;
    rules.falls.first_slag = 8;
    rules.falls.extra_slag = 2;
    // The tests about blasts beside a shield switch this on.
    rules.shields.blast_damage_per_size = None;
    // Most tests need a crew to stay where it is put.
    rules.crews.shelter_after_work = false;
    rules
}

/// Every piece of slag reaches everything on the map, so tests need not aim.
fn rules_where_slag_hits_everything() -> Rules {
    let mut rules = rules();
    rules.falls.blast_radius_per_size = MAP_SIZE;
    rules
}

fn sim_with(seed: u64, rules: Rules) -> Sim {
    Sim::new(seed, rules, Region::flat()).unwrap()
}

fn sim(seed: u64) -> Sim {
    sim_with(seed, rules())
}

fn give(sim: &mut Sim, order: Order) -> Vec<EventKind> {
    let step = sim.step();
    kinds(sim.command(&Command { step, order }))
}

fn kinds(events: Vec<Event>) -> Vec<EventKind> {
    events.into_iter().map(|event| event.kind).collect()
}

fn run(sim: &mut Sim, steps: u32) -> Vec<Event> {
    (0..steps).flat_map(|_| sim.advance()).collect()
}

fn move_crew(crew: u32, x: i32, y: i32) -> Order {
    Order::MoveCrew { crew, x, y }
}

/// Every piece of slag is size 1, so shield damage is easy to add up.
fn rules_with_small_slag(zones: u32) -> Rules {
    let mut rules = rules_where_slag_hits_everything();
    rules.falls.largest_size = 1;
    rules.falls.first_zones = zones;
    rules.falls.first_slag = zones;
    rules.falls.extra_zones = 1;
    rules.falls.extra_slag = 1;
    rules.shields.radius = MAP_SIZE;
    rules.shields.damage_per_size = 35;
    rules
}

fn health_of_crews(sim: &Sim) -> Vec<u32> {
    let crews = sim.snapshot().crews;
    crews.iter().map(|crew| crew.health).collect()
}
