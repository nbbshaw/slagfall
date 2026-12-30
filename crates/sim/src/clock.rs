//! Time: the steps, the phases, which fall comes next, and the end of the run.

use serde::{Deserialize, Serialize};

use crate::rules::in_range;
use crate::save::ensure;
use crate::sim::Sim;
use crate::{EventKind, Outcome, Phase, Rules, STEPS_PER_SECOND};

/// Raise this when what a save holds of this feature changes shape.
pub(crate) const VERSION: u32 = 2;

/// The numbers in `game/data/phases.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhaseRules {
    pub calm_seconds: u32,
    /// The calm before the first fall. As long as the others if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_calm_seconds: Option<u32>,
    pub warning_seconds: u32,
    pub fall_seconds: u32,
    pub salvage_seconds: u32,
}

impl PhaseRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("calm_seconds", self.calm_seconds, 1, 3600)?;
        let first = self.first_calm_seconds.unwrap_or(self.calm_seconds);
        in_range("first_calm_seconds", first, 1, 3600)?;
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
        let first = self.first_calm_seconds.unwrap_or(calm);
        // Every phase of the run follows the first calm, so each moves by the same time.
        (cycle * (fall - 1) + into_cycle - calm + first) * STEPS_PER_SECOND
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
            Phase::Calm => {
                self.care_for_crews();
                self.ask_question();
            }
            Phase::Warning => {
                self.drop_question();
                self.forecast_fall();
            }
            Phase::Fall => self.watch_audit(),
            Phase::Salvage => self.finish_audit(),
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

    pub(crate) fn check_saved_clock(&self) -> Result<(), String> {
        let clock = &self.clock;
        let falls = self.rules.falls.count;
        ensure(
            (1..=falls).contains(&clock.fall),
            "the fall is not one of this run's",
        )?;
        let ends = |phase, fall| self.rules.phases.ends_on_step(phase, fall);
        let starts = match clock.phase {
            Phase::Calm if clock.fall == 1 => 0,
            Phase::Calm => ends(Phase::Salvage, clock.fall - 1),
            Phase::Warning => ends(Phase::Calm, clock.fall),
            Phase::Fall => ends(Phase::Warning, clock.fall),
            Phase::Salvage => ends(Phase::Fall, clock.fall),
        };
        ensure(
            clock.phase_ends == ends(clock.phase, clock.fall),
            "the phase ends at the wrong time",
        )?;
        // The next phase begins on the last step of this one, unless the run ended there.
        let last = clock.step == clock.phase_ends;
        let outcome_fits = match clock.outcome {
            None => self.pad.health > 0 && !last,
            Some(Outcome::PadLost) => self.pad.health == 0,
            Some(Outcome::Survived) => {
                self.pad.health > 0 && last && clock.phase == Phase::Salvage && clock.fall == falls
            }
        };
        ensure(
            (starts..=clock.phase_ends).contains(&clock.step) && outcome_fits,
            "the step or the outcome does not fit the phase",
        )
    }
}
