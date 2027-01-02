use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CarryEvent {
    /// From now on, metal counts only at the pad.
    CarryingStarted,
    LoadSetOff {
        crew: u32,
        x: i32,
        y: i32,
        metal: u32,
        rare_metal: u32,
        back_to_pile: Option<u32>,
    },
    /// A truck that is not full goes on by itself to a pile that it was not sent to.
    LoadGoesOn {
        crew: u32,
        x: i32,
        y: i32,
        metal: u32,
        rare_metal: u32,
        to_pile: u32,
    },
    LoadDelivered {
        crew: u32,
        x: i32,
        y: i32,
        metal: u32,
        rare_metal: u32,
        back_to_pile: Option<u32>,
    },
    LoadDropped {
        crew: u32,
        pile: u32,
        x: i32,
        y: i32,
        metal: u32,
        rare_metal: u32,
    },
    LoadTooLate {
        crew: u32,
        x: i32,
        y: i32,
        metal: u32,
        rare_metal: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LoadView {
    pub metal: u32,
    pub rare_metal: u32,
    pub most: u32,
    /// The last step to set off for the pad and still be in time, with this load.
    pub leave_by_step: Option<u32>,
    /// The pile where its truck fills up, or is on its way to. Left out unless the crew chose it
    /// by itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fills_up_at: Option<u32>,
}
