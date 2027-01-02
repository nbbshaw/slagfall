//! Roofs over machines. Ground guns can't hit what is under one, and hardly harm the roof itself.
//! Those behind it under its cover walk no faster than it can. Everything else works as usual.
//! At the pad a roof drops, and is of no use from then on.

use serde::{Deserialize, Serialize};

use super::{Enemy, EnemyKind, WaveEvent};
use crate::MAP_SIZE;
use crate::point::Point;
use crate::rules::in_range;
use crate::sim::Sim;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoofRules {
    /// How far from the middle of it other enemies are under cover.
    pub reach: i32,
    /// What a shot of a ground gun takes off the one with the roof, in percent of what it does
    /// otherwise, and at least 1.
    pub gun_damage_percent: u32,
}

impl RoofRules {
    pub(super) fn check(&self) -> Result<(), String> {
        in_range("roof reach", self.reach, 1, MAP_SIZE)?;
        in_range("gun_damage_percent", self.gun_damage_percent, 1, 100)
    }
}

/// An enemy with a roof, where it is now.
pub(super) struct Roof {
    walked: u32,
    at: Point,
    reach: i32,
    speed: u32,
}

impl Roof {
    fn covers(&self, at: Point) -> bool {
        at.within(self.reach, self.at)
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

    pub(super) fn roofs(&self) -> Vec<Roof> {
        let enemies = self.waves.iter().flat_map(|waves| &waves.enemies);
        self.roofs_of(enemies)
    }

    pub(super) fn roofs_of<'a>(&self, enemies: impl IntoIterator<Item = &'a Enemy>) -> Vec<Roof> {
        if self.rules.enemies.is_none() {
            return Vec::new();
        }
        let route = self.wave_route();
        let roof = |enemy: &Enemy| {
            let at = enemy.at(route);
            Some(Roof {
                walked: enemy.walked,
                at,
                reach: self.roof(enemy.kind, at)?.reach,
                speed: self.numbers(enemy.kind)?.speed_per_second,
            })
        };
        enemies.into_iter().filter_map(roof).collect()
    }

    /// Whether ground guns can't hit this enemy because of a roof. Never true for one that has a
    /// roof up itself.
    pub(super) fn is_covered(&self, kind: EnemyKind, at: Point, roofs: &[Roof]) -> bool {
        self.roof(kind, at).is_none() && roofs.iter().any(|roof| roof.covers(at))
    }

    /// How fast this enemy walks now. One that is ahead of a roof never waits for it, and a roof
    /// that is held up holds up nobody else.
    pub(super) fn speed_under(&self, enemy: &Enemy, at: Point, roofs: &[Roof]) -> u32 {
        let own = self.speed(enemy.kind);
        let behind = (roofs.iter()).filter(|roof| enemy.walked < roof.walked && roof.covers(at));
        behind.map(|roof| roof.speed).fold(own, u32::min)
    }

    /// What a ground gun at this place shoots at: the nearest enemy in reach that no roof covers,
    /// or else the nearest with a roof.
    pub(crate) fn enemy_for_gun(&self, from: Point, reach: i32) -> Option<u32> {
        let roofs = self.roofs();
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
