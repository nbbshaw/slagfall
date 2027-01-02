//! The slag beacon: slagfall is a delivery, and this changes the address.
//!
//! What it calls comes down as one piece. When the pieces stayed apart, the same distance from
//! the pad was the right place in every fall.

mod messages;
mod rules;

use serde::{Deserialize, Serialize};

pub use messages::{BeaconCall, BeaconEvent, BeaconOrder, BeaconSpot, BeaconView, StandingBeacon};
pub use rules::BeaconRules;

use crate::falls::{Area, Zone};
use crate::point::Point;
use crate::save::{ensure, is_on_map};
use crate::sim::{Sim, on_map};
use crate::{Corner, EventKind, Phase, RefusedReason, Rules};

/// Raise this when what a save holds of this feature changes shape.
pub(crate) const VERSION: u32 = 1;

/// All there is of the feature while it is on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Beacon {
    standing: Option<Standing>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Standing {
    at: Point,
    /// The zones it has called, nearest first. They are now one, which has the number of the
    /// first. Empty until the fall begins.
    called: Vec<u32>,
    /// What they weigh together. Losing the pad drops them, and the view still tells.
    called_size: u32,
}

impl Beacon {
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        rules.beacon.as_ref().map(|_| Self { standing: None })
    }
}

impl Sim {
    /// Pays for a beacon, or moves the one that stands, which is free.
    pub(crate) fn place_beacon(&mut self, x: i32, y: i32) -> Result<(), RefusedReason> {
        let (at, metal_paid) = self.may_place_beacon(x, y)?;
        self.salvage.metal -= metal_paid;
        self.beacon = Some(Beacon {
            standing: Some(Standing {
                at,
                called: Vec::new(),
                called_size: 0,
            }),
        });
        self.say(EventKind::Beacon(BeaconEvent::BeaconPlaced {
            x,
            y,
            metal_paid,
        }));
        Ok(())
    }

    /// Where the beacon goes and what it costs. A bad place is named before a price that is too
    /// high.
    fn may_place_beacon(&self, x: i32, y: i32) -> Result<(Point, u32), RefusedReason> {
        let price = self.beacon_price().ok_or(RefusedReason::SwitchedOff)?;
        let at = on_map(x, y)?;
        if !self.is_seen(at) {
            Err(RefusedReason::NotSeen)
        } else if !matches!(self.clock.phase, Phase::Calm | Phase::Warning) {
            Err(RefusedReason::TooLate)
        } else if self.salvage.metal < price {
            Err(RefusedReason::NotEnoughMetal)
        } else {
            Ok((at, price))
        }
    }

    /// `None` while beacons are off.
    fn beacon_price(&self) -> Option<u32> {
        let rules = self.rules.beacon.as_ref()?;
        let moves = self.standing_beacon().is_some();
        Some(if moves { 0 } else { rules.metal_cost })
    }

    fn standing_beacon(&self) -> Option<&Standing> {
        self.beacon.as_ref()?.standing.as_ref()
    }

    /// What an order to place the beacon here now would do. Changes nothing. `None` while beacons
    /// are off.
    pub fn beacon_spot(&self, x: i32, y: i32) -> Option<BeaconSpot> {
        let metal = self.beacon_price()?;
        let rules = self.rules.beacon.as_ref()?;
        let usual = self.upgraded_beacon_reach(rules.reach);
        let reach = on_map(x, y).map_or(usual, |at| self.beacon_reach(at, rules));
        let refused = if self.clock.outcome.is_some() {
            Some(RefusedReason::RunOver)
        } else {
            self.may_place_beacon(x, y).err()
        };
        let call = on_map(x, y).map_or_else(|_| BeaconCall::default(), |at| self.would_call(at));
        Some(BeaconSpot {
            x,
            y,
            reach,
            call,
            metal,
            refused,
        })
    }

    /// A nest helps to pull slag in, so a beacon beside one calls from further. Of a nest and an
    /// upgrade, the one that reaches further counts.
    fn beacon_reach(&self, at: Point, rules: &BeaconRules) -> i32 {
        let usual = self.upgraded_beacon_reach(rules.reach);
        usual.max(self.reach_beside_nest(at).unwrap_or(0))
    }

