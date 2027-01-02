//! Upgrades for crews, shields, drills, workshops, guns and fighters: one plain improvement, and
//! then a choice of parts. A part for the beacon or the fighters is bought once, for all of them.
//! Each holds one step at a time. The second replaces the first, and the player may pay again to
//! change to another part, but never goes back to the first step.
//!
//! The rest of the simulation never asks which part is fitted. It asks for a number, such as
//! [`Sim::shield_radius`], and gets the usual one while upgrades are off.

mod messages;
mod rules;

use serde::{Deserialize, Serialize};

pub use messages::{FittedView, PartView, UpgradeEvent, UpgradeOrder, UpgradeTarget, UpgradesView};
pub use rules::{Changes, Upgrade, UpgradeRules};

use crate::save::ensure;
use crate::sim::Sim;
use crate::{EventKind, Phase, RefusedReason, Rules};

/// Raise this when what a save holds of this feature changes shape.
pub(crate) const VERSION: u32 = 1;

/// `None` in [`Sim`] while the feature is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Upgrades {
    /// In the order they were first fitted.
    fitted: Vec<Fitted>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fitted {
    on: UpgradeTarget,
    id: u32,
    /// Its place in the list of parts.
    part: usize,
}

impl Upgrades {
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        rules.upgrades.as_ref().map(|_| Self::default())
    }
}

impl Changes {
    pub(crate) fn on(&self) -> UpgradeTarget {
        match self {
            Self::Crew { .. } => UpgradeTarget::Crew,
            Self::Shield { .. } => UpgradeTarget::Shield,
            Self::Building { .. } | Self::Gun { .. } => UpgradeTarget::Building,
            Self::Fighter { .. } => UpgradeTarget::Fighter,
            Self::Beacon { .. } => UpgradeTarget::Beacon,
        }
    }

    /// The kind of building that it is for, or is bought at.
    fn kind(&self) -> Option<&String> {
        match self {
            Self::Crew { .. } | Self::Shield { .. } | Self::Fighter { .. } => None,
            Self::Building { kind, .. } | Self::Gun { kind, .. } => Some(kind),
            Self::Beacon { bought_at, .. } => bought_at.as_ref(),
        }
    }

    /// The share of its usual speed, radius or reach.
    fn first_percent(&self) -> i32 {
        match *self {
            Self::Crew { speed_percent, .. } => speed_percent,
            Self::Shield { radius_percent, .. } => radius_percent,
            Self::Building { work_percent, .. } => work_percent as i32,
            Self::Beacon { reach_percent, .. }
            | Self::Gun { reach_percent, .. }
            | Self::Fighter { reach_percent, .. } => reach_percent,
        }
    }

    /// The share of the usual damage.
    fn damage_percent(&self) -> u32 {
        match *self {
            Self::Crew { damage_percent, .. }
            | Self::Shield { damage_percent, .. }
            | Self::Building { damage_percent, .. } => damage_percent,
            Self::Beacon { .. } | Self::Gun { .. } | Self::Fighter { .. } => 100,
        }
    }

    /// The share of the usual health.
    fn health_percent(&self) -> u32 {
        match *self {
            Self::Gun { health_percent, .. } | Self::Fighter { health_percent, .. } => {
                health_percent
            }
            _ => 100,
        }
    }

    /// The share of what a crew usually gathers a second, for slag that is still hot.
    fn hot_gather_percent(&self) -> u32 {
        match *self {
            Self::Crew {
                hot_gather_percent, ..
            } => hot_gather_percent,
            _ => 100,
        }
    }
}

/// The largest number is 10,000 and the largest share 1000 percent, so this never overflows.
fn share(number: u32, percent: u32) -> u32 {
    number * percent / 100
}

/// A crew always moves, or it would never arrive.
fn speed_with(speed: i32, percent: i32) -> i32 {
    (speed * percent / 100).max(1)
}

impl Sim {
    pub(crate) fn order_upgrade(&mut self, order: &UpgradeOrder) -> Result<(), RefusedReason> {
        let UpgradeOrder::FitUpgrade { upgrade, id } = order;
        self.fit(upgrade, *id)
    }

