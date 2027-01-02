//! What goes out about storehouses. `FORMATS.md` explains it.

use serde::Serialize;

use crate::chains::StockView;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StoreEvent {
    /// Everything in it is gone. `goods` holds what there was, and never nothing.
    StoreLost {
        building: u32,
        x: i32,
        y: i32,
        goods: Vec<LostGoods>,
    },
    /// Right after `StoreLost`, if some of it blows up.
    StoreExploded {
        building: u32,
        x: i32,
        y: i32,
        goods: String,
        count: u32,
        radius: i32,
        /// What it takes off whatever it reaches.
        damage: u32,
    },
    /// `building` is what blew up, here and below. `x` and `y` are what was hurt.
    ExplosionHurtCrew {
        building: u32,
        crew: u32,
        x: i32,
        y: i32,
        damage: u32,
        health: u32,
    },
    ExplosionHurtBuilding {
        building: u32,
        other: u32,
        x: i32,
        y: i32,
        damage: u32,
        health: u32,
    },
    /// A fighter outside the shelter.
    ExplosionHurtFighter {
        building: u32,
        fighter: u32,
        x: i32,
        y: i32,
        damage: u32,
        health: u32,
    },
    /// It breaks if `health` is 0.
    ExplosionHurtShield {
        building: u32,
        shield: u32,
        x: i32,
        y: i32,
        damage: u32,
        health: u32,
    },
    /// `x` and `y` are the cut.
    ExplosionCutBelt {
        building: u32,
        belt: u32,
        x: i32,
        y: i32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LostGoods {
    pub goods: String,
    pub count: u32,
}

/// What the kind of a storehouse shows on top of every other building.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StoreKindView {
    pub goods: Vec<String>,
    pub holds: u32,
    pub reach: i32,
    /// The goods that blow up if it breaks.
    pub explodes: String,
    pub explosion_radius: i32,
    /// For each piece that was in it.
    pub damage_each: u32,
    pub only_leftovers: bool,
}

/// What lies in one storehouse.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StoreView {
    pub building: u32,
    pub stocks: Vec<StockView>,
}
