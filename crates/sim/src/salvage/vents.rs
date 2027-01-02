//! Cracks in the ground far from the pad. Each fall presses fresh slag out of one of them, and it
//! closes as the salvage ends. They lie so far out that only a truck brings all of it home in time.
//! Nobody knows which one opens, or a crew on foot could wait there and do as well as a truck.

use serde::{Deserialize, Serialize};
use slagfall_planet::RegionKind;

use super::Pile;
use crate::buildings::Tiles;
use crate::falls::place_by_risk_if_any;
use crate::paths::{HomeWays, tile_of};
use crate::point::Point;
use crate::random::Random;
use crate::rules::{MOST, in_range};
use crate::save::{ensure, is_on_map};
use crate::sim::Sim;
use crate::{EventKind, MAP_SIZE, Phase};

/// In `salvage.json`, as `vents`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VentRules {
    /// How many there are. Land without room for all of them has none.
    pub count: u32,
    /// The first fall that opens one. Each later one does so too.
    pub from_fall: u32,
    /// A crew walks at least this far to each from the pad, and less than `most_distance`.
    pub least_distance: i32,
    pub most_distance: i32,
    /// No two are closer together than this, in a straight line.
    pub apart: i32,
    /// What one holds each time it opens.
    pub rare_metal: u32,
}

impl VentRules {
    pub(super) fn check(&self) -> Result<(), String> {
        in_range("vents count", self.count, 1, 20)?;
        in_range("vents apart", self.apart, 1, 2 * MAP_SIZE)?;
        in_range("vents from_fall", self.from_fall, 1, MOST)?;
        in_range(
            "vents least_distance",
            self.least_distance,
            0,
            100 * MAP_SIZE,
        )?;
        let least = self.least_distance + 1;
        in_range(
            "vents most_distance",
            self.most_distance,
            least,
            101 * MAP_SIZE,
        )?;
        in_range("vents rare_metal", self.rare_metal, 1, MOST)
    }

    /// Whether the way home from here is as long as it should be.
    fn fits(&self, home: &HomeWays, at: Point) -> bool {
        let distance = home.on_foot().distance(tile_of(at));
        distance.is_some_and(|way| {
            (self.least_distance as u32..self.most_distance as u32).contains(&way)
        })
    }
}

