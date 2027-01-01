//! Power for shields: the outpost has enough for a few, and generators for the rest.
//!
//! Nothing is ever refused for lack of power. While it is short, every shield loses more.

mod messages;
mod rules;

use serde::{Deserialize, Serialize};

pub use messages::{PowerEvent, PowerView};
pub use rules::{GeneratorKind, PowerRules};

use crate::point::Point;
use crate::save::ensure;
use crate::sim::Sim;
use crate::{EventKind, Rules};

/// Raise this when what a save holds of this feature changes shape.
pub(crate) const VERSION: u32 = 1;

/// `None` in [`Sim`] while the feature is off. Who has power is always worked out from what
/// stands, and never kept.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Power {
    /// Whether the last thing the player was told is that power is short.
    told_short: bool,
}

impl Power {
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        let power = rules.power.as_ref()?;
        // The first snapshot shows it, so that is no news.
        let told_short = rules.shields.start.len() as u32 > power.outpost_powers;
        Some(Self { told_short })
    }
}

impl Sim {
    /// `None` while the feature is off. A shield uses power until it breaks, also while it is
    /// being set up. A generator gives some once it is finished, and until it breaks.
    pub(crate) fn power_view(&self) -> Option<PowerView> {
        let rules = self.rules.power.as_ref()?;
        let working = self.building_ids().filter(|&id| self.is_in_use(id));
        let given = working.map(|id| {
            let kind = self.kind_of_building(id);
            kind.map_or(0, |kind| self.powered_by_kind(&kind.name))
        });
        let flare = self.flare_on_power();
        // In 64 bits, because the rules allow a very strong outpost.
        let percent = flare.map_or(100, |flare| u64::from(flare.outpost_power_percent));
        let outpost = (u64::from(rules.outpost_powers) * percent / 100) as u32;
        let supply = outpost + given.sum::<u32>();
        let needed = self.shields.iter().filter(|s| s.health > 0).count() as u32;
        Some(PowerView {
            supply,
            needed,
            is_short: needed > supply,
            short_damage_percent: rules.short_damage_percent,
            weakened_by_flare: flare.is_some(),
        })
    }

    /// Finishes every generator that would be ready by this step.
    pub(crate) fn finish_generators(&mut self, by: u32) {
        let ids: Vec<u32> = self.building_ids().collect();
        for id in ids {
            let kind = self.kind_of_building(id);
            if kind.is_ok_and(|kind| self.powered_by_kind(&kind.name) > 0) {
                self.finish_building(id, by);
            }
        }
    }

    /// Whether power can be short after slag has landed here and broken this many shields. More
    /// of them may break then, and that only helps. Only a broken generator makes it worse.
    pub(crate) fn may_be_short_after(&self, broken: u32, lands_at: Point, blast: i32) -> bool {
        let Some(PowerView { supply, needed, .. }) = self.power_view() else {
            return false;
        };
        let mut buildings = self.building_ids();
        needed > supply + broken
            || buildings.any(|id| {
                let kind = self.kind_of_building(id);
                kind.is_ok_and(|kind| self.powered_by_kind(&kind.name) > 0)
                    && self.blast_reaches_building(id, lands_at, blast)
            })
    }

    /// How many shields a building of this kind keeps working.
    pub(crate) fn powered_by_kind(&self, name: &str) -> u32 {
        let mut kinds = self.rules.power.iter().flat_map(|all| &all.generators);
        let kind = kinds.find(|kind| kind.building.name == name);
        kind.map_or(0, |kind| kind.powers)
    }

    /// What a shield loses now for harm that would cost it this much with enough power. Ask for
    /// slag of size 1 and multiply that, as the screen does, or the two are rounded differently.
    pub(crate) fn strained(&self, damage: u32) -> u32 {
        match self.power_view() {
            Some(power) if power.is_short => self.strained_if_short(damage),
            _ => damage,
        }
    }

    /// The most that it can come to, however much power there is.
    pub(crate) fn strained_if_short(&self, damage: u32) -> u32 {
        let rules = self.rules.power.as_ref();
        let percent = rules.map_or(100, |rules| rules.short_damage_percent);
        // Both are checked to be small enough that this always fits, unless a save was edited.
        let damage = u64::from(damage) * u64::from(percent) / 100;
        u32::try_from(damage).unwrap_or(u32::MAX)
    }

    /// Says when power runs short or is back. Runs after every order and every step, because
    /// orders, slag, repairs and time can all change it.
    pub(crate) fn watch_power(&mut self) {
        let Some(now) = self.power_view() else {
            return;
        };
        let PowerView {
            supply,
            needed,
            is_short,
            ..
        } = now;
        let power = self.power.as_mut().expect("it is on while its rules are");
        if self.clock.outcome.is_some() || power.told_short == is_short {
            return;
        }
        power.told_short = is_short;
        self.say(EventKind::Power(if is_short {
            PowerEvent::PowerShort { supply, needed }
        } else {
            PowerEvent::PowerBack { supply, needed }
        }));
    }

    /// As a warning begins, while there is still time to do something about it.
    pub(crate) fn warn_of_short_power(&mut self) {
        let is_short = self.power_view().is_some_and(|power| power.is_short);
        if let Some(power) = &mut self.power
            && is_short
        {
            power.told_short = false;
        }
    }

    /// Call this after the shields and the buildings have been checked.
    pub(crate) fn check_saved_power(&self) -> Result<(), String> {
        let fits = match (&self.power, self.power_view()) {
            (None, None) => true,
            (Some(power), Some(now)) => {
                power.told_short == now.is_short || self.clock.outcome.is_some()
            }
            _ => false,
        };
        ensure(fits, "the power for shields")
    }
}
