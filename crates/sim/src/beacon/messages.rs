//! What goes in and out about the beacon. `FORMATS.md` explains it.

use serde::{Deserialize, Serialize};

use crate::Corner;

use crate::RefusedReason;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BeaconOrder {
    /// Buys a beacon, or moves the one that stands.
    PlaceBeacon { x: i32, y: i32 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BeaconEvent {
    BeaconPlaced {
        x: i32,
        y: i32,
        /// 0 for a move.
        metal_paid: u32,
    },
    /// The fall has begun, and `zones` have become the single zone `zone`.
    BeaconAnswered {
        x: i32,
        y: i32,
        zone: u32,
        zones: Vec<u32>,
        /// What it really weighs, which shows whether it holds more than was forecast.
        size: u32,
        blast_radius: i32,
    },
    /// The fall has begun with nothing in reach. The beacon stays for the next.
    BeaconUnanswered { x: i32, y: i32 },
    /// The slag it called has come.
    BeaconDestroyed { x: i32, y: i32, zone: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BeaconView {
    pub metal_cost: u32,
    pub reach: i32,
    pub hold: u32,
    /// `None` if there is none.
    pub standing: Option<StandingBeacon>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StandingBeacon {
    pub x: i32,
    pub y: i32,
    /// How far it calls from here. Further than usual beside a nest of the hive.
    pub reach: i32,
    #[serde(flatten)]
    pub call: BeaconCall,
}

/// The slag that a beacon at some place takes, which lands there as one piece unless a gale
/// carries it on.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct BeaconCall {
    /// The zones, nearest first.
    pub takes: Vec<u32>,
    /// More zones that it may take. They show only as a rough area, so nobody can tell yet whether
    /// they are in reach. Left out when there are none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub may_take: Vec<u32>,
    /// How many of `may_take` it calls on average, in hundredths, worked out from the rough areas
    /// alone. Left out with them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub may_take_percent: Option<u32>,
    /// The forecast sizes of `takes` added up. Once slag is falling, what the piece really weighs.
    pub size: u32,
    pub blast_radius: i32,
    /// The most it can weigh, as far as the forecast tells, with all of `may_take` that it can hold.
    pub largest_size: u32,
    pub largest_blast_radius: i32,
    /// Whether a piece of any size it can have would get through to the pad, with everything as
    /// it is.
    pub would_hurt_pad: bool,
    /// Where it lands if a gale carries it as far as it can. It then lands anywhere on the straight
    /// line between the beacon and here. Left out when there is no gale.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drifts_to: Option<Corner>,
}

/// What a beacon would do at some place, for a preview under the player's finger.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BeaconSpot {
    pub x: i32,
    pub y: i32,
    /// How far it calls from here. Further than usual beside a nest of the hive.
    pub reach: i32,
    #[serde(flatten)]
    pub call: BeaconCall,
    /// What an order to place it here now would cost.
    pub metal: u32,
    /// Why that order would be refused, or `None` if it would not.
    pub refused: Option<RefusedReason>,
}
