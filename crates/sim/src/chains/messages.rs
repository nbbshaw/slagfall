//! What goes in and out about goods and belts. `FORMATS.md` explains it.

use serde::{Deserialize, Serialize};

use crate::RefusedReason;
use crate::stores::StoreView;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChainOrder {
    LayBelt {
        from: u32,
        /// `None` is the landing pad. It must be given, so that a forgotten field is noticed.
        #[serde(deserialize_with = "Option::deserialize")]
        to: Option<u32>,
        /// A place that the belt goes through. Both or neither.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bend_x: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bend_y: Option<i32>,
    },
    /// Lays a belt that leaves another one at its tile nearest to `x` and `y`, and takes the same
    /// goods to another end.
    SplitBelt {
        belt: u32,
        x: i32,
        y: i32,
        /// As in `LayBelt`, and so is the bend.
        #[serde(deserialize_with = "Option::deserialize")]
        to: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bend_x: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bend_y: Option<i32>,
    },
    /// Whether this belt takes all it can before the other belts from the same building get any.
    /// If none does, they share evenly.
    SetBeltFirst {
        belt: u32,
        on: bool,
    },
    RemoveBelt {
        belt: u32,
    },
    RepairBelt {
        crew: u32,
        belt: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChainEvent {
    /// `x` and `y` are the middle of the belt, here and below.
    BeltLaid {
        belt: u32,
        from: u32,
        to: Option<u32>,
        goods: String,
        x: i32,
        y: i32,
        metal: u32,
        ready_at_step: u32,
    },
    /// It has another route now, and the same ends. `metal` is what that cost, and `refund` what
    /// one that still waits gave back for a shorter route.
    BeltMoved {
        belt: u32,
        x: i32,
        y: i32,
        metal: u32,
        refund: u32,
        ready_at_step: u32,
    },
    BeltReady {
        belt: u32,
        x: i32,
        y: i32,
    },
    /// `x` and `y` are the cut.
    BeltCut {
        belt: u32,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
    },
    /// `x` and `y` are where the cut was, and `cuts` is how many are left.
    BeltMended {
        belt: u32,
        crew: u32,
        x: i32,
        y: i32,
        cuts: u32,
    },
    BeltRemoved {
        belt: u32,
        x: i32,
        y: i32,
        /// What the player got back.
        metal: u32,
    },
    BeltFirstSet {
        belt: u32,
        on: bool,
    },
    /// One way of a split takes nothing, and its goods go the other way.
    BeltPassedBy {
        belt: u32,
        x: i32,
        y: i32,
        why: SplitStop,
    },
    DepositEmpty {
        building: u32,
        x: i32,
        y: i32,
        goods: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ChainsView {
    pub deposits: Vec<DepositView>,
    pub works: Vec<WorkView>,
    /// What the landing pad keeps.
    pub pad: Vec<StockView>,
    pub belts: Vec<BeltView>,
    /// What a split costs on top of its belt. `None` while belts cannot split.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub split_metal: Option<u32>,
    /// What the belts of each building give back when it is removed. `None` while belts cannot
    /// split.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub belt_refunds: Option<Vec<BeltRefundView>>,
    /// Left out while storehouses are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stores: Option<Vec<StoreView>>,
    /// Whether belts can wait for the calm and move. Left out while that is off.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub wait_and_move: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BeltRefundView {
    pub building: u32,
    pub metal: u32,
}

/// What mortars go short of for longer if goods are taken from this place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct MissedView {
    /// A workshop or storehouse. `None` is the landing pad.
    pub building: Option<u32>,
    pub mortars: u32,
    /// What they all still have room for together.
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DepositView {
    pub id: u32,
    pub goods: String,
    pub x: i32,
    pub y: i32,
    pub left: u32,
    /// How much there was at the start.
    pub held: u32,
    /// The drill that stands on it.
    pub building: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkState {
    Working,
    /// Less than it could.
    Slow,
    Stopped,
    /// Its deposit is.
    Empty,
    /// Not ready yet, or broken.
    OutOfUse,
}

/// What a drill or workshop is doing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WorkView {
    pub building: u32,
    pub makes: String,
    pub state: WorkState,
    /// The goods it is short of. If it is slow or stopped without lacking anything, what it
    /// makes has nowhere to go.
    pub lacks: Option<String>,
    pub stocks: Vec<StockView>,
    /// Whether it holds up the rest of a line to the pad. Left out if not.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub slowest: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StockView {
    pub goods: String,
    pub count: u32,
    pub holds: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Spot {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BeltView {
    pub id: u32,
    pub from: u32,
    pub to: Option<u32>,
    pub goods: String,
    /// Both ends and every corner. Straight lines between them show the belt.
    pub route: Vec<Spot>,
    /// How many tiles it covers between its two ends.
    pub tiles: u32,
    /// What it carries now.
    pub goods_an_hour: u32,
    /// What it carries from one calm to the next in the long run, whatever lies in the stores now.
    pub goods_a_fall: u32,
    /// Whether it holds up the rest of a line to the pad. Left out if not.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub slowest: bool,
    pub cuts: Vec<Spot>,
    pub ready_at_step: u32,
    /// Paid for in the salvage, and laid as the calm begins.
    pub waits: bool,
    /// The metal that taking it up would give back now.
    pub refund: u32,
    /// Where it leaves another belt. `None` if it starts at `from` itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub split: Option<SplitView>,
    /// Whether it takes all it can before the other belts from `from`. Left out if not.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub first: bool,
}

/// The place where a belt leaves another one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct SplitView {
    pub belt: u32,
    pub x: i32,
    pub y: i32,
}

/// Why a belt that shares goods with others takes none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SplitStop {
    /// Here, or on the way that it shares.
    Cut,
    /// Its end is.
    Full,
    /// The building at its end is broken or not finished.
    OutOfUse,
}

/// Where a belt would go, for a preview under the player's finger.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BeltRoute {
    /// Empty if there is no way.
    pub route: Vec<Spot>,
    pub tiles: u32,
    /// For one that moves, only what the new route costs more than the old.
    pub metal: u32,
    /// What comes back for a shorter route of a belt that still waits.
    pub refund: u32,
    /// The belt between these ends that would move, or `None` for a new one.
    pub moves: Option<u32>,
    /// Why an order to lay it now would be refused, or `None` if it would not.
    pub refused: Option<RefusedReason>,
}

impl BeltRoute {
    pub(crate) fn nowhere(why: RefusedReason) -> Self {
        Self {
            route: Vec::new(),
            tiles: 0,
            metal: 0,
            refund: 0,
            moves: None,
            refused: Some(why),
        }
    }
}
