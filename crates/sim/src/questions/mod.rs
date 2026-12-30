//! Questions the player answers during calm: the house vote on a rule, and the audit, a bet.

mod messages;
mod rules;

use serde::{Deserialize, Serialize};

pub use messages::{
    AuditFailure, AuditView, HouseRuleView, OpenQuestion, Question, QuestionEvent, QuestionOrder,
    QuestionsView,
};
pub use rules::{AuditRules, HouseRule, QuestionRules, VoteRules};

use crate::crews::Task;
use crate::save::ensure;
use crate::sim::Sim;
use crate::{Event, EventKind, Phase, RefusedReason, Rules};

/// Raise this when what a save holds of this feature changes shape.
pub(crate) const VERSION: u32 = 1;

/// The answer that turns down whatever is asked.
pub(crate) const NEITHER: &str = "neither";
/// The answer that takes the bet.
const STAKE: &str = "stake";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Questions {
    open: Option<Question>,
    /// The name of the rule the player chose.
    house_rule: Option<String>,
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
            house_rule: None,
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
        let question = match self.clock.fall {
            fall if fall == rules.house_vote.fall => Question::HouseVote,
            fall if fall == rules.audit.fall && audit_can_pay => Question::Audit,
            _ => return,
        };
        state.open = Some(question);
        self.say(EventKind::Questions(QuestionEvent::QuestionAsked {
            question,
            ends_at_step: self.clock.phase_ends,
        }));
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
            Question::HouseVote if rules.house_vote.rules.iter().any(|r| r.name == *answer) => {
                state.house_rule = Some(answer.clone());
            }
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
        // The new rule may have made treatment too dear for the player's last crew.
        self.rescue_if_stuck();
        Ok(())
    }

    fn house_rule(&self) -> Option<&HouseRule> {
        let name = self.questions.as_ref()?.house_rule.as_ref()?;
        let vote = &self.rules.questions.as_ref()?.house_vote;
        vote.rules.iter().find(|rule| rule.name == *name)
    }

    /// The metal and rare metal that the first shield built would cost.
    pub(crate) fn first_shield_cost(&self) -> (u32, u32) {
        let shields = &self.rules.shields;
        self.house_rule()
            .map_or((shields.metal_cost, shields.rare_metal_cost), |rule| {
                (rule.shield_metal_cost, rule.shield_rare_metal_cost)
            })
    }

    pub(crate) fn treatment_cost(&self) -> u32 {
        self.house_rule()
            .map_or(self.rules.crews.treatment_cost, |rule| rule.treatment_cost)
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

    fn set_audit(&mut self, audit: Audit) {
        if let Some(state) = &mut self.questions {
            state.audit = audit;
        }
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
        let pad_hurt = |event: &Event| matches!(event.kind, EventKind::PadDamaged { .. });
        let down = self.crews.iter().find(|crew| crew.health == 0);
        let broken = self.events.iter().find_map(|event| match event.kind {
            EventKind::ShieldFailed { shield, .. }
            | EventKind::ShieldTookBlast {
                shield, health: 0, ..
            } => Some(shield),
            _ => None,
        });
        // A shield that breaks is why the pad or a crew under it is hurt, so it comes first.
        let (reason, crew, shield) = if broken.is_some() {
            (AuditFailure::ShieldFailed, None, broken)
        } else if let Some(crew) = down {
            (AuditFailure::CrewDown, Some(crew.id), None)
        } else if self.events.iter().any(pad_hurt) {
            (AuditFailure::PadHurt, None, None)
        } else if self.crews.iter().all(|crew| crew.is_sheltered()) {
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
    pub(crate) fn audit_needs_outside(&self, index: usize) -> bool {
        let mut others = (0..self.crews.len()).filter(|&other| other != index);
        self.audit() == Audit::Running
            && others.all(|other| self.crews[other].task == Task::Shelter)
    }

    /// As a fall ends.
    pub(crate) fn finish_audit(&mut self) {
        let last = |rules: &QuestionRules| self.clock.fall == rules.audit.last_fall();
        if self.audit() == Audit::Running && self.rules.questions.as_ref().is_some_and(last) {
            self.set_audit(Audit::PrizeWaiting);
            self.say(EventKind::Questions(QuestionEvent::AuditPassed));
        }
    }

    pub(crate) fn questions_view(&self) -> Option<QuestionsView> {
        let (rules, state) = (self.rules.questions.as_ref()?, self.questions.as_ref()?);
        let audit = &rules.audit;
        let (first_fall, last_fall) = (audit.fall, audit.last_fall());
        let rule_view = |rule: &HouseRule| {
            let first = (rule.shield_metal_cost, rule.shield_rare_metal_cost);
            let (shield_metal_cost, shield_rare_metal_cost) = self.shield_cost_from(first);
            HouseRuleView {
                answer: rule.name.clone(),
                crew: rule.crew,
                shield_metal_cost,
                shield_rare_metal_cost,
                treatment_cost: rule.treatment_cost,
            }
        };
        Some(QuestionsView {
            open: state.open.map(|question| match question {
                Question::HouseVote => OpenQuestion::HouseVote {
                    rules: rules.house_vote.rules.iter().map(rule_view).collect(),
                },
                Question::Audit => OpenQuestion::Audit {
                    stake_metal: audit.stake_metal,
                    first_fall,
                    last_fall,
                },
            }),
            house_rule: state.house_rule.clone(),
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
        let (vote, audit) = (&rules.house_vote, &rules.audit);
        let (phase, fall) = (self.clock.phase, self.clock.fall);
        let open_fits = match state.open {
            None => true,
            Some(Question::HouseVote) => {
                phase == Phase::Calm && fall == vote.fall && state.house_rule.is_none()
            }
            Some(Question::Audit) => {
                phase == Phase::Calm
                    && fall == audit.fall
                    && state.audit == Audit::Nothing
                    && self.audit_can_pay()
            }
        };
        let rule_fits = state.house_rule.as_ref().is_none_or(|name| {
            fall >= vote.fall && vote.rules.iter().any(|rule| rule.name == *name)
        });
        let over = fall > audit.last_fall() || fall == audit.last_fall() && phase == Phase::Salvage;
        let audit_fits = match state.audit {
            Audit::Nothing => true,
            Audit::Running => fall >= audit.fall && !over && self.audit_can_pay(),
            Audit::PrizeWaiting => over,
        };
        ensure(open_fits && rule_fits && audit_fits, "a question")
    }
}
