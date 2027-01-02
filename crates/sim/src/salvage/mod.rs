//! Salvage: metal on the ground, how slag cools, and what the player has gathered.

mod rules;
mod scrap;
mod uncovered;
mod vents;

use serde::{Deserialize, Serialize};
use slagfall_planet::Region;

pub use rules::SalvageRules;
pub use scrap::ScrapEvent;
pub use uncovered::{UncoveredEvent, UncoveredRules};
pub(crate) use vents::Vents;
pub use vents::{VentEvent, VentPlace, VentRules, VentsView};

use crate::falls::place_by_risk;
use crate::paths::{PathMap, tile_of};
use crate::point::Point;
use crate::random::Random;
use crate::save::{ensure, is_on_map};
use crate::sim::Sim;
use crate::{EventKind, PileView, Rules, STEPS_PER_SECOND};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Salvage {
    pub(crate) metal: u32,
    pub(crate) rare_metal: u32,
    /// Since the start, spent or not.
    pub(crate) rare_metal_gathered: u32,
    pub(crate) piles: Vec<Pile>,
    last_pile: u32,
    /// `None` while there are none on this land.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) vents: Option<Vents>,
}

/// Metal on the ground, from old falls or new ones.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pile {
    pub(crate) id: u32,
    pub(crate) at: Point,
    /// The size of the slag, or 0 for metal that was here before the player.
    pub(crate) size: u32,
    pub(crate) metal: u32,
    pub(crate) rare_metal: u32,
    pub(crate) landed_on_step: u32,
    /// Whether it is what a shield left of slag.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) is_scrap: bool,
    /// Whether slag uncovered it. It was here before the player, but not in sight.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) is_uncovered: bool,
}

impl Salvage {
    /// `home` gives the ways to the pad, if crews go round obstacles. Metal that is there from the
    /// start is then always within reach.
    pub(crate) fn new(seed: u64, rules: &Rules, region: &Region, home: Option<&PathMap>) -> Self {
        let in_reach = |at: Point| home.is_none_or(|home| home.distance(tile_of(at)).is_some());
        let mut salvage = Self {
            metal: 0,
            rare_metal: 0,
            rare_metal_gathered: 0,
            piles: Vec::new(),
            last_pile: 0,
            vents: None,
        };
        // Falls count from 1, so 0 is free for what is already on the ground.
        let mut random = Random::for_fall(seed, 0);
        for _ in 0..rules.salvage.first_piles() {
            salvage.add_pile(Pile {
                id: 0,
                at: place_by_risk(region, &mut random, in_reach),
                size: 0,
                metal: rules.salvage.old_pile_metal,
                rare_metal: 0,
                landed_on_step: 0,
                is_scrap: false,
                is_uncovered: false,
            });
        }
        salvage
    }

    pub(crate) fn add_pile(&mut self, pile: Pile) -> u32 {
        self.last_pile += 1;
        self.piles.push(Pile {
            id: self.last_pile,
            ..pile
        });
        self.last_pile
    }
}

impl Sim {
    /// Slag loses rare metal in steps, so that players can see each drop coming.
    pub(crate) fn cool_slag(&mut self) {
        let mut cooled = Vec::new();
        for index in 0..self.salvage.piles.len() {
            let pile = &self.salvage.piles[index];
            let (heat, changed) = self.heat(pile);
            if !changed {
                continue;
            }
            let left = pile
                .rare_metal
                .min(most_rare_metal(pile, heat, &self.rules));
            let rare_metal_lost = pile.rare_metal - left;
            let pile = &mut self.salvage.piles[index];
            pile.rare_metal = left;
            let cooling = EventKind::SlagCooled {
                pile: pile.id,
                x: pile.at.x,
                y: pile.at.y,
                heat,
                rare_metal: pile.rare_metal,
                rare_metal_lost,
            };
            cooled.push((pile.at, cooling));
        }
        for (at, event) in cooled {
            if self.is_seen(at) {
                self.say(event);
            }
        }
    }

