//! Landing zones that start out as a rough area. Each shows exactly where it is only a few
//! seconds before its own slag lands, or sooner near a mast (`masts/`)
//! or with Checked twice (`lasting/checked.rs`).
//!
//! With `narrows`, the area starts larger, and moves and narrows down to the zone in steps. Each
//! area lies wholly inside the one before, so what the map has called safe stays safe.
//!
//! Everything the player could learn from goes by [`Sim::known_area`]. What is rough follows from
//! the seed, the step and what those two have shown, so there is no state to keep here.

use serde::{Deserialize, Serialize};

use super::{Zone, somewhere_within};
use crate::point::Point;
use crate::random::Random;
use crate::rules::{if_on, in_range};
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
    /// Lets the area start larger, and move and narrow down.
    #[serde(
        default,
        deserialize_with = "if_on",
        skip_serializing_if = "Option::is_none"
    )]
    pub narrows: Option<NarrowRules>,
}

/// In `falls.json`, as `narrows` in `rough`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NarrowRules {
    /// How large the area is at first, in place of the `radius` that it has without this.
    pub radius: i32,
    /// How long before its own slag lands a zone begins to narrow. The first change comes
    /// `every_seconds` later.
    pub from_seconds: u32,
    /// The time from one change to the next. The last one shows the zone exactly.
    pub every_seconds: u32,
}

/// Every step leaves this much room, so that rounding never puts an area outside the one before.
const SPARE: i32 = 3;

impl NarrowRules {
    /// How many changes there are, the last of them to the exact zone.
    fn changes(&self, exact_seconds: u32) -> u32 {
        (self.from_seconds - exact_seconds) / self.every_seconds
    }

    fn check(&self, zone_radius: i32, exact_seconds: u32) -> Result<(), String> {
        in_range("narrows radius", self.radius, zone_radius + 1, MAP_SIZE / 2)?;
        in_range("narrows every_seconds", self.every_seconds, 1, 1000)?;
        in_range(
            "narrows from_seconds",
            self.from_seconds,
            exact_seconds + 1,
            2000,
        )?;
        if !(self.from_seconds - exact_seconds).is_multiple_of(self.every_seconds) {
            return Err("narrows from_seconds must be a whole number of changes earlier".into());
        }
        in_range("changes of narrows", self.changes(exact_seconds), 1, 20)
    }
}

impl RoughRules {
    pub(crate) fn check(&self, zone_radius: i32) -> Result<(), String> {
        in_range("rough first_fall", self.first_fall, 1, 1000)?;
        in_range("rough radius", self.radius, zone_radius + 1, MAP_SIZE / 2)?;
        in_range("rough exact_seconds", self.exact_seconds, 1, 1000)?;
        self.narrows
            .as_ref()
            .map_or(Ok(()), |rules| rules.check(zone_radius, self.exact_seconds))
    }
}

/// How often to look for a next middle at random. Near the edge of what is possible few places
/// fit, and then it goes straight towards its zone.
const TRIES: u32 = 16;

