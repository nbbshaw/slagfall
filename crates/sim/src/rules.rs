//! The numbers that shape the game, read from a content file in `game/data/`.

use serde::{Deserialize, Serialize};

use crate::UNITS_PER_TILE;

/// Distances are in position units.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub map_size: i32,
    pub calm_seconds: u32,
    pub warning_seconds: u32,
    pub fall_seconds: u32,
    pub salvage_seconds: u32,
    pub first_fall_zones: u32,
    pub extra_zones_per_fall: u32,
    pub most_zones: u32,
    pub zone_radius: i32,
    /// Slag comes in sizes from 1 to this.
    pub largest_slag_size: i32,
    /// How often slag lands one size smaller, or larger, than forecast.
    pub smaller_than_forecast_percent: u32,
    pub larger_than_forecast_percent: u32,
    pub crew_speed_per_second: i32,
    pub crews: Vec<CrewStart>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrewStart {
    pub x: i32,
    pub y: i32,
}

impl Rules {
    pub fn from_json(text: &str) -> Result<Self, String> {
        let rules: Self = serde_json::from_str(text).map_err(|error| error.to_string())?;
        rules.check()?;
        Ok(rules)
    }

    /// The limits keep every sum in the simulation well inside its number type.
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("map_size", self.map_size, 1, 1024 * UNITS_PER_TILE)?;
        in_range("calm_seconds", self.calm_seconds, 1, 3600)?;
        in_range("warning_seconds", self.warning_seconds, 1, 3600)?;
        in_range("fall_seconds", self.fall_seconds, 1, 3600)?;
        in_range("salvage_seconds", self.salvage_seconds, 1, 3600)?;
        in_range("most_zones", self.most_zones, 1, 1000)?;
        in_range(
            "first_fall_zones",
            self.first_fall_zones,
            1,
            self.most_zones,
        )?;
        in_range("extra_zones_per_fall", self.extra_zones_per_fall, 0, 1000)?;
        in_range("zone_radius", self.zone_radius, 1, self.map_size / 2)?;
        in_range("largest_slag_size", self.largest_slag_size, 1, 100)?;
        let smaller = self.smaller_than_forecast_percent;
        in_range("smaller_than_forecast_percent", smaller, 0, 100)?;
        in_range(
            "larger_than_forecast_percent",
            self.larger_than_forecast_percent,
            0,
            100 - smaller,
        )?;
        in_range(
            "crew_speed_per_second",
            self.crew_speed_per_second,
            1,
            1024 * UNITS_PER_TILE,
        )?;
        for crew in &self.crews {
            if !self.on_map(crew.x, crew.y) {
                return Err(format!("a crew starts outside the map: {crew:?}"));
            }
        }
        Ok(())
    }

    pub(crate) fn on_map(&self, x: i32, y: i32) -> bool {
        (0..self.map_size).contains(&x) && (0..self.map_size).contains(&y)
    }
}

fn in_range<T: PartialOrd + std::fmt::Display>(
    name: &str,
    value: T,
    low: T,
    high: T,
) -> Result<(), String> {
    if value < low || value > high {
        return Err(format!(
            "{name} is {value}, but must be from {low} to {high}"
        ));
    }
    Ok(())
}
