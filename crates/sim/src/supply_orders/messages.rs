//! What goes in and out about orders for supplies. `FORMATS.md` explains it.

use serde::{Deserialize, Serialize};

use crate::RefusedReason;

/// What an order brings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupplyReward {
    Metal,
    ReliefCrew,
}

/// What the player tells the simulation, called a command in `FORMATS.md`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SupplyCommand {
    FillSupplyOrder {
        reward: SupplyReward,
    },
    /// The same kind of order, but the goods take the place of the rare metal of a new shield there.
    OrderShield {
        x: i32,
        y: i32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SupplyEvent {
    /// `x` and `y` are the pad.
    SupplyOrderFilled {
        reward: SupplyReward,
        x: i32,
        y: i32,
        goods: String,
        count: u32,
        /// 0 for a relief crew.
        metal: u32,
    },
    /// After the `ShieldPlaced` of that shield.
    ShieldOrdered {
        shield: u32,
        x: i32,
        y: i32,
        goods: String,
        count: u32,
        /// What was still paid.
        metal: u32,
        /// What it would have cost without the order.
        rare_metal_saved: u32,
    },
    /// It stands at the pad and is ready to go.
    ReliefArrived {
        crew: u32,
        name: String,
        x: i32,
        y: i32,
    },
    /// It leaves as the salvage ends.
    ReliefLeavesSoon {
        crew: u32,
        x: i32,
        y: i32,
        leaves_at_step: u32,
    },
    /// It was out as the salvage ended, and takes no more orders.
    ReliefGoesHome { crew: u32, x: i32, y: i32 },
    /// It is not in the snapshot any more.
    ReliefLeft {
        crew: u32,
        name: String,
        x: i32,
        y: i32,
        /// Whether it was hurt so badly that others took it along.
        down: bool,
    },
}

/// How close a relief crew is to leaving.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReliefStage {
    Here,
    LeavesSoon,
    /// It takes no more orders.
    GoesHome,
}

/// An order that takes the place of the rare metal of the next shield.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ShieldOrderView {
    pub metal_cost: u32,
    pub rare_metal_saved: u32,
    /// Why no shield can be ordered now, wherever it would stand, or `None` if one can.
    pub refused: Option<RefusedReason>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SupplyOrdersView {
    pub goods: String,
    /// What an order takes from the outpost.
    pub count: u32,
    /// What it brings if the player picks metal.
    pub metal: u32,
    pub first_fall: u32,
    /// Why no order can be filled now, or `None` if one can.
    pub refused: Option<RefusedReason>,
    pub shield: ShieldOrderView,
    /// How much of the same goods guns will take from the outpost for the next wave.
    pub guns_need: u32,
    /// How much of them would still fit in mortars that may take any. Left out while mortars are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mortars_need: Option<u32>,
}