/// On the straight way from `centre` to `from`, at most `room` away from `centre`.
fn towards(centre: Point, room: i32, from: Point) -> Point {
    // Distances are rounded down.
    let far = from.distance(centre) + 1;
    if far <= i64::from(room) {
        return from;
    }
    let part = |to: i32, from: i32| (i64::from(from - to) * i64::from(room) / far) as i32;
    Point {
        x: centre.x + part(centre.x, from.x),
        y: centre.y + part(centre.y, from.y),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RoughEvent {
    /// A zone that was a rough area shows exactly where it is.
    ZoneExact(ZoneView),
    /// A rough area has moved and narrowed down. The new one lies inside the one before.
    ZoneNarrowed(ZoneView),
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
    pub(crate) fn most_offset(&self, area: &Area) -> i32 {
        if area.is_rough {
            area.radius - self.zone_radius()
        } else {
            0
        }
    }

    /// The same for an area as large as it gets in this fall.
    fn first_offset(&self, rules: &RoughRules) -> i32 {
        let usual = self.rules.falls.zone_radius;
        let radius = (rules.narrows.as_ref()).map_or(rules.radius, |narrows| narrows.radius);
        // A flare that sharpens zones does the same for these.
        radius * self.zone_radius() / usual - self.zone_radius()
    }

    /// How many changes a rough area has in all, and how many of them are still to come. Without
    /// `narrows` there is only the one that shows the zone exactly.
    fn changes_left(&self, rules: &RoughRules, zone: &Zone) -> (i32, i32) {
        let Some(narrows) = &rules.narrows else {
            return (1, 1);
        };
        let all = narrows.changes(rules.exact_seconds);
        let exact_from = zone.lands_on_step - rules.exact_seconds * STEPS_PER_SECOND;
        let wait = exact_from.saturating_sub(self.clock.step);
        let left = wait.div_ceil(narrows.every_seconds * STEPS_PER_SECOND);
        (all as i32, left.clamp(1, all) as i32)
    }

    /// The middle of the area around this zone when `left` of its changes are still to come. Every
    /// place where it can start is as likely as any other, and from there it finds its way in.
    fn middle_of_area(&self, rules: &RoughRules, zone: &Zone, all: i32, left: i32) -> Point {
        let first = self.first_offset(rules);
        // Zones keep this far from the edge too, so moving it in never moves it away from its zone.
        let margin = self.rules.falls.zone_radius;
        let mut random = Random::for_rough_area(self.seed, self.clock.fall, zone.id);
        if rules.narrows.is_none() {
            let at = somewhere_within(zone.centre, first, &mut random);
            return at.kept_inside(MAP_SIZE, margin);
        }
        // How far from the zone it may be, a little less than what the player is told.
        let room = |left: i32| (first * left / all - SPARE * left).max(0);
        let mut at =
            somewhere_within(zone.centre, room(all), &mut random).kept_inside(MAP_SIZE, margin);
        for left in (left..all).rev() {
            // By how much the radius shrinks. So if the middle moves no further than this, the new
            // area is inside the old one.
            let most = first * (left + 1) / all - first * left / all;
            let (centre, room) = (zone.centre, room(left));
            at = (0..TRIES)
                .map(|_| somewhere_within(at, most, &mut random).kept_inside(MAP_SIZE, margin))
                .find(|&next| centre.within(room, next) && at.within(most, next))
                .unwrap_or_else(|| towards(centre, room, at));
        }
        at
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
        // There are rules, or it would not be rough.
        let Some(rules) = self.rough() else {
            return Area::spot(zone.centre);
        };
        let (all, left) = self.changes_left(rules, zone);
        Area {
            centre: self.middle_of_area(rules, zone, all, left),
            radius: radius + self.first_offset(rules) * left / all,
            is_rough: true,
        }
    }

    /// When this zone's slag lands, once that is no secret.
    pub(crate) fn known_landing(&self, zone: &Zone) -> Option<u32> {
        let is_told = self.rough().is_some() && !self.is_rough(zone) && !self.is_called(zone.id);
        is_told.then_some(zone.lands_on_step)
    }

    /// What the map shows as dangerous, so no more than the forecast says: these places, and all
    /// that is this near to one of them.
    fn danger_circles(&self, zone: &Zone) -> (Vec<Point>, i32) {
        let (middles, radius) = self.landing_circles(&self.known_area(zone));
        (middles, radius + self.blast_radius(zone.likely_size))
    }

    /// Whether that reaches this place, or comes nearer to it than `margin`.
    pub(crate) fn reaches(&self, zone: &Zone, at: Point, margin: i32) -> bool {
        let (middles, reach) = self.danger_circles(zone);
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
        self.tell_narrowed();
    }

    /// Goes after all that shows zones exactly, because those are no longer areas.
    fn tell_narrowed(&mut self) {
        let narrowed = self
            .zones
            .iter()
            .filter(|zone| self.is_rough(zone) && self.is_shown(zone) && self.narrows_now(zone));
        let views: Vec<_> = narrowed.map(|zone| self.zone_view(zone)).collect();
        for view in views {
            self.say(EventKind::Rough(RoughEvent::ZoneNarrowed(view)));
        }
    }

    /// Whether the area around this zone, which is still rough, is another one since this step.
    fn narrows_now(&self, zone: &Zone) -> bool {
        let Some(rules) = self.rough() else {
            return false;
        };
        let Some(narrows) = &rules.narrows else {
            return false;
        };
        let every = narrows.every_seconds * STEPS_PER_SECOND;
        let wait = zone.lands_on_step - rules.exact_seconds * STEPS_PER_SECOND - self.clock.step;
        wait.is_multiple_of(every) && wait / every < narrows.changes(rules.exact_seconds)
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
        let (middles, reach) = self.danger_circles(zone);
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
