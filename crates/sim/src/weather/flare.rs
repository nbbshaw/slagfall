//! The solar flare: less power for shields, and a sharper forecast.

use super::{FlareRules, WeatherKind};
use crate::Phase;
use crate::sim::Sim;

impl Sim {
    fn flare_in(&self, fall: u32) -> Option<&FlareRules> {
        let rules = self.rules.weather.as_ref()?;
        (self.weather_in(fall) == Some(WeatherKind::SolarFlare)).then_some(&rules.solar_flare)
    }

    /// The flare that weakens the outpost now. The harm lasts through the calm after its fall, so
    /// it ends as the next warning begins.
    pub(crate) fn flare_on_power(&self) -> Option<&FlareRules> {
        let fall = self.clock.fall;
        match self.clock.phase {
            Phase::Calm => self.flare_in(fall.checked_sub(1)?),
            Phase::Warning | Phase::Fall | Phase::Salvage => self.flare_in(fall),
        }
    }

    /// Whether the slag of this fall comes down in a flare. Machines that are not at the pad then
    /// stand still and hit nothing.
    pub(crate) fn flare_stops_machines(&self, fall: u32) -> bool {
        self.flare_in(fall).is_some()
    }

    /// How far from the middle of its zone the slag of this fall can land, before any gale.
    /// Rounded up, so that slag never lands outside what the forecast shows.
    pub(crate) fn zone_radius(&self) -> i32 {
        let radius = self.rules.falls.zone_radius;
        self.flare_in(self.clock.fall).map_or(radius, |flare| {
            (radius * flare.zone_radius_percent as i32 + 99) / 100
        })
    }

    /// Draws the slag of a new forecast in towards the middles of its zones.
    pub(crate) fn flare_sharpens_forecast(&mut self) {
        let Some(flare) = self.flare_in(self.clock.fall) else {
            return;
        };
        let percent = flare.zone_radius_percent as i32;
        for zone in &mut self.zones {
            let (x, y) = (zone.centre.x, zone.centre.y);
            zone.lands_at.x = x + (zone.lands_at.x - x) * percent / 100;
            zone.lands_at.y = y + (zone.lands_at.y - y) * percent / 100;
        }
    }
}
