//! How automatic players make charges: a drill, a workshop beside it, and a belt to the pad.

use slagfall_sim::{
    BuildingOrder, BuildingView, ChainOrder, ChargeOrder, CrewView, Order, Phase, Sim, Snapshot,
    TaskKind,
};

use super::within;

const DRILL: &str = "sulphur_drill";
const WORKSHOP: &str = "powder_workshop";

/// What the chain costs, with some for belts.
fn price(now: &Snapshot) -> u32 {
    let kinds = now.buildings.iter().flat_map(|all| &all.kinds);
    let works = kinds.filter(|kind| kind.kind == DRILL || kind.kind == WORKSHOP);
    15 + works.map(|kind| kind.price.metal).sum::<u32>()
}

pub fn guns(now: &Snapshot) -> usize {
    let placed = now.buildings.iter().flat_map(|all| &all.placed);
    placed.filter(|one| one.gun.is_some()).count()
}

fn of_kind<'a>(now: &'a Snapshot, kind: &str) -> Option<&'a BuildingView> {
    now.buildings.as_ref()?.placed.iter().find(|one| one.kind == kind)
}

fn place(kind: &str, (x, y): (i32, i32)) -> Order {
    Order::Buildings(BuildingOrder::PlaceBuilding {
        kind: kind.into(),
        x,
        y,
    })
}

fn belt(now: &Snapshot, from: u32, to: Option<u32>) -> Option<Order> {
    let belts = &now.chains.as_ref()?.belts;
    let stands = belts.iter().any(|one| one.from == from && one.to == to);
    (!stands).then_some(Order::Chains(ChainOrder::LayBelt {
        from,
        to,
        bend_x: None,
        bend_y: None,
    }))
}

/// The next step of the chain. `Err` while it saves up for it.
pub fn build(sim: &Sim, now: &Snapshot) -> Result<Option<Order>, ()> {
    let Some(chains) = now.chains.as_ref().filter(|_| now.charges.is_some()) else {
        return Ok(None);
    };
    if now.phase != Phase::Calm {
        // Keeps what it has for the chain.
        let saves = of_kind(now, WORKSHOP).is_none()
            && now.fall + 2 <= now.last_fall
            && chains.deposits.iter().any(|one| one.left > 0);
        return if saves { Err(()) } else { Ok(None) };
    }
    let pad = (now.pad.x, now.pad.y);
    let Some(drill) = of_kind(now, DRILL) else {
        // Not worth it for the last two falls.
        if now.fall + 2 > now.last_fall {
            return Ok(None);
        }
        let free = chains.deposits.iter().filter(|one| {
            let spot = sim.building_spot(DRILL, one.x, one.y);
            one.left > 0 && spot.is_some_and(|spot| spot.refused.is_none())
        });
        let far = |x: i32, y: i32| i64::from(x - pad.0).pow(2) + i64::from(y - pad.1).pow(2);
        let Some(best) = free.min_by_key(|one| far(one.x, one.y)) else {
            return Ok(None);
        };
        return if now.metal < price(now) {
            Err(())
        } else {
            Ok(Some(place(DRILL, (best.x, best.y))))
        };
    };
    let Some(workshop) = of_kind(now, WORKSHOP) else {
        let spots = (-5..=5).flat_map(|x| (-5..=5).map(move |y| (x * 256, y * 256)));
        let far = |(x, y): (i32, i32), to: (i32, i32)| {
            let (dx, dy) = (i64::from(x - to.0), i64::from(y - to.1));
            (dx * dx + dy * dy).isqrt()
        };
        let drill = (drill.x, drill.y);
        let free = spots
            .map(|(x, y)| (pad.0 + x, pad.1 + y))
            .filter(|&(x, y)| {
                let spot = sim.building_spot(WORKSHOP, x, y);
                spot.is_some_and(|spot| spot.refused.is_none())
            });
        return Ok(free
            .min_by_key(|&at| far(at, drill) + far(at, pad))
            .map(|at| place(WORKSHOP, at)));
    };
    Ok(belt(now, drill.id, Some(workshop.id)).or_else(|| belt(now, workshop.id, None)))
}

/// Mends the chain with the last crew, because the first one repairs the pad and raises walls. `Some(None)` while that goes on.
pub fn mend(now: &Snapshot, crew: &CrewView) -> Option<Option<Order>> {
    let chains = now.chains.as_ref()?;
    let last = now.crews.iter().rev().find(|one| one.health > 0)?.id;
    if crew.id != last || now.metal == 0 || now.phase != Phase::Calm {
        return None;
    }
    if matches!(crew.task, TaskKind::RepairBelt | TaskKind::RepairBuilding) {
        return Some(None);
    }
    let hurt = [DRILL, WORKSHOP].into_iter().filter_map(|kind| of_kind(now, kind));
    if let Some(one) = hurt.into_iter().find(|one| one.health == 0) {
        return Some(Some(Order::Buildings(BuildingOrder::RepairBuilding {
            crew: crew.id,
            building: one.id,
        })));
    }
    let cut = chains.belts.iter().find(|belt| !belt.cuts.is_empty())?;
    Some(Some(Order::Chains(ChainOrder::RepairBelt {
        crew: crew.id,
        belt: cut.id,
    })))
}

/// A crew near the pad takes a charge along before a fall, if there is one for it.
pub fn fetch(now: &Snapshot, crew: &CrewView, rules: &slagfall_sim::Rules) -> Option<Option<Order>> {
    let (chains, charges) = (now.chains.as_ref()?, now.charges.as_ref()?);
    if crew.task == TaskKind::FetchCharge {
        return Some(None);
    }
    let stock = chains.pad.iter().find(|one| one.goods == charges.goods)?;
    let others = now.crews.iter().filter(|one| one.task == TaskKind::FetchCharge);
    // Guns come first, while another wave is still to set off.
    let powder = rules.guns.as_ref().and_then(|all| all.powder.as_ref());
    let wave = now.waves.as_ref().is_some_and(|waves| waves.coming.is_some());
    let kept = powder.filter(|_| wave).map_or(0, |one| one.goods_each * guns(now) as u32);
    let enough = stock.count >= kept + charges.goods_each * (1 + others.count() as u32);
    let near = within(2_000, (crew.x, crew.y), (now.pad.x, now.pad.y));
    (enough && near && now.phase != Phase::Calm && !charges.crews.contains(&crew.id)).then_some(
        Some(Order::Charges(ChargeOrder::FetchCharge {
            crew: crew.id,
            building: None,
        })),
    )
}

/// Whether the whole line has been built.
pub fn stands(now: &Snapshot) -> bool {
    of_kind(now, WORKSHOP).is_some() && now.chains.as_ref().is_some_and(|all| all.belts.len() >= 2)
}