    fn fit(&mut self, name: &str, id: u32) -> Result<(), RefusedReason> {
        if self.upgrades.is_none() {
            return Err(RefusedReason::SwitchedOff);
        }
        let mut parts = self.parts().iter();
        let part = parts.position(|part| part.name == name && self.is_offered(part));
        let part = part.ok_or(RefusedReason::NoSuchUpgrade)?;
        let Upgrade {
            metal,
            rare_metal,
            ref changes,
            ..
        } = self.parts()[part];
        let on = changes.on();
        let index = match on {
            UpgradeTarget::Crew => {
                let index = self.crews.iter().position(|crew| crew.id == id);
                let index = index.ok_or(RefusedReason::NoSuchCrew)?;
                if self.crews[index].health == 0 {
                    return Err(RefusedReason::CrewDown);
                }
                // It would take the upgrade along.
                if self.is_relief(id) {
                    return Err(RefusedReason::ReliefCrew);
                }
                index
            }
            UpgradeTarget::Shield => {
                let index = self.shields.iter().position(|shield| shield.id == id);
                index.ok_or(RefusedReason::NoSuchShield)?
            }
            UpgradeTarget::Fighter => {
                if id != 0 {
                    return Err(RefusedReason::NoSuchFighter);
                }
                0
            }
            UpgradeTarget::Beacon if changes.kind().is_none() => {
                if id != 0 {
                    return Err(RefusedReason::NoSuchBuilding);
                }
                0
            }
            UpgradeTarget::Building | UpgradeTarget::Beacon => {
                if changes.kind() != Some(&self.kind_of_building(id)?.name) {
                    return Err(RefusedReason::NoSuchUpgrade);
                }
                if !self.is_in_use(id) {
                    return Err(RefusedReason::OutOfUse);
                }
                0
            }
        };
        // The building where it is bought does not matter later.
        let owner = if on == UpgradeTarget::Beacon { 0 } else { id };
        let fitted = self.part_on(on, owner);
        let needs = &self.parts()[part].needs;
        match fitted.map(|fitted| &self.parts()[fitted]) {
            Some(fitted) if fitted.name == name || needs.is_none() => {
                return Err(RefusedReason::AlreadyFitted);
            }
            // The step before it, or another part that needs the same step.
            Some(fitted) if needs.as_ref() == Some(&fitted.name) || fitted.needs == *needs => {}
            None if needs.is_none() => {}
            _ => return Err(RefusedReason::NeedsFirstStep),
        }
        if self.clock.phase != Phase::Calm {
            return Err(RefusedReason::NotCalm);
        }
        // After the phase, or a player would bring it home in a warning for nothing.
        let is_at_pad = match on {
            UpgradeTarget::Crew => {
                let (pad, radius) = (self.pad.at, self.rules.pad.radius);
                pad.within(radius, self.crews[index].at)
            }
            _ => true,
        };
        if !is_at_pad {
            return Err(RefusedReason::NotAtPad);
        }
        if self.salvage.metal < metal {
            return Err(RefusedReason::NotEnoughMetal);
        }
        if self.salvage.rare_metal < rare_metal {
            return Err(RefusedReason::NotEnoughRareMetal);
        }
        if on == UpgradeTarget::Crew {
            // A crew's place is worked out from where it set off, so a new speed must not count
            // for the way it has already walked.
            let crew = &self.crews[index];
            if crew.arrived_on_step.is_none() && !self.send_on(index, crew.target) {
                return Err(RefusedReason::NoWayThere);
            }
        }

        self.salvage.metal -= metal;
        self.salvage.rare_metal -= rare_metal;
        let full_before = self.full_health(on, owner);
        let fighters: Vec<(u32, u32)> = self
            .fighter_ids()
            .into_iter()
            .map(|one| (one, self.full_fighter_health(one)))
            .collect();
        let upgrades = self.upgrades.as_mut();
        let upgrades = upgrades.expect("there are parts only while upgrades are on");
        match upgrades
            .fitted
            .iter_mut()
            .find(|other| other.on == on && other.id == owner)
        {
            Some(fitted) => fitted.part = part,
            None => upgrades.fitted.push(Fitted {
                on,
                id: owner,
                part,
            }),
        }
        let (at, ready_at_step) = match on {
            UpgradeTarget::Crew => (self.crews[index].at, self.clock.step),
            UpgradeTarget::Shield => (self.shields[index].at, self.start_setup(id)),
            UpgradeTarget::Building => {
                let full = self.full_health(on, id);
                self.change_building_health(id, full_before, full);
                let at = self.building_middle(id)?;
                // A crew sets a gun up again. Anything else works again by itself.
                let ready = if self.take_gun_apart(id) {
                    self.clock.step
                } else {
                    self.rebuild(id)
                };
                (at, ready)
            }
            UpgradeTarget::Fighter => {
                for (one, before) in fighters {
                    self.change_fighter_health(one, before, self.full_fighter_health(one));
                }
                (self.pad.at, self.clock.step)
            }
            UpgradeTarget::Beacon if id == 0 => (self.pad.at, self.clock.step),
            UpgradeTarget::Beacon => (self.building_middle(id)?, self.clock.step),
        };
        self.say(EventKind::Upgrades(UpgradeEvent::UpgradeFitted {
            upgrade: name.to_owned(),
            on,
            id,
            x: at.x,
            y: at.y,
            metal,
            rare_metal,
            ready_at_step,
        }));
        // The player may have just spent what a treatment would have cost.
        self.rescue_if_stuck();
        Ok(())
    }

