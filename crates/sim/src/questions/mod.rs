//! Questions the player answers during calm. The audit, a bet, is the only one so far.

mod messages;
mod rules;

use serde::{Deserialize, Serialize};

pub use messages::{
    AuditFailure, AuditView, OpenQuestion, Question, QuestionEvent, QuestionOrder, QuestionsView,
};
pub use rules::{AuditRules, QuestionRules};

use crate::crews::{Crew, Task};
use crate::save::ensure;
use crate::sim::Sim;
use crate::stores::StoreEvent;
use crate::waves::WaveEvent;
use crate::{Event, EventKind, Phase, RefusedReason, Rules};

/// Raise this when what a save holds of this feature changes shape.
pub(crate) const VERSION: u32 = 2;

/// The answer that turns down whatever is asked.
const NEITHER: &str = "neither";
/// The answer that takes the bet.
const STAKE: &str = "stake";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Questions {
    open: Option<Question>,
    audit: Audit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Audit {
    /// Not accepted, failed, or the prize is spent.
    Nothing,
    Running,
    PrizeWaiting,
}

impl Questions {
    /// `None` while questions are off.
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        rules.questions.as_ref().map(|_| Self {
            open: None,
            audit: Audit::Nothing,
        })
    }
}

impl Sim {
    /// As calm begins.
    pub(crate) fn ask_question(&mut self) {
        let audit_can_pay = self.audit_can_pay();
        let (Some(rules), Some(state)) = (&self.rules.questions, &mut self.questions) else {
            return;
        };
        if self.clock.fall != rules.audit.fall || !audit_can_pay {
            return;
        }
        let question = Question::Audit;
        state.open = Some(question);
        self.say(EventKind::Questions(QuestionEvent::QuestionAsked {
            question,
            ends_at_step: self.clock.phase_ends,
        }));
    }

    pub(crate) fn question_is_open(&self) -> bool {
        let state = self.questions.as_ref();
        state.is_some_and(|state| state.open.is_some())
    }

    /// The prize pays for a shield, so a fall must still come after the last one that counts.
    /// Once this holds, only the player can change it, by calling the proving fall.
    fn audit_can_pay(&self) -> bool {
        let rules = self.rules.questions.as_ref();
        rules.is_some_and(|rules| rules.audit.last_fall() < self.soonest_last_fall())
    }

    /// After the player called the proving fall.
    pub(crate) fn end_audit_without_prize(&mut self) {
        if self.audit_can_pay() {
            return;
        }
        if self.questions.as_ref().and_then(|state| state.open) == Some(Question::Audit) {
            self.drop_question();
        }
        if self.audit() == Audit::Running {
            self.fail_audit(AuditFailure::RunEndsFirst, None, None);
        }
    }

    /// As calm ends, or when the question no longer makes sense.
    pub(crate) fn drop_question(&mut self) {
        if let Some(question) = self.questions.as_mut().and_then(|state| state.open.take()) {
            self.say(EventKind::Questions(QuestionEvent::QuestionLapsed {
                question,
            }));
        }
    }

    pub(crate) fn answer_question(&mut self, order: &QuestionOrder) -> Result<(), RefusedReason> {
        let QuestionOrder::AnswerQuestion { question, answer } = order;
        let (Some(rules), Some(state)) = (&self.rules.questions, &mut self.questions) else {
            return Err(RefusedReason::NoSuchQuestion);
        };
        if state.open != Some(*question) {
            return Err(RefusedReason::NoSuchQuestion);
        }
        let mut metal_paid = 0;
        match question {
            _ if answer == NEITHER => {}
            Question::Audit if answer == STAKE => {
                metal_paid = rules.audit.stake_metal;
                if self.salvage.metal < metal_paid {
                    return Err(RefusedReason::NotEnoughMetal);
                }
                self.salvage.metal -= metal_paid;
                state.audit = Audit::Running;
            }
            _ => return Err(RefusedReason::NoSuchAnswer),
        }
        state.open = None;
        self.say(EventKind::Questions(QuestionEvent::QuestionAnswered {
            question: *question,
            answer: answer.clone(),
            metal_paid,
        }));
        Ok(())
    }

    /// Whether the audit pays the rare metal of the next shield.
    pub(crate) fn has_audit_prize(&self) -> bool {
        self.audit() == Audit::PrizeWaiting
    }

    /// After a shield was paid for.
    pub(crate) fn spend_audit_prize(&mut self) {
        if self.has_audit_prize() {
            self.set_audit(Audit::Nothing);
        }
    }

    fn audit(&self) -> Audit {
        let state = self.questions.as_ref();
        state.map_or(Audit::Nothing, |state| state.audit)
    }

    #[cfg(test)]
    pub(crate) fn start_audit(&mut self) {
        self.set_audit(Audit::Running);
    }

    fn set_audit(&mut self, audit: Audit) {
        if let Some(state) = &mut self.questions {
            state.audit = audit;
        }
    }

    /// The crews that the audit looks at. It takes no notice of relief crews, for good or ill.
    fn own_crews(&self) -> impl Iterator<Item = &Crew> {
        self.crews.iter().filter(|crew| !self.is_relief(crew.id))
    }

