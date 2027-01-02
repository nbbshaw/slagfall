//! Mortars throw shells over walls and hills at enemies that stand close together.
//!
//! A mortar is a building that a crew sets up, packs and moves like a gun, so that part is in
//! `guns/`. It takes goods for every shell from a small store of its own, which a belt fills, or
//! from a storehouse nearby. Its place in the flows is in `chains/magazines.rs`. Without goods it
//! is silent, and it can't aim at what is near.
//! Shells hurt enemies only.

mod messages;
mod rules;

use serde::{Deserialize, Serialize};

pub use messages::{MortarEvent, MortarKindView, MortarView, MortarsView, ShellView};
pub use rules::MortarRules;

use crate::point::Point;
use crate::save::{ensure, is_on_map};
use crate::sim::Sim;
use crate::waves::By;
use crate::{EventKind, Rules, STEPS_PER_SECOND};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 1;

/// `None` in [`Sim`] while the feature is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Mortars {
    /// One for each building that is a mortar, oldest first.
    mortars: Vec<Mortar>,
    /// Those in the air, the next to land first.
    shells: Vec<Shell>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Mortar {
    building: u32,
    /// How many seconds of setting up are done. Packing it up takes them off again.
    set_up: u32,
    /// The player's setting.
    powder_on: bool,
    /// Before this step it does not shoot again.
    loaded_on_step: u32,
    /// Whether the player was told that it has no powder, since its last shot in this wave.
    told_empty: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Shell {
    building: u32,
    at: Point,
    lands_on_step: u32,
}

impl Mortars {
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        rules.mortars.as_ref().map(|_| Self::default())
    }
}

impl MortarRules {
    fn flight_steps(&self) -> u32 {
        self.flight_seconds * STEPS_PER_SECOND
    }

    fn reload_steps(&self) -> u32 {
        self.shot_every_seconds * STEPS_PER_SECOND
    }
}

impl Sim {
    /// `None` for a building that is no mortar.
    fn mortar(&self, building: u32) -> Option<&Mortar> {
        let mut mortars = self.mortars.iter().flat_map(|all| &all.mortars);
        mortars.find(|mortar| mortar.building == building)
    }

    fn mortar_mut(&mut self, building: u32) -> Option<&mut Mortar> {
        let mut mortars = self.mortars.iter_mut().flat_map(|all| &mut all.mortars);
        mortars.find(|mortar| mortar.building == building)
    }

    fn is_mortar(&self, building: u32) -> bool {
        let rules = self.rules.mortars.as_ref();
        let kind = self.kind_of_building(building).ok();
        rules.is_some_and(|rules| kind == Some(&rules.building))
    }

    pub(crate) fn mortar_placed(&mut self, building: u32) {
        let is_mortar = self.is_mortar(building);
        if let Some(all) = &mut self.mortars
            && is_mortar
        {
            all.mortars.push(Mortar {
                building,
                set_up: 0,
                powder_on: true,
                loaded_on_step: 0,
                told_empty: false,
            });
        }
    }

    /// Call this once the building is gone. Shells in the air still land.
    pub(crate) fn mortar_removed(&mut self, building: u32) {
        if let Some(all) = &mut self.mortars {
            all.mortars.retain(|mortar| mortar.building != building);
        }
    }

    /// The goods it keeps, and how much of them fits inside. `None` if it is no mortar.
    pub(crate) fn mortar_magazine(&self, building: u32) -> Option<(&str, u32)> {
        let rules = self.rules.mortars.as_ref()?;
        self.is_mortar(building)
            .then_some((rules.goods.as_str(), rules.holds))
    }

    /// How much of these goods still fits in the mortars that may take any. `None` while mortars are
    /// off.
    pub(crate) fn room_in_mortars(&self, goods: &str) -> Option<u32> {
        let rules = self.rules.mortars.as_ref()?;
        let mortars = self.mortars.iter().flat_map(|all| &all.mortars);
        let taking = mortars.filter(|mortar| mortar.powder_on && rules.goods == goods);
        let room = |mortar: &Mortar| {
            let inside = self.goods_in_magazine(mortar.building, goods);
            rules.holds.saturating_sub(inside)
        };
        Some(taking.map(room).sum())
    }

    /// Whether the player lets it take goods. True for every other building.
    pub(crate) fn mortar_takes_goods(&self, building: u32) -> bool {
        self.mortar(building).is_none_or(|mortar| mortar.powder_on)
    }