    /// For what has a first step from the start of the run, before anything moves.
    pub(crate) fn begin_with_part(&mut self, on: UpgradeTarget, id: u32, name: &str) {
        let first = |rules: &UpgradeRules| rules.first_step_for(on, name);
        let part = self.rules.upgrades.as_ref().and_then(first);
        if let (Some(all), Some(part)) = (&mut self.upgrades, part) {
            all.fitted.push(Fitted { on, id, part });
        }
    }

    fn parts(&self) -> &[Upgrade] {
        self.rules.upgrades.as_ref().map_or(&[], |all| &all.parts)
    }

    fn part_on(&self, on: UpgradeTarget, id: u32) -> Option<usize> {
        let mut fitted = self.upgrades.iter().flat_map(|all| &all.fitted);
        let found = fitted.find(|other| other.on == on && other.id == id);
        found.map(|fitted| fitted.part)
    }

    /// What the part on this thing does. `None` also for a part that the rules lack, because other
    /// checks of a save ask for these numbers before [`Sim::check_saved_upgrades`] refuses it.
    fn changes_on(&self, on: UpgradeTarget, id: u32) -> Option<&Changes> {
        let owner = match on {
            // One part is for every guard rig, and for no ram.
            UpgradeTarget::Fighter if self.ram_rules(id).is_some() => return None,
            UpgradeTarget::Fighter => 0,
            _ => id,
        };
        let part = self.part_on(on, owner)?;
        Some(&self.parts().get(part)?.changes)
    }

    /// Whether the part is on, and this run has what it is for.
    fn is_offered(&self, part: &Upgrade) -> bool {
        let kind = part.changes.kind();
        part.on
            && kind.is_none_or(|kind| self.has_building_kind(kind))
            && match &part.changes {
                Changes::Beacon { .. } => self.rules.beacon.is_some(),
                Changes::Fighter { .. } => self.rules.fighters.is_some(),
                Changes::Gun { kind, .. } => self.gun_kind(kind).is_some(),
                _ => true,
            }
    }

    /// What the part on this thing does to its numbers, and nothing if there is none.
    fn percents(&self, on: UpgradeTarget, id: u32) -> (i32, u32) {
        self.changes_on(on, id).map_or((100, 100), |changes| {
            (changes.first_percent(), changes.damage_percent())
        })
    }

    /// Call this once the building is gone.
    pub(crate) fn upgrade_removed(&mut self, building: u32) {
        if let Some(all) = &mut self.upgrades {
            let on = UpgradeTarget::Building;
            all.fitted.retain(|one| one.on != on || one.id != building);
        }
    }

    /// The most health of a building or a fighter. What it is never lasts less with a part.
    fn full_health(&self, on: UpgradeTarget, id: u32) -> u32 {
        let usual = match on {
            UpgradeTarget::Building => self.kind_of_building(id).map_or(0, |kind| kind.health),
            UpgradeTarget::Fighter => self.usual_fighter_health(id),
            _ => 0,
        };
        let percent = self.changes_on(on, id).map_or(100, Changes::health_percent);
        share(usual, percent)
    }

    pub(crate) fn full_building_health(&self, id: u32) -> u32 {
        self.full_health(UpgradeTarget::Building, id)
    }

    pub(crate) fn full_fighter_health(&self, id: u32) -> u32 {
        self.full_health(UpgradeTarget::Fighter, id)
    }

