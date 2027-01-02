//! Lost property: a packed gun from the last outpost lies far out. It is a building like any other
//! gun, and a crew that packs it up to move it has fetched it.

use serde::{Deserialize, Serialize};

use super::{LastingEvent, LastingUpgrade, PropertyRules, PropertyView, version_of};
use crate::buildings::Tiles;
use crate::falls::{Zone, place_by_risk_if_any};
use crate::paths::{HomeWays, tile_of};
use crate::point::Point;
use crate::random::Random;
use crate::save::ensure;
use crate::shields::Toll;
use crate::sim::Sim;
use crate::{EventKind, Rules, UNITS_PER_TILE};

/// It stays here for the whole run, also once the gun is gone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Property {
    building: u32,
    /// Whether a crew has packed it up or set it up. From then on it is a gun like any other.
    fetched: bool,
}

impl PropertyRules {
    /// A name that no gun has would silently bring nothing.
    pub(super) fn check(&self, all: &Rules) -> Result<(), String> {
        let Some(guns) = &all.guns else {
            return Ok(());
        };
        let mut guns = guns.guns.iter();
        if guns.any(|kind| kind.building.name == self.gun) {
            return Ok(());
        }
        Err(format!("{} is no gun", self.gun))
    }
}

impl Sim {
    fn property_rules(&self) -> Option<&PropertyRules> {
        let (rules, state) = (self.rules.lasting.as_ref()?, self.lasting.as_ref()?);
        version_of(
            &rules.lost_property,
            LastingUpgrade::LostProperty,
            &state.carried,
        )
    }

    /// Puts what is left of the last outpost on the map, as a run starts.
    pub(crate) fn leave_lost_property(&mut self) {
        let Some(rules) = self.property_rules() else {
            return;
        };
        let Some(gun) = self.gun_kind(&rules.gun) else {
            return;
        };
        let (width, depth) = (gun.building.width, gun.building.depth);
        let least = rules.least_tiles_away as i32;
        let home = self.home_ways.as_ref().map(HomeWays::on_foot);
        let pad = self.pad.at;
        let place = |tiles: i32| {
            let mut random = Random::for_lost_property(self.seed);
            place_by_risk_if_any(&self.region, &mut random, |at| {
                let under = Tiles::around(at, width, depth);
                // It may stand half a tile closer to the pad.
                !pad.within((tiles + 1) * UNITS_PER_TILE, at)
                    && self.could_stand(under)
                    && home.is_none_or(|home| home.distance(tile_of(under.middle())).is_some())
            })
        };
        let Some(at) = (0..=least).rev().find_map(place) else {
            return;
        };
        let name = rules.gun.clone();
        // What allowed the place went by the middle of its tile.
        let under = Tiles::around(Tiles::one(at).middle(), width, depth);
        let building = self.leave_building(&name, under);
        if let Some(state) = &mut self.lasting {
            state.property = Some(Property {
                building,
                fetched: false,
            });
        }
    }

    /// The gun, while it still lies there.
    fn lost_property(&self) -> Option<u32> {
        let property = self.lasting.as_ref()?.property.as_ref()?;
        let is_there = !property.fetched && self.building_middle(property.building).is_ok();
        is_there.then_some(property.building)
    }

    /// Nobody sells from afar what they have not fetched.
    pub(crate) fn is_lost_property(&self, building: u32) -> bool {
        self.lost_property() == Some(building)
    }

    /// As a crew has packed up or set up a gun. Goes before it is moved.
    pub(crate) fn fetch_lost_property(&mut self, crew: u32, building: u32) {
        if !self.is_lost_property(building) {
            return;
        }
        let Point { x, y } = self.building_middle(building).expect("it is there");
        let state = self.lasting.as_mut();
        if let Some(property) = state.and_then(|state| state.property.as_mut()) {
            property.fetched = true;
        }
        self.say(EventKind::Lasting(LastingEvent::LostPropertyFetched {
            crew,
            building,
            x,
            y,
        }));
    }

    /// Counts the shots of the gun that lay there.
    pub(crate) fn count_for_property(&mut self, building: u32) {
        let property = self.lasting.as_ref().and_then(|all| all.property.as_ref());
        if property.is_some_and(|property| property.building == building) {
            self.count_for(LastingUpgrade::LostProperty, 1);
        }
    }

    /// Slag destroys it wherever it would hurt a crew outside.
    pub(crate) fn destroy_lost_property(&mut self, blast: &Zone, toll: &mut Toll) {
        let Some(building) = self.lost_property() else {
            return;
        };
        let at = self.building_middle(building).expect("it is there");
        let reach = blast.size as i32 * self.rules.falls.blast_radius_per_size;
        if !at.within(reach, blast.lands_at) || self.stop_blast(blast, at, toll).is_ok() {
            return;
        }
        self.say(EventKind::Lasting(LastingEvent::LostPropertyDestroyed {
            zone: blast.id,
            building,
            x: at.x,
            y: at.y,
        }));
        self.remove_building(building).expect("it is there");
    }

    /// As calm begins: if it still lies there, it goes away once its last fall is over.
    pub(crate) fn lost_property_expires(&mut self) {
        let last = self.property_rules().map(|rules| rules.gone_after_fall);
        if last.is_none_or(|last| self.clock.fall <= last) {
            return;
        }
        let Some(building) = self.lost_property() else {
            return;
        };
        let Point { x, y } = self.building_middle(building).expect("it is there");
        self.say(EventKind::Lasting(LastingEvent::LostPropertyExpired {
            building,
            x,
            y,
        }));
        self.remove_building(building).expect("it is there");
    }

    pub(crate) fn could_destroy_property(&self, middle: Point, blast: i32) -> bool {
        let at = self.lost_property().map(|id| self.building_middle(id));
        at.is_some_and(|at| at.is_ok_and(|at| middle.within(blast, at)))
    }

    pub(super) fn property_view(&self) -> Option<PropertyView> {
        let building = self.lost_property()?;
        let Point { x, y } = self.building_middle(building).ok()?;
        Some(PropertyView {
            building,
            x,
            y,
            gone_after_fall: self.property_rules()?.gone_after_fall,
        })
    }

    pub(super) fn check_saved_property(&self) -> Result<(), String> {
        let property = self.lasting.as_ref().and_then(|all| all.property.as_ref());
        let Some(property) = property else {
            return Ok(());
        };
        let Some(rules) = self.property_rules() else {
            return Err("lost property without the upgrade for it".into());
        };
        let kind = self.kind_of_building(property.building);
        ensure(
            // The first building of all, because it is there before the first step.
            property.building == 1
                && self.had_building(1)
                && kind.map_or(true, |kind| kind.name == rules.gun),
            "the lost property",
        )?;
        ensure(
            self.clock.fall <= rules.gone_after_fall || self.lost_property().is_none(),
            "lost property after its time",
        )
    }
}
