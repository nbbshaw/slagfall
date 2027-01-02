//! Guns that shoot at enemies on the ground, and never at slag.
//!
//! A gun is a building, so its place, price, health and repairs are those of any building. On top
//! of that, a crew has to set it up, and can pack it up and take it to another place.
//!
//! As a wave sets off, each gun takes powder from the landing pad, if there is any.

mod messages;
mod rules;

use serde::{Deserialize, Serialize};

pub use messages::{GunEvent, GunKindView, GunOrder, GunView, PowderKindView, PowderView};
pub use rules::{GunKind, GunRules, PowderRules};

use crate::buildings::BuildingSpot;
use crate::crews::Task;
use crate::point::Point;
use crate::save::{ensure, is_on_map};
use crate::sim::Sim;
use crate::waves::{By, WaveEvent};
use crate::{EventKind, FinishedReason, RefusedReason, Rules, STEPS_PER_SECOND};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 1;

/// `None` in [`Sim`] while the feature is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Guns {
    /// One for each building that is a gun, oldest first.
    guns: Vec<Gun>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Gun {
    building: u32,
    /// How many seconds of setting up are done. Packing it up takes them off again.
    set_up: u32,
    /// `None` while powder is off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    powder: Option<Powder>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Powder {
    /// The player's setting for this gun.
    on: bool,
    load: Load,
}

/// What a gun got for the wave that is here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Load {
    /// It has not asked yet: no wave is here, or it can't shoot, or it is not to take any.
    Unasked,
    Loaded,
    /// There was too little for it.
    Without,
}

impl Guns {
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        rules.guns.as_ref().map(|_| Self::default())
    }
}

impl Gun {
    fn is_loaded(&self) -> bool {
        self.powder
            .is_some_and(|powder| powder.load == Load::Loaded)
    }
}

impl PowderRules {
    fn damage(&self, kind: &GunKind) -> u32 {
        kind.damage_per_second * self.damage_percent / 100
    }
}

impl Task {
    /// The gun that a crew sets up, packs up or carries.
    fn gun(self) -> Option<u32> {
        match self {
            Self::SetUpGun { building }
            | Self::PackGun { building, .. }
            | Self::CarryGun { building } => Some(building),
            _ => None,
        }
    }
}

impl Sim {
    pub(crate) fn gun_kind(&self, name: &str) -> Option<&GunKind> {
        let mut kinds = self.rules.guns.iter().flat_map(|all| &all.guns);
        kinds.find(|kind| kind.building.name == name)
    }

    /// `None` for a building that is no gun.
    fn gun(&self, building: u32) -> Option<(&Gun, &GunKind)> {
        let mut guns = self.guns.iter().flat_map(|all| &all.guns);
        let gun = guns.find(|gun| gun.building == building)?;
        let kind = self.kind_of_building(building).ok()?;
        Some((gun, self.gun_kind(&kind.name)?))
    }

    /// Where the middle of each one that has lost health is.
    pub(crate) fn damaged_guns(&self) -> impl Iterator<Item = (u32, Point)> {
        let guns = self.guns.iter().flat_map(|all| &all.guns);
        guns.filter_map(|gun| {
            let (health, full) = self.building_health(gun.building);
            let at = self.building_middle(gun.building).ok()?;
            (health < full).then_some((gun.building, at))
        })
    }

    fn gun_mut(&mut self, building: u32) -> &mut Gun {
        let mut guns = self.guns.iter_mut().flat_map(|all| &mut all.guns);
        let gun = guns.find(|gun| gun.building == building);
        gun.expect("it was just there")
    }

    pub(crate) fn gun_placed(&mut self, building: u32) {
        let kind = self.kind_of_building(building);
        let is_gun = kind.is_ok_and(|kind| self.gun_kind(&kind.name).is_some());
        let has_powder = self.powder_rules().is_some();
        if let Some(all) = &mut self.guns
            && is_gun
        {
            all.guns.push(Gun {
                building,
                set_up: 0,
                powder: has_powder.then_some(Powder {
                    on: true,
                    load: Load::Unasked,
                }),
            });
        }
    }

