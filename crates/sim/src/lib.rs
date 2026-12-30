//! The rules of Slagfall. Builds and tests without the game engine.
//!
//! The same seed and inputs must give the same result on every platform.
//!
//! [`Sim`] is the simulation. `FORMATS.md` in this crate describes what goes in and what comes out.

// Decimals can differ between processors. `clippy.toml` bans the clock and hash maps.
#![deny(clippy::float_arithmetic)]

mod checksum;
mod messages;
mod random;
mod replay;
mod rules;
mod sim;

pub use messages::{
    Command, CrewView, Event, EventKind, Order, Phase, RefusedReason, Snapshot, ZoneView,
};
pub use replay::{Replay, platform_check};
pub use rules::{CrewStart, Rules};
pub use sim::Sim;

/// How many steps make one second of game time at normal speed.
pub const STEPS_PER_SECOND: u32 = 10;

/// How many position units make one map tile. The planet crate measures height in the same unit.
pub const UNITS_PER_TILE: i32 = 256;
