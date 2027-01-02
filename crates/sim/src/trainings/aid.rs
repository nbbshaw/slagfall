//! First aid course: the first crew that goes down in each fall gets up by itself as the next
//! calm begins, hurt and where it lies.

use super::{AidView, Training, TrainingEvent};
use crate::EventKind;
use crate::opponents::HiveEvent;
use crate::point::Point;
use crate::save::ensure;
use crate::sim::Sim;
use crate::stores::StoreEvent;
use crate::waves::WaveEvent;
use crate::weather::WeatherEvent;

/// The crew that goes down with this event.
fn goes_down(kind: &EventKind) -> Option<u32> {
    match *kind {
        EventKind::CrewHurt {
            crew, health: 0, ..
        }
        | EventKind::Weather(WeatherEvent::FogHurtCrew {
            crew, health: 0, ..
        })
        | EventKind::Hive(HiveEvent::HiveHurtCrew {
            crew, health: 0, ..
        })
        | EventKind::Waves(WaveEvent::EnemyHitCrew {
            crew, health: 0, ..
        })
        | EventKind::Stores(StoreEvent::ExplosionHurtCrew {
            crew, health: 0, ..
        }) => Some(crew),
        _ => None,
    }
}

impl Sim {
    /// Every event comes through here, so whatever can put a crew down counts.
    pub(crate) fn note_first_down(&mut self, kind: &EventKind) {
        let Some(crew) = goes_down(kind) else {
            return;
        };
        if self.has_taken(Training::FirstAidCourse)
            && let Some(all) = &mut self.trainings
        {
            all.first_down.get_or_insert(crew);
        }
    }

    /// As a calm begins, before anybody asks for treatment.
    pub(crate) fn first_aid(&mut self) {
        let first = self
            .trainings
            .as_mut()
            .and_then(|all| all.first_down.take());
        let rules = self.rules.trainings.as_ref();
        let aid = rules.and_then(|rules| rules.first_aid_course.as_ref());
        let (Some(id), Some(aid)) = (first, aid) else {
            return;
        };
        let health = (self.rules.crews.health * aid.health_percent / 100).max(1);
        let step = self.clock.step;
        let crew = self.crews.iter_mut().find(|crew| crew.id == id);
        // It can have been treated, if it went down in the last calm.
        let Some(crew) = crew.filter(|crew| crew.health == 0) else {
            return;
        };
        crew.health = health;
        crew.stop(step);
        let Point { x, y } = crew.at;
        self.tell_training(TrainingEvent::CrewGotUp {
            crew: id,
            x,
            y,
            health,
        });
        self.no_longer_down(id);
    }

    pub(super) fn aid_view(&self) -> Option<AidView> {
        let next = self.trainings.as_ref()?.first_down;
        let is_down = |id: &u32| {
            let mut crews = self.crews.iter();
            crews.any(|crew| crew.id == *id && crew.health == 0)
        };
        self.has_taken(Training::FirstAidCourse).then(|| AidView {
            used: next.is_some(),
            gets_up: next.filter(is_down),
        })
    }

    pub(super) fn check_saved_aid(&self, first_down: Option<u32>) -> Result<(), String> {
        let fits = |id| {
            let mut crews = self.crews.iter();
            self.has_taken(Training::FirstAidCourse) && crews.any(|crew| crew.id == id)
        };
        ensure(first_down.is_none_or(fits), "the crew that gets first aid")
    }
}
