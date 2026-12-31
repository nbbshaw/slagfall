//! Blueprints: a group of buildings and belts that is placed with one order, all or nothing.
//!
//! The parts go through the same orders as single ones, on a copy of the run. The copy is kept
//! only if every part fits and the player can pay for them all.

mod messages;

use serde::{Deserialize, Serialize};

pub use messages::{Blueprint, BlueprintBelt, BlueprintBuilding, BlueprintOrder, BlueprintSpot};

use crate::buildings::BuildingOrder;
use crate::chains::ChainOrder;
use crate::rules::in_range;
use crate::sim::Sim;
use crate::{BeltRoute, BuildingSpot, RefusedReason, UNITS_PER_TILE};

/// Raise this when `BlueprintRules` changes shape or meaning. There is no other state.
pub(crate) const VERSION: u32 = 1;

/// The numbers in `game/data/blueprints.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlueprintRules {
    /// Buildings and belts together.
    pub most_parts: u32,
}

impl BlueprintRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("most_parts", self.most_parts, 1, 200)
    }

    fn check_size(&self, blueprint: &Blueprint) -> Result<(), RefusedReason> {
        let buildings = blueprint.buildings.len();
        let known = |index: u32| (index as usize) < buildings;
        let belts = &blueprint.belts;
        let makes_sense = buildings > 0
            && buildings + belts.len() <= self.most_parts as usize
            && (belts.iter()).all(|belt| known(belt.from) && belt.to.is_none_or(known));
        makes_sense
            .then_some(())
            .ok_or(RefusedReason::NotUnderstood)
    }
}

impl Sim {
    pub(crate) fn order_blueprint(&mut self, order: &BlueprintOrder) -> Result<(), RefusedReason> {
        let BlueprintOrder::PlaceBlueprint { x, y, blueprint } = order;
        let rules = self.rules.blueprints.as_ref();
        let rules = rules.ok_or(RefusedReason::SwitchedOff)?;
        rules.check_size(blueprint)?;
        let (placed, spot) = self.try_blueprint(blueprint, *x, *y);
        match spot.refused {
            Some(reason) => Err(reason),
            None => {
                *self = placed;
                // It looked at the metal of the copy, which had plenty.
                self.rescue_if_stuck();
                Ok(())
            }
        }
    }

    /// Where the parts would go, what they would cost, and whether an order to place them would
    /// be allowed now. `None` while blueprints are off, or if this is not a blueprint that an
    /// order could name.
    pub fn blueprint_spot(&self, blueprint: &Blueprint, x: i32, y: i32) -> Option<BlueprintSpot> {
        self.rules.blueprints.as_ref()?.check_size(blueprint).ok()?;
        let mut spot = self.try_blueprint(blueprint, x, y).1;
        if self.clock.outcome.is_some() {
            spot.refused = Some(RefusedReason::RunOver);
        }
        Some(spot)
    }

    /// The buildings with these ids, and the belts that join them to each other and to the pad.
    /// `None` if one does not exist, or if an order could not name so much or so little.
    pub fn blueprint_of(&self, buildings: &[u32]) -> Option<Blueprint> {
        let mut ids = buildings.to_vec();
        ids.sort_unstable();
        ids.dedup();
        let mut parts = Vec::new();
        for &id in &ids {
            let kind = self.kind_of_building(id).ok()?.name.clone();
            let at = self.tiles_of(id)?.middle();
            parts.push(BlueprintBuilding {
                kind,
                x: at.x,
                y: at.y,
            });
        }
        // The middle of them all, on the corner of a tile, so that nothing shifts against the rest.
        let middle = |place: fn(&BlueprintBuilding) -> i32| {
            let lowest = parts.iter().map(place).min()?;
            let highest = parts.iter().map(place).max()?;
            Some(to_corner(i32::midpoint(lowest, highest)))
        };
        let (x, y) = (middle(|part| part.x)?, middle(|part| part.y)?);
        for part in &mut parts {
            part.x -= x;
            part.y -= y;
        }
        let index_of = |id: u32| ids.binary_search(&id).ok().map(|index| index as u32);
        let belts = self.belt_joins().filter_map(|(from, to)| {
            Some(BlueprintBelt {
                from: index_of(from)?,
                to: match to {
                    None => None,
                    Some(to) => Some(index_of(to)?),
                },
            })
        });
        let blueprint = Blueprint {
            belts: belts.collect(),
            buildings: parts,
        };
        let rules = self.rules.blueprints.as_ref()?;
        rules.check_size(&blueprint).ok().map(|()| blueprint)
    }

