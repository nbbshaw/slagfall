//! Crews with nothing to do that go to fight enemies at the pad by themselves.

use super::{WaveEvent, Waves};
use crate::crews::{Crew, Task};
use crate::point::Point;
use crate::save::ensure;
use crate::sim::Sim;
use crate::{Food, Phase};

impl Sim {
    /// Whether crews go by themselves now. In a warning or a fall, whether one hides or fights is
    /// the player's choice alone.
    fn crews_defend_now(&self) -> bool {
        (self.rules.waves.as_ref()).is_some_and(|rules| rules.idle_crews_defend)
            && matches!(self.clock.phase, Phase::Calm | Phase::Salvage)
            && self.enemies_at().iter().any(|&(_, at)| self.at_pad(at))
    }

    /// Of two equally near, the one that appeared first.
    fn nearest_enemy_at_pad(&self, from: Point) -> Option<(u32, Point)> {
        let at_pad = self.enemies_at().into_iter();
        at_pad
            .filter(|&(_, at)| self.at_pad(at))
            .min_by_key(|&(id, at)| (from.distance(at), id))
    }

    /// Sends each crew at the pad that has nothing to do to the nearest enemy there, and stops
    /// those on their way once they can fight or nobody is left to fight.
    pub(super) fn idle_crews_defend(&mut self) {
        if !self.crews_defend_now() {
            self.crews_stop_defending();
            return;
        }
        let Some(reach) = self.rules.waves.as_ref().map(|rules| rules.marcher.reach) else {
            return;
        };
        let near_pad = self.rules.pad.radius + reach;
        for index in 0..self.crews.len() {
            let crew = &self.crews[index];
            let (id, at) = (crew.id, crew.at);
            let fights = self.nearest_enemy(at, reach).is_some();
            if crew.task == Task::Defend {
                if fights {
                    self.stop_defending(index);
                }
                continue;
            }
            let is_free = crew.health > 0 && (crew.task == Task::Idle || crew.is_sheltered());
            if !is_free
                || crew.task == Task::Idle && fights
                || !at.within(near_pad, self.pad.at)
                || self.was_told_to_stay(id)
                || self.food(id) == Food::Resting
            {
                continue;
            }
            let Some((enemy, to)) = self.nearest_enemy_at_pad(at) else {
                return;
            };
            if self.send_crew(index, Task::Defend, to) {
                let Point { x, y } = to;
                self.tell_of_wave(WaveEvent::CrewDefends {
                    crew: id,
                    enemy,
                    x,
                    y,
                });
            }
        }
    }

    /// Those on their way stand still and have nothing to do again.
    pub(super) fn crews_stop_defending(&mut self) {
        for index in 0..self.crews.len() {
            if self.crews[index].task == Task::Defend {
                self.stop_defending(index);
            }
        }
    }

    /// As a warning begins. What the player said counts until then, or until the wave is gone.
    pub(crate) fn end_defence(&mut self) {
        self.crews_stop_defending();
        if let Some(wave) = self.waves.as_mut().and_then(|waves| waves.here.as_mut()) {
            wave.told_to_stay.clear();
        }
    }

    fn stop_defending(&mut self, index: usize) {
        let crew = &mut self.crews[index];
        crew.target = crew.at;
        self.arrivals();
    }

    fn was_told_to_stay(&self, crew: u32) -> bool {
        let wave = self.waves.as_ref().and_then(|waves| waves.here.as_ref());
        wave.is_some_and(|wave| wave.told_to_stay.contains(&crew))
    }

    /// A crew that the player sends somewhere or to the shelter while enemies are at the pad
    /// stays there while the wave is here. One that gets work is free again after it.
    pub(crate) fn note_order_in_attack(&mut self, crew: u32, task: Task) {
        let stays = matches!(task, Task::Move | Task::Shelter) && self.crews_defend_now();
        if let Some(wave) = self.waves.as_mut().and_then(|waves| waves.here.as_mut()) {
            wave.told_to_stay.retain(|&other| other != crew);
            if stays {
                wave.told_to_stay.push(crew);
                wave.told_to_stay.sort_unstable();
            }
        }
    }

    pub(super) fn check_saved_defence(&self, waves: &Waves) -> Result<(), String> {
        let told = (waves.here.as_ref()).map_or(&[][..], |wave| &wave.told_to_stay);
        let defends = |crew: &Crew| crew.task == Task::Defend;
        let on = (self.rules.waves.as_ref()).is_some_and(|rules| rules.idle_crews_defend);
        let can_be = on && matches!(self.clock.phase, Phase::Calm | Phase::Salvage);
        ensure(
            told.is_sorted_by(|first, second| first < second)
                && told
                    .iter()
                    .all(|id| self.crews.iter().any(|crew| crew.id == *id))
                && (can_be || told.is_empty() && !self.crews.iter().any(defends)),
            "crews that defend the pad",
        )
    }
}
