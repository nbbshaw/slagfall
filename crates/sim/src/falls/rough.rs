//! Landing zones that start out as a rough area. Each shows exactly where it is only a few
//! seconds before its own slag lands, or sooner near a mast (`masts/`)
//! or with Checked twice (`lasting/checked.rs`).
//!
//! Everything the player could learn from goes by [`Sim::known_area`]. What is rough follows from
//! the seed, the step and what those two have shown, so there is no state to keep here.

use serde::{Deserialize, Serialize};

use super::{Zone, somewhere_within};
use crate::point::Point;
use crate::random::Random;
use crate::rules::in_range;
use crate::sim::Sim;
use crate::{EventKind, MAP_SIZE, STEPS_PER_SECOND, ZoneView};

/// In `falls.json`, as `rough`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoughRules {
    /// Falls before this one show every zone exactly from the start.
    pub first_fall: u32,
    /// How large the rough area is. The whole zone lies somewhere in it.
    pub radius: i32,
    /// How long before its own slag lands a zone shows exactly.
    pub exact_seconds: u32,
}

impl RoughRules {
    pub(crate) fn check(&self, zone_radius: i32) -> Result<(), String> {
        in_range("rough first_fall", self.first_fall, 1, 1000)?;
        in_range("rough radius", self.radius, zone_radius + 1, MAP_SIZE / 2)?;
        in_range("rough exact_seconds", self.exact_seconds, 1, 1000)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RoughEvent {
    /// A zone that was a rough area shows exactly where it is.
    ZoneExact(ZoneView),
    /// This crew is out in the open where slag of the likely size could hurt it, as the exact
    /// zone shows.
    CrewInZone {
        crew: u32,
        zone: u32,
        x: i32,
        y: i32,
        lands_at_step: u32,
    },
}

/// Where the player knows that a piece of slag will land, before any gale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Area {
    pub(crate) centre: Point,
    pub(crate) radius: i32,
    pub(crate) is_rough: bool,
}

impl Area {
    /// A single place, such as a beacon.
    pub(crate) fn spot(centre: Point) -> Self {
        Self {
            centre,
            radius: 0,
            is_rough: false,
        }
    }
}

impl Sim {
    /// The rules for this fall, or `None` if all its zones are exact from the start.
    fn rough(&self) -> Option<&RoughRules> {
        let rules = self.rules.falls.rough.as_ref()?;
        (self.clock.fall >= rules.first_fall).then_some(rules)
    }

    pub(crate) fn is_rough(&self, zone: &Zone) -> bool {
        self.starts_rough(zone) && !self.is_shown_by_check(zone.id)
    }

    /// Whether it is rough for a player without Checked twice.
    pub(crate) fn starts_rough(&self, zone: &Zone) -> bool {
        self.rough().is_some_and(|rules| {
            let exact_steps = rules.exact_seconds * STEPS_PER_SECOND;
            self.clock.step + exact_steps < zone.lands_on_step
                && !self.is_called(zone.id)
                && !self.is_shown_by_mast(zone.id)
        })
    }

    /// How far the middle of a rough area can be from the middle of its zone.
    pub(crate) fn most_offset(&self) -> i32 {
        let usual = self.rules.falls.zone_radius;
        // A flare that sharpens zones does the same for these.
        let rough = self.rough().map_or(usual, |rules| rules.radius);
        rough * self.zone_radius() / usual - self.zone_radius()
    }

    /// What the player may know of where this zone is.
    pub(crate) fn known_area(&self, zone: &Zone) -> Area {
        let radius = self.zone_radius();
        if self.is_called(zone.id) {
            // Slag that a beacon called starts from exactly there.
            return Area::spot(zone.centre);
        }
        if !self.is_rough(zone) {
            return Area {
                centre: zone.centre,
                radius,
                is_rough: false,
            };
        }
        let offset = self.most_offset();
        let mut random = Random::for_rough_area(self.seed, self.clock.fall, zone.id);
        // Zones keep this far from the edge too, so moving it in never moves it away from its zone.
        let centre = somewhere_within(zone.centre, offset, &mut random)
            .kept_inside(MAP_SIZE, self.rules.falls.zone_radius);
        Area {
            centre,
            radius: radius + offset,
            is_rough: true,
        }
    }

    /// When this zone's slag lands, once that is no secret.
    pub(crate) fn known_landing(&self, zone: &Zone) -> Option<u32> {
        let is_told = self.rough().is_some() && !self.is_rough(zone) && !self.is_called(zone.id);
        is_told.then_some(zone.lands_on_step)
    }

    /// What is dangerous if slag of this size lands in the zone, going by what the map shows: these
    /// places, and all that is this near to one of them.
    fn danger_circles(&self, zone: &Zone, size: u32) -> (Vec<Point>, i32) {
        let (middles, radius) = self.landing_circles(&self.known_area(zone));
        (middles, radius + self.blast_radius(size))
    }

    /// Whether slag of this size could reach this place, or come nearer to it than `margin`.
    pub(crate) fn reaches(&self, zone: &Zone, size: u32, at: Point, margin: i32) -> bool {
        let (middles, reach) = self.danger_circles(zone, size);
        middles
            .iter()
            .any(|middle| middle.within(reach + margin, at))
    }

    /// Goes before crews look around, so that a zone they find in this step is told only once.
    pub(crate) fn zones_become_exact(&mut self) {
        let Some(exact_steps) = self
            .rough()
            .map(|rules| rules.exact_seconds * STEPS_PER_SECOND)
        else {
            return;
        };
        for index in 0..self.zones.len() {
            let zone = &self.zones[index];
            if zone.lands_on_step != self.clock.step + exact_steps
                || self.is_called(zone.id)
                || self.is_shown_by_mast(zone.id)
            {
                continue;
            }
            if self.is_shown_by_check(zone.id) {
                // The player has known where it is since the forecast, when it was too soon to
                // warn anybody.
                self.warn_those_in_zone(index);
            } else {
                self.tell_exact(index);
            }
        }
        for index in self.masts_look() {
            self.tell_exact(index);
        }
    }

    /// Says nothing of a zone that the player does not know of.
    fn tell_exact(&mut self, index: usize) {
        let zone = &self.zones[index];
        if self.is_shown(zone) {
            let view = self.zone_view(zone);
            self.say(EventKind::Rough(RoughEvent::ZoneExact(view)));
            self.warn_those_in_zone(index);
        }
    }

    /// A zone has just shown exactly where it is. Does nothing in a fall without rough areas.
    pub(crate) fn warn_those_in_zone(&mut self, index: usize) {
        let zone = &self.zones[index];
        let Some(lands_at_step) = self.known_landing(zone) else {
            return;
        };
        let id = zone.id;
        let (middles, reach) = self.danger_circles(zone, zone.likely_size);
        let crews = self.crews.iter().filter(|crew| {
            crew.health > 0
                && !crew.is_sheltered()
                && self.site_around(crew).is_none()
                && self.shield_over(crew.at).is_none()
                && middles.iter().any(|middle| middle.within(reach, crew.at))
        });
        let warnings: Vec<RoughEvent> = crews
            .map(|crew| RoughEvent::CrewInZone {
                crew: crew.id,
                zone: id,
                x: crew.at.x,
                y: crew.at.y,
                lands_at_step,
            })
            .collect();
        for warning in warnings {
            self.say(EventKind::Rough(warning));
        }
        self.warn_fighters_in_zone(id, &middles, reach, lands_at_step);
    }
}
