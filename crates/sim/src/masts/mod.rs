//! Watch masts: a landing zone near one shows exactly where it is sooner than the others.
//!
//! Only in falls whose zones start out as rough areas, see `falls/rough.rs`. What a mast has shown
//! the player cannot unlearn, so it stays exact when the mast breaks or is taken down.

mod rules;

use serde::{Deserialize, Serialize};

pub use rules::{MastKind, MastRules};

use crate::falls::Zone;
use crate::point::Point;
use crate::save::ensure;
use crate::sim::Sim;
use crate::{Corner, Phase, Rules};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 1;

/// `None` in [`Sim`] while the feature is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Masts {
    /// The zones of the last forecast that a mast has made exact.
    shown: Vec<Shown>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Shown {
    zone: u32,
    /// The building. It may be gone by now, so what it tells is kept here.
    mast: u32,
    tells_spot: bool,
    tells_size: bool,
}

/// What a mast tells of a zone, besides where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct MastSight {
    /// The building that made the zone exact.
    pub mast: u32,
    /// The place where the slag comes down, if the kind of mast tells that.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spot: Option<Corner>,
    /// What comes down, if the kind of mast tells that.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slag: Option<RealSlag>,
    /// Whether the beacon that stands now could still call it elsewhere. Left out if not.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub may_move: bool,
}

/// By the real size, where the forecast goes by the likely one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct RealSlag {
    pub size: u32,
    pub blast_radius: i32,
    /// What it holds as it lands.
    pub rare_metal: u32,
}

/// For a screen that draws how far a mast sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct MastKindView {
    pub reach: i32,
    pub exact_seconds: u32,
    pub shows_spot: bool,
    pub shows_size: bool,
}

impl Masts {
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        rules.masts.as_ref().map(|_| Self::default())
    }
}

impl Sim {
    pub(crate) fn is_shown_by_mast(&self, zone: u32) -> bool {
        self.shown_by_mast(zone).is_some()
    }

    fn shown_by_mast(&self, zone: u32) -> Option<Shown> {
        let mut shown = self.masts.iter().flat_map(|masts| &masts.shown);
        shown.find(|shown| shown.zone == zone).copied()
    }

    /// `None` also for what a beacon called, because that is another piece of slag by then.
    pub(crate) fn mast_sight(&self, zone: &Zone) -> Option<MastSight> {
        let shown = self.shown_by_mast(zone.id)?;
        if self.is_called(zone.id) {
            return None;
        }
        // A gale has carried the slag already when the forecast was made.
        let Point { x, y } = zone.lands_at;
        let size = zone.size;
        Some(MastSight {
            mast: shown.mast,
            spot: shown.tells_spot.then_some(Corner { x, y }),
            slag: shown.tells_size.then(|| RealSlag {
                size,
                blast_radius: self.blast_radius(size),
                rare_metal: size * self.rules.salvage.rare_metal_per_size[0],
            }),
            may_move: self.beacon_may_take(zone.id),
        })
    }

    fn mast_kind(&self, name: &str) -> Option<&MastKind> {
        let mut kinds = self.rules.masts.iter().flat_map(|all| &all.masts);
        kinds.find(|kind| kind.building.name == name)
    }

    pub(crate) fn mast_kind_view(&self, name: &str) -> Option<MastKindView> {
        self.mast_kind(name).map(|kind| MastKindView {
            reach: kind.reach,
            exact_seconds: kind.exact_seconds,
            shows_spot: kind.shows_spot,
            shows_size: kind.shows_size,
        })
    }

    /// The oldest mast that makes this zone exact by now, if it is rough. It must be finished and
    /// not broken. What counts is the middle of the rough area, which the player sees. Going by
    /// the real place would tell something of each zone that stays rough.
    fn mast_that_sees(&self, zone: &Zone) -> Option<Shown> {
        if !self.is_rough(zone) {
            return None;
        }
        let middle = self.known_area(zone).centre;
        self.building_ids().find_map(|id| {
            let mast = self.mast_kind(&self.kind_of_building(id).ok()?.name)?;
            let at = self.building_middle(id).ok()?;
            let sees = self.clock.step + mast.exact_steps() >= zone.lands_on_step
                && self.is_in_use(id)
                && at.within(mast.reach, middle);
            sees.then_some(Shown {
                zone: zone.id,
                mast: id,
                tells_spot: mast.shows_spot,
                tells_size: mast.shows_size,
            })
        })
    }

    /// Lets the masts look for zones that are still rough, and returns the places in the list of
    /// those that they make exact now.
    pub(crate) fn masts_look(&mut self) -> Vec<usize> {
        if self.masts.is_none() {
            return Vec::new();
        }
        let zones = self.zones.iter().enumerate();
        let (places, new): (Vec<usize>, Vec<Shown>) = zones
            .filter_map(|(index, zone)| Some((index, self.mast_that_sees(zone)?)))
            .unzip();
        if let Some(masts) = &mut self.masts {
            masts.shown.extend(new);
        }
        places
    }

    /// For a new forecast, before the player hears of it. So what a mast sees at once is exact in
    /// the forecast itself.
    pub(crate) fn masts_see_forecast(&mut self) {
        if let Some(masts) = &mut self.masts {
            // Zone ids start again with each fall.
            masts.shown.clear();
            self.masts_look();
        }
    }

    /// Once all slag is down. The next fall may have fewer zones.
    pub(crate) fn forget_mast_sights(&mut self) {
        if let Some(masts) = &mut self.masts {
            masts.shown.clear();
        }
    }

    pub(crate) fn check_saved_masts(&self) -> Result<(), String> {
        ensure(
            self.rules.masts.is_some() == self.masts.is_some(),
            "masts are both on and off",
        )?;
        let Some(masts) = &self.masts else {
            return Ok(());
        };
        let pieces = self.rules.pieces(self.seed, &self.region, self.clock.fall);
        let shown = &masts.shown;
        ensure(
            shown.is_empty() || matches!(self.clock.phase, Phase::Warning | Phase::Fall),
            "a mast sees slag in a quiet phase",
        )?;
        // Some may have landed since.
        let fits = |(index, one): (usize, &Shown)| {
            let mut before = shown[..index].iter();
            (1..=pieces.count).contains(&one.zone)
                && one.mast > 0
                && !before.any(|other| other.zone == one.zone)
        };
        ensure(
            shown.iter().enumerate().all(fits),
            "the zones that a mast has shown",
        )
    }
}
