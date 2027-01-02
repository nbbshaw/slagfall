//! Mines that crews bury on the way of an announced wave.
//!
//! The first enemy to reach one sets it off, and so does slag that lands near it. Either way it
//! hurts the nearest few enemies in its blast and nothing else, not even another mine. It stays until then,
//! also once its wave is over.

mod messages;
mod rules;

use serde::{Deserialize, Serialize};

pub use messages::{MineEvent, MineOrder, MineView, MinesView};
pub use rules::MineRules;

use crate::crews::{Crew, Task};
use crate::falls::Zone;
use crate::paths::tile_of;
use crate::point::Point;
use crate::save::{ensure, is_on_map};
use crate::sim::{Sim, on_map};
use crate::waves::By;
use crate::{EventKind, FinishedReason, RefusedReason, Rules};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 1;

/// `None` in [`Sim`] while the feature is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Mines {
    /// Those that lie ready, by id.
    laid: Vec<Mine>,
    last_id: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Mine {
    id: u32,
    at: Point,
}

/// What set a mine off.
#[derive(Clone, Copy)]
enum SetOffBy {
    Enemy(u32),
    Slag(u32),
}

impl Mines {
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        rules.mines.as_ref().map(|_| Self::default())
    }
}

/// The orders, and the work of crews.
impl Sim {
    pub(crate) fn order_mine(&mut self, order: MineOrder) -> Result<(), RefusedReason> {
        let Some(mines) = &self.mines else {
            return Err(RefusedReason::SwitchedOff);
        };
        match order {
            MineOrder::LayMine { crew, x, y } => {
                let at = self.place_for_mine(crew, on_map(x, y)?)?;
                self.order_crew(crew, Task::LayMine, at)
            }
            MineOrder::DigUpMine { crew, mine } => {
                let found = mines.laid.iter().find(|other| other.id == mine);
                let at = found.ok_or(RefusedReason::NoSuchMine)?.at;
                self.order_crew(crew, Task::DigUpMine { mine }, at)
            }
        }
    }

    /// Where on the way of a wave this crew would bury a mine.
    fn place_for_mine(&self, crew: u32, near: Point) -> Result<Point, RefusedReason> {
        let rules = self.rules.mines.as_ref();
        let rules = rules.ok_or(RefusedReason::SwitchedOff)?;
        let at = self.nearest_on_announced_way(near);
        let at = at.ok_or(RefusedReason::NoWaveAnnounced)?;
        // Crews that are on their way to bury one count as if they had.
        let others = || self.crews_laying().filter(|other| other.id != crew);
        let soon = others().count() as u32;
        let taken = self.laid().map(|mine| mine.at);
        let mut taken = taken.chain(others().map(|other| other.target));
        if !near.within(rules.path_reach, at) {
            Err(RefusedReason::NotOnTheWay)
        } else if at.within(self.rules.pad.radius, self.pad.at) {
            // Enemies stop before they get there.
            Err(RefusedReason::TooCloseToPad)
        } else if taken.any(|other| tile_of(other) == tile_of(at)) {
            Err(RefusedReason::TileTaken)
        } else if self.laid().count() as u32 + soon >= rules.most {
            Err(RefusedReason::TooManyMines)
        } else if self.sees_enemy_within(rules.blast_radius, at) {
            Err(RefusedReason::EnemyNear)
        } else if self.salvage.metal < rules.metal * (soon + 1) {
            Err(RefusedReason::NotEnoughMetal)
        } else if self.has_goods_for(rules, soon + 1) {
            Ok(at)
        } else {
            Err(RefusedReason::NotEnoughGoods)
        }
    }

    fn has_goods_for(&self, rules: &MineRules, mines: u32) -> bool {
        // Mines that cost no goods may be on while chains are off.
        rules.goods_each == 0 || self.goods_at_pad(&rules.goods) >= rules.goods_each * mines
    }

    fn laid(&self) -> impl Iterator<Item = &Mine> {
        self.mines.iter().flat_map(|mines| &mines.laid)
    }

    fn crews_laying(&self) -> impl Iterator<Item = &Crew> {
        self.crews.iter().filter(|crew| crew.task == Task::LayMine)
    }

    /// One second of work by a crew. It pays as it is done, so one that is called away has lost
    /// nothing but time.
    pub(crate) fn lay_mine(&mut self, index: usize, seconds: u32) {
        let Some(rules) = self.rules.mines.clone() else {
            return;
        };
        let Crew { id: crew, at, .. } = self.crews[index];
        // Otherwise a crew could bury one after another under enemies that a wall holds up.
        if self.sees_enemy_within(rules.blast_radius, at) {
            self.finish(index, FinishedReason::EnemyNear);
            return;
        }
        if self.salvage.metal < rules.metal {
            self.finish(index, FinishedReason::NoMetal);
            return;
        }
        if !self.has_goods_for(&rules, 1) {
            self.finish(index, FinishedReason::NoGoods);
            return;
        }
        if seconds < rules.bury_seconds {
            return;
        }
        self.salvage.metal -= rules.metal;
        if rules.goods_each > 0 {
            self.take_goods(None, &rules.goods, rules.goods_each);
        }
        let Some(mines) = &mut self.mines else {
            return;
        };
        mines.last_id += 1;
        let mine = mines.last_id;
        mines.laid.push(Mine { id: mine, at });
        let ready = mines.laid.len() as u32;
        self.say(EventKind::Mines(MineEvent::MineLaid {
            mine,
            crew,
            x: at.x,
            y: at.y,
            metal: rules.metal,
            count: rules.goods_each,
            ready,
        }));
        self.finish(index, FinishedReason::MineLaid);
    }

