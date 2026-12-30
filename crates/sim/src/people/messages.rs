//! What comes out about people. `FORMATS.md` explains it.

use serde::Serialize;

use super::Moment;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PeopleEvent {
    /// Names the one in the crew who was hurt worst, straight after slag hurt the crew,
    /// or fog brought it down.
    PersonHurt {
        person: u32,
        crew: u32,
        /// `None` if it was not slag that did it.
        zone: Option<u32>,
        x: i32,
        y: i32,
        /// The crew went down.
        down: bool,
    },
}

/// The names, the job, the reason and the habit count from 1 in the lists of words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PersonView {
    pub id: u32,
    pub crew: u32,
    pub given_name: u32,
    pub family_name: u32,
    pub job: u32,
    pub reason: u32,
    pub habit: u32,
    /// The crew is down, and nobody in it was hurt worse.
    pub hurt_worst: bool,
    /// The oldest first.
    pub moments: Vec<Moment>,
}
