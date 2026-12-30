//! What the calculation of a region's production promises.

mod items;
mod layout;

use items::Items;
use layout::{Layout, Random, Region, cuts};
use slagfall_sim::production::{Good, Plan, Production, Refused, Working};

const SULPHUR: Good = Good(1);
const POWDER: Good = Good(2);
const CABLE: Good = Good(3);

fn drill(deposit: Option<u32>) -> Plan {
    Plan::Maker {
        takes: vec![],
        makes: (SULPHUR, 1),
        batch_seconds: 5,
        holds: 20,
        deposit,
    }
}

fn workshop(batch_seconds: u32) -> Plan {
    Plan::Maker {
        takes: vec![(SULPHUR, 2)],
        makes: (POWDER, 1),
        batch_seconds,
        holds: 20,
        deposit: None,
    }
}

fn pad(holds: u32) -> Plan {
    Plan::Store {
        goods: vec![SULPHUR, POWDER],
        holds,
    }
}

#[test]
fn a_region_ends_up_the_same_however_its_time_is_divided() {
    for seed in 0..60 {
        let mut random = Random(seed);
        let (drills, workshops) = (random.between(1, 4), random.between(0, 6));
        let layout = Layout::random(&mut random, drills, workshops);
        let mut watched = layout.build();
        let mut away = watched.clone();
        let mut visited = watched.clone();
        let pad = layout.pad();
        for (step, belt, cut) in cuts(&mut random, layout.lines.len(), 3) {
            while watched.production.step() < step {
                let next = watched.production.step() + 1;
                watched.production.advance_to(next);
            }
            away.production.advance_to(step);
            while visited.production.step() < step {
                let stop = visited.production.step() + random.between(1, 400);
                visited.production.advance_to(stop.min(step));
                read_everything(&visited);
            }
            assert_eq!(watched.production, away.production, "seed {seed}");
            assert_eq!(watched.production, visited.production, "seed {seed}");

            // Spending and bringing goods, as well as cuts.
            let good = Good(random.below(drills) as u16);
            let spends = random.below(3);
            for region in [&mut watched, &mut away, &mut visited] {
                let site = region.sites[pad];
                let _ = region.production.take(site, good, spends * 4);
                region.production.put(site, good, spends).unwrap();
                region.production.set_cut(region.belts[belt], cut).unwrap();
            }
        }
    }
}

fn read_everything(region: &Region) {
    for &site in &region.sites {
        region.production.working(site).unwrap();
        region.production.deposit(site).unwrap();
    }
    for &belt in &region.belts {
        region.production.goods_an_hour(belt).unwrap();
    }
}

/// Counts everything in raw goods, because a workshop's goods are worth what went into them.
#[test]
fn nothing_appears_or_disappears() {
    for seed in 0..60 {
        let mut random = Random(seed);
        let layout = Layout::random(&mut random, 3, 6);
        let mut region = layout.build();
        let mut worth: Vec<u32> = Vec::new();
        for plan in &layout.plans {
            if let Plan::Maker { takes, .. } = plan {
                let inside = takes.iter().map(|&(good, n)| n * worth[good.0 as usize]);
                worth.push(inside.sum::<u32>().max(1));
            }
        }
        let endless = |plan: &Plan| matches!(plan, Plan::Maker { takes, deposit: None, .. } if takes.is_empty());
        if layout.plans.iter().any(endless) {
            continue;
        }
        let total = |region: &Region| {
            let (mut whole, mut partly) = (0, 0);
            for &id in &region.sites {
                whole += region.production.deposit(id).unwrap().unwrap_or(0);
                partly += 1;
                for (good, worth) in worth.iter().enumerate() {
                    if let Ok(goods) = region.production.goods(id, Good(good as u16)) {
                        whole += goods * worth;
                        partly += worth;
                    }
                }
            }
            (whole, partly)
        };
        let (start, _) = total(&region);
        for (step, belt, cut) in cuts(&mut random, layout.lines.len(), 5) {
            region.production.advance_to(step);
            region.production.set_cut(region.belts[belt], cut).unwrap();
            let (now, partly) = total(&region);
            assert!(now <= start && start < now + partly, "seed {seed}");
        }
    }
}

/// Compares deliveries to the pad with a model in which every item moves by itself.
#[test]
fn deliveries_match_a_model_with_every_item_on_its_belt() {
    let (mut calculated, mut counted, mut apart, mut worst) = (0, 0, 0, (0, 0, 0));
    for seed in 0..40 {
        let mut random = Random(seed);
        let layout = Layout::random(&mut random, 3, 4);
        let mut region = layout.build();
        let mut items = Items::new(&layout);
        for (step, belt, cut) in cuts(&mut random, layout.lines.len(), 10) {
            region.production.advance_to(step);
            items.advance_to(step);
            region.production.set_cut(region.belts[belt], cut).unwrap();
            items.set_cut(belt, cut);
        }
        region.production.advance_to(19_500);
        items.advance_to(19_500);
        let pad = layout.pad();
        for good in (0..pad as u16).map(Good) {
            let one = region.production.goods(region.sites[pad], good).unwrap();
            let other = items.goods(pad, good);
            calculated += one;
            counted += other;
            apart += one.abs_diff(other);
            worst = worst.max((one.abs_diff(other), one, other));
        }
    }
    println!("calculated {calculated}, counted {counted}, apart {apart}, worst {worst:?}");
    // Goods on their way and half-finished batches are the difference.
    assert!(calculated.abs_diff(counted) * 100 < counted);
    assert!(apart * 50 < counted, "{apart} of {counted}");
    assert!(worst.0 <= 30, "{worst:?}");
}

