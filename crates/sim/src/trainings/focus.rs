//! Focus fire: the player marks one enemy. Ground guns shoot at it before any other, and reach it
//! from further away. It moves nothing, and no gun stops shooting for it.

use super::{FocusRules, FocusView, Training, TrainingEvent};
use crate::RefusedReason;
use crate::point::Point;
use crate::save::ensure;
use crate::sim::Sim;

impl Sim {
    pub(super) fn mark_enemy(&mut self, enemy: Option<u32>) -> Result<(), RefusedReason> {
        if self.trainings.is_none() {
            return Err(RefusedReason::SwitchedOff);
        }
        if !self.has_taken(Training::FocusFire) {
            return Err(RefusedReason::NotTrained);
        }
        let before = self.marked_enemy();
        let Some(enemy) = enemy else {
            self.end_mark(before.ok_or(RefusedReason::NothingMarked)?);
            return Ok(());
        };
        if !self.is_enemy_shown(enemy) {
            return Err(RefusedReason::NoSuchEnemy);
        }
        if let Some(before) = before.filter(|&before| before != enemy) {
            self.end_mark(before);
        }
        if let Some(all) = &mut self.trainings {
            all.marked = Some(enemy);
        }
        let (Point { x, y }, _) = self.enemy_there(enemy);
        let guns = self.guns_on_marked();
        self.tell_training(TrainingEvent::EnemyMarked { enemy, x, y, guns });
        Ok(())
    }

    pub(crate) fn marked_enemy(&self) -> Option<u32> {
        self.trainings.as_ref()?.marked
    }

    fn focus_rules(&self) -> Option<&FocusRules> {
        self.rules.trainings.as_ref()?.focus_fire.as_ref()
    }

    /// From how far a gun that usually has this reach hits the marked enemy.
    pub(crate) fn reach_to_marked(&self, usual: i32) -> i32 {
        let percent = self.focus_rules().map_or(100, |rules| rules.reach_percent);
        (i64::from(usual) * i64::from(percent) / 100) as i32
    }

    /// The guns that can hit the marked enemy now.
    fn guns_on_marked(&self) -> Vec<u32> {
        let Some(marked) = self.marked_enemy() else {
            return Vec::new();
        };
        let mut guns = self.gun_ids();
        guns.retain(|&gun| self.target_of(gun) == Some(marked));
        guns
    }

    /// Call this once the player sees this enemy no more, or as it goes.
    pub(crate) fn end_mark(&mut self, enemy: u32) {
        let all = self.trainings.as_mut();
        let marked = all.and_then(|all| all.marked.take_if(|marked| *marked == enemy));
        if marked.is_some() {
            self.tell_training(TrainingEvent::MarkEnded { enemy });
        }
    }

    pub(super) fn focus_view(&self) -> Option<FocusView> {
        let rules = self.focus_rules()?;
        self.has_taken(Training::FocusFire).then(|| FocusView {
            marked: self.marked_enemy(),
            guns: self.guns_on_marked(),
            reach_percent: rules.reach_percent,
        })
    }

    pub(super) fn check_saved_mark(&self, marked: Option<u32>) -> Result<(), String> {
        let fits = |id| self.has_taken(Training::FocusFire) && self.is_enemy_shown(id);
        ensure(marked.is_none_or(fits), "the marked enemy")
    }
}
