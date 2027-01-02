//! How automatic players use fighters.

use slagfall_sim::{FighterOrder, FightersView, HomeReason, Order, Phase, RamOrder, Snapshot};

use super::defend::{far, wave, way};

/// How far from the pad they wait for a wave. The shield at the pad covers them there, guns beside
/// the pad reach past them, and a wall stands in front of them, which no enemy hits over.
const FROM_PAD: i64 = 500;

/// One with less than this part of its health stays at home to mend, in percent.
const FIT: u32 = 50;

/// One to pay for now. `Err` if it is saving up for one.
pub fn buy(most: usize, rams: usize, now: &Snapshot) -> Result<Option<Order>, ()> {
    let Some(fighters) = &now.fighters else {
        return Ok(None);
    };
    let have_rams = now.rams.as_ref();
    let on_order = have_rams.map_or(0, |rams| rams.ready_at_steps.len());
    let have = fighters.all.len() + fighters.ready_at_steps.len() + on_order;
    let ram = have_rams.filter(|have| have.all.len() + on_order < rams);
    if wave(now).is_none() || have >= most.min(fighters.most as usize) {
        return Ok(None);
    }
    if now.metal < ram.map_or(fighters.metal_cost, |ram| ram.metal_cost) {
        return Err(());
    }
    Ok(Some(match ram {
        Some(_) => Order::Rams(RamOrder::BuyRam),
        None => Order::Fighters(FighterOrder::BuyFighter),
    }))
}

/// All that are fit go to where the next wave comes past, with one order. They stay there until a
/// wave comes another way.
pub fn send(now: &Snapshot) -> Option<Order> {
    let fighters = now.fighters.as_ref()?;
    let wave = wave(now)?;
    // One that is not here yet can wait until the fall before it is over, and so can they.
    let is_here = now.waves.as_ref()?.here.is_some();
    if !is_here && now.phase != Phase::Calm {
        return None;
    }
    // A wave that comes past in the fall is met at the shield, so they have to go out again.
    let pad = (now.pad.x, now.pad.y);
    let places = way(now, wave).into_iter();
    let (x, y) = places.min_by_key(|&place| (far(place, pad) - FROM_PAD).abs())?;
    let wanted = wanted(fighters, (x, y), is_here);
    (!wanted.is_empty()).then_some(Order::Fighters(FighterOrder::SendFighters {
        fighters: wanted,
        x,
        y,
    }))
}

fn wanted(fighters: &FightersView, at: (i32, i32), is_here: bool) -> Vec<u32> {
    let fit = fighters.all.iter().filter(|one| {
        let is_there = far((one.post_x, one.post_y), at) < 400;
        let hides = one.home.is_some() && is_here;
        one.health * 100 >= fighters.max_health * FIT
            && one.home != Some(HomeReason::Damage)
            && (!is_there || hides)
    });
    fit.map(|one| one.id).collect()
}
