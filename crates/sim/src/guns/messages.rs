//! What goes in and out about guns. `FORMATS.md` explains it.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GunOrder {
    SetUpBuilding {
        crew: u32,
        building: u32,
    },
    /// `x` and `y` are where its middle should be, as when a building is placed.
    MoveBuilding {
        crew: u32,
        building: u32,
        x: i32,
        y: i32,
    },
    /// Whether this gun takes powder when a wave sets off.
    SetGunPowder {
        building: u32,
        on: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GunEvent {
    /// It shoots from now on.
    BuildingSetUp {
        building: u32,
        crew: u32,
        x: i32,
        y: i32,
    },
    /// The crew takes it from `x` and `y` to its new place, which is taken from now on.
    BuildingPacked {
        building: u32,
        crew: u32,
        x: i32,
        y: i32,
        to_x: i32,
        to_y: i32,
    },
    GunFired {
        building: u32,
        x: i32,
        y: i32,
        enemy: u32,
        enemy_x: i32,
        enemy_y: i32,
        damage: u32,
        /// Left out for a shot without powder.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        loaded: bool,
    },
    /// The answer to the order, also when it changes nothing.
    GunPowderSet { building: u32, on: bool },
    /// It took its goods from the landing pad or a storehouse, and hits harder until this wave is
    /// over.
    GunLoaded {
        building: u32,
        x: i32,
        y: i32,
        count: u32,
        /// Left out for the pad.
        #[serde(skip_serializing_if = "Option::is_none")]
        storehouse: Option<u32>,
    },
    /// There was too little for it, so it shoots as always in this wave.
    GunNotLoaded { building: u32, x: i32, y: i32 },
}

/// What the kind of a gun shows on top of every other building.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GunKindView {
    pub setup_seconds: u32,
    pub reach: i32,
    pub damage_per_second: u32,
    /// Left out while powder is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub powder: Option<PowderKindView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PowderKindView {
    pub goods: String,
    pub goods_each: u32,
    /// Of a loaded gun.
    pub damage_per_second: u32,
}

/// What a gun that was placed shows on top of every other building.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GunView {
    /// 0 once it is set up. A crew that packs it up makes this rise again.
    pub setup_steps_left: u32,
    /// The crew that is on its way with it.
    pub carried_by: Option<u32>,
    /// The enemy it shoots at now.
    pub target: Option<u32>,
    /// The nest it shoots at now, because no enemy is in its reach. Left out if there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nest: Option<u32>,
    /// Left out while powder is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub powder: Option<PowderView>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct PowderView {
    /// The player's setting for this gun.
    pub on: bool,
    /// For the wave that is here.
    pub loaded: bool,
    /// It found too little in the wave that is here, and doesn't ask again before the next. Left
    /// out otherwise.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub missed: bool,
}
