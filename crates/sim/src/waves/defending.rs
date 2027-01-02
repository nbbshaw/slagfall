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
        if let Some(wave) = self.waves.as_mut().and_then(|waves| waves.here.as_mut()) {
            wave.told_to_stay.get_or_insert_default();
        }
        let Some(rules) = &self.rules.waves else {
            return;
        };
        let (reach, least) = (rules.marcher.reach, rules.defends_from_health);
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
            let was_sheltered = crew.is_sheltered();
            let is_free = crew.health >= least && (crew.task == Task::Idle || was_sheltered);
            if !is_free
                || crew.task == Task::Idle && fights
                || !at.within(near_pad, self.pad.at)
                || self.was_told_to_stay(id)
                || self.food(id) == Food::Resting
                || self.is_leaving(id)
            {
                continue;
            }
            let Some((enemy, to)) = self.nearest_enemy_at_pad(at) else {
                return;
            };
            if self.send_crew(index, Task::Defend, to) {
                // It may have gone back without an order already, such as to rest.
                if was_sheltered
                    && let Some(waves) = &mut self.waves
                    && !waves.from_shelter.contains(&id)
                {
                    waves.from_shelter.push(id);
                    waves.from_shelter.sort_unstable();
                }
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
    fn crews_stop_defending(&mut self) {
        for index in 0..self.crews.len() {
            if self.crews[index].task == Task::Defend {
                self.stop_defending(index);
            }
        }
    }

    /// As a warning begins, or once the wave is gone. Crews that came from the shelter go back to
    /// it, also if crews don't seek it by themselves, because the last order they had was to hide.
    /// Until then they stay out, or they would walk to and fro between one enemy and the next.
    pub(crate) fn end_defence(&mut self) {
        self.crews_stop_defending();
        let Some(waves) = &mut self.waves else {
            return;
        };
        if let Some(wave) = &mut waves.here {
            wave.told_to_stay = None;
        }
        for id in std::mem::take(&mut waves.from_shelter) {
            let index = self.crews.iter().position(|crew| crew.id == id);
            let Some(index) = index else { continue };
            if self.crews[index].health > 0 && self.crews[index].task == Task::Idle {
                self.go_to_shelter(index);
            }
        }
    }

    fn stop_defending(&mut self, index: usize) {
        let crew = &mut self.crews[index];
        crew.target = crew.at;
        self.arrivals();
    }

    fn was_told_to_stay(&self, crew: u32) -> bool {
        let wave = self.waves.as_ref().and_then(|waves| waves.here.as_ref());
        let told = wave.and_then(|wave| wave.told_to_stay.as_ref());
        told.is_some_and(|told| told.contains(&crew))
    }

    /// A crew that the player sends somewhere or to the shelter once enemies have come to the pad
    /// stays there while the wave is here, also if none is at the pad for a moment. One that gets
    /// work is free again after it.
    pub(crate) fn note_order_in_attack(&mut self, crew: u32, task: Task) {
        let Some(waves) = &mut self.waves else {
            return;
        };
        waves.from_shelter.retain(|&other| other != crew);
        if let Some(told) = (waves.here.as_mut()).and_then(|wave| wave.told_to_stay.as_mut()) {
            told.retain(|&other| other != crew);
            if matches!(task, Task::Move | Task::Shelter) {
                told.push(crew);
                told.sort_unstable();
            }
        }
    }

    /// This crew leaves for good.
    pub(crate) fn defence_forgets(&mut self, crew: u32) {
        let Some(waves) = &mut self.waves else {
            return;
        };
        waves.from_shelter.retain(|&other| other != crew);
        if let Some(told) = (waves.here.as_mut()).and_then(|wave| wave.told_to_stay.as_mut()) {
            told.retain(|&other| other != crew);
        }
    }

    pub(super) fn check_saved_defence(&self, waves: &Waves) -> Result<(), String> {
        let told = waves
            .here
            .as_ref()
            .and_then(|wave| wave.told_to_stay.as_ref());
        let lists = [told.unwrap_or(&waves.from_shelter), &waves.from_shelter];
        let known = |list: &Vec<u32>| {
            list.is_sorted_by(|first, second| first < second)
                && (list.iter()).all(|id| self.crews.iter().any(|crew| crew.id == *id))
        };
        let defends = |crew: &Crew| crew.task == Task::Defend;
        let on = (self.rules.waves.as_ref()).is_some_and(|rules| rules.idle_crews_defend);
        let can_be = on && matches!(self.clock.phase, Phase::Calm | Phase::Salvage);
        ensure(
            lists.into_iter().all(known)
                && (can_be
                    || told.is_none()
                        && waves.from_shelter.is_empty()
                        && !self.crews.iter().any(defends)),
            "crews that defend the pad",
        )
    }
}