    /// Gives a copy of the run in which every part that fits is placed.
    fn try_blueprint(&self, blueprint: &Blueprint, x: i32, y: i32) -> (Self, BlueprintSpot) {
        let mut copy = self.clone();
        // Places come before prices, and the price is for all parts together.
        copy.salvage.metal = u32::MAX;
        copy.salvage.rare_metal = u32::MAX;
        let (x, y) = (to_corner(x), to_corner(y));

        let mut ids = Vec::new();
        let mut buildings = Vec::new();
        for part in &blueprint.buildings {
            let (x, y) = (x.saturating_add(part.x), y.saturating_add(part.y));
            let kind = part.kind.clone();
            let order = BuildingOrder::PlaceBuilding { kind, x, y };
            let spot = copy.building_spot(&part.kind, x, y);
            let refused = copy.order_building(&order).err();
            ids.push(match refused {
                None => copy.building_ids().last(),
                Some(_) => None,
            });
            buildings.push(match spot {
                Some(spot) => BuildingSpot { refused, ..spot },
                None => BuildingSpot::nowhere(RefusedReason::NoSuchKind),
            });
        }

        let mut belts = Vec::new();
        for part in &blueprint.belts {
            let from = ids[part.from as usize];
            let to = part.to.map(|to| ids[to as usize]);
            belts.push(match (from, to) {
                (Some(from), None | Some(Some(_))) => copy.try_belt(from, to.flatten()),
                _ => BeltRoute::nowhere(RefusedReason::NoSuchBuilding),
            });
        }

        let metal = u32::MAX - copy.salvage.metal;
        let rare_metal = u32::MAX - copy.salvage.rare_metal;
        let of_buildings = buildings.iter().filter_map(|spot| spot.refused);
        let of_belts = belts.iter().filter_map(|route| route.refused);
        let too_dear = if self.salvage.metal < metal {
            Some(RefusedReason::NotEnoughMetal)
        } else if self.salvage.rare_metal < rare_metal {
            Some(RefusedReason::NotEnoughRareMetal)
        } else {
            None
        };
        let refused = of_buildings.chain(of_belts).chain(too_dear).next();
        copy.salvage.metal = self.salvage.metal.saturating_sub(metal);
        copy.salvage.rare_metal = self.salvage.rare_metal.saturating_sub(rare_metal);
        let spot = BlueprintSpot {
            buildings,
            belts,
            metal,
            rare_metal,
            refused,
        };
        (copy, spot)
    }

    /// Lays a belt if it can, and says where it goes or would have gone.
    fn try_belt(&mut self, from: u32, to: Option<u32>) -> BeltRoute {
        let order = ChainOrder::LayBelt {
            from,
            to,
            bend_x: None,
            bend_y: None,
        };
        // Finding a way is slow, so one that was laid is not looked for again.
        match self.order_chain(&order) {
            Ok(()) => self.newest_belt(),
            Err(why) => {
                let route = self.belt_route(from, to, None);
                let route = route.unwrap_or_else(|| BeltRoute::nowhere(why));
                BeltRoute {
                    refused: Some(why),
                    ..route
                }
            }
        }
    }
}

/// The nearest place where four tiles meet.
fn to_corner(at: i32) -> i32 {
    let tile = at.saturating_add(UNITS_PER_TILE / 2);
    tile.div_euclid(UNITS_PER_TILE) * UNITS_PER_TILE
}