    /// `usual` is the reach of its kind.
    pub(crate) fn upgraded_gun_reach(&self, building: u32, usual: i32) -> i32 {
        match self.changes_on(UpgradeTarget::Building, building) {
            Some(Changes::Gun { reach_percent, .. }) => usual * reach_percent / 100,
            _ => usual,
        }
    }

    /// `usual` is what a shot of its kind does, loaded or not.
    pub(crate) fn upgraded_shot(&self, building: u32, usual: u32) -> u32 {
        match self.changes_on(UpgradeTarget::Building, building) {
            Some(Changes::Gun { shot_percent, .. }) => share(usual, *shot_percent),
            _ => usual,
        }
    }

    /// `usual` is the reach in the rules.
    pub(crate) fn upgraded_fighter_reach(&self, id: u32, usual: i32) -> i32 {
        usual * self.percents(UpgradeTarget::Fighter, id).0 / 100
    }

    /// How fast it makes goods, as a share of the usual speed.
    pub(crate) fn work_percent(&self, building: u32) -> u32 {
        self.percents(UpgradeTarget::Building, building).0 as u32
    }

    /// How much it uses for a batch that usually takes this many goods.
    pub(crate) fn upgraded_takes(&self, building: u32, usual: u32) -> u32 {
        match self.changes_on(UpgradeTarget::Building, building) {
            Some(Changes::Building { takes_percent, .. }) => {
                (u64::from(usual) * u64::from(*takes_percent)).div_ceil(100) as u32
            }
            _ => usual,
        }
    }

    /// `usual` is that of its kind.
    pub(crate) fn building_damage_per_size(&self, id: u32, usual: u32) -> u32 {
        share(usual, self.percents(UpgradeTarget::Building, id).1)
    }

    /// `usual` is the reach in the rules.
    pub(crate) fn upgraded_beacon_reach(&self, usual: i32) -> i32 {
        usual * self.percents(UpgradeTarget::Beacon, 0).0 / 100
    }

    /// `usual` is what a beacon holds in the rules.
    pub(crate) fn upgraded_beacon_hold(&self, usual: u32) -> u32 {
        match self.changes_on(UpgradeTarget::Beacon, 0) {
            Some(Changes::Beacon { extra_hold, .. }) => usual + extra_hold,
            _ => usual,
        }
    }

    pub(crate) fn crew_speed(&self, id: u32) -> i32 {
        let (speed, _) = self.percents(UpgradeTarget::Crew, id);
        speed_with(self.rules.crews.speed_per_second, speed)
    }

    pub(crate) fn crew_damage_per_size(&self, id: u32) -> u32 {
        let (_, damage) = self.percents(UpgradeTarget::Crew, id);
        share(self.rules.crews.damage_per_size, damage)
    }

    /// What a crew gathers in this second of its work. A share such as one and a half is spread
    /// over the seconds, because metal is counted whole. What a specialist gathers more or less
    /// multiplies the rest.
    pub(crate) fn crew_gathers(&self, id: u32, hot: bool, second: u32) -> u32 {
        let changes = self.changes_on(UpgradeTarget::Crew, id).filter(|_| hot);
        let percent = changes.map_or(100, Changes::hot_gather_percent);
        let rate = u64::from(self.rules.crews.gather_per_second * percent);
        let rate = rate * u64::from(self.gather_percent(id));
        let by = |second: u32| u64::from(second) * rate / 10_000;
        (by(second) - by(second - 1)) as u32
    }

    pub(crate) fn shield_radius(&self, id: u32) -> i32 {
        let (radius, _) = self.percents(UpgradeTarget::Shield, id);
        self.rules.shields.radius * radius / 100
    }

    /// For slag that lands on the shield.
    pub(crate) fn shield_damage_per_size(&self, id: u32) -> u32 {
        let (_, damage) = self.percents(UpgradeTarget::Shield, id);
        share(self.rules.shields.damage_per_size, damage)
    }

    /// For a blast that the shield keeps from something. A part takes the same share off it as
    /// off a direct hit. `None` while blasts cost shields nothing.
    pub(crate) fn shield_blast_damage_per_size(&self, id: u32) -> Option<u32> {
        let (_, damage) = self.percents(UpgradeTarget::Shield, id);
        let cost = self.rules.shields.blast_damage_per_size?;
        Some(share(cost, damage))
    }