    /// How many seconds of setting up are done and how many it takes, for a gun or a mortar.
    fn set_up(&self, building: u32) -> Option<(u32, u32)> {
        let gun = self.gun(building);
        gun.map(|(gun, kind)| (gun.set_up, kind.setup_seconds))
            .or_else(|| self.mortar_set_up(building))
    }

    fn change_set_up(&mut self, building: u32, to: u32) {
        if self.gun(building).is_some() {
            self.gun_mut(building).set_up = to;
        } else {
            self.change_mortar_set_up(building, to);
        }
    }

    /// Call this once the building is gone.
    pub(crate) fn gun_removed(&mut self, building: u32) {
        if let Some(all) = &mut self.guns {
            all.guns.retain(|gun| gun.building != building);
        }
        self.mortar_removed(building);
        self.end_gun_work(building, None, FinishedReason::BuildingRemoved);
    }

    /// For a new part. A crew has to set it up again from the start. Returns whether it is a gun.
    pub(crate) fn take_gun_apart(&mut self, building: u32) -> bool {
        let is_gun = self.gun(building).is_some();
        if is_gun {
            self.gun_mut(building).set_up = 0;
        }
        is_gun
    }

    pub(crate) fn order_gun(&mut self, order: GunOrder) -> Result<(), RefusedReason> {
        if self.guns.is_none() && self.mortars.is_none() {
            return Err(RefusedReason::SwitchedOff);
        }
        match order {
            GunOrder::SetUpBuilding { crew, building } => {
                let at = self.building_middle(building)?;
                // Any other building works without a crew.
                let is_done = self
                    .set_up(building)
                    .is_none_or(|(done, full)| done == full);
                if is_done {
                    return Err(RefusedReason::AlreadySetUp);
                }
                let task = Task::SetUpGun { building };
                // The crew that carries it does this anyway.
                if self.carrier_of(building) == Some(crew) {
                    return self.order_crew(crew, Task::CarryGun { building }, at);
                }
                self.order_crew(crew, task, at)?;
                self.stop_others(crew, building, |other| {
                    matches!(other, Task::PackGun { .. })
                });
                Ok(())
            }
            GunOrder::MoveBuilding {
                crew,
                building,
                x,
                y,
            } => {
                let at = self.building_middle(building)?;
                let spot = self.move_spot(building, x, y);
                let spot = spot.ok_or(RefusedReason::CannotMove)?;
                if let Some(reason) = spot.refused {
                    return Err(reason);
                }
                let to = spot.middle();
                let task = Task::PackGun { building, to };
                self.order_crew(crew, task, at)?;
                self.stop_others(crew, building, |other| {
                    other.gun().is_some() && other != task
                });
                Ok(())
            }
            GunOrder::SetGunPowder { building, on } => {
                if self.set_mortar_powder(building, on) {
                    self.say(EventKind::Guns(GunEvent::GunPowderSet { building, on }));
                    return Ok(());
                }
                if self.powder_rules().is_none() {
                    return Err(RefusedReason::SwitchedOff);
                }
                self.building_middle(building)?;
                if self.gun(building).is_none() {
                    return Err(RefusedReason::WrongGoods);
                }
                if let Some(powder) = &mut self.gun_mut(building).powder {
                    powder.on = on;
                }
                self.say(EventKind::Guns(GunEvent::GunPowderSet { building, on }));
                Ok(())
            }
        }
    }

    /// Where this gun would stand if it were moved there, and why an order for it would be
    /// refused. `None` if it cannot be moved at all.
    pub fn move_spot(&self, building: u32, x: i32, y: i32) -> Option<BuildingSpot> {
        self.set_up(building)?;
        let mut spot = self.spot_for_move(building, x, y)?;
        let (from, to) = (self.building_middle(building).ok()?, spot.middle());
        if spot.refused.is_none() && !self.is_way(from, to) {
            spot.refused = Some(RefusedReason::NoWayThere);
        }
        Some(spot)
    }

