//! Power for shields: the outpost has enough for a few, and generators for the rest.
//!
//! Nothing is ever refused for lack of power. While it is short, every shield loses more.

mod messages;
mod rules;

use serde::{Deserialize, Serialize};

pub use messages::{PowerEvent, PowerView};
pub use rules::{GeneratorKind, PowerRules};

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
        let supply = rules.outpost_powers + given.sum::<u32>();
        let needed = self.shields.iter().filter(|s| s.health > 0).count() as u32;
        Some(PowerView {
            supply,
            needed,
            is_short: needed > supply,
            short_damage_percent: rules.short_damage_percent,
        })
    }

    /// How many shields a building of this kind keeps working.
    pub(crate) fn powered_by_kind(&self, name: &str) -> u32 {
        let mut kinds = self.rules.power.iter().flat_map(|all| &all.generators);
        let kind = kinds.find(|kind| kind.building.name == name);
        kind.map_or(0, |kind| kind.powers)
    }

    /// What a shield loses now for harm that would cost it this much with enough power.
    pub(crate) fn strained(&self, damage: u32) -> u32 {
        self.strained_without(0, damage)
    }

    /// The same once this many more shields have broken, which then need no power.
    pub(crate) fn strained_without(&self, broken: u32, damage: u32) -> u32 {
        let percent = match self.power_view() {
            Some(power) if power.needed > power.supply + broken => power.short_damage_percent,
            _ => return damage,
        };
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
