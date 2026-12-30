//! Weather: it changes how one fall is played, and is announced a whole fall ahead.
//!
//! Which falls have weather follows from the seed and the rules, so there is no state to keep.

mod messages;
mod rules;

pub use messages::{WeatherEvent, WeatherKind, WeatherView};
pub use rules::{FogRules, WeatherRules};

use crate::random::Random;
use crate::sim::Sim;
use crate::{EventKind, Phase, STEPS_PER_SECOND};

/// Raise this when what a save holds of this feature changes shape.
pub(crate) const VERSION: u32 = 1;

impl WeatherRules {
    /// The weather of a fall, from nothing that the player did.
    pub(crate) fn in_fall(&self, seed: u64, fall: u32) -> Option<WeatherKind> {
        let mut allowed_from = self.first_fall;
        for earlier in self.first_fall..=fall {
            let rolled = Random::for_weather(seed, earlier).below(100) < self.chance_percent;
            if earlier < allowed_from || !rolled {
                continue;
            }
            if earlier == fall {
                return Some(WeatherKind::AcidFog);
            }
            allowed_from = earlier + self.falls_between + 1;
        }
        None
    }
}

impl Sim {
    /// The weather of a fall of this run.
    pub(crate) fn weather_in(&self, fall: u32) -> Option<WeatherKind> {
        if fall > self.rules.falls.count {
            return None;
        }
        self.rules.weather.as_ref()?.in_fall(self.seed, fall)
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
        if !self.clock.step.is_multiple_of(STEPS_PER_SECOND) || self.weather_now().is_none() {
            return;
        }
        let Some(rules) = &self.rules.weather else {
            return;
        };
        let most = rules.acid_fog.crew_damage_per_second;
        for index in 0..self.crews.len() {
            let crew = &self.crews[index];
            if crew.health == 0 || crew.is_sheltered() || self.shield_over(crew.at).is_some() {
                continue;
            }
            let crew = &mut self.crews[index];
            let damage = most.min(crew.health);
            crew.health -= damage;
            if crew.health == 0 {
                crew.stop(self.clock.step);
            }
            let event = WeatherEvent::FogHurtCrew {
                crew: crew.id,
                x: crew.at.x,
                y: crew.at.y,
                damage,
                health: crew.health,
            };
            self.say_weather(event);
        }
    }

    pub(crate) fn weather_view(&self) -> Option<WeatherView> {
        let now = self.clock.fall;
        let (kind, fall) = [now, now + 1]
            .into_iter()
            .find_map(|fall| Some((self.weather_in(fall)?, fall)))?;
        Some(WeatherView {
            kind,
            fall,
            is_here: self.weather_now().is_some(),
            crew_damage_per_second: self.rules.weather.as_ref()?.acid_fog.crew_damage_per_second,
        })
    }
}