    pub(crate) fn upgrades_view(&self) -> Option<UpgradesView> {
        let upgrades = self.upgrades.as_ref()?;
        let part_view = |part: &Upgrade| {
            let changes = &part.changes;
            let (percent, damage) = (changes.first_percent(), changes.damage_percent());
            let (crews, shields) = (&self.rules.crews, &self.rules.shields);
            let mut view = PartView {
                upgrade: part.name.clone(),
                on: changes.on(),
                needs: part.needs.clone(),
                kind: changes.kind().cloned(),
                metal: part.metal,
                rare_metal: part.rare_metal,
                speed_per_second: None,
                hot_gather_percent: None,
                radius: None,
                work_percent: None,
                takes_percent: None,
                reach: None,
                hold: None,
                max_health: None,
                damage_per_second: None,
                damage_per_size: None,
                blast_damage_per_size: None,
            };
            match changes {
                Changes::Crew { .. } => {
                    view.speed_per_second = Some(speed_with(crews.speed_per_second, percent));
                    view.hot_gather_percent = Some(changes.hot_gather_percent());
                    view.damage_per_size = Some(share(crews.damage_per_size, damage));
                }
                Changes::Shield { .. } => {
                    let strained = |cost| Some(self.strained(share(cost, damage)));
                    view.radius = Some(shields.radius * percent / 100);
                    view.damage_per_size = strained(shields.damage_per_size);
                    view.blast_damage_per_size =
                        strained(shields.blast_damage_per_size.unwrap_or(0));
                }
                Changes::Building {
                    kind,
                    work_percent,
                    takes_percent,
                    ..
                } => {
                    view.takes_percent = Some(*takes_percent);
                    view.work_percent = Some(*work_percent);
                    view.damage_per_size = Some(share(self.usual_damage_to(kind), damage));
                }
                Changes::Gun {
                    kind, shot_percent, ..
                } => {
                    if let Some(usual) = self.gun_kind(kind) {
                        let health = changes.health_percent();
                        view.reach = Some(usual.reach * percent / 100);
                        view.damage_per_second =
                            Some(share(usual.damage_per_second, *shot_percent));
                        view.max_health = Some(share(usual.building.health, health));
                    }
                }
                Changes::Fighter { .. } => {
                    if let Some(usual) = &self.rules.fighters {
                        view.reach = Some(usual.reach * percent / 100);
                        view.max_health = Some(share(usual.health, changes.health_percent()));
                    }
                }
                Changes::Beacon { extra_hold, .. } => {
                    let usual = self.rules.beacon.as_ref();
                    view.reach = usual.map(|rules| rules.reach * percent / 100);
                    view.hold = usual.map(|rules| rules.hold + extra_hold);
                }
            }
            view
        };
        let fitted_view = |fitted: &Fitted| FittedView {
            on: fitted.on,
            id: fitted.id,
            upgrade: self.parts()[fitted.part].name.clone(),
        };
        Some(UpgradesView {
            crew_speed_per_second: self.rules.crews.speed_per_second,
            parts: self
                .parts()
                .iter()
                .filter(|part| self.is_offered(part))
                .map(part_view)
                .collect(),
            fitted: upgrades.fitted.iter().map(fitted_view).collect(),
        })
    }

    pub(crate) fn check_saved_upgrades(&self) -> Result<(), String> {
        ensure(
            self.rules.upgrades.is_some() == self.upgrades.is_some(),
            "upgrades are both on and off",
        )?;
        let fitted = self.upgrades.as_ref().map_or(&[][..], |all| &all.fitted);
        for (index, one) in fitted.iter().enumerate() {
            let part = self.parts().get(one.part);
            let exists = match one.on {
                UpgradeTarget::Crew => {
                    self.crews.iter().any(|crew| crew.id == one.id) && !self.is_relief(one.id)
                }
                UpgradeTarget::Shield => self.shields.iter().any(|shield| shield.id == one.id),
                UpgradeTarget::Building => self.kind_of_building(one.id).is_ok_and(|kind| {
                    part.is_some_and(|part| part.changes.kind() == Some(&kind.name))
                }),
                UpgradeTarget::Fighter | UpgradeTarget::Beacon => {
                    one.id == 0 && part.is_some_and(|part| self.is_offered(part))
                }
            };
            let mut older = fitted[..index].iter();
            ensure(
                exists
                    && part.is_some_and(|part| part.changes.on() == one.on)
                    && !older.any(|other| other.on == one.on && other.id == one.id),
                "an upgrade",
            )?;
        }
        Ok(())
    }
}