/// The player knows all the places from the start. They never change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Vents {
    places: Vec<Point>,
    /// What the open one holds, until somebody has taken all of it or it closes.
    pile: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum VentEvent {
    /// As the calm before the first fall that opens one begins.
    VentsStir { rare_metal: u32 },
    /// As salvage begins. Only now is it known which one.
    VentOpened {
        pile: u32,
        x: i32,
        y: i32,
        rare_metal: u32,
        closes_at_step: u32,
    },
    /// As salvage ends. What nobody took is lost. Left out if it was empty by then.
    VentClosed {
        pile: u32,
        x: i32,
        y: i32,
        rare_metal_lost: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VentsView {
    pub from_fall: u32,
    /// What one holds each time it opens.
    pub rare_metal: u32,
    pub places: Vec<VentPlace>,
    /// What the open one holds, in `piles`. `None` while all are closed or empty.
    pub pile: Option<u32>,
    /// `None` while all are closed or empty.
    pub closes_at_step: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct VentPlace {
    pub x: i32,
    pub y: i32,
}

impl Sim {
    /// As a run starts, once everything else has its place.
    pub(crate) fn place_vents(&mut self) {
        let (Some(rules), Some(home)) = (&self.rules.salvage.vents, &self.home_ways) else {
            return;
        };
        // Roads and trucks are of little use between its islands.
        if self.region.kind() == RegionKind::SlagSea {
            return;
        }
        // Deposits, nests and machines, also those that this run leaves out.
        let sites = self.region.sites(self.seed);
        let mut random = Random::for_vents(self.seed, 0);
        let mut places: Vec<Point> = Vec::new();
        for _ in 0..rules.count {
            let is_free = |at: Point| {
                let tile = tile_of(at);
                rules.fits(home, at)
                    && !places.iter().any(|other| other.within(rules.apart, at))
                    && !self
                        .salvage
                        .piles
                        .iter()
                        .any(|pile| tile_of(pile.at) == tile)
                    && !sites.iter().any(|site| site.at == tile)
            };
            let Some(at) = place_by_risk_if_any(&self.region, &mut random, is_free) else {
                return;
            };
            places.push(at);
        }
        for &at in &places {
            self.know_from_start(at);
        }
        self.salvage.vents = Some(Vents { places, pile: None });
    }

    /// As calm begins.
    pub(crate) fn vents_stir(&mut self) {
        let (Some(rules), Some(_)) = (&self.rules.salvage.vents, &self.salvage.vents) else {
            return;
        };
        if self.clock.fall == rules.from_fall {
            let rare_metal = rules.rare_metal;
            self.say(EventKind::Vent(VentEvent::VentsStir { rare_metal }));
        }
    }

    /// As salvage begins.
    pub(crate) fn open_vent(&mut self) {
        let (Some(rules), Some(vents)) = (&self.rules.salvage.vents, &self.salvage.vents) else {
            return;
        };
        let fall = self.clock.fall;
        if fall < rules.from_fall {
            return;
        }
        let which = Random::for_vents(self.seed, fall).below(vents.places.len() as u32);
        let (at, rare_metal) = (vents.places[which as usize], rules.rare_metal);
        let pile = self.salvage.add_pile(Pile {
            id: 0,
            at,
            size: 0,
            metal: 0,
            rare_metal,
            landed_on_step: self.clock.step,
            is_scrap: false,
            is_uncovered: false,
        });
        if let Some(vents) = &mut self.salvage.vents {
            vents.pile = Some(pile);
        }
        self.say(EventKind::Vent(VentEvent::VentOpened {
            pile,
            x: at.x,
            y: at.y,
            rare_metal,
            closes_at_step: self.clock.phase_ends,
        }));
    }

    /// As salvage ends, also the last one. Crews that work there see that nothing is left, and go home with their load.
    pub(crate) fn close_vent(&mut self) {
        let vents = self.salvage.vents.as_mut();
        let Some(pile) = vents.and_then(|vents| vents.pile.take()) else {
            return;
        };
        let piles = &mut self.salvage.piles;
        let Some(place) = piles.iter().position(|other| other.id == pile) else {
            return;
        };
        let left = piles.remove(place);
        self.say(EventKind::Vent(VentEvent::VentClosed {
            pile,
            x: left.at.x,
            y: left.at.y,
            rare_metal_lost: left.rare_metal,
        }));
    }

    /// Whether this pile is what the open vent holds.
    pub(crate) fn is_vent(&self, pile: u32) -> bool {
        let vents = self.salvage.vents.as_ref();
        vents.is_some_and(|vents| vents.pile == Some(pile))
    }

    /// No building and no belt can lie on one, open or not.
    pub(crate) fn vent_lies_on(&self, tiles: Tiles) -> bool {
        let mut vents = self.salvage.vents.iter().flat_map(|vents| &vents.places);
        vents.any(|&at| tiles.contain(at))
    }

    pub(crate) fn vents_view(&self) -> Option<VentsView> {
        let rules = self.rules.salvage.vents.as_ref()?;
        let vents = self.salvage.vents.as_ref()?;
        let pile = vents.pile.filter(|&pile| self.is_pile(pile));
        let places = vents.places.iter();
        Some(VentsView {
            from_fall: rules.from_fall,
            rare_metal: rules.rare_metal,
            places: places.map(|&Point { x, y }| VentPlace { x, y }).collect(),
            pile,
            closes_at_step: pile.map(|_| self.clock.phase_ends),
        })
    }

    /// How many piles they can have brought up so far.
    pub(super) fn most_from_vents(&self) -> u32 {
        let Some(rules) = &self.rules.salvage.vents else {
            return 0;
        };
        let falls = self.clock.fall - u32::from(self.clock.phase != Phase::Salvage);
        (falls + 1).saturating_sub(rules.from_fall)
    }

    /// Once the ways home are known, because they say whether each is as far out as it should be.
    pub(crate) fn check_saved_vents(&self) -> Result<(), String> {
        let Some(vents) = &self.salvage.vents else {
            return Ok(());
        };
        let (Some(rules), Some(home)) = (&self.rules.salvage.vents, &self.home_ways) else {
            return Err("vents without their rules".into());
        };
        let fits = |&at: &Point| is_on_map(at) && rules.fits(home, at) && self.is_seen(at);
        let mut pairs = (1..).zip(&vents.places);
        let are_apart = pairs.all(|(next, at)| {
            !vents.places[next..]
                .iter()
                .any(|o| o.within(rules.apart, *at))
        });
        ensure(
            vents.places.len() == rules.count as usize
                && vents.places.iter().all(fits)
                && are_apart,
            "where the vents are",
        )?;
        let Some(pile) = vents.pile else {
            return Ok(());
        };
        let mut piles = self.salvage.piles.iter();
        let holds = |pile: &Pile| {
            vents.places.contains(&pile.at)
                && pile.size == 0
                && pile.metal == 0
                && pile.rare_metal <= rules.rare_metal
                && !pile.is_scrap
                && !pile.is_uncovered
        };
        ensure(
            self.clock.phase == Phase::Salvage
                && self.clock.fall >= rules.from_fall
                && self.had_pile(pile)
                && piles.find(|other| other.id == pile).is_none_or(holds),
            "what the open vent holds",
        )
    }
}
