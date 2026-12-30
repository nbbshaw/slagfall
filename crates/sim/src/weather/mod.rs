//! Weather: it changes how one fall is played, and is announced a whole fall ahead.
//!
//! Which falls have weather follows from the seed and the rules, so that is not state to keep.

mod messages;
mod rules;

pub use messages::{WeatherEffect, WeatherEvent, WeatherKind, WeatherView};
pub use rules::{ColdRules, FogRules, RegionWeather, WeatherRules};

use serde::{Deserialize, Serialize};
use slagfall_planet::Region;

use crate::random::Random;
use crate::save::ensure;
use crate::sim::Sim;
use crate::{EventKind, Phase, STEPS_PER_SECOND};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 2;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Weather {
    /// The crews out in the fog that the player has been warned about.
    warned_of: Vec<u32>,
    /// The piles of slag that landed in a cold snap and are still there.
    cracked: Vec<u32>,
}

impl Weather {
    #[cfg(test)]
    pub(crate) fn cracked_piles(&self) -> &[u32] {
        &self.cracked
    }

    /// Always so while weather is off, which keeps it out of the checksum.
    pub(crate) fn is_empty(&self) -> bool {
        self.warned_of.is_empty() && self.cracked.is_empty()
    }
}

impl WeatherRules {
    /// The weather of a fall, from nothing that the player did.
    pub(crate) fn in_fall(&self, seed: u64, region: &Region, fall: u32) -> Option<WeatherKind> {
        let kinds = self.regions.on(region);
        if kinds.is_empty() {
            return None;
        }
        let mut allowed_from = self.first_fall;
        for earlier in self.first_fall..=fall {
            let mut random = Random::for_weather(seed, earlier);
            let rolled = random.below(100) < self.chance_percent;
            if earlier < allowed_from || !rolled {
                continue;
            }
            if earlier == fall {
                return Some(kinds[random.below(kinds.len() as u32) as usize]);
            }
            allowed_from = earlier + self.falls_between + 1;
        }
        None
    }
}

impl Sim {
    /// The weather of a fall of this run.
    pub(crate) fn weather_in(&self, fall: u32) -> Option<WeatherKind> {
        if fall > self.last_fall() {
            return None;
        }
        let rules = self.rules.weather.as_ref()?;
        rules.in_fall(self.seed, &self.region, fall)
    }

    /// Weather comes with the warning and lasts to the end of the salvage.
    fn weather_now(&self) -> Option<WeatherKind> {
        match self.clock.phase {
            Phase::Calm => None,
            Phase::Warning | Phase::Fall | Phase::Salvage => self.weather_in(self.clock.fall),
        }
    }

    /// What there is to say as a phase begins.
    pub(crate) fn tell_weather(&mut self) {
        let fall = self.clock.fall;
        match self.clock.phase {
            Phase::Calm => {
                self.weather.warned_of.clear();
                if let Some(weather) = self.weather_in(fall - 1) {
                    let fall = fall - 1;
                    self.say_weather(WeatherEvent::WeatherEnded { weather, fall });
                }
                if let Some(weather) = self.weather_in(fall + 1) {
                    let fall = fall + 1;
                    self.say_weather(WeatherEvent::WeatherForecast { weather, fall });
                }
            }
            Phase::Warning => {
                if let Some(weather) = self.weather_in(fall) {
                    self.say_weather(WeatherEvent::WeatherStarted { weather, fall });
                }
            }
            Phase::Fall | Phase::Salvage => {}
        }
    }

    fn say_weather(&mut self, event: WeatherEvent) {
        self.say(EventKind::Weather(event));
    }

