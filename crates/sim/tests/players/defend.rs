//! How automatic players use guns and walls against enemies.

use slagfall_sim::{
    BeaconOrder, BuildingOrder, BuildingView, CrewView, GunOrder, MAP_SIZE, Order, Phase, Sim,
    Snapshot, TaskKind, WallOrder, WallView, WaveView,
};

use super::within;

/// What a player puts up against enemies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Defend {
    /// The most guns it buys.
    pub guns: usize,
    /// Raises the wall that the next wave comes to while it has fewer than two guns, and fights
    /// beside it.
    pub walls: bool,
    /// Raises the wall on the side that the fall leans to instead, and puts the beacon outside it.
    pub routine: bool,
    /// Guns on top of those, out of reach of the outpost's powder, beside the wave's way.
    pub far: usize,
    /// Whether those get powder.
    pub far_powder: bool,
    /// Leaves those where they are, instead of moving them for each wave.
    pub far_stays: bool,
    /// Puts those where they reach the machines that stop at the wall.
    pub far_at_wall: bool,
    /// Raises the wall with two guns too.
    pub keeps_wall: bool,
}

impl Defend {
    pub const NOTHING: Self = Self {
        guns: 0,
        walls: false,
        routine: false,
        far: 0,
        far_powder: true,
        far_stays: false,
        far_at_wall: false,
        keeps_wall: false,
    };
    pub const BOTH: Self = Self {
        guns: 2,
        walls: true,
        routine: false,
        far: 0,
        far_powder: true,
        far_stays: false,
        far_at_wall: false,
        keeps_wall: false,
    };
}

type At = (i32, i32);

/// How far the outpost's powder reaches, in the plan for guns further out.
const NEAR: i32 = 2_048;

/// The wall that a gun far out should reach past.
fn held(plan: Defend, now: &Snapshot, next: &WaveView) -> Option<At> {
    let wall = wall(now, next).filter(|_| plan.far_at_wall)?;
    Some((wall.x, wall.y))
}

fn is_out(now: &Snapshot, one: &BuildingView) -> bool {
    !within(NEAR, (one.x, one.y), (now.pad.x, now.pad.y))
}

pub fn far(a: At, b: At) -> i64 {
    let (dx, dy) = (i64::from(a.0 - b.0), i64::from(a.1 - b.1));
    (dx * dx + dy * dy).isqrt()
}

/// The wave that is here, or else the next one.
pub fn wave(now: &Snapshot) -> Option<&WaveView> {
    let waves = now.waves.as_ref()?;
    waves.here.as_ref().or(waves.coming.as_ref())
}

/// Places along the way of a wave, about 100 apart, up to the edge of the pad.
pub fn way(now: &Snapshot, wave: &WaveView) -> Vec<At> {
    let pad = (now.pad.x, now.pad.y);
    let mut places = Vec::new();
    for pair in wave.route.windows(2) {
        let (from, to) = ((pair[0].x, pair[0].y), (pair[1].x, pair[1].y));
        let parts = (far(from, to) / 100).max(1) as i32;
        places.extend((0..=parts).map(|part| {
            (
                from.0 + (to.0 - from.0) * part / parts,
                from.1 + (to.1 - from.1) * part / parts,
            )
        }));
    }
    places.retain(|&place| far(place, pad) >= i64::from(now.pad.radius));
    places
}

/// The wall that this wave comes to.
pub fn wall<'a>(now: &'a Snapshot, wave: &WaveView) -> Option<&'a WallView> {
    let walls = now.walls.as_ref()?;
    let pad = (now.pad.x, now.pad.y);
    let ring = far((walls.sides[0].x, walls.sides[0].y), pad);
    let way = way(now, wave);
    let at = way.iter().find(|&&place| far(place, pad) <= ring)?;
    walls
        .sides
        .iter()
        .min_by_key(|wall| far((wall.x, wall.y), *at))
}

/// How much of the way a gun here can shoot at, or `None` if enemies would hit it.
fn worth(now: &Snapshot, way: &[At], reach: i32, at: At) -> Option<usize> {
    let safe = i64::from(now.waves.as_ref()?.reach) + 100;
    way.iter().all(|&place| far(place, at) > safe).then(|| {
        way.iter()
            .filter(|&&place| within(reach, at, place))
            .count()
    })
}

