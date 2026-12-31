//! What weather says to the game.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeatherKind {
    AcidFog,
    ColdSnap,
    DustStorm,
    Gale,
    SporeBloom,
    SolarFlare,
}

/// North is towards smaller `y`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Compass {
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
    NorthWest,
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
    /// Spores took a bite of a pile that has been found, also one that is out of view now. It is
    /// gone if nothing is `left`, unless it is a dropped load that also holds rare metal.
    SporesAteMetal {
        pile: u32,
        x: i32,
        y: i32,
        metal: u32,
        left: u32,
    },
}

/// The weather that is here or has been announced.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WeatherView {
    pub fall: u32,
    pub is_here: bool,
    #[serde(flatten)]
    pub effect: WeatherEffect,
}

/// What each kind does, in the numbers of the rules.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WeatherEffect {
    AcidFog {
        crew_damage_per_second: u32,
    },
    /// For all slag that lands in it, and for as long as that slag lies there.
    ColdSnap {
        cools_times_faster: u32,
        gathered_times_faster: u32,
    },
    /// Hides how large the slag is. What lands in it stays hot for longer, as long as it lies there.
    DustStorm {
        cooling_percent: u32,
    },
    /// Slag lands downwind of its zone, all of it by the same distance. How far that is this time
    /// is not told, only the most it can be.
    Gale {
        blows_to: Compass,
        most_drift: i32,
    },
    /// Every cold pile on the ground loses metal. Slag that is still hot does not.
    SporeBloom {
        seconds_per_bite: u32,
        metal_per_bite: u32,
    },
    /// The outpost gives less power until the next warning, and slag lands closer to the middle of
    /// its zone, which `radius` of each zone already counts.
    SolarFlare {
        outpost_power_percent: u32,
        zone_radius_percent: u32,
    },
}