    /// The zones a beacon here takes, nearest first. One that no longer fits is left out, and a
    /// smaller one further away may still be taken.
    fn zones_called_to(&self, at: Point) -> Vec<&Zone> {
        let Some(rules) = &self.rules.beacon else {
            return Vec::new();
        };
        // Zones the player cannot see stay where they are, because the preview cannot tell of them.
        let mut near: Vec<&Zone> = self.zones.iter().collect();
        let reach = self.beacon_reach(at, rules);
        near.retain(|zone| at.within(reach, zone.centre) && self.is_shown(zone));
        near.sort_by_key(|zone| (at.squared_distance(zone.centre), zone.id));
        let mut room = self.upgraded_beacon_hold(rules.hold);
        near.retain(|zone| {
            let fits = zone.likely_size <= room;
            if fits {
                room -= zone.likely_size;
            }
            fits
        });
        near
    }

    /// The zones that a beacon here is sure to take, nearest first, and those that it may take, from
    /// what the player knows of where they are.
    fn zones_foreseen(&self, at: Point) -> (Vec<&Zone>, Vec<&Zone>) {
        let Some(rules) = &self.rules.beacon else {
            return Default::default();
        };
        let reach = self.beacon_reach(at, rules);
        let hold = self.upgraded_beacon_hold(rules.hold);
        let most_offset = self.most_offset();
        // Each with its area, and how far from the middle of that its own middle can be.
        let mut near: Vec<(&Zone, Area, i32)> = self
            .zones
            .iter()
            .filter(|zone| self.is_shown(zone))
            .map(|zone| {
                let area = self.known_area(zone);
                (zone, area, if area.is_rough { most_offset } else { 0 })
            })
            .filter(|(_, area, offset)| at.within(reach + offset, area.centre))
            .collect();
        if near.iter().all(|(_, area, _)| !area.is_rough) {
            return (self.zones_called_to(at), Vec::new());
        }
        near.sort_by_key(|(zone, area, _)| (at.squared_distance(area.centre), zone.id));
        let nearest =
            |(_, area, offset): &(&Zone, Area, i32)| at.distance(area.centre) - i64::from(*offset);
        // Distances are rounded down.
        let furthest = |(_, area, offset): &(&Zone, Area, i32)| {
            at.distance(area.centre) + 1 + i64::from(*offset)
        };
        let is_sure = |one: &(&Zone, Area, i32)| {
            let (zone, area, offset) = one;
            // All that could be nearer may go first and take the room.
            let before = near
                .iter()
                .filter(|other| other.0.id != zone.id && nearest(other) <= furthest(one));
            let before: u32 = before.map(|other| other.0.likely_size).sum();
            reach >= *offset
                && at.within(reach - offset, area.centre)
                && before + zone.likely_size <= hold
        };
        let (mut sure, mut maybe) = (Vec::new(), Vec::new());
        for one in &near {
            if is_sure(one) {
                sure.push(one.0);
            } else if one.0.likely_size <= hold {
                maybe.push(one.0);
            }
        }
        (sure, maybe)
    }

    /// Whether the beacon that stands now could still call this zone, from what the player knows.
    /// It calls as the fall begins, and never after.
    pub(crate) fn beacon_may_take(&self, zone: u32) -> bool {
        let standing = self.standing_beacon();
        self.clock.phase == Phase::Warning
            && standing.is_some_and(|beacon| {
                let (sure, maybe) = self.zones_foreseen(beacon.at);
                sure.iter().chain(&maybe).any(|other| other.id == zone)
            })
    }

