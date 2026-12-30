//! What weather says to the game.

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WeatherKind {
    AcidFog,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WeatherEvent {
    /// The next fall will have this weather.
    WeatherForecast {
        weather: WeatherKind,
        fall: u32,
    },
    WeatherStarted {
        weather: WeatherKind,
        fall: u32,
    },
    WeatherEnded {
        weather: WeatherKind,
        fall: u32,
    },
    /// Once a second for each crew outside in acid fog.
    FogHurtCrew {
        crew: u32,
        x: i32,
        y: i32,
        damage: u32,
        health: u32,
    },
    /// Once for each time a crew stays out so long that it will soon be down.
    FogEndangersCrew {
        crew: u32,
        x: i32,
        y: i32,
        seconds_left: u32,
    },
}

/// The weather that is here or has been announced.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WeatherView {
    pub kind: WeatherKind,
    pub fall: u32,
    pub is_here: bool,
    pub crew_damage_per_second: u32,
}
