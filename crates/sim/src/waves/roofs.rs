//! Roofs over machines. Ground guns can't hit what is under one, and hardly harm the roof itself.
//! Some of those behind it stay under its cover, one behind the other, and walk no faster than it
//! can. The others walk past. Everything else works as usual. At the pad a roof drops, and is of no
//! use from then on.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Enemy, EnemyKind, WaveEvent};
use crate::point::Point;
use crate::rules::in_range;
use crate::sim::Sim;
use crate::{MAP_SIZE, STEPS_PER_SECOND};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoofRules {
    /// How far from the middle of it other enemies are under cover.
    pub reach: i32,
    /// How far apart those that stay under it keep. As many find a place as fit within `reach`.
    pub keeps_apart: i32,
    /// What a shot of a ground gun takes off the one with the roof, in percent of what it does
    /// otherwise, and at least 1.
    pub gun_damage_percent: u32,
}

impl RoofRules {
    pub(super) fn check(&self) -> Result<(), String> {
        in_range("roof reach", self.reach, 1, MAP_SIZE)?;
        in_range("roof keeps_apart", self.keeps_apart, 1, self.reach)?;
        in_range("gun_damage_percent", self.gun_damage_percent, 1, 100)
    }
}

/// An enemy with a roof, where it is now.
pub(super) struct Roof {
    walked: u32,
    at: Point,
    reach: i32,
    keeps_apart: i32,
    speed: u32,
}

impl Roof {
    fn covers(&self, at: Point) -> bool {
        at.within(self.reach, self.at)
    }

    /// How many can stay behind it under its cover.
    fn places(&self) -> usize {
        (self.reach / self.keeps_apart) as usize
    }
}

impl Sim {
    /// `None` for a kind without one, and for an enemy at the pad.
    fn roof(&self, kind: EnemyKind, at: Point) -> Option<&RoofRules> {
        let roof = self.kind(kind)?.roof.as_ref()?;
        (!self.at_pad(at)).then_some(roof)
    }

    /// An enemy came to the pad. Call this once the player was told.
    pub(super) fn reached_pad(&mut self, id: u32) {
        let kind = self.enemy(id).kind;
        if self.kind(kind).is_some_and(|rules| rules.roof.is_some()) {
            let (Point { x, y }, _) = self.enemy_there(id);
            self.tell_of_wave(WaveEvent::RoofDropped { enemy: id, x, y });
        }
    }

    /// The roofs that are up among these enemies.
    pub(super) fn roofs<'a>(&self, enemies: impl IntoIterator<Item = &'a Enemy>) -> Vec<Roof> {
        if self.rules.enemies.is_none() {
            return Vec::new();
        }
        let route = self.wave_route();
        let roof = |enemy: &Enemy| {
            let at = enemy.at(route);
            let rules = self.roof(enemy.kind, at)?;
            Some(Roof {
                walked: enemy.walked,
                at,
                reach: rules.reach,
                keeps_apart: rules.keeps_apart,
                speed: self.speed(enemy.kind),
            })
        };
        enemies.into_iter().filter_map(roof).collect()
    }

    /// Those that the roof of this enemy covers. `None` if it has none.
    pub(super) fn under_its_roof(&self, enemy: &Enemy) -> Option<impl Iterator<Item = &Enemy>> {
        let roof = self.roofs([enemy]).pop()?;
        let route = self.wave_route();
        let enemies = self.waves.iter().flat_map(|waves| &waves.enemies);
        Some(enemies.filter(move |other| {
            let at = other.at(route);
            self.roof(other.kind, at).is_none() && roof.covers(at)
        }))
    }

    /// Whether ground guns can't hit this enemy because of a roof. Never true for one that has a
    /// roof up itself.
    pub(super) fn is_covered(&self, kind: EnemyKind, at: Point, roofs: &[Roof]) -> bool {
        self.roof(kind, at).is_none() && roofs.iter().any(|roof| roof.covers(at))
    }

    /// How far those that stay under a roof walk in this step, by id. Those that set off first have
    /// the first choice of a place, so nobody loses one to somebody who walks past. One that finds
    /// none at a roof may find one at the next. They fill the cover from the front, and never stand
    /// still, so they get past a roof that is held up.
    pub(super) fn paces<'a>(
        &self,
        enemies: impl IntoIterator<Item = &'a Enemy> + Clone,
    ) -> BTreeMap<u32, u32> {
        let mut roofs = self.roofs(enemies.clone());
        if roofs.is_empty() {
            return BTreeMap::new();
        }
        // The one furthest back is the first that somebody behind it meets.
        roofs.sort_by_key(|roof| roof.walked);
        let mut under: Vec<Vec<&Enemy>> = roofs.iter().map(|_| Vec::new()).collect();
        // They are in the order in which they set off.
        for enemy in enemies {
            let place = roofs.iter().zip(&mut under).find(|(roof, under)| {
                enemy.walked < roof.walked
                    && self.speed(enemy.kind) > roof.speed
                    && roof.walked - enemy.walked <= roof.reach as u32 * STEPS_PER_SECOND
                    && under.len() < roof.places()
            });
            if let Some((_, under)) = place {
                under.push(enemy);
            }
        }
        let mut paces = BTreeMap::new();
        for (roof, mut under) in roofs.iter().zip(under) {
            // From the front. The sort keeps the order of those that are level.
            under.sort_by_key(|enemy| std::cmp::Reverse(enemy.walked));
            let gap = roof.keeps_apart as u32 * STEPS_PER_SECOND;
            let mut ahead = roof.walked;
            for enemy in under {
                let room = (ahead + roof.speed).saturating_sub(gap + enemy.walked);
                let pace = room.clamp(roof.speed, self.speed(enemy.kind));
                paces.insert(enemy.id, pace);
                ahead = enemy.walked;
            }
        }
        paces
    }

    /// How far this enemy walks in this step. A step off a wall is never a short one, or the wall
    /// would still be in its way.
    pub(super) fn pace_of(&self, enemy: &Enemy, paces: &BTreeMap<u32, u32>) -> u32 {
        let pace = paces.get(&enemy.id).filter(|_| enemy.on_wall_steps == 0);
        pace.copied().unwrap_or_else(|| self.speed(enemy.kind))
    }

    /// What a ground gun at this place shoots at: the nearest enemy in reach that no roof covers,
    /// or else the nearest with a roof.
    pub(crate) fn enemy_for_gun(&self, from: Point, reach: i32) -> Option<u32> {
        let roofs = self.roofs(self.waves.iter().flat_map(|waves| &waves.enemies));
        if roofs.is_empty() {
            return self.nearest_enemy(from, reach);
        }
        let enemies = self.enemies_at().into_iter();
        let near = enemies.filter_map(|(id, at)| {
            let kind = self.enemy(id).kind;
            let can_hit = from.within(reach, at) && !self.is_covered(kind, at, &roofs);
            can_hit.then(|| (self.roof(kind, at).is_some(), from.distance(at), id))
        });
        near.min().map(|(_, _, id)| id)
    }

    /// What a shot of a ground gun does to this enemy, if it bounces off a roof.
    pub(crate) fn bounced_damage(&self, enemy: u32, damage: u32) -> Option<u32> {
        let roof = self.roof(self.enemy(enemy).kind, self.enemy_there(enemy).0)?;
        Some((damage * roof.gun_damage_percent / 100).max(1))
    }
}
