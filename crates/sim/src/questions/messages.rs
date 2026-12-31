//! What goes in and comes out about questions.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Question {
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
    pub audit: Option<AuditView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "question", rename_all = "snake_case")]
pub enum OpenQuestion {
    Audit {
        stake_metal: u32,
        first_fall: u32,
        last_fall: u32,
    },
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
