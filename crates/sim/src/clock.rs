//! Time: the steps, the phases, which fall comes next, and the end of the run.

use serde::{Deserialize, Serialize};
use slagfall_planet::{Region, RegionKind};

use crate::rules::in_range;
use crate::save::ensure;
use crate::sim::Sim;
use crate::stores::StoreEvent;
use crate::weather::is_flat;
use crate::{CalmView, EventKind, Outcome, Phase, RefusedReason, Rules, STEPS_PER_SECOND};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 3;

/// The numbers in `game/data/phases.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhaseRules {
    /// The calm before each fall, in order. Later falls use the last one.
    pub calm_seconds: Vec<u32>,
    pub calm_percent: CalmPercent,
    /// Added to a calm after a fall that hit the pad, broke a shield or put a crew down.
    pub hard_fall_seconds: u32,
    /// No calm is shorter than this, apart from the first.
    pub shortest_calm_seconds: u32,
    pub warning_seconds: u32,
    pub fall_seconds: u32,
    pub salvage_seconds: u32,
}

/// How long a calm is on each kind of land, against the time in `calm_seconds`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalmPercent {
    pub flat: u32,
    pub glass_desert: u32,
    pub slag_sea: u32,
    pub fungus_forest: u32,
    pub polar_ice: u32,
    pub canyon: u32,
    pub megastructure: u32,
}

impl CalmPercent {
    fn on(&self, region: &Region) -> u32 {
        // Flat land has no kind of its own. It says that it is a glass desert.
        if is_flat(region) {
            return self.flat;
        }
        match region.kind() {
            RegionKind::GlassDesert => self.glass_desert,
            RegionKind::SlagSea => self.slag_sea,
            RegionKind::FungusForest => self.fungus_forest,
            RegionKind::PolarIce => self.polar_ice,
            RegionKind::Canyon => self.canyon,
            RegionKind::Megastructure => self.megastructure,
            RegionKind::Caves => 100,
        }
    }
}

impl PhaseRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range(
            "the length of calm_seconds",
            self.calm_seconds.len(),
            1,
            100,
        )?;
        for &calm in &self.calm_seconds {
            in_range("calm_seconds", calm, 1, 3600)?;
        }
        let percent = &self.calm_percent;
        for (land, percent) in [
            ("flat", percent.flat),
            ("glass_desert", percent.glass_desert),
            ("slag_sea", percent.slag_sea),
            ("fungus_forest", percent.fungus_forest),
            ("polar_ice", percent.polar_ice),
            ("canyon", percent.canyon),
            ("megastructure", percent.megastructure),
        ] {
            in_range(&format!("calm_percent for {land}"), percent, 10, 1000)?;
        }
        in_range("hard_fall_seconds", self.hard_fall_seconds, 0, 3600)?;
        in_range("shortest_calm_seconds", self.shortest_calm_seconds, 1, 3600)?;
        in_range("warning_seconds", self.warning_seconds, 1, 3600)?;
        in_range("fall_seconds", self.fall_seconds, 1, 3600)?;
        in_range("salvage_seconds", self.salvage_seconds, 1, 3600)?;
        Ok(())
    }

    /// The calm before this fall, and what makes it that long.
    fn calm(&self, region: &Region, fall: u32, after_hard_fall: bool) -> CalmView {
        let last = self.calm_seconds.len() - 1;
        let usual_seconds = self.calm_seconds[last.min(fall as usize - 1)];
        let land_percent = self.calm_percent.on(region);
        let hard_fall_seconds = if after_hard_fall {
            self.hard_fall_seconds
        } else {
            0
        };
        let shortest = if fall == 1 {
            1
        } else {
            self.shortest_calm_seconds
        };
        let seconds = usual_seconds * land_percent / 100 + hard_fall_seconds;
        CalmView {
            seconds: seconds.max(shortest),
            usual_seconds,
            land_percent,
            hard_fall_seconds,
        }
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
    /// Whether the latest fall hit the pad, broke a shield or put a crew down.
    hard_fall: bool,
    pub(crate) outcome: Option<Outcome>,
}

impl Clock {
    pub(crate) fn new(rules: &Rules, region: &Region) -> Self {
        Self {
            step: 0,
            phase: Phase::Calm,
            phase_ends: rules.phases.calm(region, 1, false).seconds * STEPS_PER_SECOND,
            fall: 1,
            hard_fall: false,
            outcome: None,
        }
    }

