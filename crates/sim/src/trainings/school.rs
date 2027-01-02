//! Foreman school: one crew of the start becomes a specialist, like the crews that come with a
//! level of the command center.

use serde::{Deserialize, Serialize};

use super::{SchoolView, Training, TrainingEvent};
use crate::RefusedReason;
use crate::levels::Specialist;
use crate::point::Point;
use crate::save::ensure;
use crate::sim::Sim;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Schooled {
    crew: u32,
    specialist: Specialist,
}

impl Sim {
    pub(super) fn school_crew(
        &mut self,
        crew: u32,
        specialist: Specialist,
    ) -> Result<(), RefusedReason> {
        let all = self.trainings.as_ref().ok_or(RefusedReason::SwitchedOff)?;
        if !self.has_taken(Training::ForemanSchool) {
            return Err(RefusedReason::NotTrained);
        }
        if all.schooled.is_some() {
            return Err(RefusedReason::AlreadySchooled);
        }
        let index = self.crews.iter().position(|one| one.id == crew);
        let index = index.ok_or(RefusedReason::NoSuchCrew)?;
        if !self.is_from_start(crew) {
            return Err(RefusedReason::NotFromStart);
        }
        if let Some(all) = &mut self.trainings {
            all.schooled = Some(Schooled { crew, specialist });
        }
        let Point { x, y } = self.crews[index].at;
        self.tell_training(TrainingEvent::CrewSchooled {
            crew,
            name: self.crew_name(crew),
            specialist,
            x,
            y,
        });
        Ok(())
    }

    fn is_from_start(&self, crew: u32) -> bool {
        (1..=self.rules.crews.start.len() as u32).contains(&crew)
    }

    /// What this crew learned there, if it is the one that went.
    pub(crate) fn schooled_as(&self, crew: u32) -> Option<Specialist> {
        let schooled = self.trainings.as_ref()?.schooled?;
        (schooled.crew == crew).then_some(schooled.specialist)
    }

    pub(super) fn school_view(&self) -> Option<SchoolView> {
        let schooled = self.trainings.as_ref()?.schooled;
        let crew = schooled.map(|one| one.crew);
        self.has_taken(Training::ForemanSchool)
            .then_some(SchoolView { crew })
    }

    pub(super) fn check_saved_school(&self, schooled: Option<Schooled>) -> Result<(), String> {
        let fits =
            |one: Schooled| self.has_taken(Training::ForemanSchool) && self.is_from_start(one.crew);
        ensure(schooled.is_none_or(fits), "the crew that went to school")
    }
}