    /// The same for digging one up, which gives back what it took.
    pub(crate) fn dig_up_mine(&mut self, index: usize, id: u32, seconds: u32) {
        let Some(rules) = self.rules.mines.clone() else {
            return;
        };
        if seconds < rules.bury_seconds {
            return;
        }
        let Point { x, y } = self.remove_mine(id).at;
        self.salvage.metal += rules.metal;
        let count = if rules.goods_each > 0 {
            self.bring_goods(&rules.goods, rules.goods_each)
        } else {
            0
        };
        self.say(EventKind::Mines(MineEvent::MineDugUp {
            mine: id,
            crew: self.crews[index].id,
            x,
            y,
            metal: rules.metal,
            count,
        }));
        self.finish(index, FinishedReason::MineDugUp);
        self.end_tasks(Task::DigUpMine { mine: id }, FinishedReason::MineGone);
    }

    fn remove_mine(&mut self, id: u32) -> Mine {
        let mines = self.mines.as_mut().expect("there is a mine");
        let index = mines.laid.iter().position(|mine| mine.id == id);
        mines
            .laid
            .remove(index.expect("once it is gone, nobody works on it"))
    }
}

/// How they go off.
impl Sim {
    /// Every mine that an enemy has come to goes off, oldest first. If one wrecks all that are near
    /// the next, that one stays.
    pub(crate) fn enemies_set_off_mines(&mut self) {
        let Some(rules) = &self.rules.mines else {
            return;
        };
        let trigger = rules.trigger_distance;
        let laid: Vec<Mine> = self.laid().copied().collect();
        for mine in laid {
            if let Some(enemy) = self.nearest_to_come_by(mine.at, trigger) {
                self.set_off(mine, SetOffBy::Enemy(enemy));
            }
        }
    }

    fn mines_under(&self, zone: &Zone) -> Vec<Mine> {
        let Some(rules) = &self.rules.mines else {
            return Vec::new();
        };
        let near = |mine: &&Mine| mine.at.within(rules.slag_reach, zone.lands_at);
        self.laid().filter(near).copied().collect()
    }

    /// Whether the player learns from a mine where this slag came down.
    pub(crate) fn hits_a_mine(&self, zone: &Zone) -> bool {
        !self.mines_under(zone).is_empty()
    }

    pub(crate) fn slag_sets_off_mines(&mut self, zone: &Zone) {
        for mine in self.mines_under(zone) {
            self.set_off(mine, SetOffBy::Slag(zone.id));
        }
    }

    fn set_off(&mut self, mine: Mine, by: SetOffBy) {
        let Some(rules) = &self.rules.mines else {
            return;
        };
        let (radius, damage, most) = (rules.blast_radius, rules.damage, rules.hurts_most);
        let Mine { id, at } = self.remove_mine(mine.id);
        let (enemy, zone) = match by {
            SetOffBy::Enemy(enemy) => (Some(enemy), None),
            SetOffBy::Slag(zone) => (None, Some(zone)),
        };
        // The blast lights up what it hits.
        let hit = self.show_nearest_enemies(most, radius, at);
        self.say(EventKind::Mines(MineEvent::MineSetOff {
            mine: id,
            enemy,
            zone,
            x: at.x,
            y: at.y,
        }));
        self.end_tasks(Task::DigUpMine { mine: id }, FinishedReason::MineGone);
        for enemy in hit {
            self.hurt_enemy(enemy, damage, By::Mine(id));
        }
    }
}

/// The snapshot and saves.
impl Sim {
    pub(crate) fn mines_view(&self) -> Option<MinesView> {
        let rules = self.rules.mines.as_ref()?;
        let view = |mine: &Mine| MineView {
            id: mine.id,
            x: mine.at.x,
            y: mine.at.y,
        };
        Some(MinesView {
            laid: self.laid().map(view).collect(),
            most: rules.most,
            metal: rules.metal,
            goods: rules.goods.clone(),
            goods_each: rules.goods_each,
            bury_seconds: rules.bury_seconds,
            damage: rules.damage,
            hurts_most: rules.hurts_most,
            blast_radius: rules.blast_radius,
            slag_reach: rules.slag_reach,
            path_reach: rules.path_reach,
        })
    }

    pub(crate) fn has_mine_at(&self, id: u32, at: Point) -> bool {
        self.laid().any(|mine| mine.id == id && mine.at == at)
    }

    /// Call this after the crews have been checked.
    pub(crate) fn check_saved_mines(&self) -> Result<(), String> {
        let (rules, mines) = match (&self.rules.mines, &self.mines) {
            (None, None) => return Ok(()),
            (Some(rules), Some(mines)) => (rules, mines),
            _ => return Err("mines are both on and off".into()),
        };
        let places = mines.laid.iter().map(|mine| mine.at);
        let places: Vec<Point> = places
            .chain(self.crews_laying().map(|crew| crew.target))
            .collect();
        let is_apart = |(index, at): (usize, &Point)| {
            let mut before = places[..index].iter();
            before.all(|other| tile_of(*other) != tile_of(*at))
        };
        let ids = mines.laid.iter().map(|mine| mine.id);
        ensure(
            ids.clone().is_sorted_by(|first, second| first < second)
                && ids.clone().all(|id| (1..=mines.last_id).contains(&id))
                // So that it can still count on.
                && mines.last_id < u32::MAX / 2
                && places.len() <= rules.most as usize
                && places.iter().all(|at| is_on_map(*at))
                && places.iter().enumerate().all(is_apart),
            "the mines",
        )
    }
}