#[test]
fn a_whole_deposit_reaches_the_pad_to_the_last_grain() {
    let mut production = Production::new(0);
    let mine = production.add_site(drill(Some(120))).unwrap();
    let shop = production.add_site(workshop(7)).unwrap();
    let store = production.add_site(pad(500)).unwrap();
    production.add_belt(mine, shop, SULPHUR, 60).unwrap();
    production.add_belt(shop, store, POWDER, 60).unwrap();

    production.advance_to(3_000);
    assert_eq!(production.goods(store, POWDER), Ok(30));
    production.advance_to(100_000);
    assert_eq!(production.deposit(mine), Ok(Some(0)));
    assert_eq!(production.working(mine), Ok(Working::Dry));
    assert_eq!(production.goods(store, POWDER), Ok(60));
    assert_eq!(production.next_change(), None);
}

#[test]
fn a_full_store_stops_the_whole_line_and_spending_starts_it_again() {
    let mut production = Production::new(0);
    let mine = production.add_site(drill(None)).unwrap();
    let shop = production.add_site(workshop(10)).unwrap();
    let store = production.add_site(pad(15)).unwrap();
    production.add_belt(mine, shop, SULPHUR, 60).unwrap();
    let last = production.add_belt(shop, store, POWDER, 60).unwrap();
    assert_eq!(production.goods_an_hour(last), Ok(360));

    production.advance_to(50_000);
    assert_eq!(production.goods(store, POWDER), Ok(15));
    assert_eq!(production.goods(shop, POWDER), Ok(20));
    assert_eq!(production.goods(mine, SULPHUR), Ok(20));
    assert_eq!(production.working(mine), Ok(Working::Blocked));
    assert_eq!(production.goods_an_hour(last), Ok(0));

    assert_eq!(production.take(store, POWDER, 16), Err(Refused::NotEnough));
    production.take(store, POWDER, 5).unwrap();
    assert!(production.goods_an_hour(last).unwrap() > 0);
    production.advance_to(50_100);
    assert_eq!(production.goods(store, POWDER), Ok(15));
}

#[test]
fn a_cut_belt_starves_what_comes_after_it() {
    let mut production = Production::new(0);
    let mine = production.add_site(drill(None)).unwrap();
    let shop = production.add_site(workshop(5)).unwrap();
    let store = production.add_site(pad(500)).unwrap();
    let first = production.add_belt(mine, shop, SULPHUR, 60).unwrap();
    production.add_belt(shop, store, POWDER, 60).unwrap();
    // It could use twice what the drill gives.
    assert_eq!(production.working(shop), Ok(Working::Short(SULPHUR)));

    production.advance_to(1_000);
    let before = production.goods(store, POWDER).unwrap();
    production.set_cut(first, true).unwrap();
    production.advance_to(2_000);
    assert!(production.goods(store, POWDER).unwrap() <= before + 1);
    production.set_cut(first, false).unwrap();
    production.advance_to(3_000);
    // The 20 that waited in the drill come on top of a thousand steps of digging.
    let after = production.goods(store, POWDER).unwrap() - before;
    assert!((19..=20).contains(&after), "{after}");
}

#[test]
fn belts_share_evenly_and_pass_on_what_one_cannot_take() {
    let mut production = Production::new(0);
    let mine = production.add_site(drill(None)).unwrap();
    let small = production.add_site(pad(10)).unwrap();
    let large = production.add_site(pad(1_000)).unwrap();
    let one = production.add_belt(mine, small, SULPHUR, 60).unwrap();
    let other = production.add_belt(mine, large, SULPHUR, 60).unwrap();
    assert_eq!(production.goods_an_hour(one), Ok(360));
    assert_eq!(production.goods_an_hour(other), Ok(360));
    production.advance_to(1_001);
    assert_eq!(production.goods_an_hour(one), Ok(0));
    assert_eq!(production.goods_an_hour(other), Ok(720));
}

#[test]
fn plans_and_belts_that_cannot_work_are_refused() {
    let mut production = Production::new(0);
    let mine = production.add_site(drill(None)).unwrap();
    let shop = production.add_site(workshop(5)).unwrap();
    let store = production.add_site(pad(50)).unwrap();
    let other = production.add_site(pad(50)).unwrap();
    production.add_belt(store, other, POWDER, 60).unwrap();
    let before = production.clone();

    let mut belt = |from, to, good, rate| production.add_belt(from, to, good, rate).err();
    assert_eq!(belt(mine, shop, POWDER, 60), Some(Refused::WrongGoods));
    assert_eq!(belt(shop, store, SULPHUR, 60), Some(Refused::WrongGoods));
    assert_eq!(belt(store, shop, CABLE, 60), Some(Refused::WrongGoods));
    assert_eq!(belt(other, store, SULPHUR, 60), Some(Refused::Loop));
    assert_eq!(belt(store, store, SULPHUR, 60), Some(Refused::Loop));
    assert_eq!(belt(mine, shop, SULPHUR, 0), Some(Refused::BadPlan));
    for plan in [workshop(0), pad(0), drill(Some(0))] {
        assert_eq!(production.add_site(plan), Err(Refused::BadPlan));
    }
    assert_eq!(production.put(store, POWDER, 51), Err(Refused::NoRoom));
    assert_eq!(production, before);

    production.remove_site(store).unwrap();
    assert_eq!(production.goods(store, POWDER), Err(Refused::NoSuchSite));
    assert!(production.add_belt(other, shop, SULPHUR, 60).is_ok());
}
