//! What the calculation of a region's production promises.

mod items;
mod layout;

use items::Items;
use layout::{Layout, Random, Region, cuts};
use slagfall_sim::production::{Deposit, Good, LongRun, Plan, Production, Refused, Working};

const SULPHUR: Good = Good(1);
const POWDER: Good = Good(2);
const CABLE: Good = Good(3);

fn drill(deposit: Option<u32>) -> Plan {
    Plan::Maker {
        takes: vec![],
        makes: (SULPHUR, 1),
        batch_seconds: 5,
        holds: 20,
        deposit: deposit.map(Deposit::new),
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
        let layout = Layout::random(&mut random, drills, workshops, 2);
        let mut watched = layout.build();
        // In every other region, drills go on slowly once their deposits are empty.
        for &site in &watched.sites {
            let percent = (seed % 2) as u32 * 30;
            watched.production.set_trickle(site, percent).unwrap();
        }
        // In some, the last belt from each building comes first.
        if seed % 3 == 0 {
            for &belt in &watched.belts {
                watched.production.set_first(belt, true).unwrap();
            }
        }
        if seed % 4 == 0 {
            watched.production.count_ends_once();
        }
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
                let site = region.sites[belt % pad];
                region.production.set_stopped(site, cut).unwrap();
            }
        }
    }
}