    /// The last order counts, so two crews never undo each other's work.
    fn stop_others(&mut self, crew: u32, building: u32, against: impl Fn(Task) -> bool) {
        for index in 0..self.crews.len() {
            let other = &self.crews[index];
            if other.id != crew && other.task.gun() == Some(building) && against(other.task) {
                self.finish(index, FinishedReason::OtherOrder);
            }
        }
    }

    /// Stops every crew that works on this gun, apart from the one at this place in the list.
    fn end_gun_work(&mut self, building: u32, but: Option<usize>, reason: FinishedReason) {
        for index in 0..self.crews.len() {
            if Some(index) != but && self.crews[index].task.gun() == Some(building) {
                self.finish(index, reason);
            }
        }
    }

    /// The crew that is on its way with this gun. If it is stopped, the gun is at its new place all
    /// the same, so that it is never lost.
    pub(crate) fn carrier_of(&self, building: u32) -> Option<u32> {
        let mut crews = self.crews.iter();
        let carrier = crews.find(|crew| {
            crew.task == Task::CarryGun { building } && crew.arrived_on_step.is_none()
        });
        carrier.map(|crew| crew.id)
    }

    /// One second of work by a crew.
    pub(crate) fn work_on_gun(&mut self, index: usize, task: Task) {
        let Some(building) = task.gun() else {
            return;
        };
        let found = self.set_up(building);
        let (set_up, full) = found.expect("removing it ends the work on it");
        if let Task::PackGun { to, .. } = task {
            let left = set_up.saturating_sub(1);
            self.change_set_up(building, left);
            // Once it is set up again, it asks again.
            if self.gun(building).is_some()
                && let Some(powder) = &mut self.gun_mut(building).powder
                && powder.load == Load::Without
            {
                powder.load = Load::Unasked;
            }
            if left == 0 {
                self.carry_gun(index, building, to);
            }
            return;
        }
        // Another crew is still on its way with it.
        if self.carrier_of(building).is_some() {
            return;
        }
        self.change_set_up(building, (set_up + 1).min(full));
        if set_up + 1 >= full {
            let crew = &self.crews[index];
            let event = GunEvent::BuildingSetUp {
                building,
                crew: crew.id,
                x: crew.at.x,
                y: crew.at.y,
            };
            self.say(EventKind::Guns(event));
            self.fetch_lost_property(self.crews[index].id, building);
            self.end_gun_work(building, None, FinishedReason::SetUp);
        }
    }

    /// It is packed. The crew sets off with it, if its new place is still free.
    fn carry_gun(&mut self, index: usize, building: u32, to: Point) {
        let spot = self.spot_for_move(building, to.x, to.y);
        if spot.is_none_or(|spot| spot.refused.is_some()) {
            self.finish(index, FinishedReason::PlaceTaken);
            return;
        }
        if !self.send_crew(index, Task::CarryGun { building }, to) {
            self.finish(index, FinishedReason::NoWayThere);
            return;
        }
        self.fetch_lost_property(self.crews[index].id, building);
        // Goods inside stay there.
        self.remove_belts_of(building);
        let from = self.stand_building_at(building, to);
        let crew = self.crews[index].id;
        self.say(EventKind::Guns(GunEvent::BuildingPacked {
            building,
            crew,
            x: from.x,
            y: from.y,
            to_x: to.x,
            to_y: to.y,
        }));
        self.end_gun_work(building, Some(index), FinishedReason::BuildingMoved);
        self.end_tasks(
            Task::RepairBuilding { building },
            FinishedReason::BuildingMoved,
        );
        self.show_zones();
    }

    /// Where this gun shoots from and how far, once it is set up and unless it is broken.
    pub(crate) fn covers(&self, building: u32) -> Option<(Point, i32)> {
        let (gun, kind) = self.gun(building)?;
        if gun.set_up < kind.setup_seconds || !self.is_in_use(building) {
            return None;
        }
        let reach = self.upgraded_gun_reach(building, kind.reach);
        Some((self.building_middle(building).ok()?, reach))
    }

    /// The enemy that this gun can shoot now: the nearest one in reach, unless roofs cover it. The player sees every
    /// enemy in reach of a gun, so this gives no hidden one away.
    pub(crate) fn target_of(&self, building: u32) -> Option<u32> {
        let (from, reach) = self.covers(building)?;
        self.enemy_for_gun(from, reach)
    }

