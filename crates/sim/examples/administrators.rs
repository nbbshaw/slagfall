//! Compares the priorities of an administrator: how many goods each sends over 20 falls, on
//! random layouts with one, two and four lines of belts.
//!
//!     cargo run --release -p slagfall-sim --example administrators
//!
//! To try other numbers, give them as `supply.metal_a_fall=3`.

use std::fs;

use slagfall_sim::{
    BuildingOrder, ChainOrder, Command, DepositRules, EventKind, Order, Priority, Rules, Settled,
    SettledEventKind, Sim,
};

const LAYOUTS: u64 = 200;
const FALLS: u32 = 20;
/// The shortest calm, a warning, a fall and a salvage, as they ship.
const STEPS_A_FALL: u32 = 1600;
const TILE: i32 = 256;

struct Random(u64);

impl Random {
    /// SplitMix64.
    fn between(&mut self, low: i32, high: i32) -> i32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        low + (z % (high - low + 1) as u64) as i32
    }

    /// From 5 to 20 tiles from the pad.
    fn place(&mut self) -> (i32, i32) {
        loop {
            let (x, y) = (self.between(-20, 20), self.between(-20, 20));
            if (25..=400).contains(&(x * x + y * y)) {
                return (x * TILE, y * TILE);
            }
        }
    }
}

/// What ships, but cheap to build, with a pad that survives six falls without help, and with
/// deposits that never run dry.
fn rules(changes: &[String]) -> Rules {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game/data");
    let read = |name: &str| {
        let text = fs::read_to_string(format!("{folder}/{name}.json")).expect(name);
        let mut file: serde_json::Value = serde_json::from_str(&text).expect(name);
        if ["buildings", "chains", "settled"].contains(&name) {
            file["on"] = true.into();
        }
        if name == "settled" {
            for change in changes {
                let (field, number) = change.split_once('=').expect("a change is name=number");
                let field = format!("/{}", field.replace('.', "/"));
                let old = file.pointer_mut(&field).expect("the file has that number");
                *old = number.parse::<u32>().expect("a whole number").into();
            }
        }
        file.to_string()
    };
    let mut rules = Rules::from_files(read).expect("the rules are fine");
    rules.pad.health = 10_000;
    rules.pad.damage_per_size = 1;
    rules.crews.speed_per_second = 10_000;
    let chains = rules.chains.as_mut().expect("chains are on");
    chains.belts.tiles_per_metal = 100;
    for kind in &mut chains.kinds {
        kind.building.price.metal = 1;
    }
    rules
}

/// Whether the order was carried out.
fn give(sim: &mut Sim, order: Order) -> bool {
    let step = sim.step();
    let events = sim.command(&Command { step, order });
    !matches!(events[0].kind, EventKind::OrderRefused { .. })
}

/// A drill and a workshop somewhere, and the belts from one to the other and to the pad.
fn region(seed: u64, lines: usize, mut rules: Rules) -> Option<Settled> {
    let mut random = Random(seed);
    let deposits = (0..lines).map(|_| {
        let (x, y) = random.place();
        let goods = "sulphur".into();
        let holds = 10_000;
        DepositRules { goods, holds, x, y }
    });
    let deposits: Vec<_> = deposits.collect();
    let places: Vec<_> = deposits.iter().map(|all| (all.x, all.y)).collect();
    let chains = rules.chains.as_mut()?;
    chains.in_land.clear();
    chains.deposits = deposits;
    let mut sim = Sim::new(seed, rules, slagfall_planet::Region::flat()).ok()?;
    let now = sim.snapshot();
    let pile = now.piles.first()?.id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    while sim.snapshot().metal < 4 * lines as u32 {
        sim.advance();
    }
    let place = |sim: &mut Sim, kind: &str, (x, y): (i32, i32)| {
        let kind = kind.into();
        let (x, y) = (now.pad.x + x, now.pad.y + y);
        let placed = Order::Buildings(BuildingOrder::PlaceBuilding { kind, x, y });
        give(sim, placed).then(|| sim.snapshot().buildings.unwrap().placed.last().unwrap().id)
    };
    let lay = |sim: &mut Sim, from, to| {
        give(
            sim,
            Order::Chains(ChainOrder::LayBelt {
                from,
                to,
                bend_x: None,
                bend_y: None,
            }),
        )
    };
    for at in places {
        let drill = place(&mut sim, "sulphur_drill", at)?;
        let shop = (0..50).find_map(|_| {
            let at = random.place();
            place(&mut sim, "powder_workshop", at)
        })?;
        if !lay(&mut sim, drill, Some(shop)) || !lay(&mut sim, shop, None) {
            return None;
        }
    }
    while sim.outcome().is_none() {
        sim.advance();
    }
    sim.settle()
}

/// The goods sent, and the falls at whose start a belt was still cut.
fn play(mut region: Settled, priority: Priority) -> (u32, u32) {
    region.set_priority(priority);
    let (mut sent, mut cut) = (0, 0);
    for fall in 7..7 + FALLS {
        let begins = region.step() + STEPS_A_FALL;
        region.expect_fall(fall, begins).expect("it fits");
        region.advance_to(begins - 1);
        cut += u32::from(!region.cut_belts().is_empty());
        for event in region.advance_to(begins) {
            if let SettledEventKind::GoodsSent { count, .. } = event.kind {
                sent += count;
            }
        }
    }
    (sent, cut)
}

fn main() {
    let changes: Vec<String> = std::env::args().skip(1).collect();
    let rules = rules(&changes);
    println!(
        "| Lines | Layouts | Supply sends | Fortify sends | Supply better | Fortify better | Falls with a cut belt: supply | fortify |"
    );
    println!("| --- | --- | --- | --- | --- | --- | --- | --- |");
    for lines in [1, 2, 4] {
        let regions = (1..).filter_map(|seed| region(seed, lines, rules.clone()));
        let (mut supply, mut fortify, mut better) = ((0, 0), (0, 0), (0, 0));
        for region in regions.take(LAYOUTS as usize) {
            let a = play(region.clone(), Priority::Supply);
            let b = play(region, Priority::Fortify);
            supply = (supply.0 + a.0, supply.1 + a.1);
            fortify = (fortify.0 + b.0, fortify.1 + b.1);
            better.0 += u32::from(a.0 > b.0);
            better.1 += u32::from(b.0 > a.0);
        }
        let each = |sum: u32| f64::from(sum) / LAYOUTS as f64;
        println!(
            "| {lines} | {LAYOUTS} | {:.0} | {:.0} | {:.0}% | {:.0}% | {:.1} | {:.1} |",
            each(supply.0),
            each(fortify.0),
            each(better.0) * 100.0,
            each(better.1) * 100.0,
            each(supply.1),
            each(fortify.1),
        );
    }
}
