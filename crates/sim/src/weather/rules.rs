//! The numbers in `game/data/weather.json`.

use serde::{Deserialize, Serialize};
use slagfall_planet::{Region, RegionKind};

use super::WeatherKind;
use crate::rules::{MOST, in_range};
use crate::{MAP_SIZE, STEPS_PER_SECOND};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeatherRules {
    /// The first fall that can have weather. Never the very first, which nothing could announce.
    pub first_fall: u32,
    /// How many falls after one with weather have none. At least one, so that there is only ever
    /// one weather to tell the player about.
    pub falls_between: u32,
    /// How often a fall that may have weather does.
    pub chance_percent: u32,
    /// Which kinds each type of region has. A fall that has weather has one of them. Solar flares
    /// are left out while power is off, because they would only help.
    pub regions: RegionWeather,
    pub acid_fog: FogRules,
    pub cold_snap: ColdRules,
    pub dust_storm: DustRules,
    pub gale: GaleRules,
    pub spore_bloom: SporeRules,
    pub solar_flare: FlareRules,
}

/// A region without any never has weather.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionWeather {
    /// Only test runs are played on flat land.
    pub flat: Vec<WeatherKind>,
    pub glass_desert: Vec<WeatherKind>,
    pub slag_sea: Vec<WeatherKind>,
    pub fungus_forest: Vec<WeatherKind>,
    pub polar_ice: Vec<WeatherKind>,
    pub canyon: Vec<WeatherKind>,
    pub megastructure: Vec<WeatherKind>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FogRules {
    /// What a crew loses while it is outside and no working shield covers it.
    pub crew_damage_per_second: u32,
    /// The player is warned when a crew outside has this long left, or less.
    pub crew_warned_at_seconds: u32,
}

/// Slag that lands in the cold cracks. That is lasting, so it ends with the slag and not with
/// the weather.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColdRules {
    pub cools_times_faster: u32,
    pub gathered_times_faster: u32,
}

/// Nobody can tell how large the slag is, so the forecast shows the worst case. Slag that lands in
/// it is covered in dust for as long as it lies there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DustRules {
    /// How long covered slag takes to cool, against 100 for any other.
    pub cooling_percent: u32,
}

/// All slag of the fall drifts downwind by the same distance, so the first piece to land tells
/// roughly where the rest will.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GaleRules {
    /// The furthest that slag can drift.
    pub most_drift: i32,
}

/// Spores eat metal that lies on the ground. Slag that is still hot burns them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SporeRules {
    pub seconds_per_bite: u32,
    /// What each cold pile loses to a bite.
    pub metal_per_bite: u32,
}

/// The outpost has less power until the next warning. The charged sky also makes the forecast of
/// where slag lands sharper.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlareRules {
    /// What is left of the outpost's own power, rounded down. Generators are not hurt.
    pub outpost_power_percent: u32,
    pub zone_radius_percent: u32,
}

impl RegionWeather {
    pub(crate) fn on(&self, region: &Region) -> &[WeatherKind] {
        // Flat land has no kind of its own. It says that it is a glass desert.
        if region.heights().iter().all(|&height| height == 0) {
            return &self.flat;
        }
        match region.kind() {
            RegionKind::GlassDesert => &self.glass_desert,
            RegionKind::SlagSea => &self.slag_sea,
            RegionKind::FungusForest => &self.fungus_forest,
            RegionKind::PolarIce => &self.polar_ice,
            RegionKind::Canyon => &self.canyon,
            RegionKind::Megastructure => &self.megastructure,
            RegionKind::Caves => &[],
        }
    }

    /// Two at most, so that players learn what a place is like.
    fn check(&self) -> Result<(), String> {
        for (land, kinds) in [
            ("flat", &self.flat),
            ("glass_desert", &self.glass_desert),
            ("slag_sea", &self.slag_sea),
            ("fungus_forest", &self.fungus_forest),
            ("polar_ice", &self.polar_ice),
            ("canyon", &self.canyon),
            ("megastructure", &self.megastructure),
        ] {
            in_range(
                &format!("the kinds of weather for {land}"),
                kinds.len(),
                0,
                2,
            )?;
            if let [first, second] = kinds[..]
                && first == second
            {
                return Err(format!("the weather for {land} names one kind twice"));
            }
        }
        Ok(())
    }
}

impl WeatherRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("first_fall", self.first_fall, 2, 100)?;
        in_range("falls_between", self.falls_between, 1, 100)?;
        in_range("chance_percent", self.chance_percent, 0, 100)?;
        self.regions.check()?;
        let damage = self.acid_fog.crew_damage_per_second;
        in_range("fog crew_damage_per_second", damage, 1, MOST)?;
        let warned_at = self.acid_fog.crew_warned_at_seconds;
        in_range("fog crew_warned_at_seconds", warned_at, 1, 100)?;
        let cold = &self.cold_snap;
        // No more than there are steps in a second, so that every length stays above none.
        let most = STEPS_PER_SECOND;
        in_range("cools_times_faster", cold.cools_times_faster, 1, most)?;
        in_range("gathered_times_faster", cold.gathered_times_faster, 1, most)?;
        let cooling = self.dust_storm.cooling_percent;
        in_range("dust cooling_percent", cooling, 100, 1_000)?;
        in_range("gale most_drift", self.gale.most_drift, 1, MAP_SIZE / 8)?;
        let spores = &self.spore_bloom;
        in_range("spore seconds_per_bite", spores.seconds_per_bite, 1, 100)?;
        in_range("spore metal_per_bite", spores.metal_per_bite, 1, MOST)?;
        let flare = &self.solar_flare;
        in_range(
            "flare outpost_power_percent",
            flare.outpost_power_percent,
            0,
            100,
        )?;
        in_range(
            "flare zone_radius_percent",
            flare.zone_radius_percent,
            1,
            100,
        )
    }
}
