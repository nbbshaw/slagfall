//! The landing pad: the one thing the player must not lose.

mod rules;

use serde::{Deserialize, Serialize};
use slagfall_planet::Region;

pub use rules::PadRules;

use crate::falls::Zone;
use crate::lasting::Blow;
use crate::point::Point;
use crate::save::ensure;
use crate::shields::Toll;
use crate::sim::Sim;
use crate::{EventKind, MAP_SIZE, PadView, Rules, UNITS_PER_TILE};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pad {
    pub(crate) at: Point,
    pub(crate) health: u32,
}

impl Pad {
    pub(crate) fn new(rules: &Rules, region: &Region) -> Self {
        let site = region.landing_site();
        Self {
            at: Point {
                x: site.x as i32 * UNITS_PER_TILE + UNITS_PER_TILE / 2,
                y: site.y as i32 * UNITS_PER_TILE + UNITS_PER_TILE / 2,
            },
            health: rules.pad.health,
        }
    }

    /// Start positions in the rules are counted from the middle of the pad.
    pub(crate) fn offset(&self, x: i32, y: i32) -> Point {
        Point {
            x: self.at.x + x,
            y: self.at.y + y,
        }
        .kept_inside(MAP_SIZE, 0)
    }
}

impl Sim {
    pub(crate) fn damage_pad(&mut self, zone: &Zone, toll: &mut Toll) {
        let blast = zone.size as i32 * self.rules.falls.blast_radius_per_size;
        if !self
            .pad
            .at
            .within(blast + self.rules.pad.radius, zone.lands_at)
        {
            return;
        }
        let rest = self.past_wall(zone, self.pad.at, toll);
        if rest.is_nothing() {
            return;
        }
        let (cover, shield) = match self.stop_blast(zone, self.pad.at, toll) {
            Ok(shield) => {
                self.say(EventKind::PadSaved {
                    shield,
                    zone: zone.id,
                    x: self.pad.at.x,
                    y: self.pad.at.y,
                    size: toll.size,
                });
                return;
            }
            Err(why) => why,
        };
        let damage = if self.is_pad_spared() {
            0
        } else {
            rest.of(zone.size * self.rules.pad.damage_per_size)
                .min(self.pad.health)
        };
        self.pad.health -= damage;
        self.say(EventKind::PadDamaged {
            zone: zone.id,
            x: self.pad.at.x,
            y: self.pad.at.y,
            size: toll.size,
            damage,
            health: self.pad.health,
            cover,
            shield,
        });
        self.pad_was_hit(damage, Blow::Slag { size: toll.size });
    }

    pub(crate) fn pad_view(&self) -> PadView {
        PadView {
            x: self.pad.at.x,
            y: self.pad.at.y,
            radius: self.rules.pad.radius,
            health: self.pad.health,
            max_health: self.rules.pad.health,
        }
    }

    pub(crate) fn check_saved_pad(&self) -> Result<(), String> {
        ensure(
            self.pad.at == Pad::new(&self.rules, &self.region).at
                && self.pad.health <= self.rules.pad.health,
            "the pad",
        )
    }
}