    /// Acid fog, once a second.
    pub(crate) fn weather_acts(&mut self) {
        if !self.clock.step.is_multiple_of(STEPS_PER_SECOND) {
            return;
        }
        let warned_before = std::mem::take(&mut self.weather.warned_of);
        if self.weather_now() != Some(WeatherKind::AcidFog) {
            return;
        }
        let Some(rules) = &self.rules.weather else {
            return;
        };
        let most = rules.acid_fog.crew_damage_per_second;
        let warned_at = rules.acid_fog.crew_warned_at_seconds;
        for index in 0..self.crews.len() {
            let crew = &self.crews[index];
            if crew.health == 0
                || crew.is_sheltered()
                || self.site_around(crew).is_some()
                || self.shield_over(crew.at).is_some()
            {
                continue;
            }
            let task = crew.task;
            let crew = &mut self.crews[index];
            let damage = most.min(crew.health);
            crew.health -= damage;
            if crew.health == 0 {
                crew.stop(self.clock.step);
            }
            let (id, at, health) = (crew.id, crew.at, crew.health);
            self.say_weather(WeatherEvent::FogHurtCrew {
                crew: id,
                x: at.x,
                y: at.y,
                damage,
                health,
            });
            if health == 0 {
                self.put_down(id, task);
                self.get_out(id);
            }
            let seconds_left = health.div_ceil(most);
            if seconds_left == 0 || seconds_left > warned_at {
                continue;
            }
            // A crew that takes cover leaves the list, so going out again brings a new warning.
            self.weather.warned_of.push(id);
            if !warned_before.contains(&id) {
                self.say_weather(WeatherEvent::FogEndangersCrew {
                    crew: id,
                    x: at.x,
                    y: at.y,
                    seconds_left,
                });
            }
        }
    }

    /// Slag lands as this pile. In a cold snap it cracks.
    pub(crate) fn weather_meets_slag(&mut self, pile: u32) {
        if self.weather_now() == Some(WeatherKind::ColdSnap) {
            self.weather.cracked.push(pile);
        }
    }

    /// Nothing is left of this pile.
    pub(crate) fn forget_cracked(&mut self, pile: u32) {
        self.weather.cracked.retain(|&other| other != pile);
    }

    /// The rules for a pile that landed in a cold snap, or `None` for any other.
    pub(crate) fn cracked(&self, pile: u32) -> Option<&ColdRules> {
        let rules = self.rules.weather.as_ref()?;
        // Ids only go up, so the list is in order.
        let found = self.weather.cracked.binary_search(&pile);
        found.is_ok().then_some(&rules.cold_snap)
    }

    pub(crate) fn check_saved_weather(&self) -> Result<(), String> {
        let warned_of = &self.weather.warned_of;
        let known = |id: &u32| self.crews.iter().any(|crew| crew.id == *id);
        ensure(
            warned_of.is_empty() || self.weather_now() == Some(WeatherKind::AcidFog),
            "a warning about fog that is not here",
        )?;
        ensure(
            warned_of.iter().all(known) && warned_of.is_sorted_by(|a, b| a < b),
            "the crews in danger from fog",
        )?;
        let cracked = &self.weather.cracked;
        let is_slag = |id: &u32| {
            let mut piles = self.salvage.piles.iter();
            piles.any(|pile| pile.id == *id && pile.size > 0)
        };
        let has_been_cold = || {
            (1..=self.clock.fall).any(|fall| self.weather_in(fall) == Some(WeatherKind::ColdSnap))
        };
        ensure(
            cracked.iter().all(is_slag)
                && cracked.is_sorted_by(|a, b| a < b)
                && (cracked.is_empty() || has_been_cold()),
            "the slag that cracked in the cold",
        )
    }

    pub(crate) fn weather_view(&self) -> Option<WeatherView> {
        let now = self.clock.fall;
        let (kind, fall) = [now, now + 1]
            .into_iter()
            .find_map(|fall| Some((self.weather_in(fall)?, fall)))?;
        let rules = self.rules.weather.as_ref()?;
        Some(WeatherView {
            fall,
            is_here: self.weather_now().is_some(),
            effect: match kind {
                WeatherKind::AcidFog => WeatherEffect::AcidFog {
                    crew_damage_per_second: rules.acid_fog.crew_damage_per_second,
                },
                WeatherKind::ColdSnap => WeatherEffect::ColdSnap {
                    cools_times_faster: rules.cold_snap.cools_times_faster,
                    gathered_times_faster: rules.cold_snap.gathered_times_faster,
                },
            },
        })
    }
}