fn read_everything(region: &Region) {
    let saved = serde_json::to_string(&region.production).unwrap();
    let loaded: Production = serde_json::from_str(&saved).unwrap();
    assert_eq!(loaded, region.production);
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
        let layout = Layout::random(&mut random, 3, 6, 2);
        let mut region = layout.build();
        let mut worth: Vec<u32> = Vec::new();
        for plan in &layout.plans {
            if let Plan::Maker { takes, makes, .. } = plan {
                let inside = takes.iter().map(|&(good, n)| n * worth[good.0 as usize]);
                let inside: u32 = inside.sum();
                // Raw goods count 64, so that halving it for each of six workshops is exact.
                worth.push(if takes.is_empty() {
                    64
                } else {
                    inside / makes.1
                });
            }
        }
        let endless = |plan: &Plan| matches!(plan, Plan::Maker { takes, deposit: None, .. } if takes.is_empty());
        if layout.plans.iter().any(endless) {
            continue;
        }
        let total = |region: &Region| {
            let (mut whole, mut partly) = (0, 0);
            for &id in &region.sites {
                let left = region.production.deposit(id).unwrap();
                whole += 64 * left.map_or(0, Deposit::goods);
                partly += 64;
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

/// Compares deliveries to the pad with a model in which every item moves by itself. Goods on
/// their way and half-finished batches make a difference, and where goods come two at a time,
/// belts share them out less evenly there.
#[test]
fn deliveries_match_a_model_with_every_item_on_its_belt() {
    // The second number is how many goods in a thousand may arrive as another kind, and the third
    // is how many of one kind in one region.
    for (most_made, may_differ, worst_may) in [(1, 20, 30), (2, 40, 50)] {
        let (mut calculated, mut counted, mut apart, mut worst) = (0, 0, 0, 0);
        for seed in 0..40 {
            let mut random = Random(seed);
            let layout = Layout::random(&mut random, 3, 4, most_made);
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
                worst = worst.max(one.abs_diff(other));
            }
        }
        println!("{most_made} at most: calculated {calculated}, counted {counted}, apart {apart}");
        assert!(calculated.abs_diff(counted) * 100 < counted);
        assert!(apart * 1_000 < counted * may_differ, "{apart} of {counted}");
        assert!(worst <= worst_may, "{worst}");
    }
}

/// The flows in the long run are what comes to the pad over hours, also where stores fill and drain
/// in turn.
#[test]
fn flows_in_the_long_run_are_what_arrives_over_hours() {
    const HOURS: u32 = 10;
    let (mut lines, mut off) = (0, 0);
    for seed in 0..1_000 {
        let mut random = Random(seed);
        let mut layout = Layout::random(&mut random, 3, 5, 2);
        for plan in &mut layout.plans {
            if let Plan::Maker { deposit, .. } = plan {
                *deposit = None;
            }
        }
        let mut region = layout.build();
        let pad = layout.pad();
        let later = region.production.in_the_long_run(region.sites[pad]);
        region.production.advance_to(50_000);
        assert_eq!(
            later,
            region.production.in_the_long_run(region.sites[pad]),
            "seed {seed}"
        );
        let held =
            |region: &Region, good| region.production.goods(region.sites[pad], good).unwrap();
        let goods: Vec<_> = (0..pad as u16).map(Good).collect();
        let before: Vec<u32> = goods.iter().map(|&good| held(&region, good)).collect();
        region.production.advance_to(50_000 + HOURS * 36_000);
        for (good, before) in goods.into_iter().zip(before) {
            let came = held(&region, good) - before;
            let belts = layout.lines.iter().zip(&region.belts);
            let belts = belts.filter(|(line, _)| line.to == pad && line.good == good);
            let told: u32 = belts
                .map(|(_, &belt)| later.goods_an_hour(belt).unwrap())
                .sum();
            let apart = came.abs_diff(told * HOURS);
            lines += u32::from(came > 0);
            // Whole goods, and an hour's worth is rounded down for each belt.
            if apart > 2 * HOURS + 1 + came / 50 {
                off += 1;
                println!("seed {seed}: {came} came, not {}", told * HOURS);
            }
        }
    }
    println!("{off} of {lines}");
    assert!(off * 200 < lines, "{off} of {lines}");
}

/// What is kept is never out of date, whatever is cut or runs dry, and following goods on their way
/// does not work it out again.
#[test]
fn kept_flows_are_those_of_the_buildings_and_belts_as_they_are() {
    for seed in 0..200 {
        let mut random = Random(seed);
        let layout = Layout::random(&mut random, 3, 5, 2);
        let mut region = layout.build();
        let pad = region.sites[layout.pad()];
        let kept = LongRun::default();
        for (step, belt, cut) in cuts(&mut random, layout.lines.len(), 20) {
            for step in [step.saturating_sub(40), step] {
                region
                    .production
                    .advance_to(step.max(region.production.step()));
                let fresh = region.production.in_the_long_run(pad);
                kept.look(&region.production, pad, |later| {
                    assert_eq!(*later, fresh, "seed {seed}");
                });
            }
            region.production.set_cut(region.belts[belt], cut).unwrap();
        }
    }
}

/// A store beside the pad takes its share only until it is full.
#[test]
fn a_store_that_fills_up_takes_nothing_in_the_long_run() {
    let mut region = Production::new(0);
    let drill = region.add_site(drill(Some(50))).unwrap();
    let [pad, store] = [10, 10].map(|holds| region.add_site(pad(holds)).unwrap());
    let good = SULPHUR;
    let [to_pad, to_store] = [pad, store].map(|to| region.add_belt(drill, to, good, 60).unwrap());
    let now = region.goods_an_hour(to_pad).unwrap();
    assert_eq!(region.goods_an_hour(to_store), Ok(now));
    let later = region.in_the_long_run(pad);
    assert!(later.goods_an_hour(to_pad).unwrap() >= 2 * now);
    assert_eq!(later.goods_an_hour(to_store), Ok(0));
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
    assert_eq!(production.deposit(mine), Ok(Some(Deposit::new(0))));
    assert_eq!(production.working(mine), Ok(Working::Dry));
    assert_eq!(production.goods(store, POWDER), Ok(60));
    assert_eq!(production.next_change(), None);
}

#[test]
fn a_drill_can_go_on_slowly_once_its_deposit_is_empty() {
    let mut production = Production::new(0);
    let mine = production.add_site(drill(Some(120))).unwrap();
    let endless = production.add_site(drill(None)).unwrap();
    let store = production.add_site(pad(500)).unwrap();
    production.add_belt(mine, store, SULPHUR, 60).unwrap();
    assert_eq!(production.set_trickle(mine, 101), Err(Refused::BadPlan));
    production.set_trickle(mine, 25).unwrap();
    production.set_trickle(endless, 25).unwrap();

    // One in 5 seconds.
    production.advance_to(3_000);
    assert_eq!(production.goods(store, SULPHUR), Ok(60));
    production.advance_to(6_000);
    assert_eq!(production.goods(store, SULPHUR), Ok(120));
    assert_eq!(production.working(mine), Ok(Working::Dry));
    assert_eq!(production.made_an_hour(mine), Ok(180));
    // One in 20.
    production.advance_to(10_000);
    assert_eq!(production.goods(store, SULPHUR), Ok(140));
    assert_eq!(production.deposit(mine), Ok(Some(Deposit::new(0))));
    assert_eq!(production.made_an_hour(endless), Ok(0), "its store is full");
    assert_eq!(production.deposit(endless), Ok(None));

    // Never faster than at full speed, and never without a deposit.
    let saved = serde_json::to_value(&production).unwrap();
    let most = saved["sites"][0]["work"]["most"].as_u64().unwrap();
    for (site, trickle, fine) in [(0, most, true), (0, most + 1, false), (1, 1, false)] {
        let mut changed = saved.clone();
        changed["sites"][site]["work"]["trickle"] = trickle.into();
        let loaded = serde_json::from_value::<Production>(changed);
        assert_eq!(loaded.is_ok(), fine, "{site} {trickle}");
    }
}

#[test]
fn a_building_can_work_faster_or_use_less() {
    let mut production = Production::new(0);
    let mine = production.add_site(drill(None)).unwrap();
    let shop = production.add_site(workshop(10)).unwrap();
    let store = production.add_site(pad(500)).unwrap();
    production.add_belt(mine, shop, SULPHUR, 60).unwrap();
    let last = production.add_belt(shop, store, POWDER, 60).unwrap();
    assert_eq!(production.goods_an_hour(last), Ok(360));

    // The drill is what limits it, so half the sulphur for a batch makes twice as much.
    production.set_work(shop, &[1], 10, 200).unwrap();
    assert_eq!(production.goods_an_hour(last), Ok(720));
    assert_eq!(production.works_like(shop, &[1], 10, 200), Ok(true));
    assert_eq!(production.works_like(shop, &[2], 10, 200), Ok(false));
    assert_eq!(production.works_like(shop, &[1], 10, 100), Ok(false));
    production.set_work(shop, &[2], 10, 100).unwrap();
    assert_eq!(production.goods_an_hour(last), Ok(360));

    let bad = Err(Refused::BadPlan);
    for (takes, percent) in [(&[][..], 100), (&[0], 100), (&[1_000], 100), (&[2], 0)] {
        assert_eq!(production.set_work(shop, takes, 10, percent), bad);
    }
    assert_eq!(
        production.set_work(store, &[], 10, 100),
        bad,
        "it only stores"
    );
    assert_eq!(production.goods_an_hour(last), Ok(360), "nothing changed");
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
    for plan in [workshop(0), pad(0), drill(Some(1_000_001))] {
        assert_eq!(production.add_site(plan), Err(Refused::BadPlan));
    }
    assert_eq!(production.put(store, POWDER, 51), Err(Refused::NoRoom));
    assert_eq!(production, before);

    production.remove_site(store).unwrap();
    assert_eq!(production.goods(store, POWDER), Err(Refused::NoSuchSite));
    assert!(production.add_belt(other, shop, SULPHUR, 60).is_ok());
}

#[test]
fn a_stopped_building_keeps_its_goods_and_nothing_moves_to_or_from_it() {
    let mut production = Production::new(0);
    let mine = production.add_site(drill(None)).unwrap();
    let shop = production.add_site(workshop(5)).unwrap();
    let store = production.add_site(pad(500)).unwrap();
    let first = production.add_belt(mine, shop, SULPHUR, 60).unwrap();
    let last = production.add_belt(shop, store, POWDER, 60).unwrap();
    production.advance_to(1_000);
    let there = |production: &Production| {
        let goods = [(shop, SULPHUR), (shop, POWDER), (store, POWDER)];
        goods.map(|(site, good)| production.goods(site, good).unwrap())
    };

    production.set_stopped(shop, true).unwrap();
    let before = there(&production);
    assert_eq!(production.working(shop), Ok(Working::Stopped));
    assert_eq!(production.goods_an_hour(first), Ok(0));
    assert_eq!(production.goods_an_hour(last), Ok(0));
    production.advance_to(5_000);
    assert_eq!(there(&production), before);
    assert_eq!(production.working(mine), Ok(Working::Blocked));

    production.set_stopped(shop, false).unwrap();
    assert!(production.goods_an_hour(last).unwrap() > 0);
}

#[test]
fn a_deposit_can_be_passed_from_drill_to_drill() {
    let mut production = Production::new(0);
    let store = production.add_site(pad(500)).unwrap();
    let mut left = Deposit::new(50);
    for turn in 1..=100 {
        let mut plan = drill(None);
        if let Plan::Maker { deposit, .. } = &mut plan {
            *deposit = Some(left);
        }
        let mine = production.add_site(plan).unwrap();
        production.add_belt(mine, store, SULPHUR, 60).unwrap();
        // Never a whole number of batches.
        production.advance_to(turn * 37);
        left = production.deposit(mine).unwrap().unwrap();
        production.remove_site(mine).unwrap();
    }
    assert_eq!(left, Deposit::new(0));
    assert_eq!(production.goods(store, SULPHUR), Ok(50));
}

/// A changed save must be refused, or go on without a crash.
#[test]
fn no_changed_number_in_a_save_can_cause_a_crash() {
    let mut random = Random(5);
    let layout = Layout::random(&mut random, 3, 3, 2);
    let mut region = layout.build();
    for &site in &region.sites {
        region.production.set_trickle(site, 30).unwrap();
    }
    region.production.advance_to(1_234);
    let saved = serde_json::to_value(&region.production).unwrap();
    let mut places = Vec::new();
    find_numbers(&saved, String::new(), &mut places);
    let mut refused = 0;
    for place in &places {
        for number in [0, 1, 7, 1_000_000_000, u64::from(u32::MAX), u64::MAX] {
            let mut changed = saved.clone();
            *changed.pointer_mut(place).unwrap() = number.into();
            match serde_json::from_value::<Production>(changed) {
                Ok(mut production) => production.advance_to(production.step().max(9_000)),
                Err(_) => refused += 1,
            }
        }
    }
    assert!(refused > places.len() * 2, "{refused} of {}", places.len());

    // The last belt turned round makes a loop.
    let mut changed = saved;
    let belts = changed["belts"].as_array_mut().unwrap();
    let mut back = belts[0].clone();
    (back["from"], back["to"]) = (back["to"].clone(), back["from"].clone());
    belts.push(back);
    assert!(serde_json::from_value::<Production>(changed).is_err());
}

fn find_numbers(value: &serde_json::Value, place: String, found: &mut Vec<String>) {
    match value {
        serde_json::Value::Number(_) => found.push(place),
        serde_json::Value::Array(list) => {
            for (index, value) in list.iter().enumerate() {
                find_numbers(value, format!("{place}/{index}"), found);
            }
        }
        serde_json::Value::Object(fields) => {
            for (name, value) in fields {
                find_numbers(value, format!("{place}/{name}"), found);
            }
        }
        _ => {}
    }
}

#[test]
fn a_building_names_the_goods_it_lacks_and_not_those_it_is_full_of() {
    let mut production = Production::new(0);
    let mine = production.add_site(drill(None)).unwrap();
    let shop = Plan::Maker {
        takes: vec![(SULPHUR, 1), (CABLE, 1)],
        makes: (POWDER, 1),
        batch_seconds: 5,
        holds: 20,
        deposit: None,
    };
    let shop = production.add_site(shop).unwrap();
    production.add_belt(mine, shop, SULPHUR, 60).unwrap();
    production.advance_to(5_000);
    assert_eq!(production.goods(shop, SULPHUR), Ok(20));
    assert_eq!(production.working(shop), Ok(Working::Short(CABLE)));
}

#[test]
fn a_belt_carries_what_a_blocked_one_beside_it_leaves_and_then_stays_steady() {
    let mut production = Production::new(0);
    let mine = production.add_site(drill(None)).unwrap();
    let store = production.add_site(pad(100_000)).unwrap();
    let shop = production.add_site(workshop(5)).unwrap();
    let steady = production.add_belt(mine, store, SULPHUR, 60).unwrap();
    production.add_belt(mine, shop, SULPHUR, 60).unwrap();
    // Nothing takes the powder away, so the workshop fills up.
    production.advance_to(20_000);
    assert_eq!(production.goods(shop, POWDER), Ok(20));
    assert_eq!(production.goods_an_hour(steady), Ok(720));
    // The next change is when the pad is full, at one in 50 steps.
    assert!(production.next_change().unwrap() > 4_000_000);
}

#[test]
fn a_belt_that_comes_first_takes_all_it_can_and_the_others_share_the_rest() {
    let mut production = Production::new(0);
    let mine = production.add_site(drill(None)).unwrap();
    let ends = [10, 1_000, 1_000].map(|holds| production.add_site(pad(holds)).unwrap());
    // The first one is too slow for all that the drill digs, which is 12 in a minute.
    let belts = ends.map(|end| {
        let goods_a_minute = if end == ends[0] { 8 } else { 60 };
        production
            .add_belt(mine, end, SULPHUR, goods_a_minute)
            .unwrap()
    });
    let hourly =
        |production: &Production| belts.map(|belt| production.goods_an_hour(belt).unwrap());
    assert_eq!(hourly(&production), [240, 240, 240]);
    production.set_first(belts[0], true).unwrap();
    assert_eq!(hourly(&production), [480, 120, 120]);
    assert_eq!(production.is_first(belts[0]), Ok(true));
    let saved = serde_json::to_string(&production).unwrap();
    let loaded: Production = serde_json::from_str(&saved).unwrap();
    assert_eq!(loaded, production);
    // Once its store is full, the others get everything.
    production.advance_to(2_000);
    assert_eq!(hourly(&production), [0, 360, 360]);
    production.set_first(belts[1], true).unwrap();
    assert_eq!(production.is_first(belts[0]), Ok(false));
    assert_eq!(hourly(&production), [0, 720, 0]);
    production.set_cut(belts[1], true).unwrap();
    assert_eq!(hourly(&production), [0, 0, 720]);
    // Two that both come first make no sense.
    let twice = saved.replace("\"cut\":false,", "\"cut\":false,\"first\":true,");
    let twice = twice.replace("\"first\":true,\"first\":true,", "\"first\":true,");
    let why = serde_json::from_str::<Production>(&twice).unwrap_err();
    assert!(why.to_string().contains("comes first"), "{why}");
}

/// The workshop is full of sulphur but has no cable, so it is only found to be blocked after the
/// goods have been shared out.
#[test]
fn a_belt_beside_a_workshop_that_lacks_other_goods_stays_steady() {
    for pads_in_a_row in [1, 8] {
        let mut production = Production::new(0);
        let mine = production.add_site(drill(None)).unwrap();
        let shop = Plan::Maker {
            takes: vec![(SULPHUR, 1), (CABLE, 1)],
            makes: (POWDER, 1),
            batch_seconds: 5,
            holds: 20,
            deposit: None,
        };
        let shop = production.add_site(shop).unwrap();
        production.add_belt(mine, shop, SULPHUR, 60).unwrap();
        let mut last = mine;
        let mut belts = Vec::new();
        for number in 1..=pads_in_a_row {
            let holds = if number == pads_in_a_row { 100_000 } else { 20 };
            let next = production.add_site(pad(holds)).unwrap();
            belts.push(production.add_belt(last, next, SULPHUR, 60).unwrap());
            last = next;
        }
        production.advance_to(20_000);
        let mut changes = 0;
        while let Some(change) = production.next_change()
            && change < 120_000
        {
            production.advance_to(change);
            changes += 1;
        }
        assert!(changes <= 2, "{changes} changes with {pads_in_a_row}");
        for &belt in &belts {
            assert_eq!(production.goods_an_hour(belt), Ok(720));
        }
    }
}

#[test]
fn a_drill_that_makes_several_at_a_time_digs_its_whole_deposit() {
    let mut production = Production::new(0);
    let mut plan = drill(Some(120));
    if let Plan::Maker { makes, .. } = &mut plan {
        makes.1 = 3;
    }
    let mine = production.add_site(plan).unwrap();
    let store = production.add_site(pad(500)).unwrap();
    production.add_belt(mine, store, SULPHUR, 60).unwrap();
    assert_eq!(production.deposit(mine), Ok(Some(Deposit::new(120))));
    production.advance_to(1_000);
    assert_eq!(production.goods(store, SULPHUR), Ok(60));
    production.advance_to(10_000);
    assert_eq!(production.goods(store, SULPHUR), Ok(120));
}