    /// The step on which the warning of this fall began. Only for the warning and the fall itself.
    pub(crate) fn warning_began(&self, rules: &Rules) -> u32 {
        let phases = &rules.phases;
        let fall = match self.phase {
            Phase::Fall => phases.fall_seconds,
            _ => 0,
        };
        let seconds = phases.warning_seconds + fall;
        self.phase_ends.saturating_sub(seconds * STEPS_PER_SECOND)
    }

    pub(crate) fn is_hard_fall(&self) -> bool {
        self.hard_fall
    }
}

impl Sim {
    pub(crate) fn next_phase(&mut self) {
        let phase = match self.clock.phase {
            Phase::Calm => Phase::Warning,
            Phase::Warning => Phase::Fall,
            Phase::Fall => Phase::Salvage,
            Phase::Salvage if self.clock.fall == self.last_fall() => {
                self.wave_leaves();
                self.close_vent();
                self.end(self.outcome_at_last());
                return;
            }
            Phase::Salvage => Phase::Calm,
        };
        if phase == Phase::Calm {
            self.clock.fall += 1;
        }
        let fall = self.clock.fall;
        self.clock.phase = phase;
        self.clock.phase_ends = self.clock.step + self.phase_steps();
        self.say(EventKind::PhaseStarted {
            phase,
            fall,
            ends_at_step: self.clock.phase_ends,
            calm: self.calm_view(),
        });
        self.tell_weather();
        self.waves_begin();
        // What each feature does as a phase begins. The order is part of the rules.
        match phase {
            Phase::Calm => {
                self.close_vent();
                self.vents_stir();
                self.lost_property_expires();
                self.prove_if_due();
                self.announce_fall();
                // Before the care for crews, which asks who is still up.
                self.relief_is_over();
                self.care_for_crews();
                self.hive_rests();
                self.welcome_new_people();
                self.start_carrying();
                self.lay_waiting_belts();
                self.ask_again_before_a_trap();
                self.walls_begin_calm();
                self.tell_side();
                self.feed_crews();
                self.ask_question();
                // After the question, which comes first if both are due.
                self.offer_training();
            }
            Phase::Warning => {
                self.drop_question();
                self.drop_training_card();
                self.crumble_walls();
                self.forecast_fall();
                self.watcher_leaves();
                self.warn_of_short_power();
                self.grieving_crews_shelter();
                self.shelter_idle_crews();
                self.shelter_fighters();
            }
            Phase::Fall => {
                self.clock.hard_fall = false;
                self.hive_learns();
                self.beacon_calls();
                self.watch_audit();
            }
            Phase::Salvage => {
                self.uncover_metal();
                self.open_vent();
                self.forget_side();
                self.forget_mast_sights();
                self.forget_check();
                self.ask_again_before_a_trap();
                self.settle_if_proven();
                self.finish_audit();
                self.pods_hatch();
            }
        }
    }

    /// How long the phase that runs now is.
    fn phase_steps(&self) -> u32 {
        let rules = &self.rules.phases;
        let seconds = match self.clock.phase {
            Phase::Calm => self.calm().seconds,
            Phase::Warning => rules.warning_seconds,
            Phase::Fall => rules.fall_seconds,
            Phase::Salvage => rules.salvage_seconds,
        };
        seconds * STEPS_PER_SECOND
    }

    fn calm(&self) -> CalmView {
        let Clock {
            fall, hard_fall, ..
        } = self.clock;
        self.rules.phases.calm(&self.region, fall, hard_fall)
    }

    pub(crate) fn calm_view(&self) -> Option<CalmView> {
        (self.clock.phase == Phase::Calm).then(|| self.calm())
    }

    /// From one calm to the next, if nothing makes the calm before this fall longer than usual.
    pub(crate) fn seconds_a_fall(&self) -> u32 {
        let rules = &self.rules.phases;
        rules.calm(&self.region, self.clock.fall, false).seconds
            + rules.warning_seconds
            + rules.fall_seconds
            + rules.salvage_seconds
    }

    /// Remembers what makes the next calm longer. Fog does not, because going home avoids it, and nor do
    /// enemies, because calm already waits for them.
    pub(crate) fn note_harm(&mut self, kind: &EventKind) {
        // A relief crew costs nothing if it is hurt, and gives no time either.
        if let EventKind::CrewHurt { crew, .. }
        | EventKind::Stores(StoreEvent::ExplosionHurtCrew { crew, .. }) = *kind
            && self.is_relief(crew)
        {
            return;
        }
        self.clock.hard_fall |= matches!(
            kind,
            EventKind::PadDamaged { damage: 1.., .. }
                | EventKind::ShieldFailed { .. }
                | EventKind::ShieldTookBlast { health: 0, .. }
                | EventKind::CrewHurt { health: 0, .. }
        );
        // Enemies can also break a storehouse before or after the slag.
        self.clock.hard_fall |= self.clock.phase == Phase::Fall
            && matches!(
                kind,
                EventKind::Stores(
                    StoreEvent::ExplosionHurtCrew { health: 0, .. }
                        | StoreEvent::ExplosionHurtShield { health: 0, .. }
                )
            );
    }

