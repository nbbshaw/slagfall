//! The rules of Slagfall. Builds and tests without the game engine.
//!
//! The same seed and inputs must give the same result on every platform.
//!
//! [`Sim`] is the simulation. `FORMATS.md` in this crate describes what goes in and what comes out.

// Decimals can differ between processors. `clippy.toml` bans the clock and hash maps.
#![deny(clippy::float_arithmetic)]

mod beacon;
mod blueprints;
mod buildings;
mod carry;
mod chains;
mod charges;
mod checksum;
mod clock;
mod crews;
mod falls;
mod fetching;
mod fighters;
mod guns;
mod hiring;
mod lasting;
mod lengths;
mod levels;
mod lobbers;
mod loss;
mod machines;
mod masts;
mod menders;
mod messages;
mod mines;
mod mortars;
mod opponents;
mod pad;
mod paths;
mod people;
mod point;
mod power;
pub mod production;
mod questions;
mod rams;
mod random;
mod replay;
mod roads;
mod rules;
mod salvage;
mod save;
mod scouting;
mod settled;
mod shields;
mod sim;
mod stages;
mod stores;
mod supply_orders;
mod trainings;
mod trucks;
mod upgrades;
mod walls;
mod waves;
mod weather;

pub use beacon::{
    BeaconCall, BeaconEvent, BeaconOrder, BeaconRules, BeaconSpot, BeaconView, StandingBeacon,
};
pub use blueprints::{
    Blueprint, BlueprintBelt, BlueprintBuilding, BlueprintOrder, BlueprintRules, BlueprintSpot,
};
pub use buildings::{
    BuildingEvent, BuildingKind, BuildingOrder, BuildingRules, BuildingSpot, BuildingView,
    BuildingsView, KindView, Price,
};
pub use carry::{CarryEvent, CarryRules, LoadView};
pub use chains::{
    Batch, BeltRefundView, BeltRoute, BeltRules, BeltView, ChainEvent, ChainOrder, ChainRules,
    ChainsView, DepositRules, DepositView, FirstPrice, LandGoods, MissedView, PadStore, SplitRules,
    SplitStop, SplitView, Spot, StockView, Work, WorkKind, WorkState, WorkView,
};
pub use charges::{ChargeEvent, ChargeOrder, ChargeRules, ChargesView};
pub use clock::{CalmPercent, PhaseRules};
pub use crews::{CrewRules, CrewStart};
pub use falls::{
    FallKind, FallNews, FallRules, HeavySlag, RoughEvent, RoughRules, ShapeEvent, ShapeRules,
};
pub use fetching::{FetchingEvent, FetchingOrder, FetchingRules};
pub use fighters::{
    FighterEvent, FighterOrder, FighterRules, FighterView, FightersView, HomeReason,
};
pub use guns::{
    GunEvent, GunKind, GunKindView, GunOrder, GunRules, GunView, PowderKindView, PowderRules,
    PowderView,
};
pub use hiring::{Food, HiringEvent, HiringOrder, HiringRules, HiringView};
pub use lasting::{
    Carried, Cause, CauseRules, CheckSight, CheckedRules, Choice, DangerRules, DangerView, Face,
    FaceRules, FaceView, GraceRules, HandoverRules, LastingEvent, LastingRules, LastingUpgrade,
    LastingView, LongerFormRules, Offer, PickRefused, PropertyRules, PropertyView, Record,
    RecordView,
};
pub use lengths::{HeavyFallRules, HeavySizes, LengthKind, LengthRules, MapRules, RunLength};
pub use levels::{
    GoodsDiscount, LevelEvent, LevelGoodsView, LevelOrder, LevelPrice, LevelPriceView, LevelRules,
    LevelsView, Specialist, SpecialistRules, SpecialistView,
};
pub use lobbers::{LobberEvent, LobberRules, LobberShellView, LobberView, LobbersView};
pub use loss::{GriefReason, LossEvent, LossOrder, LossRules, MemorialView, NameView, PlaceView};
pub use machines::{
    MachineEvent, MachineOrder, MachineRules, MachineSiteKind, SiteRules, SiteState, SiteView,
};
pub use masts::{MastKind, MastKindView, MastRules, MastSight, RealSlag};
pub use menders::{
    MenderEvent, MenderHomeReason, MenderJob, MenderOrder, MenderRules, MenderView, MendersView,
    Mends, OrderedMender,
};
pub use messages::*;
pub use mines::{MineEvent, MineOrder, MineRules, MineView, MinesView};
pub use mortars::{MortarEvent, MortarKindView, MortarRules, MortarView, MortarsView, ShellView};
pub use opponents::{
    FlightView, HiveEvent, HiveOrder, HiveRules, HiveView, LearningRules, NestRules, NestView,
    PodsView, Share, Tactic, TacticView, WatcherRules, WatcherState, WatcherView,
};
pub use pad::PadRules;
pub use people::{Moment, PeopleEvent, PeopleRules, PersonView};
pub use power::{GeneratorKind, PowerEvent, PowerRules, PowerView};
pub use questions::{
    AuditFailure, AuditRules, AuditView, OpenQuestion, Question, QuestionEvent, QuestionOrder,
    QuestionRules, QuestionsView,
};
pub use rams::{RamEvent, RamOrder, RamRules, RamView, RamsView};
pub use replay::{RECORDINGS, Replay, platform_check};
pub use roads::{RoadEvent, RoadOrder, RoadPlan, RoadRules, RoadsView};
pub use rules::Rules;
pub use salvage::{
    SalvageRules, ScrapEvent, UncoveredEvent, UncoveredRules, VentEvent, VentPlace, VentRules,
    VentsView,
};
pub use save::{Land, LoadError};
pub use scouting::{CrewSight, ScoutingEvent, ScoutingRules, ScoutingView};
pub use settled::{
    FallRefused, Priority, PriorityRules, Settled, SettledEvent, SettledEventKind, SettledRules,
};
pub use shields::{ShieldRules, ShieldStart};
pub use sim::Sim;
pub use stages::{ProvingReason, Stage, StageEvent, StageOrder, StageRules, StagesView};
pub use stores::{
    ExplosionRules, LostGoods, StoreEvent, StoreKind, StoreKindView, StoreRules, StoreView,
};
pub use supply_orders::{
    ReliefStage, SupplyCommand, SupplyEvent, SupplyOrderRules, SupplyOrdersView, SupplyReward,
};
pub use trainings::{
    AidRules, AidView, DrillRules, FocusRules, FocusView, GoodsPrice, Pay, RallyRules, RallyView,
    SchoolView, Training, TrainingEvent, TrainingOrder, TrainingRules, TrainingsView,
};
pub use trucks::{TruckEvent, TruckOrder, TruckRules, TruckView, TrucksView};
pub use upgrades::{
    Changes, FittedView, PartView, Upgrade, UpgradeEvent, UpgradeOrder, UpgradeRules,
    UpgradeTarget, UpgradesView,
};
pub use walls::{WallEvent, WallOrder, WallRules, WallView, WallsView};
pub use waves::{
    EnemyCount, EnemyKind, EnemyKindRules, EnemyKindView, EnemyKindsRules, EnemyRules, EnemyTarget,
    EnemyView, RoofRules, WaveEvent, WaveRules, WaveTiming, WaveView, WavesView,
};
pub use weather::{
    ColdRules, Compass, DustRules, FlareRules, FogRules, GaleRules, RegionWeather, WeatherEffect,
    WeatherEvent, WeatherKind, WeatherRules, WeatherView,
};

/// How many steps make one second of game time at normal speed.
pub const STEPS_PER_SECOND: u32 = 10;

/// How many position units make one map tile. Height uses the same unit.
pub const UNITS_PER_TILE: i32 = slagfall_planet::HEIGHT_PER_TILE;

/// How many position units the map is wide and high.
pub const MAP_SIZE: i32 = slagfall_planet::REGION_SIZE as i32 * UNITS_PER_TILE;
