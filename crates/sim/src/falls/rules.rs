//! The numbers in `game/data/falls.json`.

use serde::{Deserialize, Serialize};

use super::RoughRules;
use crate::MAP_SIZE;
use crate::rules::{MOST, if_on, in_range, is_zero};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FallRules {
    /// The run is won after this many.
    pub count: u32,
    pub first_zones: u32,
    pub extra_zones: u32,
    /// The sizes of all the slag in the first fall, added up.
    pub first_slag: u32,
    pub extra_slag: u32,
    /// On top in every fall, from the danger that the player chose. A run sets it, never a file.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub danger_slag: u32,
    /// On top in the last falls of a long map. A run sets it from `lengths.json`, never this file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heavy: Option<HeavySlag>,
    /// Slag comes in sizes from 1 to this.
    pub largest_size: u32,
    pub zone_radius: i32,
    /// This share of the zones is aimed at land within `near_pad_distance` of the pad.
    pub near_pad_percent: u32,
    pub near_pad_distance: i32,
    /// How often two pieces of slag turn out one size away from the forecast, one larger and
    /// one smaller.
    pub surprise_percent: u32,
    pub blast_radius_per_size: i32,
    /// `None` while every zone shows exactly where it is from the start of the warning.
    #[serde(
        default,
        deserialize_with = "if_on",
        skip_serializing_if = "Option::is_none"
    )]
    pub rough: Option<RoughRules>,
}

/// More slag from some fall on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeavySlag {
    pub from_fall: u32,
    /// In sizes, like `first_slag`.
    pub extra_slag: u32,
}

impl FallRules {
    pub(crate) fn zones_in(&self, fall: u32) -> u32 {
        self.first_zones + self.extra_zones * (fall - 1)
    }

    pub(crate) fn slag_in(&self, fall: u32) -> u32 {
        let slag = self.first_slag + self.extra_slag * (fall - 1);
        let heavy = self.heavy.filter(|heavy| fall >= heavy.from_fall);
        let more = heavy.map_or(0, |heavy| heavy.extra_slag) + self.danger_slag;
        if more == 0 {
            return slag;
        }
        // An ordinary fall gets no new zones for either, so it stops where they can hold no more.
        slag.max((slag + more).min(self.zones_in(fall) * self.largest_size))
    }
}

impl FallRules {
    pub(crate) fn check(&self, last_fall: u32) -> Result<(), String> {
        in_range("count", self.count, 1, 100)?;
        in_range("first_zones", self.first_zones, 1, 100)?;
        in_range("extra_zones", self.extra_zones, 0, 10)?;
        in_range("first_slag", self.first_slag, 1, MOST)?;
        in_range("extra_slag", self.extra_slag, 0, MOST)?;
        in_range("danger_slag", self.danger_slag, 0, MOST)?;
        if let Some(heavy) = &self.heavy {
            in_range("from_fall of heavy falls", heavy.from_fall, 1, 100)?;
            in_range("extra_slag of heavy falls", heavy.extra_slag, 1, MOST)?;
        }
        in_range("largest_size", self.largest_size, 1, 10)?;
        for fall in 1..=last_fall.min(100) {
            let zones = self.zones_in(fall);
            in_range(
                &format!("the total slag in fall {fall}"),
                self.slag_in(fall),
                zones,
                zones * self.largest_size,
            )?;
        }
        in_range("zone_radius", self.zone_radius, 1, MAP_SIZE / 4)?;
        in_range("near_pad_percent", self.near_pad_percent, 0, 100)?;
        in_range("near_pad_distance", self.near_pad_distance, 256, MAP_SIZE)?;
        in_range("surprise_percent", self.surprise_percent, 0, 100)?;
        in_range(
            "blast_radius_per_size",
            self.blast_radius_per_size,
            0,
            MAP_SIZE,
        )?;
        let rough = self.rough.as_ref();
        rough.map_or(Ok(()), |rough| rough.check(self.zone_radius))
    }
}
