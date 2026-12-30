//! Sites: the places on the land worth going to, such as metal in the ground.

use crate::TilePos;

/// What is at a site. The numbers are part of the format, so only add new ones at the end. Code
/// that reads them must skip numbers it does not know.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum SiteKind {
    /// Ordinary metal in the ground.
    Metal = 0,
    /// Ice thick enough to cut, for water.
    Ice = 1,
    /// The next four hold machines left from before.
    Depot = 2,
    GuardPost = 3,
    RepairBay = 4,
    Factory = 5,
}

/// One place worth going to. It never changes: what is left there, and who holds it, belong to
/// the simulation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Site {
    pub kind: SiteKind,
    pub at: TilePos,
    /// How much there is, in percent of an ordinary site of this kind. Always 100 for machines.
    pub richness: u8,
}
