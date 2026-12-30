//! Lets many regions produce for ten falls, in one of three ways, so that they can be timed:
//!
//!     cargo build --release -p slagfall-sim --example background
//!     time target/release/examples/background calculated 96
//!
//! `items` moves every item by itself, `steps` calculates one step at a time as a region on
//! screen does, and `calculated` goes from change to change as a region in the background does.

#[allow(dead_code, reason = "shared with the tests")]
#[path = "../tests/production/items.rs"]
mod items;
#[allow(dead_code, reason = "shared with the tests")]
#[path = "../tests/production/layout.rs"]
mod layout;

use items::Items;
use layout::{Layout, Random, cuts};
use slagfall_sim::production::Good;

const FALLS: u32 = 10;
const END: u32 = FALLS * 1950;

fn main() {
    let mut words = std::env::args().skip(1);
    let way = words.next().unwrap_or_else(|| "calculated".into());
    let regions = words.next().map_or(96, |count| {
        count.parse().expect("the second word is how many regions")
    });
    let (mut delivered, mut sums) = (0_u64, 0_u64);
    for seed in 0..regions {
        let mut random = Random(seed);
        let layout = Layout::random(&mut random, 6, 14, 2);
        let mut changes = cuts(&mut random, layout.lines.len(), FALLS);
        changes.push((END, 0, false));
        let pad = layout.pad();
        let goods = (0..pad as u16).map(Good);
        if way == "items" {
            let mut items = Items::new(&layout);
            for (step, belt, cut) in changes {
                items.advance_to(step);
                items.set_cut(belt, cut);
            }
            delivered += goods
                .map(|good| u64::from(items.goods(pad, good)))
                .sum::<u64>();
            continue;
        }
        let mut region = layout.build();
        for (step, belt, cut) in changes {
            while region.production.step() < step {
                let next = if way == "steps" {
                    region.production.step() + 1
                } else {
                    let change = region.production.next_change();
                    change.map_or(step, |change| change.min(step))
                };
                region.production.advance_to(next);
                sums += 1;
            }
            region.production.set_cut(region.belts[belt], cut).unwrap();
        }
        let at_pad = |good| region.production.goods(region.sites[pad], good).unwrap();
        delivered += goods.map(|good| u64::from(at_pad(good))).sum::<u64>();
    }
    println!("{regions} regions, {way}: {delivered} goods delivered, {sums} sums");
}