/// The best place near the pad, where its shield covers a gun.
fn best(now: &Snapshot, way: &[At], reach: i32, out: Option<Option<At>>, free: impl Fn(At) -> bool) -> Option<(usize, At)> {
    if let Some(holds) = out {
        let pad = (now.pad.x, now.pad.y);
        let spots = (-14..=14).flat_map(|x| (-14..=14).map(move |y| (pad.0 + x * 256, pad.1 + y * 256)));
        let mut all: Vec<(usize, i64, At)> = spots
            .filter(|&at| !within(NEAR, at, pad) && within(3_600, at, pad))
            .filter(|&at| holds.is_none_or(|wall| within(reach - 400, at, wall)))
            .filter(|at| (0..MAP_SIZE).contains(&at.0) && (0..MAP_SIZE).contains(&at.1))
            .filter_map(|at| Some((worth(now, way, reach, at)?, -far(at, pad), at)))
            .collect();
        all.sort_unstable_by(|a, b| b.cmp(a));
        return all.into_iter().find(|&(_, _, at)| free(at)).map(|(worth, _, at)| (worth, at));
    }
    let pad = (now.pad.x, now.pad.y);
    let spots = (-4..=4).flat_map(|x| (-4..=4).map(move |y| (pad.0 + x * 256, pad.1 + y * 256)));
    let inside = |at: &At| (0..MAP_SIZE).contains(&at.0) && (0..MAP_SIZE).contains(&at.1);
    spots
        .filter(|&at| within(900, at, pad))
        .filter(inside)
        .filter(|&at| free(at))
        .filter_map(|at| Some((worth(now, way, reach, at)?, at)))
        .max()
}

/// Guns to pay for now, one at a time. `Err` if it is saving up for one.
pub fn buy(plan: Defend, sim: &Sim, now: &Snapshot) -> Result<Option<Order>, ()> {
    let (Some(buildings), Some(wave)) = (&now.buildings, wave(now)) else {
        return Ok(None);
    };
    let Some((kind, gun)) = buildings
        .kinds
        .iter()
        .find_map(|kind| Some((kind, kind.gun.as_ref()?)))
    else {
        return Ok(None);
    };
    let have = buildings.placed.iter().filter(|one| one.gun.is_some());
    let (outer, near): (Vec<_>, Vec<_>) = have.partition(|one| is_out(now, one));
    let out = near.len() >= plan.guns;
    if out && outer.len() >= plan.far {
        return Ok(None);
    }
    if now.metal < kind.price.metal {
        return Err(());
    }
    let free = |(x, y): At| {
        let spot = sim.building_spot(&kind.kind, x, y);
        spot.is_some_and(|spot| spot.refused.is_none())
    };
    let Some((_, (x, y))) = best(now, &way(now, wave), gun.reach, out.then(|| held(plan, now, wave)), free) else {
        return Ok(None);
    };
    Ok(Some(Order::Buildings(BuildingOrder::PlaceBuilding {
        kind: kind.kind.clone(),
        x,
        y,
    })))
}

/// The beacon just outside the strongest wall, if it calls more than one size of slag there and
/// the pad stays safe. That is all this player looks at.
pub fn beside_wall(plan: Defend, sim: &Sim, now: &Snapshot) -> Option<Order> {
    let beacon = now.beacon.as_ref()?;
    let can =
        now.phase == Phase::Warning && beacon.standing.is_none() && now.metal >= beacon.metal_cost;
    if !plan.routine || !can {
        return None;
    }
    let mut walls = now.walls.as_ref()?.sides.iter();
    let wall = walls.by_ref().max_by_key(|wall| wall.health)?;
    if wall.health < 40 {
        return None;
    }
    let (dx, dy) = (wall.x - now.pad.x, wall.y - now.pad.y);
    let ring = far((wall.x, wall.y), (now.pad.x, now.pad.y)) as i32;
    let spots =
        [1100, 1300, 1500].map(|out| (now.pad.x + dx * out / ring, now.pad.y + dy * out / ring));
    let good = spots.into_iter().filter_map(|(x, y)| {
        let spot = sim.beacon_spot(x, y)?;
        let is_good = spot.refused.is_none() && !spot.call.would_hurt_pad && spot.call.size > 1;
        is_good.then_some((spot.call.size, x, y))
    });
    let (_, x, y) = good.max()?;
    Some(Order::Beacon(BeaconOrder::PlaceBeacon { x, y }))
}

