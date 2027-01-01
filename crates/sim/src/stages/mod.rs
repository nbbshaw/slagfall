//! The stages of taking a region: scout, clear, secure and settle. Each fall is larger than the
//! last, so a player who gets to the proving fall early faces a smaller one.

mod rules;

use serde::{Deserialize, Serialize};

pub use rules::StageRules;

use crate::save::ensure;
use crate::sim::Sim;
use crate::{EventKind, Outcome, Phase, RefusedReason, Rules};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Scout,
    Clear,
    Secure,
    /// The pad has survived the proving fall.
    Settle,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Stages {
    stage: Stage,
    /// The fall that will be the proving fall if the player does not call one before. Known once
    /// the secure stage begins.
    prove_by: Option<u32>,
    /// The number of the proving fall, once there is one. It is always the coming one.
    proving_fall: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StageOrder {
    CallProvingFall,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StageEvent {
    StageStarted { stage: Stage, fall: u32 },
    ProvingFallCalled { fall: u32, reason: ProvingReason },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProvingReason {
    /// The player called it.
    Order,
    /// The player had no falls left to choose from.
    Waited,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StagesView {
    pub stage: Stage,
    /// The fall that will be the proving fall if none is called before.
    pub prove_by: Option<u32>,
    pub proving_fall: Option<u32>,
    /// An order to call it would be allowed and would change something.
    pub can_call_proving_fall: bool,
    /// How many more waves have to be over before the player can call it.
    pub waves_before_call: u32,
    /// Off where it only ever comes by itself.
    pub player_calls: bool,
}

impl Stages {
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        rules.stages.as_ref().map(|_| Self {
            stage: Stage::Scout,
            prove_by: None,
            proving_fall: None,
        })
    }
}

impl Rules {
    /// The last fall that a run can have.
    pub(crate) fn last_fall(&self) -> u32 {
        let stages = self.stages.as_ref();
        stages.map_or(self.falls.count, |stages| stages.last_fall)
    }
}

impl Sim {
    /// The fall after which the run ends, as far as anyone knows yet.
    pub(crate) fn last_fall(&self) -> u32 {
        let known = |stages: &Stages| stages.proving_fall.or(stages.prove_by);
        let known = self.stages.as_ref().and_then(known);
        known.unwrap_or(self.rules.last_fall())
    }

    /// The earliest fall that can be the last one if the player calls none. During calm, a region
    /// that is not secure yet may become so at once.
    pub(crate) fn soonest_last_fall(&self) -> u32 {
        match (&self.stages, &self.rules.stages) {
            (Some(stages), Some(rules)) if stages.prove_by.is_none() => {
                rules.prove_by(self.clock.fall)
            }
            _ => self.last_fall(),
        }
    }

    /// The fall that brings the last stand unless the player calls an earlier one, once that is
    /// sure. A fall that has begun can no longer become one.
    pub(crate) fn last_stand(&self) -> Option<u32> {
        let Some(stages) = &self.stages else {
            return Some(self.rules.falls.count);
        };
        let clock = &self.clock;
        let to_come = |by: &u32| *by > clock.fall || clock.phase == Phase::Calm;
        stages.proving_fall.or(stages.prove_by.filter(to_come))
    }

    /// How a run ends if the pad outlasts its last fall.
    pub(crate) fn outcome_at_last(&self) -> Outcome {
        if self.stages.is_none() || self.is_proving_fall() {
            Outcome::Survived
        } else {
            Outcome::NotSecured
        }
    }

    /// Goes on to the next stage once the player has done what this one asks.
    pub(crate) fn follow_stages(&mut self) {
        while let Some(stages) = &self.stages {
            let main_site = self.main_site();
            let next = match stages.stage {
                // The hive holds a region instead of machines, so this comes before the main site.
                Stage::Scout if self.first_nest_is_known() == Some(true) => Stage::Clear,
                Stage::Scout | Stage::Clear if self.has_nests() => return,
                Stage::Scout if main_site.is_some_and(|site| site.found) => Stage::Clear,
                // Nothing holds this land, as on every slag sea.
                Stage::Scout if main_site.is_none() && self.is_scouted() => Stage::Secure,
                Stage::Clear if main_site.is_none_or(|site| !site.works) => Stage::Secure,
                _ => return,
            };
            self.start_stage(next);
            if next == Stage::Secure {
                self.wait_for_call();
            }
        }
    }

    fn start_stage(&mut self, stage: Stage) {
        if let Some(stages) = &mut self.stages {
            stages.stage = stage;
            let fall = self.clock.fall;
            self.say(EventKind::Stages(StageEvent::StageStarted { stage, fall }));
        }
    }

    /// Counts the falls the player can choose from. The first is the coming one during calm, and
    /// otherwise the one after.
    fn wait_for_call(&mut self) {
        let (Some(stages), Some(rules)) = (&mut self.stages, &self.rules.stages) else {
            return;
        };
        let first = self.clock.fall + u32::from(self.clock.phase != Phase::Calm);
        stages.prove_by = Some(rules.prove_by(first));
        self.prove_if_due();
        self.tell_new_last_stand(None);
    }

    pub(crate) fn call_proving_fall(&mut self) -> Result<(), RefusedReason> {
        if self.stages.is_some() && !self.player_calls() {
            return Err(RefusedReason::SwitchedOff);
        }
        let stage = self.stages.as_ref().map(|stages| stages.stage);
        if stage != Some(Stage::Secure) {
            return Err(RefusedReason::NotSecuredYet);
        }
        if self.clock.phase != Phase::Calm {
            return Err(RefusedReason::NotCalm);
        }
        // Once it is called, the same order again is no news.
        if !self.is_proving_fall() && self.waves_before_call() > 0 {
            return Err(RefusedReason::WavesToCome);
        }
        let before = self.last_stand();
        self.set_proving_fall(ProvingReason::Order);
        self.tell_new_last_stand(before);
        self.end_audit_without_prize();
        Ok(())
    }

    fn player_calls(&self) -> bool {
        let rules = self.rules.stages.as_ref();
        rules.is_some_and(|rules| rules.player_calls)
    }

    /// A factory or nests that are gone were enough of a fight. Elsewhere, some waves have to be over first.
    fn waves_before_call(&self) -> u32 {
        let Some(rules) = self.rules.stages.as_ref() else {
            return 0;
        };
        if self.main_site().is_some() || self.first_nest_is_known().is_some() {
            return 0;
        }
        let (over, all) = self.waves_over_by(rules.last_fall - 1);
        rules.waves_to_call.min(all).saturating_sub(over)
    }

    /// Makes the coming fall the proving fall. The same again changes nothing.
    fn set_proving_fall(&mut self, reason: ProvingReason) {
        if let Some(stages) = &mut self.stages {
            let fall = self.clock.fall;
            stages.proving_fall = Some(fall);
            let called = StageEvent::ProvingFallCalled { fall, reason };
            self.say(EventKind::Stages(called));
        }
    }

    /// A player who has waited too long gets the proving fall anyway. Only during calm, so that
    /// it never comes as a surprise.
    pub(crate) fn prove_if_due(&mut self) {
        let due = self.stages.as_ref().and_then(|stages| stages.prove_by);
        if self.clock.phase == Phase::Calm && due == Some(self.clock.fall) {
            self.set_proving_fall(ProvingReason::Waited);
        }
    }

    /// As salvage begins. The pad still stands, or the run would be over.
    pub(crate) fn settle_if_proven(&mut self) {
        if self.is_proving_fall() {
            self.start_stage(Stage::Settle);
        }
    }

    fn is_proving_fall(&self) -> bool {
        let stages = self.stages.as_ref();
        stages.is_some_and(|stages| stages.proving_fall == Some(self.clock.fall))
    }

    pub(crate) fn stages_view(&self) -> Option<StagesView> {
        let stages = self.stages.as_ref()?;
        Some(StagesView {
            stage: stages.stage,
            prove_by: stages.prove_by,
            proving_fall: stages.proving_fall,
            can_call_proving_fall: self.can_call_proving_fall(),
            waves_before_call: self.waves_before_call(),
            player_calls: self.player_calls(),
        })
    }

    pub(crate) fn can_call_proving_fall(&self) -> bool {
        let ready =
            |stages: &Stages| stages.stage == Stage::Secure && stages.proving_fall.is_none();
        self.stages.as_ref().is_some_and(ready)
            && self.clock.phase == Phase::Calm
            && self.clock.outcome.is_none()
            && self.player_calls()
            && self.waves_before_call() == 0
    }

    pub(crate) fn check_saved_stages(&self) -> Result<(), String> {
        let Some(stages) = &self.stages else {
            return Ok(());
        };
        let clock = &self.clock;
        let proving = self.is_proving_fall();
        let secure = matches!(stages.stage, Stage::Secure | Stage::Settle);
        let falls = clock.fall..=self.rules.last_fall();
        let due = clock.phase == Phase::Calm && stages.prove_by == Some(clock.fall);
        ensure(
            stages.prove_by.is_some() == secure
                && stages.prove_by.is_none_or(|by| falls.contains(&by))
                && (stages.proving_fall.is_none() || proving && secure)
                && (proving || !due),
            "the proving fall",
        )?;
        let settled = stages.stage == Stage::Settle;
        ensure(
            settled == (proving && self.clock.phase == Phase::Salvage),
            "the stage",
        )
    }
}