    /// The first and the last step on which the salvage after this fall can end. It depends on how
    /// many of the falls before it were hard.
    fn cycle_ends(&self) -> (u32, u32) {
        let rules = &self.rules.phases;
        let others = rules.warning_seconds + rules.fall_seconds + rules.salvage_seconds;
        let sum = |hard| -> u32 {
            (1..=self.clock.fall)
                .map(|fall| rules.calm(&self.region, fall, hard && fall > 1).seconds + others)
                .sum()
        };
        let held = self.held_steps();
        (
            sum(false) * STEPS_PER_SECOND + held,
            sum(true) * STEPS_PER_SECOND + held,
        )
    }

    /// Whether all there is left to do in this run is to gather.
    pub(crate) fn can_finish(&self) -> bool {
        self.clock.outcome.is_none() && self.pad_is_safe()
    }

    /// Nothing can hurt the pad any more: the last slag is down, and the last wave is gone, with
    /// all that it threw.
    fn pad_is_safe(&self) -> bool {
        self.clock.phase == Phase::Salvage
            && self.clock.fall == self.last_fall()
            && !self.has_wave_here()
            && !self.has_lobber_shells()
    }

    pub(crate) fn finish_run(&mut self) -> Result<(), RefusedReason> {
        if !self.can_finish() {
            return Err(RefusedReason::NotNow);
        }
        self.end(self.outcome_at_last());
        Ok(())
    }

    pub(crate) fn end(&mut self, outcome: Outcome) {
        self.lose_loads();
        self.clock.outcome = Some(outcome);
        self.say(EventKind::RunEnded {
            outcome,
            fall: self.clock.fall,
            rare_metal: self.salvage.rare_metal,
            rare_metal_gathered: self.salvage.rare_metal_gathered,
            lost_to: self.lost_to(),
        });
    }

    pub(crate) fn check_saved_clock(&self) -> Result<(), String> {
        let clock = &self.clock;
        // What the stages say of the last fall is itself from the save, and is checked later. The
        // rules are fine by now, and keep the sums below from running on without end.
        let falls = self.last_fall().min(self.rules.last_fall());
        ensure(
            (1..=falls).contains(&clock.fall),
            "the fall is not one of this run's",
        )?;
        let quiet = matches!(clock.phase, Phase::Calm | Phase::Warning);
        ensure(
            !(clock.hard_fall && quiet && clock.fall == 1),
            "a hard fall before the first",
        )?;
        let rules = &self.rules.phases;
        let still_to_come = match clock.phase {
            Phase::Calm => rules.warning_seconds + rules.fall_seconds + rules.salvage_seconds,
            Phase::Warning => rules.fall_seconds + rules.salvage_seconds,
            Phase::Fall => rules.salvage_seconds,
            Phase::Salvage => 0,
        } * STEPS_PER_SECOND;
        let (soonest, latest) = self.cycle_ends();
        ensure(
            (soonest - still_to_come..=latest - still_to_come).contains(&clock.phase_ends),
            "the phase ends at the wrong time",
        )?;
        // A wave may have held up this phase, or an earlier one. An edited save can ask for a phase
        // that is longer than the run so far.
        let starts = clock.phase_ends.checked_sub(self.phase_steps());
        let starts = starts.map(|starts| starts.saturating_sub(self.held_steps()));
        // The next phase begins on the last step of this one, unless the run ended there. The player
        // can end it a little earlier.
        let last = clock.step == clock.phase_ends;
        let outcome_fits = match clock.outcome {
            None => self.pad.health > 0 && !last,
            Some(Outcome::PadLost) => self.pad.health == 0,
            Some(outcome) => {
                outcome == self.outcome_at_last()
                    && self.pad.health > 0
                    && (last || self.pad_is_safe())
                    && clock.phase == Phase::Salvage
                    && clock.fall == falls
            }
        };
        ensure(
            starts.is_some_and(|starts| (starts..=clock.phase_ends).contains(&clock.step))
                && outcome_fits,
            "the step or the outcome does not fit the phase",
        )
    }
}