/// What this crew does for the defences now. `Some(None)` if it goes on as it is.
pub fn work(
    plan: Defend,
    sim: &Sim,
    now: &Snapshot,
    crew: &CrewView,
    taken: &mut Vec<u32>,
) -> Option<Option<Order>> {
    let wave = wave(now)?;
    if matches!(crew.task, TaskKind::SetUpBuilding | TaskKind::MoveBuilding) {
        return Some(None);
    }
    let at = (crew.x, crew.y);
    if plan.guns + plan.far > 0
        && let Some(buildings) = &now.buildings
    {
        let mut guns: Vec<&BuildingView> = buildings
            .placed
            .iter()
            .filter(|one| one.gun.is_some() && !taken.contains(&one.id))
            .collect();
        guns.sort_by_key(|gun| far((gun.x, gun.y), at));
        for one in guns {
            let (building, gun) = (one.id, one.gun.as_ref()?);
            let busy = now.crews.iter().any(|other| {
                other.id != crew.id
                    && matches!(
                        other.task,
                        TaskKind::SetUpBuilding | TaskKind::MoveBuilding | TaskKind::RepairBuilding
                    )
                    && far((other.target_x, other.target_y), (one.x, one.y)) < 300
            });
            if busy || gun.carried_by.is_some() {
                continue;
            }
            let order = if one.health < one.max_health && now.metal > 0 {
                if crew.task == TaskKind::RepairBuilding {
                    return Some(None);
                }
                Order::Buildings(BuildingOrder::RepairBuilding {
                    crew: crew.id,
                    building,
                })
            } else if gun.setup_steps_left > 0 {
                Order::Guns(GunOrder::SetUpBuilding {
                    crew: crew.id,
                    building,
                })
            } else {
                // Moves it for the next wave, if it stands in the way or reaches much less. Looks
                // only now and then, because it tries many places.
                let calm = now.phase == Phase::Calm && now.waves.as_ref()?.here.is_none();
                if !calm || !now.step.is_multiple_of(100) || plan.far_stays && is_out(now, one) {
                    continue;
                }
                let way = way(now, wave);
                let kind = buildings.kinds.iter().find(|kind| kind.kind == one.kind)?;
                let reach = kind.gun.as_ref()?.reach;
                let here = worth(now, &way, reach, (one.x, one.y)).unwrap_or(0);
                let free = |(x, y): At| {
                    let spot = sim.move_spot(building, x, y);
                    spot.is_some_and(|spot| spot.refused.is_none())
                };
                let there = best(now, &way, reach, is_out(now, one).then(|| held(plan, now, wave)), free).filter(|(there, _)| here * 10 < there * 7 || is_out(now, one) && held(plan, now, wave).is_some_and(|wall| !within(reach - 400, (one.x, one.y), wall)));
                let Some((_, (x, y))) = there else {
                    continue;
                };
                Order::Guns(GunOrder::MoveBuilding {
                    crew: crew.id,
                    building,
                    x,
                    y,
                })
            };
            taken.push(building);
            return Some(Some(order));
        }
    }
    let first = now.crews.iter().find(|one| one.health > 0)?.id == crew.id;
    if first && plan.walls && crew.task == TaskKind::RaiseWall {
        return Some(None);
    }
    // A second gun does what a wall does, and the wall keeps a crew busy all through the calm.
    let buildings = now.buildings.iter().flat_map(|all| &all.placed);
    let guns = buildings.filter(|one| one.gun.is_some()).count();
    if plan.walls
        && (guns < 2 || plan.routine || plan.keeps_wall)
        && first
        && matches!(now.phase, Phase::Calm | Phase::Salvage)
        && now.metal > 0
        && let Some(wall) = if plan.routine {
            let walls = now.walls.as_ref()?;
            walls.sides.get(walls.leans_to.unwrap_or(0) as usize)
        } else {
            wall(now, wave)
        }
        && wall.health - wall.to_crumble < now.walls.as_ref()?.max_health
    {
        return Some(Some(Order::Walls(WallOrder::RaiseWall {
            crew: crew.id,
            side: wall.side,
        })));
    }
    None
}

/// The place that calls most slag and keeps the pad safe, the nearest of those to the pad.
pub fn read_beacon(sim: &Sim, now: &Snapshot) -> Option<Order> {
    let beacon = now.beacon.as_ref()?;
    let can = now.phase == Phase::Warning
        && beacon.standing.is_none()
        && now.metal >= beacon.metal_cost
        && now.step.is_multiple_of(50);
    if !can {
        return None;
    }
    let pad = (now.pad.x, now.pad.y);
    let spots = (-8..=8).flat_map(|x| (-8..=8).map(move |y| (pad.0 + x * 400, pad.1 + y * 400)));
    let good = spots.filter_map(|(x, y)| {
        let spot = sim.beacon_spot(x, y)?;
        let good = spot.refused.is_none() && !spot.call.would_hurt_pad && spot.call.takes.len() > 1;
        good.then_some((spot.call.size, -far((x, y), pad), x, y))
    });
    let (_, _, x, y) = good.max()?;
    Some(Order::Beacon(BeaconOrder::PlaceBeacon { x, y }))
}

/// Turns powder off for guns far out, for a plan that gives them none.
pub fn no_powder(plan: Defend, now: &Snapshot) -> Vec<Order> {
    let guns = now.buildings.iter().flat_map(|all| &all.placed);
    guns.filter(|one| !plan.far_powder && is_out(now, one))
        .filter(|one| one.gun.as_ref().and_then(|gun| gun.powder.as_ref()).is_some_and(|powder| powder.on))
        .map(|one| Order::Guns(GunOrder::SetGunPowder { building: one.id, on: false }))
        .collect()
}