    pub(crate) fn is_in_reach_of_a_gun(&self, at: Point) -> bool {
        let mut guns = self.guns.iter().flat_map(|all| &all.guns);
        guns.any(|gun| {
            let covers = self.covers(gun.building);
            covers.is_some_and(|(from, reach)| from.within(reach, at))
        })
    }

    /// Those that can shoot, and where they stand.
    pub(crate) fn working_guns(&self) -> impl Iterator<Item = (u32, Point)> {
        let guns = self.guns.iter().flat_map(|all| &all.guns);
        guns.filter_map(|gun| Some((gun.building, self.covers(gun.building)?.0)))
    }

    pub(crate) fn gun_ids(&self) -> Vec<u32> {
        let guns = self.guns.iter().flat_map(|all| &all.guns);
        guns.map(|gun| gun.building).collect()
    }

    /// What one shot of this gun takes off an enemy.
    pub(crate) fn gun_damage(&self, building: u32) -> Option<u32> {
        let (gun, kind) = self.gun(building)?;
        let usual = match self.powder_rules() {
            Some(powder) if gun.is_loaded() => powder.damage(kind),
            _ => kind.damage_per_second,
        };
        Some(self.upgraded_shot(building, usual))
    }

    fn powder_rules(&self) -> Option<&PowderRules> {
        self.rules.guns.as_ref()?.powder.as_ref()
    }

    /// Each gun that can shoot asks for powder once in a wave: as it sets off, or later as soon as
    /// the gun is set up, repaired or allowed to. The guns nearest to the wave's way come first.
    pub(crate) fn load_guns(&mut self) {
        let Some(rules) = self.powder_rules() else {
            return;
        };
        if !self.wave_is_on_its_way() {
            return;
        }
        let (goods, count) = (rules.goods.clone(), rules.goods_each);
        let asks = |gun: &&Gun| {
            let asks = (gun.powder).is_some_and(|powder| powder.on && powder.load == Load::Unasked);
            asks && self.covers(gun.building).is_some()
        };
        let guns = self.guns.iter().flat_map(|all| &all.guns).filter(asks);
        let mut in_turn: Vec<(i64, u32, Point)> = guns
            .map(|gun| {
                let (at, _) = self.covers(gun.building).expect("it can shoot");
                (self.distance_to_wave_route(at), gun.building, at)
            })
            .collect();
        in_turn.sort_by_key(|&(distance, building, _)| (distance, building));
        for (_, building, Point { x, y }) in in_turn {
            let is_loaded = self.take_goods(None, &goods, count);
            if let Some(powder) = &mut self.gun_mut(building).powder {
                powder.load = if is_loaded {
                    Load::Loaded
                } else {
                    Load::Without
                };
            }
            self.say(EventKind::Guns(if is_loaded {
                GunEvent::GunLoaded {
                    building,
                    x,
                    y,
                    count,
                }
            } else {
                GunEvent::GunNotLoaded { building, x, y }
            }));
        }
    }

    /// How much of these goods guns will take from the landing pad for the next wave: enough for
    /// each that is set up and is to load. Crews leave it there unless the player sends one.
    pub(crate) fn needed_by_guns(&self, goods: &str) -> u32 {
        let powder = self.powder_rules().filter(|powder| powder.goods == goods);
        let Some(powder) = powder.filter(|_| self.wave_will_set_off()) else {
            return 0;
        };
        let guns = self.guns.iter().flat_map(|all| &all.guns);
        let loads = guns.filter(|gun| {
            let full = self.gun(gun.building).map(|(_, kind)| kind.setup_seconds);
            full == Some(gun.set_up) && gun.powder.is_some_and(|powder| powder.on)
        });
        powder.goods_each * loads.count() as u32
    }

    /// Call this once the wave that is here is over.
    pub(crate) fn unload_guns(&mut self) {
        let guns = self.guns.iter_mut().flat_map(|all| &mut all.guns);
        for powder in guns.filter_map(|gun| gun.powder.as_mut()) {
            powder.load = Load::Unasked;
        }
    }