    /// Rare metal first, because it is the part that will not last. `second` counts from 1 since
    /// the crew arrived.
    pub(crate) fn gather(&mut self, index: usize, pile: u32, second: u32) {
        if self.room(index) == 0 {
            self.stop_or_carry_home(index, Some(pile));
            return;
        }
        let place = self
            .salvage
            .piles
            .iter()
            .position(|other| other.id == pile)
            .expect("work() checks that the pile is there");
        let faster = self
            .cracked(pile)
            .map_or(1, |cold| cold.gathered_times_faster);
        let (heat, _) = self.heat(&self.salvage.piles[place]);
        let gathers = self.crew_gathers(self.crews[index].id, heat > 0, second);
        if gathers == 0 {
            // A slow crew needs more than this second for a whole piece. Its charge can wait too.
            return;
        }
        // A charge would only widen the crack, so the crew keeps it.
        let blown_open = if self.is_vent(pile) {
            1
        } else {
            self.charge_times(index, pile, self.salvage.piles[place].rare_metal)
        };
        let room = self.room(index);
        let rate = (gathers * faster * blown_open).min(room);
        let beside_percent = self.rules.salvage.metal_beside_rare_percent;
        let found = &mut self.salvage.piles[place];
        let rare_metal = rate.min(found.rare_metal);
        // From what the pile holds before and after, so that parts of a metal add up over seconds.
        let share = |rare_metal: u32| rare_metal * beside_percent / 100;
        let beside = share(found.rare_metal) - share(found.rare_metal - rare_metal);
        let metal = (rate - rare_metal + beside)
            .min(found.metal)
            .min(room - rare_metal);
        found.rare_metal -= rare_metal;
        found.metal -= metal;
        let empty = found.rare_metal == 0 && found.metal == 0;
        self.pick_up(index, metal, rare_metal);
        self.find_lost_property(self.crews[index].id, pile);

        let crew = &self.crews[index];
        self.say(EventKind::MetalGathered {
            crew: crew.id,
            pile,
            x: crew.at.x,
            y: crew.at.y,
            metal,
            rare_metal,
        });
        if empty {
            self.salvage.piles.remove(place);
            self.weather_forgets(pile);
        }
        self.stop_or_carry_home(index, (!empty).then_some(pile));
    }

    pub(crate) fn is_hot(&self, pile: &Pile) -> bool {
        self.heat(pile).0 > 0
    }

    pub(crate) fn pile_view(&self, pile: &Pile) -> PileView {
        let salvage = &self.rules.salvage;
        let (heat, _) = self.heat(pile);
        let steps = salvage.rare_metal_per_size.len() as u32;
        let length = self.cooling_step(pile);
        let will_cool = heat > 0 && self.clock.outcome.is_none();
        let cooling = steps * length;
        let heat_percent = if heat == 0 {
            0
        } else {
            ((cooling - (self.clock.step - pile.landed_on_step)) * 100).div_ceil(cooling)
        };
        PileView {
            id: pile.id,
            x: pile.at.x,
            y: pile.at.y,
            size: pile.size,
            metal: pile.metal,
            rare_metal: pile.rare_metal,
            heat,
            heat_percent,
            cools_at_step: will_cool.then(|| pile.landed_on_step + (steps - heat + 1) * length),
            rare_metal_after_cooling: if will_cool {
                let most = most_rare_metal(pile, heat - 1, &self.rules);
                pile.rare_metal.min(most)
            } else {
                pile.rare_metal
            },
            cracked: self.cracked(pile.id).is_some(),
            dusted: self.dusted(pile.id).is_some(),
            scrap: pile.is_scrap,
            uncovered: pile.is_uncovered,
            vent: self.is_vent(pile.id),
        }
    }

