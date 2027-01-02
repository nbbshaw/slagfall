//! How long and how hard a run is, and the numbers in `game/data/lengths.json`. Each map has a length of its
//! own, which the player can be told before they start.

use serde::{Deserialize, Serialize};
use slagfall_planet::Region;

use crate::Rules;
use crate::falls::HeavySlag;
use crate::random::Random;
use crate::rules::{MOST, if_on, in_range};
use crate::save::ensure;
use crate::sim::Sim;

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LengthKind {
    Short,
    Normal,
    Hard,
}

/// What the player is told of the length of a run, before it starts and during it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct RunLength {
    pub kind: LengthKind,
    /// The most falls the run can have. With region stages, the last stand is one of them.
    pub falls: u32,
    /// The first of the heavy falls at the end. `None` if the map has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heavy_from: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LengthRules {
    pub short: MapRules,
    pub normal: MapRules,
    pub hard: MapRules,
    /// `None` while the last falls only grow like the others.
    #[serde(
        default,
        deserialize_with = "if_on",
        skip_serializing_if = "Option::is_none"
    )]
    pub heavy_falls: Option<HeavyFallRules>,
}

/// More slag in the last falls of a map.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeavyFallRules {
    /// How many falls are heavy, counted back from the map's last one.
    pub last_falls: u32,
    pub extra_slag: HeavySizes,
}

/// How much more each heavy fall brings on each kind of map, in sizes, like `first_slag` in
/// `falls.json`. With 0 that kind of map has no heavy falls.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeavySizes {
    pub short: u32,
    pub normal: u32,
    pub hard: u32,
}

/// What a map of one kind is like. Each number takes the place of one in `falls.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapRules {
    /// Takes the place of `count`.
    pub falls: u32,
    pub extra_zones: u32,
    pub extra_slag: u32,
}

impl LengthRules {
    /// `all` holds the other files, because every kind of map has to fit them.
    pub(crate) fn check(&self, all: &Rules) -> Result<(), String> {
        in_range("short falls", self.short.falls, 1, 100)?;
        in_range("normal falls", self.normal.falls, self.short.falls, 100)?;
        in_range("hard falls", self.hard.falls, self.normal.falls, 100)?;
        for (name, kind) in [
            ("short", LengthKind::Short),
            ("normal", LengthKind::Normal),
            ("hard", LengthKind::Hard),
        ] {
            let map = self.map(kind);
            if let Some(heavy) = &self.heavy_falls {
                let extra_slag = heavy.on(kind);
                in_range(&format!("extra_slag for {name}"), extra_slag, 0, MOST)?;
                let most = if extra_slag > 0 { map.falls } else { 100 };
                in_range(&format!("last_falls for {name}"), heavy.last_falls, 1, most)?;
            }
            let mut rules = all.clone();
            rules.lengths = None;
            rules.play_on(map, self.heavy_on(kind));
            rules.check().map_err(|why| format!("{name}: {why}"))?;
        }
        Ok(())
    }

    fn map(&self, kind: LengthKind) -> &MapRules {
        match kind {
            LengthKind::Short => &self.short,
            LengthKind::Normal => &self.normal,
            LengthKind::Hard => &self.hard,
        }
    }

    fn heavy_on(&self, kind: LengthKind) -> Option<HeavySlag> {
        let heavy = self.heavy_falls.as_ref()?;
        let extra_slag = heavy.on(kind);
        (extra_slag > 0).then(|| HeavySlag {
            from_fall: self.map(kind).falls - heavy.last_falls + 1,
            extra_slag,
        })
    }
}

impl HeavyFallRules {
    fn on(&self, kind: LengthKind) -> u32 {
        match kind {
            LengthKind::Short => self.extra_slag.short,
            LengthKind::Normal => self.extra_slag.normal,
            LengthKind::Hard => self.extra_slag.hard,
        }
    }
}

impl Rules {
    /// The length of the run on this seed. `None` while every run is as long as the others.
    pub fn run_length(&self, seed: u64) -> Option<RunLength> {
        let lengths = self.lengths.as_ref()?;
        let kind = match Random::for_length(seed).below(3) {
            0 => LengthKind::Short,
            1 => LengthKind::Normal,
            _ => LengthKind::Hard,
        };
        Some(RunLength {
            kind,
            falls: lengths.map(kind).falls,
            heavy_from: lengths.heavy_on(kind).map(|heavy| heavy.from_fall),
        })
    }

    /// The most falls that any run can have.
    pub fn most_falls(&self) -> u32 {
        let lengths = self.lengths.as_ref();
        lengths.map_or(self.last_fall(), |lengths| lengths.hard.falls)
    }

    /// These rules as a run on this seed and land with this danger plays them, with what its map
    /// says in the places that the other features look at. So none of them has to know about
    /// lengths and danger, or where the land has its deposits. Doing it again changes nothing.
    pub(crate) fn for_run(mut self, seed: u64, region: &Region, danger: u32) -> Self {
        if let Some(chains) = &mut self.chains {
            chains.dig_into(region, seed);
        }
        if let (Some(length), Some(lengths)) = (self.run_length(seed), &self.lengths) {
            let map = lengths.map(length.kind).clone();
            let heavy = lengths.heavy_on(length.kind);
            self.play_on(&map, heavy);
        }
        self.face_danger(danger);
        self
    }

    fn play_on(&mut self, map: &MapRules, heavy: Option<HeavySlag>) {
        self.falls.count = map.falls;
        self.falls.extra_zones = map.extra_zones;
        self.falls.extra_slag = map.extra_slag;
        self.falls.heavy = heavy;
        if let Some(stages) = &mut self.stages {
            stages.last_fall = map.falls;
            // Nobody has to make the last stand before the map's last fall.
            stages.falls_to_call = map.falls;
        }
        if let Some(questions) = &mut self.questions {
            questions.audit.fit_into(map.falls);
        }
    }
}

impl Sim {
    /// Whether a new run on the same seed and land with the same danger would have the same rules,
    /// if the game has `shipped`. Parts that are off change no run, so they may differ.
    pub fn plays_by(&self, shipped: &Rules) -> bool {
        let played = |mut rules: Rules| {
            if let Some(upgrades) = &mut rules.upgrades {
                upgrades.drop_parts_that_are_off();
            }
            rules
        };
        let new = shipped
            .clone()
            .for_run(self.seed, &self.region, self.danger());
        played(new) == played(self.rules.clone())
    }

    pub(crate) fn check_saved_length(&self) -> Result<(), String> {
        ensure(
            self.plays_by(&self.rules),
            "the length or danger of the run",
        )
    }
}