    /// Fails the audit if something it forbids has happened. Runs as a fall begins, and in
    /// every step after slag and weather have done their harm, so that this step's events show it.
    pub(crate) fn watch_audit(&mut self) {
        let counts = |rules: &QuestionRules| self.clock.fall >= rules.audit.fall;
        if self.audit() != Audit::Running
            || self.clock.phase != Phase::Fall
            || !self.rules.questions.as_ref().is_some_and(counts)
        {
            return;
        }
        let pad_hurt = |event: &Event| {
            matches!(
                event.kind,
                EventKind::PadDamaged { damage: 1.., .. }
                    | EventKind::Waves(WaveEvent::EnemyHitPad { .. })
            )
        };
        let down = self.own_crews().find(|crew| crew.health == 0);
        let broken = self.events.iter().find_map(|event| match event.kind {
            EventKind::ShieldFailed { shield, .. }
            | EventKind::ShieldTookBlast {
                shield, health: 0, ..
            } => Some(shield),
            // One in the last step of the warning came too early, and makes no calm longer either.
            EventKind::Stores(StoreEvent::ExplosionHurtShield {
                shield, health: 0, ..
            }) if self.clock.is_hard_fall() => Some(shield),
            _ => None,
        });
        // A shield that breaks is why the pad or a crew under it is hurt, so it comes first.
        let (reason, crew, shield) = if broken.is_some() {
            (AuditFailure::ShieldFailed, None, broken)
        } else if let Some(crew) = down {
            (AuditFailure::CrewDown, Some(crew.id), None)
        } else if self.events.iter().any(pad_hurt) {
            (AuditFailure::PadHurt, None, None)
        } else if self.own_crews().all(|crew| crew.is_sheltered()) {
            (AuditFailure::NobodyOutside, None, None)
        } else {
            return;
        };
        self.fail_audit(reason, crew, shield);
    }

    fn fail_audit(&mut self, reason: AuditFailure, crew: Option<u32>, shield: Option<u32>) {
        self.set_audit(Audit::Nothing);
        self.say(EventKind::Questions(QuestionEvent::AuditFailed {
            reason,
            crew,
            shield,
        }));
    }

    /// Whether the audit would fail for want of a crew outside if this one took shelter too.
    /// One that waits for the watcher of the hive goes in soon, so it does not count.
    pub(crate) fn audit_needs_outside(&self, index: usize) -> bool {
        let counts = |index: usize| !self.is_relief(self.crews[index].id);
        let others = (0..self.crews.len()).filter(|&other| other != index);
        let mut others = others.filter(|&other| counts(other));
        self.audit() == Audit::Running
            && counts(index)
            && others.all(|other| {
                self.crews[other].task == Task::Shelter || self.waits_for_watcher(other)
            })
    }

    /// As a fall ends.
    pub(crate) fn finish_audit(&mut self) {
        let Some(rules) = &self.rules.questions else {
            return;
        };
        let (first, last) = (rules.audit.fall, rules.audit.last_fall());
        if self.audit() != Audit::Running || self.clock.fall < first {
            return;
        }
        // The hive can put a crew down after this fall was last watched.
        let down = self.own_crews().find(|crew| crew.health == 0);
        if let Some(crew) = down.map(|crew| crew.id) {
            self.fail_audit(AuditFailure::CrewDown, Some(crew), None);
        } else if self.clock.fall == last {
            self.set_audit(Audit::PrizeWaiting);
            self.say(EventKind::Questions(QuestionEvent::AuditPassed));
        }
    }

    pub(crate) fn questions_view(&self) -> Option<QuestionsView> {
        let (rules, state) = (self.rules.questions.as_ref()?, self.questions.as_ref()?);
        let audit = &rules.audit;
        let (first_fall, last_fall) = (audit.fall, audit.last_fall());
        Some(QuestionsView {
            open: state.open.map(|question| match question {
                Question::Audit => OpenQuestion::Audit {
                    stake_metal: audit.stake_metal,
                    first_fall,
                    last_fall,
                },
            }),
            audit: match state.audit {
                Audit::Nothing => None,
                Audit::Running => Some(AuditView::Running {
                    first_fall,
                    last_fall,
                }),
                Audit::PrizeWaiting => Some(AuditView::PrizeWaiting),
            },
        })
    }

    pub(crate) fn check_saved_questions(&self) -> Result<(), String> {
        let (Some(rules), Some(state)) = (&self.rules.questions, &self.questions) else {
            return ensure(
                self.rules.questions.is_none() && self.questions.is_none(),
                "questions without their rules, or the other way round",
            );
        };
        let audit = &rules.audit;
        let (phase, fall) = (self.clock.phase, self.clock.fall);
        let open_fits = match state.open {
            None => true,
            Some(Question::Audit) => {
                phase == Phase::Calm
                    && fall == audit.fall
                    && state.audit == Audit::Nothing
                    && self.audit_can_pay()
            }
        };
        let over = fall > audit.last_fall() || fall == audit.last_fall() && phase == Phase::Salvage;
        let audit_fits = match state.audit {
            Audit::Nothing => true,
            Audit::Running => fall >= audit.fall && !over && self.audit_can_pay(),
            Audit::PrizeWaiting => over,
        };
        ensure(open_fits && audit_fits, "a question")
    }
}
