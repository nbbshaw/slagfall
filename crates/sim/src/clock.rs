//! Time: the steps, the phases, which fall comes next, and the end of the run.

use serde::{Deserialize, Serialize};

use crate::rules::in_range;
use crate::sim::Sim;
use crate::{EventKind, Outcome, Phase, Rules, STEPS_PER_SECOND};

/// The numbers in `game/data/phases.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhaseRules {
    pub calm_seconds: u32,
    pub warning_seconds: u32,
    pub fall_seconds: u32,
    pub salvage_seconds: u32,
}

impl PhaseRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("calm_seconds", self.calm_seconds, 1, 3600)?;
        in_range("warning_seconds", self.warning_seconds, 1, 3600)?;
        in_range("fall_seconds", self.fall_seconds, 1, 3600)?;
        in_range("salvage_seconds", self.salvage_seconds, 1, 3600)?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Clock {
    pub(crate) step: u32,
    pub(crate) phase: Phase,
    pub(crate) phase_ends: u32,
    /// The fall being waited for or cleaned up after, counted from 1.
    pub(crate) fall: u32,
    pub(crate) outcome: Option<Outcome>,
}

impl Clock {
    pub(crate) fn new(rules: &Rules) -> Self {
        Self {
            step: 0,
            phase: Phase::Calm,
            phase_ends: rules.phases.ends_on_step(Phase::Calm, 1),
            fall: 1,
            outcome: None,
        }
    }
}

impl PhaseRules {
    /// The step on which this phase of this fall ends. The only place that adds up phases.
    pub(crate) fn ends_on_step(&self, phase: Phase, fall: u32) -> u32 {
        let calm = self.calm_seconds;
        let warning = calm + self.warning_seconds;
        let falling = warning + self.fall_seconds;
        let cycle = falling + self.salvage_seconds;
        let into_cycle = match phase {
            Phase::Calm => calm,
            Phase::Warning => warning,
            Phase::Fall => falling,
            Phase::Salvage => cycle,
        };
        (cycle * (fall - 1) + into_cycle) * STEPS_PER_SECOND
    }
}

impl Sim {
    pub(crate) fn next_phase(&mut self) {
        let phase = match self.clock.phase {
            Phase::Calm => Phase::Warning,
            Phase::Warning => Phase::Fall,
            Phase::Fall => Phase::Salvage,
            Phase::Salvage if self.clock.fall == self.rules.falls.count => {
                self.end(Outcome::Survived);
                return;
            }
            Phase::Salvage => Phase::Calm,
        };
        if phase == Phase::Calm {
            self.clock.fall += 1;
        }
        let fall = self.clock.fall;
        self.clock.phase = phase;
        self.clock.phase_ends = self.rules.phases.ends_on_step(phase, fall);
        self.say(EventKind::PhaseStarted {
            phase,
            fall,
            ends_at_step: self.clock.phase_ends,
        });
        // What each feature does as a phase begins. The order is part of the rules.
        match phase {
            Phase::Calm => self.care_for_crews(),
            Phase::Warning => self.forecast_fall(),
            Phase::Fall | Phase::Salvage => {}
        }
    }

    pub(crate) fn end(&mut self, outcome: Outcome) {
        self.clock.outcome = Some(outcome);
        self.say(EventKind::RunEnded {
            outcome,
            fall: self.clock.fall,
            rare_metal: self.salvage.rare_metal,
            rare_metal_gathered: self.salvage.rare_metal_gathered,
        });
    }
}
