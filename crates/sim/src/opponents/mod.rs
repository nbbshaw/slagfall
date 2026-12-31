//! How opponents respond to the way the player plays.
//!
//! Nothing here sorts the player into a type. Each opponent reacts to things the player did, so
//! it can always say why, and the player can use that against it. `hive.rs` and `company.rs`
//! only decide: nothing there moves a unit or draws a random number. `nests/` plays the hive out
//! on the map.

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "rival companies come in a later change")
)]
mod company;
mod harm;
mod hive;
mod nests;

pub use harm::Tactic;
pub use hive::{Answer, LearningRules};
pub use nests::{
    FlightView, HiveEvent, HiveOrder, HiveRules, HiveView, NestRules, NestView, PodsView, Share,
    TacticView, WatcherRules, WatcherState, WatcherView,
};
pub(crate) use nests::{Hold, VERSION};
