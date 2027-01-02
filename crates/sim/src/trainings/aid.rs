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
    /// Every event comes through here, so whatever can put a crew down counts. A relief crew is gone
    /// before first aid could help it, so it leaves that to the next one.
    pub(crate) fn note_first_down(&mut self, kind: &EventKind) {
        let Some(crew) = goes_down(kind) else {
            return;
        };
        if self.has_taken(Training::FirstAidCourse)
            && !self.is_relief(crew)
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
        // It can be up already, because it was treated in the last calm or has just come back free.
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

    /// The crew that gets up as the next calm begins. Nobody does if no calm follows.
    pub(crate) fn gets_first_aid(&self) -> Option<u32> {
        let another_calm = self.clock.outcome.is_none() && self.clock.fall < self.last_fall();
        let is_down = |id: &u32| {
            let mut crews = self.crews.iter();
            crews.any(|crew| crew.id == *id && crew.health == 0)
        };
        let first = self.trainings.as_ref()?.first_down;
        first.filter(is_down).filter(|_| another_calm)
    }

    pub(super) fn aid_view(&self) -> Option<AidView> {
        let used = self.trainings.as_ref()?.first_down.is_some();
        self.has_taken(Training::FirstAidCourse).then(|| AidView {
            used,
            gets_up: self.gets_first_aid(),
        })
    }

    pub(super) fn check_saved_aid(&self, first_down: Option<u32>) -> Result<(), String> {
        let fits = |id| {
            let mut crews = self.crews.iter();
            self.has_taken(Training::FirstAidCourse)
                && !self.is_relief(id)
                && crews.any(|crew| crew.id == id)
        };
        ensure(first_down.is_none_or(fits), "the crew that gets first aid")
    }
}
