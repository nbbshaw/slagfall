//! The gale: slag lands downwind of its zone. Its direction is told, and how far it carries is not.

use super::{Compass, WeatherKind};
use crate::MAP_SIZE;
use crate::falls::Area;
use crate::point::Point;
use crate::random::Random;
use crate::sim::Sim;

const COMPASS: [Compass; 8] = [
    Compass::North,
    Compass::NorthEast,
    Compass::East,
    Compass::SouthEast,
    Compass::South,
    Compass::SouthWest,
    Compass::West,
    Compass::NorthWest,
];

impl Compass {
    /// Which way it goes on each axis.
    fn signs(self) -> (i32, i32) {
        match self {
            Self::North => (0, -1),
            Self::NorthEast => (1, -1),
            Self::East => (1, 0),
            Self::SouthEast => (1, 1),
            Self::South => (0, 1),
            Self::SouthWest => (-1, 1),
            Self::West => (-1, 0),
            Self::NorthWest => (-1, -1),
        }
    }
}

pub(crate) struct Wind {
    pub(crate) blows_to: Compass,
    /// How far it carries every piece, which the player is never told. The spots that
    /// a watch mast tells narrow it down.
    drift: i32,
}

impl Wind {
    /// Where something `distance` downwind of the middle of a zone is. The whole zone stays on
    /// the map, so near the edge the wind carries less far.
    fn carry(&self, centre: Point, radius: i32, distance: i32) -> Point {
        let (x, y) = self.blows_to.signs();
        let room = |sign: i32, at: i32| match sign {
            1 => MAP_SIZE - 1 - radius - at,
            -1 => at - radius,
            _ => i32::MAX,
        };
        let along = self.on_each_axis(distance);
        let along = along.min(room(x, centre.x)).min(room(y, centre.y));
        Point {
            x: centre.x + x * along,
            y: centre.y + y * along,
        }
    }

    /// The same without an edge of the map.
    fn carry_freely(&self, centre: Point, distance: i32) -> Point {
        let (x, y) = self.blows_to.signs();
        let along = self.on_each_axis(distance);
        Point {
            x: centre.x + x * along,
            y: centre.y + y * along,
        }
    }

    fn on_each_axis(&self, distance: i32) -> i32 {
        let (x, y) = self.blows_to.signs();
        if x != 0 && y != 0 {
            // On a slant, this much on each axis: 1 / sqrt(2).
            distance * 181 / 256
        } else {
            distance
        }
    }
}

impl Sim {
    /// The wind of a fall that has a gale, from nothing that the player did.
    pub(super) fn wind(&self, fall: u32) -> Wind {
        let mut random = Random::for_wind(self.seed, fall);
        let blows_to = COMPASS[random.below(COMPASS.len() as u32) as usize];
        let rules = self.rules.weather.as_ref();
        let most = rules.map_or(0, |rules| rules.gale.most_drift);
        Wind {
            blows_to,
            drift: random.between(0, most),
        }
    }

    /// Moves where the slag of a new forecast lands. Its zones stay where they are.
    pub(crate) fn gale_carries_slag(&mut self) {
        let fall = self.clock.fall;
        if self.weather_in(fall) != Some(WeatherKind::Gale) {
            return;
        }
        let wind = self.wind(fall);
        let radius = self.rules.falls.zone_radius;
        for zone in &mut self.zones {
            let to = wind.carry(zone.centre, radius, wind.drift);
            zone.lands_at.x += to.x - zone.centre.x;
            zone.lands_at.y += to.y - zone.centre.y;
        }
    }

    /// Where the one piece that a beacon here gathered lands. The gale carries it like any other.
    pub(crate) fn lands_from_beacon(&self, at: Point) -> Point {
        let fall = self.clock.fall;
        if self.weather_in(fall) != Some(WeatherKind::Gale) {
            return at;
        }
        let wind = self.wind(fall);
        wind.carry(at, 0, wind.drift)
    }

    /// Where slag from here would come down if the gale carried it as far as it can, or `None` if
    /// this fall has no gale.
    pub(crate) fn furthest_downwind(&self, from: &Area) -> Option<Point> {
        let fall = self.clock.fall;
        if self.weather_in(fall) != Some(WeatherKind::Gale) {
            return None;
        }
        let most = self.rules.weather.as_ref()?.gale.most_drift;
        let wind = self.wind(fall);
        Some(if from.is_rough {
            // The zone in it may be further from the edge, and so be carried further.
            wind.carry_freely(from.centre, most)
        } else {
            wind.carry(from.centre, from.radius, most)
        })
    }