    /// How many steps this pile stays at each level of heat.
    fn cooling_step(&self, pile: &Pile) -> u32 {
        let steps = self.rules.salvage.cooling_step_seconds * STEPS_PER_SECOND;
        let faster = self
            .cracked(pile.id)
            .map_or(1, |cold| cold.cools_times_faster);
        let percent = self
            .dusted(pile.id)
            .map_or(100, |dust| dust.cooling_percent);
        // No fall has two kinds of weather, so only one of them ever counts.
        steps * percent / 100 / faster
    }

    /// How many cooling steps a pile has left, and whether it dropped on this very step.
    fn heat(&self, pile: &Pile) -> (u32, bool) {
        if pile.size == 0 {
            return (0, false);
        }
        let steps = self.rules.salvage.rare_metal_per_size.len() as u32;
        let length = self.cooling_step(pile);
        let age = self.clock.step - pile.landed_on_step;
        let passed = age / length;
        let changed = age > 0 && age.is_multiple_of(length) && passed <= steps;
        (steps.saturating_sub(passed), changed)
    }

    pub(crate) fn check_saved_salvage(&self) -> Result<(), String> {
        let rules = &self.rules.salvage;
        let salvage = &self.salvage;
        // More than any rules can give, with room to gather everything again.
        let most = 2_000_000_000;
        ensure(
            salvage.metal <= most
                && salvage.rare_metal <= salvage.rare_metal_gathered
                && salvage.rare_metal_gathered <= most,
            "the amount of metal",
        )?;
        let fallen: u32 = (1..=self.clock.fall)
            .map(|fall| self.rules.pieces(self.seed, &self.region, fall).count)
            .sum();
        let (wrecks, wreck_metal) = self.wreck_piles();
        let (property, property_metal) = self.property_pile();
        let others = rules.first_piles()
            + self.most_uncovered()
            + self.most_from_vents()
            + property
            + fallen
            + self.broken_nests();
        ensure(
            // Crews can drop a load as often as they like.
            salvage.last_pile <= others.saturating_add(wrecks)
                || (self.rules.carry.is_some() && salvage.last_pile <= most),
            "the number of piles",
        )?;
        let mut last = 0;
        for pile in &salvage.piles {
            ensure(
                pile.id > last
                    && pile.id <= salvage.last_pile
                    && is_on_map(pile.at)
                    && pile.size <= self.largest_slag()
                    && pile.landed_on_step <= self.clock.step
                    && !(pile.is_scrap && pile.size > 0)
                    && !(pile.is_uncovered
                        && (pile.is_scrap || pile.size > 0 || self.most_uncovered() == 0)),
                "a pile",
            )?;
            let (metal, rare_metal) = match pile.size {
                0 if pile.is_scrap => (self.most_scrap(), 0),
                0 if pile.is_uncovered => (rules.old_pile_metal, 0),
                // `check_saved_vents` has the rest.
                0 if self.is_vent(pile.id) => (0, pile.rare_metal),
                0 => {
                    let dropped = self.largest_dropped_load();
                    let (metal, rare_metal) = self.most_in_a_nest();
                    (
                        (rules.old_pile_metal.max(dropped))
                            .max(metal)
                            .max(wreck_metal)
                            .max(property_metal),
                        dropped.max(rare_metal),
                    )
                }
                size => (size * rules.metal_per_size, rules.rare_metal_in(size, 0)),
            };
            ensure(
                pile.metal <= metal && pile.rare_metal <= rare_metal,
                "the metal in a pile",
            )?;
            last = pile.id;
        }
        Ok(())
    }

    pub(crate) fn is_pile(&self, id: u32) -> bool {
        self.salvage.piles.iter().any(|pile| pile.id == id)
    }

    /// Whether there has ever been a pile with this id. It may be gone by now.
    pub(crate) fn had_pile(&self, id: u32) -> bool {
        (1..=self.salvage.last_pile).contains(&id)
    }
}

/// The most rare metal a pile of slag can hold with this many cooling steps left.
fn most_rare_metal(pile: &Pile, heat: u32, rules: &Rules) -> u32 {
    let steps = rules.salvage.rare_metal_per_size.len() as u32;
    rules.salvage.rare_metal_in(pile.size, steps - heat)
}