    /// The same as [`Sim::expected`] when nobody can tell yet whether `maybe` are in reach.
    fn expected_at_most(&self, at: Point, sure: &[&Zone], maybe: &[&Zone]) -> BeaconCall {
        let hold = self.rules.beacon.as_ref().map_or(0, |rules| rules.hold);
        let pieces = self.rules.pieces(self.seed, &self.region, self.clock.fall);
        let likely = |zones: &[&Zone]| zones.iter().map(|zone| zone.likely_size).sum::<u32>();
        let fits = (likely(sure) + likely(maybe)).min(self.upgraded_beacon_hold(hold));
        let has_surprises = self.rules.falls.surprise_percent > 0;
        let (size, least, most) = if self.hides_sizes(self.clock.fall) {
            // The forecast is the worst case already, and all that is sure is that each has a size.
            let count = sure.len() as u32;
            (count, count, fits)
        } else if let Some(hidden_size) = pieces.hidden_size() {
            (likely(sure), likely(sure), fits + hidden_size - 1)
        } else if has_surprises {
            let all = || sure.iter().chain(maybe);
            let can_grow = all().filter(|zone| zone.likely_size < pieces.largest);
            let can_shrink = sure.iter().filter(|zone| zone.likely_size > 1);
            // None weighs less than 1, so it can hold no more pieces than this.
            let more = (can_grow.count() as u32).min(fits);
            let less = can_shrink.count() as u32;
            (likely(sure), likely(sure) - less, fits + more)
        } else {
            (likely(sure), likely(sure), fits)
        };
        let ids = |zones: &[&Zone]| zones.iter().map(|zone| zone.id).collect();
        BeaconCall {
            may_take: ids(maybe),
            may_take_percent: Some(self.likely_count(at, likely(sure), maybe)),
            ..self.call(at, ids(sure), size, least.max(1)..=most)
        }
    }

    /// How many of `maybe` a beacon here calls on average, in hundredths, when pieces of `taken`
    /// together are sure to come. The nearest come first, as long as there is room.
    fn likely_count(&self, at: Point, taken: u32, maybe: &[&Zone]) -> u32 {
        const WHOLE: u64 = 1 << 20;
        let Some(rules) = &self.rules.beacon else {
            return 0;
        };
        let reach = self.beacon_reach(at, rules);
        let room = self.upgraded_beacon_hold(rules.hold).saturating_sub(taken) as usize;
        // How likely it is that so much is taken.
        let mut filled = vec![0; room + 1];
        filled[0] = WHOLE;
        let mut count = 0;
        for zone in maybe {
            let size = zone.likely_size as usize;
            let area = self.known_area(zone);
            let offset = if area.is_rough { self.most_offset() } else { 0 };
            let (inside, all) = share_within(at, reach, area.centre, offset);
            // From the fullest down, so that no piece counts twice.
            for before in (0..(room + 1).saturating_sub(size)).rev() {
                let comes = filled[before] * inside / all;
                filled[before] -= comes;
                filled[before + size] += comes;
                count += comes;
            }
        }
        ((count * 100 + WHOLE / 2) / WHOLE) as u32
    }

    /// What a beacon here would call as the fall begins. Once slag is falling, it calls nothing
    /// more, even if a crew then uncovers a zone.
    fn would_call(&self, at: Point) -> BeaconCall {
        if self.clock.phase == Phase::Warning {
            let (sure, maybe) = self.zones_foreseen(at);
            if maybe.is_empty() {
                self.expected(at, &sure)
            } else {
                self.expected_at_most(at, &sure, &maybe)
            }
        } else {
            BeaconCall::default()
        }
    }