    /// Every single place where the piece of a beacon here may land, nearest first. Without a gale
    /// that is only the beacon's own.
    pub(crate) fn places_downwind(&self, from: Point) -> impl Iterator<Item = Point> {
        let fall = self.clock.fall;
        let rules = self.rules.weather.as_ref();
        let gale = rules.filter(|_| self.weather_in(fall) == Some(WeatherKind::Gale));
        let wind = gale.map(|rules| (self.wind(fall), rules.gale.most_drift));
        let most = wind.as_ref().map_or(0, |&(_, most)| most);
        let mut last = None;
        (0..=most)
            .map(move |distance| match &wind {
                Some((wind, _)) => wind.carry(from, 0, distance),
                None => from,
            })
            // On a slant and at the edge, several distances come to the same place.
            .filter(move |&place| last.replace(place) != Some(place))
    }

    /// Circles that together hold every place where slag from here may land: their middles, and
    /// one radius for all of them.
    pub(crate) fn landing_circles(&self, area: &Area) -> (Vec<Point>, i32) {
        let (from, radius) = (area.centre, area.radius);
        let Some(end) = self.furthest_downwind(area) else {
            return (vec![from], radius);
        };
        let apart = (radius / 8).max(64);
        let count = from.distance(end) as i32 / apart + 1;
        let (x, y) = (end.x - from.x, end.y - from.y);
        let middles = (0..=count).map(|index| Point {
            x: from.x + x * index / count,
            y: from.y + y * index / count,
        });
        // Fills the notches between two circles, and makes up for rounding.
        let notch = (apart * apart / (4 * radius.max(1))).min(apart / 2) + 2;
        (middles.collect(), radius + notch)
    }
}

#[cfg(test)]
mod tests {
    use slagfall_planet::Region;

    use super::*;
    use crate::{Phase, RECORDINGS, Replay, Rules};

    fn rules_of(wanted: &str) -> Rules {
        let (_, text) = RECORDINGS.iter().find(|(name, _)| *name == wanted).unwrap();
        Replay::from_json(text)
            .unwrap()
            .start()
            .unwrap()
            .rules
            .clone()
    }

    /// Only a gap of 30 units in the middle of the way lets a piece through to the pad, and the
    /// warning must find it, whatever distance the wind really has.
    #[test]
    fn a_beacon_warns_of_a_narrow_gap_between_safety_and_a_shield() {
        let mut rules = rules_of("gale.json");
        rules.beacon = rules_of("beacon.json").beacon;
        rules.shields.health = 10_000;
        for seed in 0..12 {
            let mut sim = Sim::new(seed, rules.clone(), Region::flat()).unwrap();
            while sim.weather_in(sim.clock.fall) != Some(WeatherKind::Gale)
                || sim.clock.phase != Phase::Warning
            {
                sim.advance();
                assert!(sim.clock.outcome.is_none());
            }
            let (x, y) = sim.wind(sim.clock.fall).blows_to.signs();
            if x != 0 && y != 0 {
                continue;
            }
            let pad = sim.pad.at;
            let upwind = |distance: i32| Point {
                x: pad.x - x * distance,
                y: pad.y - y * distance,
            };
            sim.zones.truncate(1);
            // So large that a shield can stand in its way without covering the pad.
            sim.zones[0].likely_size = 3;
            for start in (200..264).step_by(8) {
                sim.zones[0].centre = upwind(2_500);
                let call = sim.beacon_spot(upwind(2_500).x, upwind(2_500).y).unwrap();
                let danger = call.call.largest_blast_radius + sim.rules.pad.radius;
                let spot = upwind(danger + start);
                sim.zones[0].centre = spot;
                let radius = sim.shield_radius(1);
                sim.shields[0].at = upwind(danger - 30 - radius);
                let open = sim.beacon_spot(spot.x, spot.y).unwrap().call;
                assert_eq!(open.takes.len(), 1);
                assert!(open.would_hurt_pad, "seed {seed}, start {start}");
                sim.shields[0].at = upwind(danger + 1 - radius);
                let closed = sim.beacon_spot(spot.x, spot.y).unwrap().call;
                assert!(!closed.would_hurt_pad, "seed {seed}, start {start}");
            }
        }
    }

    fn from(x: i32, y: i32, blows_to: Compass, distance: i32) -> (i32, i32) {
        let wind = Wind { blows_to, drift: 0 };
        let to = wind.carry(Point { x, y }, 700, distance);
        (to.x - x, to.y - y)
    }

    #[test]
    fn the_wind_carries_as_far_on_a_slant_as_along_an_axis() {
        assert_eq!(from(4_000, 4_000, Compass::North, 1_000), (0, -1_000));
        assert_eq!(from(4_000, 4_000, Compass::SouthEast, 1_000), (707, 707));
        assert_eq!(from(4_000, 4_000, Compass::SouthWest, 1_000), (-707, 707));
    }

    #[test]
    fn a_zone_stays_on_the_map_and_in_line_with_the_wind() {
        let edge = MAP_SIZE - 1 - 700;
        assert_eq!(from(edge - 100, 4_000, Compass::East, 1_000), (100, 0));
        assert_eq!(from(800, 4_000, Compass::NorthWest, 1_000), (-100, -100));
        assert_eq!(from(700, 700, Compass::NorthWest, 1_000), (0, 0));
    }
}
