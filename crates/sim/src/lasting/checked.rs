//! Checked twice: as the forecast comes, the player learns the very spot and the real size of the
//! largest piece.

use serde::Serialize;

use super::{CheckedRules, LastingEvent, LastingUpgrade, version_of};
use crate::falls::Zone;
use crate::masts::RealSlag;
use crate::save::ensure;
use crate::sim::Sim;
use crate::{Corner, EventKind, Phase};

/// What Tally tells of the zone that they have checked, besides where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct CheckSight {
    /// The place where the slag comes down.
    pub spot: Corner,
    /// What comes down. Left out in a shower.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slag: Option<RealSlag>,
    /// Whether the beacon that stands now could still call it elsewhere. Left out if not.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub may_move: bool,
}

impl Sim {
    fn checked_rules(&self) -> Option<&CheckedRules> {
        let (rules, state) = (self.rules.lasting.as_ref()?, self.lasting.as_ref()?);
        version_of(
            &rules.checked_twice,
            LastingUpgrade::CheckedTwice,
            &state.carried,
        )
    }

    fn checked_zone(&self) -> Option<u32> {
        self.lasting.as_ref()?.checked
    }

    /// What they know of where it is they cannot unlearn.
    pub(crate) fn is_shown_by_check(&self, zone: u32) -> bool {
        self.checked_zone() == Some(zone)
    }

    /// Whether this is a fall with one huge piece that looks as small as the others.
    fn one_is_hidden(&self) -> bool {
        let pieces = self.rules.pieces(self.seed, &self.region, self.clock.fall);
        pieces.hidden_size().is_some()
    }

    /// Right after the player has heard the forecast.
    ///
    /// In a shower both the choice and what is told go only by what they see. To pass the huge
    /// piece over, or to leave out its size alone, would give it away.
    pub(crate) fn check_largest_zone(&mut self) {
        if self.checked_rules().is_none() {
            return;
        }
        let one_is_hidden = self.one_is_hidden();
        let pad = self.pad.at;
        let in_view = self.zones.iter().filter(|zone| self.is_shown(zone));
        // Of several that are as large, the one nearest to the pad.
        let chosen = in_view.min_by_key(|zone| {
            let size = if one_is_hidden {
                zone.likely_size
            } else {
                zone.size
            };
            let middle = self.known_area(zone).centre;
            (
                std::cmp::Reverse(size),
                middle.squared_distance(pad),
                zone.id,
            )
        });
        let chosen = chosen.cloned();
        if let Some(state) = &mut self.lasting {
            state.checked = chosen.as_ref().map(|zone| zone.id);
        }
        if let Some(zone) = chosen {
            self.count_for(LastingUpgrade::CheckedTwice, 1);
            let view = self.zone_view(&zone);
            self.say(EventKind::Lasting(LastingEvent::LargestZoneChecked(view)));
        }
    }

    /// `None` also for what a beacon called, because that is another piece of slag by then.
    pub(crate) fn check_sight(&self, zone: &Zone) -> Option<CheckSight> {
        if !self.is_shown_by_check(zone.id) || self.is_called(zone.id) {
            return None;
        }
        let tells_size = self.checked_rules()?.shows_size && !self.one_is_hidden();
        Some(CheckSight {
            spot: zone.real_spot(),
            slag: tells_size.then(|| self.real_slag(zone)),
            may_move: self.beacon_may_take(zone.id),
        })
    }

    /// Once all slag is down. The next fall may have fewer zones.
    pub(crate) fn forget_check(&mut self) {
        if let Some(state) = &mut self.lasting {
            state.checked = None;
        }
    }

    pub(super) fn check_saved_check(&self) -> Result<(), String> {
        let Some(zone) = self.checked_zone() else {
            return Ok(());
        };
        let pieces = self.rules.pieces(self.seed, &self.region, self.clock.fall);
        ensure(
            self.checked_rules().is_some()
                && matches!(self.clock.phase, Phase::Warning | Phase::Fall)
                && (1..=pieces.count).contains(&zone),
            "the zone that Tally has checked",
        )
    }
}