    /// What the player can expect of these zones, worked out from the forecast alone, so that it
    /// never gives away what really comes.
    fn expected(&self, at: Point, called: &[&Zone]) -> BeaconCall {
        let pieces = self.rules.pieces(self.seed, &self.region, self.clock.fall);
        let takes: Vec<u32> = called.iter().map(|zone| zone.id).collect();
        if self.hides_sizes(self.clock.fall) {
            // All that is sure is that each piece has some size.
            let count = takes.len() as u32;
            return self.call(at, takes, count, count..=count * pieces.largest);
        }
        let size = called.iter().map(|zone| zone.likely_size).sum();
        if let Some(hidden_size) = pieces.hidden_size() {
            // Any of these may be the large one, and nothing else is a surprise.
            let more = if takes.is_empty() { 0 } else { hidden_size - 1 };
            return self.call(at, takes, size, [size, size + more]);
        }
        // Slag only moves from one piece to another. So for each piece that turns out larger than
        // forecast, one that was not called must turn out smaller, or the sum stays the same.
        // The other way round for each that turns out smaller.
        if self.rules.falls.surprise_percent == 0 {
            return self.call(at, takes, size, [size]);
        }
        let can_grow = |zone: &&Zone| zone.likely_size < pieces.largest;
        let can_shrink = |zone: &&Zone| zone.likely_size > 1;
        let others = || {
            let left = self.zones.iter().filter(|zone| !takes.contains(&zone.id));
            left.filter(|zone| self.is_shown(zone))
        };
        let (hidden_grow, hidden_shrink) = self.hidden_surprises(pieces.largest);
        let more = (called.iter().copied().filter(can_grow).count())
            .min(others().filter(can_shrink).count() + hidden_shrink);
        let less = (called.iter().copied().filter(can_shrink).count())
            .min(others().filter(can_grow).count() + hidden_grow);
        self.call(at, takes, size, size - less as u32..=size + more as u32)
    }

    /// The most zones out of sight that can turn out larger than forecast, and the most that can
    /// turn out smaller. The player knows only how many there are and what they weigh together,
    /// so nothing else counts here.
    fn hidden_surprises(&self, largest: u32) -> (usize, usize) {
        let hidden = self.zones.iter().filter(|zone| !self.is_shown(zone));
        let (mut count, mut size) = (0, 0);
        for zone in hidden {
            count += 1;
            size += zone.likely_size as usize;
        }
        let room = count * largest as usize - size;
        (count.min(room), count.min(size - count))
    }

    /// `sizes` are all that the piece can have. A smaller one can do harm that the largest does
    /// not, because the largest may break a shield and so leave more power for the one at the pad.
    fn call(
        &self,
        at: Point,
        takes: Vec<u32>,
        size: u32,
        sizes: impl IntoIterator<Item = u32>,
    ) -> BeaconCall {
        let sizes: Vec<u32> = sizes.into_iter().collect();
        let largest_size = sizes.iter().copied().max().unwrap_or(0);
        // The largest is the most likely to do harm, and one that does ends the search.
        let mut sizes = sizes.into_iter().rev();
        let furthest = self.furthest_downwind(&Area::spot(at));
        BeaconCall {
            may_take: Vec::new(),
            may_take_percent: None,
            drifts_to: furthest
                .filter(|_| largest_size > 0)
                .map(|Point { x, y }| Corner { x, y }),
            takes,
            size,
            blast_radius: self.blast_radius(size),
            largest_size,
            largest_blast_radius: self.blast_radius(largest_size),
            would_hurt_pad: sizes.any(|size| self.would_hurt_pad(self.places_downwind(at), size)),
        }
    }

    /// As the fall begins, slag changes course.
    pub(crate) fn beacon_calls(&mut self) {
        let Some(Standing { at, .. }) = self.standing_beacon() else {
            return;
        };
        let at = *at;
        let Point { x, y } = at;
        let called = self.zones_called_to(at);
        let zones: Vec<u32> = called.iter().map(|zone| zone.id).collect();
        // No slag is lost, so it weighs what the pieces really do, and not what was forecast.
        let size = called.iter().map(|zone| zone.size).sum();
        // It keeps the number of the nearest, and comes down with the last of them.
        let last = called.iter().map(|zone| zone.lands_on_step).max();
        let (Some(&zone), Some(lands_on_step)) = (zones.first(), last) else {
            self.say(EventKind::Beacon(BeaconEvent::BeaconUnanswered { x, y }));
            return;
        };
        self.zones.retain(|other| !zones.contains(&other.id));
        self.walk_on_past(&zones);
        self.zones.push(Zone {
            id: zone,
            centre: at,
            likely_size: size,
            lands_at: self.lands_from_beacon(at),
            lands_on_step,
            size,
        });
        self.beacon = Some(Beacon {
            standing: Some(Standing {
                at,
                called: zones.clone(),
                called_size: size,
            }),
        });
        self.say(EventKind::Beacon(BeaconEvent::BeaconAnswered {
            x,
            y,
            zone,
            zones,
            size,
            blast_radius: self.blast_radius(size),
        }));
    }