    /// Every gun shoots once.
    pub(crate) fn guns_fire(&mut self) {
        for building in self.gun_ids() {
            let (Some(enemy), Some(most)) = (self.target_of(building), self.gun_damage(building))
            else {
                continue;
            };
            let bounced = self.bounced_damage(enemy, most);
            let most = bounced.unwrap_or(most);
            let loaded = self.gun(building).is_some_and(|(gun, _)| gun.is_loaded());
            let Point { x, y } = self.building_middle(building).expect("it just shot");
            let (at, health) = self.enemy_there(enemy);
            self.say(EventKind::Guns(GunEvent::GunFired {
                building,
                x,
                y,
                enemy,
                enemy_x: at.x,
                enemy_y: at.y,
                damage: most.min(health),
                loaded,
            }));
            if bounced.is_some() {
                self.say(EventKind::Waves(WaveEvent::ShotBounced {
                    enemy,
                    building,
                    x: at.x,
                    y: at.y,
                }));
            }
            self.count_for_property(building);
            self.hurt_enemy(enemy, most, By::Building(building));
        }
    }

    pub(crate) fn gun_kind_view(&self, name: &str) -> Option<GunKindView> {
        let kind = self.gun_kind(name)?;
        Some(GunKindView {
            setup_seconds: kind.setup_seconds,
            reach: kind.reach,
            damage_per_second: kind.damage_per_second,
            powder: self.powder_rules().map(|powder| PowderKindView {
                goods: powder.goods.clone(),
                goods_each: powder.goods_each,
                damage_per_second: powder.damage(kind),
            }),
        })
    }

    pub(crate) fn gun_view(&self, building: u32) -> Option<GunView> {
        let (gun, kind) = self.gun(building)?;
        Some(GunView {
            setup_steps_left: (kind.setup_seconds - gun.set_up) * STEPS_PER_SECOND,
            carried_by: self.carrier_of(building),
            target: self.target_of(building),
            nest: self.nest_shot_by(building),
            reach: self.upgraded_gun_reach(building, kind.reach),
            powder: gun.powder.map(|powder| PowderView {
                on: powder.on,
                loaded: gun.is_loaded(),
                missed: powder.load == Load::Without,
            }),
        })
    }

    pub(crate) fn gun_work_fits(&self, task: Task, target: Point) -> bool {
        let new_place_fits = match task {
            Task::PackGun { building, to } => {
                let spot = self.spot_for_move(building, to.x, to.y);
                is_on_map(to) && spot.is_some_and(|spot| spot.middle() == to)
            }
            _ => true,
        };
        task.gun().is_some_and(|building| {
            self.set_up(building).is_some() && self.building_stands_at(building, target)
        }) && new_place_fits
    }

    /// Call this after the buildings have been checked, and before the crews.
    pub(crate) fn check_saved_guns(&self) -> Result<(), String> {
        ensure(
            self.rules.guns.is_some() == self.guns.is_some(),
            "guns are both on and off",
        )?;
        let guns = self.guns.iter().flat_map(|all| &all.guns);
        let is_gun = |id: &u32| {
            let kind = self.kind_of_building(*id);
            kind.is_ok_and(|kind| self.gun_kind(&kind.name).is_some())
        };
        ensure(
            guns.clone()
                .map(|gun| gun.building)
                .eq(self.building_ids().filter(is_gun)),
            "which buildings are guns",
        )?;
        let (has_powder, waits) = (self.powder_rules().is_some(), !self.wave_is_on_its_way());
        ensure(
            guns.clone().all(|gun| match gun.powder {
                None => !has_powder,
                Some(powder) => has_powder && (powder.load == Load::Unasked || !waits),
            }),
            "the powder in the guns",
        )?;
        let mut kinds = guns.map(|gun| (gun, self.gun(gun.building)));
        ensure(
            kinds.all(|(gun, found)| {
                found.is_some_and(|(_, kind)| gun.set_up <= kind.setup_seconds)
            }),
            "how far a gun is set up",
        )
    }
}
