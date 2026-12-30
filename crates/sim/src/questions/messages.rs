//! What goes in and comes out about questions.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Question {
    HouseVote,
    Audit,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum QuestionOrder {
    AnswerQuestion { question: Question, answer: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum QuestionEvent {
    QuestionAsked {
        question: Question,
        ends_at_step: u32,
    },
    QuestionAnswered {
        question: Question,
        answer: String,
        metal_paid: u32,
    },
    /// Calm ended without an answer, or the audit could no longer pay. It means the same as neither.
    QuestionLapsed {
        question: Question,
    },
    AuditPassed,
    AuditFailed {
        reason: AuditFailure,
        /// The crew that went down, if that was the reason.
        crew: Option<u32>,
        /// The shield that broke, if that was the reason.
        shield: Option<u32>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditFailure {
    CrewDown,
    PadHurt,
    ShieldFailed,
    NobodyOutside,
    /// The player called the proving fall, and no fall is left after the audit.
    RunEndsFirst,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct QuestionsView {
    /// The question that waits for an answer.
    pub open: Option<OpenQuestion>,
    /// The name of the rule the player chose.
    pub house_rule: Option<String>,
    pub audit: Option<AuditView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "question", rename_all = "snake_case")]
pub enum OpenQuestion {
    HouseVote {
        rules: Vec<HouseRuleView>,
    },
    Audit {
        stake_metal: u32,
        first_fall: u32,
        last_fall: u32,
    },
}

/// The prices as they would be right after choosing this rule.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HouseRuleView {
    pub answer: String,
    pub crew: u32,
    pub shield_metal_cost: u32,
    pub shield_rare_metal_cost: u32,
    pub treatment_cost: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum AuditView {
    Running {
        first_fall: u32,
        last_fall: u32,
    },
    /// The next shield needs no rare metal.
    PrizeWaiting,
}