    /// Goes just before the slag lands, because losing the pad to it ends the run.
    pub(crate) fn destroy_beacon_under(&mut self, zone: u32) {
        if let Some(&Standing { at, .. }) = self.standing_beacon()
            && self.is_called(zone)
        {
            self.beacon = Some(Beacon { standing: None });
            let Point { x, y } = at;
            self.say(EventKind::Beacon(BeaconEvent::BeaconDestroyed {
                x,
                y,
                zone,
            }));
        }
    }

    /// Whether this is the one piece made of all the beacon called.
    pub(crate) fn is_called(&self, zone: u32) -> bool {
        self.standing_beacon()
            .is_some_and(|beacon| beacon.called.first() == Some(&zone))
    }

    pub(crate) fn beacon_view(&self) -> Option<BeaconView> {
        let rules = self.rules.beacon.as_ref()?;
        let standing = self.standing_beacon().map(|beacon| {
            let at = beacon.at;
            let call = if beacon.called.is_empty() {
                self.would_call(at)
            } else {
                let size = beacon.called_size;
                self.call(at, beacon.called.clone(), size, [size])
            };
            StandingBeacon {
                x: at.x,
                y: at.y,
                reach: self.beacon_reach(at, rules),
                call,
            }
        });
        Some(BeaconView {
            metal_cost: rules.metal_cost,
            reach: self.upgraded_beacon_reach(rules.reach),
            hold: self.upgraded_beacon_hold(rules.hold),
            standing,
        })
    }

    pub(crate) fn check_saved_beacon(&self) -> Result<(), String> {
        ensure(
            self.beacon.is_some() == self.rules.beacon.is_some(),
            "a beacon that is switched off",
        )?;
        let Some(beacon) = self.standing_beacon() else {
            return Ok(());
        };
        // Losing the pad ends the run with slag still in the air, and drops it.
        let its_own = |zone: &Zone| {
            self.is_called(zone.id)
                && zone.centre == beacon.at
                && zone.lands_at == self.lands_from_beacon(beacon.at)
                && zone.likely_size == zone.size
                && zone.size == beacon.called_size
        };
        let called_fits = if beacon.called.is_empty() {
            beacon.called_size == 0
        } else {
            self.clock.phase == Phase::Fall
                && (1..=self.largest_slag()).contains(&beacon.called_size)
                && (self.clock.outcome.is_some() || self.zones.iter().any(its_own))
        };
        ensure(is_on_map(beacon.at) && called_fits, "the beacon")
    }

    /// The largest slag that can lie on the ground, for checking a save. A beacon calls at most
    /// `hold` pieces, because none weighs less than 1.
    pub(crate) fn largest_slag(&self) -> u32 {
        let hold = |rules: &BeaconRules| self.upgraded_beacon_hold(rules.hold);
        let pieces = self.rules.beacon.as_ref().map_or(1, hold);
        self.rules.largest_piece() * pieces
    }
}

/// Of a fixed grid of places within `offset` of `centre`, how many lie within `reach` of `at`, and how
/// many there are.
fn share_within(at: Point, reach: i32, centre: Point, offset: i32) -> (u64, u64) {
    const STEPS: i32 = 8;
    let (mut inside, mut all) = (0, 0);
    for across in -STEPS..=STEPS {
        for along in -STEPS..=STEPS {
            if across * across + along * along > STEPS * STEPS {
                continue;
            }
            let place = Point {
                x: centre.x + offset * across / STEPS,
                y: centre.y + offset * along / STEPS,
            };
            all += 1;
            inside += u64::from(at.within(reach, place));
        }
    }
    (inside, all)
}
