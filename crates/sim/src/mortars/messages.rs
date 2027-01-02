//! What comes out about mortars. They take the same orders as guns. `FORMATS.md` explains it.

use serde::Serialize;

/// `x` and `y` are the mortar, unless it says otherwise.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MortarEvent {
    MortarFired {
        building: u32,
        x: i32,
        y: i32,
        /// Where the shell will land.
        target_x: i32,
        target_y: i32,
        lands_at_step: u32,
        /// How much of its goods it took for this shell.
        count: u32,
        /// Where it took them from. `None` if they were in the mortar itself.
        storehouse: Option<u32>,
    },
    /// `x` and `y` are where the shell landed.
    ShellLanded { building: u32, x: i32, y: i32 },
    /// It has something to shoot at, and too little powder.
    MortarEmpty { building: u32, x: i32, y: i32 },
}

/// What the kind of a mortar shows on top of every other building.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MortarKindView {
    pub setup_seconds: u32,
    pub nearest: i32,
    pub reach: i32,
    pub shot_every_seconds: u32,
    pub flight_seconds: u32,
    pub damage: u32,
    pub blast_radius: i32,
    pub goods: String,
    pub goods_each: u32,
    pub holds: u32,
}

/// What a mortar that was placed shows on top of every other building.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MortarView {
    /// 0 once it is set up. A crew that packs it up makes this rise again.
    pub setup_steps_left: u32,
    /// The crew that is on its way with it.
    pub carried_by: Option<u32>,
    /// The player's setting: whether it may take powder, and so whether it shoots at all.
    pub powder_on: bool,
    /// How much is in its store.
    pub powder: u32,
    /// Whether there is enough powder for its next shell, in its store or in a storehouse nearby.
    pub has_powder: bool,
    /// Before this step it does not shoot again.
    pub loaded_at_step: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MortarsView {
    /// Those in the air, the next to land first.
    pub shells: Vec<ShellView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ShellView {
    /// The mortar that shot it, which may be gone by now.
    pub building: u32,
    /// Where it lands.
    pub x: i32,
    pub y: i32,
    pub lands_at_step: u32,
    pub blast_radius: i32,
}