    /// How many seconds of setting up this mortar are done, and how many it takes.
    pub(crate) fn mortar_set_up(&self, building: u32) -> Option<(u32, u32)> {
        let rules = self.rules.mortars.as_ref()?;
        Some((self.mortar(building)?.set_up, rules.setup_seconds))
    }

    pub(crate) fn change_mortar_set_up(&mut self, building: u32, to: u32) {
        if let Some(mortar) = self.mortar_mut(building) {
            mortar.set_up = to;
        }
    }

    /// Whether this is a mortar, whose setting is then changed.
    pub(crate) fn set_mortar_powder(&mut self, building: u32, on: bool) -> bool {
        let Some(mortar) = self.mortar_mut(building) else {
            return false;
        };
        mortar.powder_on = on;
        self.work_changed(building);
        true
    }

    /// Call this as a wave starts. One without powder says so again.
    pub(crate) fn mortars_meet_wave(&mut self) {
        for mortar in self.mortars.iter_mut().flat_map(|all| &mut all.mortars) {
            mortar.told_empty = false;
        }
    }

    /// Everything mortars do in a step. After the enemies have moved, so that one that walks on
    /// is where the shell was aimed.
    pub(crate) fn mortars_act(&mut self) {
        self.land_shells();
        if !self.has_wave_here() || !self.clock.step.is_multiple_of(STEPS_PER_SECOND) {
            return;
        }
        let mortars = self.mortars.iter().flat_map(|all| &all.mortars);
        let ids: Vec<u32> = mortars.map(|mortar| mortar.building).collect();
        for building in ids {
            self.fire_mortar(building);
        }
    }

    fn land_shells(&mut self) {
        let step = self.clock.step;
        let Some(all) = &mut self.mortars else {
            return;
        };
        let in_air = all
            .shells
            .iter()
            .position(|shell| shell.lands_on_step > step);
        let landed: Vec<Shell> = all
            .shells
            .drain(..in_air.unwrap_or(all.shells.len()))
            .collect();
        for Shell { building, at, .. } in landed {
            let Some(MortarRules {
                damage,
                blast_radius,
                ..
            }) = self.rules.mortars
            else {
                return;
            };
            let Point { x, y } = at;
            self.say(EventKind::Mortars(MortarEvent::ShellLanded {
                building,
                x,
                y,
            }));
            for enemy in self.enemies_within(blast_radius, at) {
                self.hurt_enemy(enemy, damage, By::Building(building));
            }
        }
    }

    fn fire_mortar(&mut self, building: u32) {
        let (Some(rules), Some(mortar)) = (&self.rules.mortars, self.mortar(building)) else {
            return;
        };
        let step = self.clock.step;
        if mortar.set_up < rules.setup_seconds
            || !mortar.powder_on
            || mortar.loaded_on_step > step
            || !self.is_in_use(building)
        {
            return;
        }
        let Ok(from) = self.building_middle(building) else {
            return;
        };
        let Some(target) = self.aim_mortar(rules, from) else {
            return;
        };
        let was_told = mortar.told_empty;
        let (goods, count) = (rules.goods.clone(), rules.goods_each);
        let lands_on_step = step + rules.flight_steps();
        let loaded_on_step = step + rules.reload_steps();
        let Point { x, y } = from;
        // All from one place, and its own store first.
        let storehouse = if self.goods_in_magazine(building, &goods) < count {
            self.shelves(&goods).take_near(from, count)
        } else {
            None
        };
        if !self.take_goods(storehouse.or(Some(building)), &goods, count) {
            if let Some(mortar) = self.mortar_mut(building) {
                mortar.told_empty = true;
            }
            if !was_told {
                self.say(EventKind::Mortars(MortarEvent::MortarEmpty {
                    building,
                    x,
                    y,
                }));
            }
            return;
        }
        if let Some(mortar) = self.mortar_mut(building) {
            mortar.loaded_on_step = loaded_on_step;
            mortar.told_empty = false;
        }
        if let Some(all) = &mut self.mortars {
            all.shells.push(Shell {
                building,
                at: target,
                lands_on_step,
            });
        }
        self.say(EventKind::Mortars(MortarEvent::MortarFired {
            building,
            x,
            y,
            target_x: target.x,
            target_y: target.y,
            lands_at_step: lands_on_step,
            count,
            storehouse,
        }));
    }

    /// Where a shell shot now would hit the most enemies: where one of them will be, or halfway
    /// between two, if that hits more. Of equally good places, the one nearest to the pad. It counts only enemies that the player sees, so it gives no hidden one away.
    fn aim_mortar(&self, rules: &MortarRules, from: Point) -> Option<Point> {
        let enemies = self.seen_enemies_after(rules.flight_steps());
        let can_hit = |at: &Point| {
            from.within(rules.reach, *at)
                && from.squared_distance(*at) >= i64::from(rules.nearest).pow(2)
        };
        let at_one = enemies.iter().map(|&at| (false, at));
        let pairs = enemies.iter().enumerate();
        let pairs = pairs.flat_map(|(index, a)| enemies[..index].iter().map(move |b| (a, b)));
        let between = pairs
            .filter(|(a, b)| a.within(2 * rules.blast_radius, **b))
            .map(|(a, b)| Point {
                x: (a.x + b.x) / 2,
                y: (a.y + b.y) / 2,
            })
            .map(|at| (true, at));
        let places = at_one.chain(between).filter(|(_, at)| can_hit(at));
        let best = places.min_by_key(|(is_between, place)| {
            let hit = enemies
                .iter()
                .filter(|at| place.within(rules.blast_radius, **at));
            let hits = hit.count();
            (
                std::cmp::Reverse(hits),
                *is_between,
                self.pad.at.squared_distance(*place),
            )
        });
        best.map(|(_, at)| at)
    }

    pub(crate) fn mortar_kind_view(&self, name: &str) -> Option<MortarKindView> {
        let rules = self.rules.mortars.as_ref()?;
        (rules.building.name == name).then(|| MortarKindView {
            setup_seconds: rules.setup_seconds,
            nearest: rules.nearest,
            reach: rules.reach,
            shot_every_seconds: rules.shot_every_seconds,
            flight_seconds: rules.flight_seconds,
            damage: rules.damage,
            blast_radius: rules.blast_radius,
            goods: rules.goods.clone(),
            goods_each: rules.goods_each,
            holds: rules.holds,
        })
    }

    pub(crate) fn mortar_view(&self, building: u32) -> Option<MortarView> {
        let (rules, mortar) = (self.rules.mortars.as_ref()?, self.mortar(building)?);
        let powder = self.goods_in_magazine(building, &rules.goods);
        let in_reach = || {
            let from = self.building_middle(building).ok();
            from.is_some_and(|from| {
                let mut shelves = self.shelves(&rules.goods);
                shelves.take_near(from, rules.goods_each).is_some()
            })
        };
        Some(MortarView {
            setup_steps_left: (rules.setup_seconds - mortar.set_up) * STEPS_PER_SECOND,
            carried_by: self.carrier_of(building),
            powder_on: mortar.powder_on,
            powder,
            has_powder: powder >= rules.goods_each || in_reach(),
            loaded_at_step: mortar.loaded_on_step,
        })
    }

    pub(crate) fn mortars_view(&self) -> Option<MortarsView> {
        let (rules, all) = (self.rules.mortars.as_ref()?, self.mortars.as_ref()?);
        let view = |shell: &Shell| ShellView {
            building: shell.building,
            x: shell.at.x,
            y: shell.at.y,
            lands_at_step: shell.lands_on_step,
            blast_radius: rules.blast_radius,
        };
        Some(MortarsView {
            shells: all.shells.iter().map(view).collect(),
        })
    }

    /// Call this after the buildings have been checked, and before the crews.
    pub(crate) fn check_saved_mortars(&self) -> Result<(), String> {
        let (rules, all) = match (&self.rules.mortars, &self.mortars) {
            (None, None) => return Ok(()),
            (Some(rules), Some(all)) => (rules, all),
            _ => return ensure(false, "mortars are both on and off"),
        };
        let placed = self.building_ids().filter(|id| self.is_mortar(*id));
        ensure(
            all.mortars.iter().map(|mortar| mortar.building).eq(placed),
            "which buildings are mortars",
        )?;
        let step = self.clock.step;
        ensure(
            all.mortars.iter().all(|mortar| {
                mortar.set_up <= rules.setup_seconds
                    && mortar.loaded_on_step <= step + rules.reload_steps()
            }),
            "a mortar",
        )?;
        // A lost run ends before the shells of its last step land.
        let next = step + u32::from(self.clock.outcome.is_none());
        ensure(
            all.shells.is_sorted_by_key(|shell| shell.lands_on_step)
                && all.shells.iter().all(|shell| {
                    (next..=step + rules.flight_steps()).contains(&shell.lands_on_step)
                        && is_on_map(shell.at)
                }),
            "a shell in the air",
        )
    }
}
