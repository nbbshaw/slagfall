//! What goes into the simulation and what comes out. `FORMATS.md` is the guide for the
//! people who use these; keep the two in step.

use serde::{Deserialize, Serialize};

use crate::beacon::{BeaconEvent, BeaconOrder, BeaconView};
use crate::blueprints::BlueprintOrder;
use crate::buildings::{BuildingEvent, BuildingOrder, BuildingsView};
use crate::carry::{CarryEvent, LoadView};
use crate::chains::{ChainEvent, ChainOrder, ChainsView};
use crate::charges::{ChargeEvent, ChargeOrder, ChargesView};
use crate::falls::{FallNews, RoughEvent, ShapeEvent};
use crate::fetching::{FetchingEvent, FetchingOrder};
use crate::fighters::{FighterEvent, FighterOrder, FightersView};
use crate::guns::{GunEvent, GunOrder};
use crate::hiring::{Food, HiringEvent, HiringOrder, HiringView};
use crate::lasting::CheckSight;
use crate::lasting::{Cause, LastingEvent, LastingView};
use crate::lengths::RunLength;
use crate::levels::{LevelEvent, LevelOrder, LevelsView, Specialist};
use crate::lobbers::{LobberEvent, LobbersView};
use crate::loss::{LossEvent, LossOrder, MemorialView};
use crate::machines::{MachineEvent, MachineOrder, SiteView};
use crate::masts::MastSight;
use crate::menders::{MenderEvent, MenderOrder, MendersView};
use crate::mines::{MineEvent, MineOrder, MinesView};
use crate::mortars::{MortarEvent, MortarsView};
use crate::opponents::{HiveEvent, HiveOrder, HiveView};
use crate::people::{PeopleEvent, PersonView};
use crate::power::{PowerEvent, PowerView};
use crate::questions::{QuestionEvent, QuestionOrder, QuestionsView};
use crate::rams::{RamEvent, RamOrder, RamsView};
use crate::roads::{RoadEvent, RoadOrder, RoadsView};
use crate::salvage::{ScrapEvent, UncoveredEvent, VentEvent, VentsView};
use crate::scouting::{ScoutingEvent, ScoutingView};
use crate::stages::{StageEvent, StageOrder, StagesView};
use crate::stores::StoreEvent;
use crate::supply_orders::{ReliefStage, SupplyCommand, SupplyEvent, SupplyOrdersView};
use crate::trainings::{TrainingEvent, TrainingOrder, TrainingsView};
use crate::trucks::{TruckEvent, TruckOrder, TrucksView};
use crate::upgrades::{UpgradeEvent, UpgradeOrder, UpgradesView};
use crate::walls::{WallEvent, WallOrder, WallsView};
use crate::waves::{WaveEvent, WavesView};
use crate::weather::{WeatherEvent, WeatherView};

/// One player action. `step` must be the step the simulation is on now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Command {
    pub step: u32,
    #[serde(flatten)]
    pub order: Order,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Order {
    MoveCrew {
        crew: u32,
        x: i32,
        y: i32,
    },
    ShelterCrew {
        crew: u32,
    },
    TreatCrew {
        crew: u32,
    },
    Gather {
        crew: u32,
        pile: u32,
    },
    RepairPad {
        crew: u32,
    },
    RepairShield {
        crew: u32,
        shield: u32,
    },
    BuildShield {
        x: i32,
        y: i32,
    },
    MoveShield {
        shield: u32,
        x: i32,
        y: i32,
    },
    /// The player's setting for whether crews that finish work near a fall go to the shelter by
    /// themselves.
    SetShelterAlone {
        on: bool,
    },
    /// Ends the run early, once nothing more can happen to the pad.
    FinishRun,
    #[serde(untagged)]
    Stages(StageOrder),
    #[serde(untagged)]
    Buildings(BuildingOrder),
    #[serde(untagged)]
    Upgrades(UpgradeOrder),
    #[serde(untagged)]
    Fetching(FetchingOrder),
    #[serde(untagged)]
    Machines(MachineOrder),
    #[serde(untagged)]
    Beacon(BeaconOrder),
    #[serde(untagged)]
    Walls(WallOrder),
    #[serde(untagged)]
    Chains(ChainOrder),
    #[serde(untagged)]
    Questions(QuestionOrder),
    #[serde(untagged)]
    Roads(RoadOrder),
    #[serde(untagged)]
    Hive(HiveOrder),
    #[serde(untagged)]
    Trucks(TruckOrder),
    #[serde(untagged)]
    Guns(GunOrder),
    #[serde(untagged)]
    Charges(ChargeOrder),
    #[serde(untagged)]
    Blueprints(BlueprintOrder),
    #[serde(untagged)]
    Loss(LossOrder),
    #[serde(untagged)]
    Hiring(HiringOrder),
    #[serde(untagged)]
    Levels(LevelOrder),
    #[serde(untagged)]
    Supplies(SupplyCommand),
    #[serde(untagged)]
    Fighters(FighterOrder),
    #[serde(untagged)]
    Rams(RamOrder),
    #[serde(untagged)]
    Trainings(TrainingOrder),
    #[serde(untagged)]
    Menders(MenderOrder),
    #[serde(untagged)]
    Mines(MineOrder),
}

/// One thing that happened, for the game to show or play a sound for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Event {
    pub step: u32,
    #[serde(flatten)]
    pub kind: EventKind,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EventKind {
    PhaseStarted {
        phase: Phase,
        fall: u32,
        ends_at_step: u32,
        /// Only when calm begins.
        #[serde(skip_serializing_if = "Option::is_none")]
        calm: Option<CalmView>,
    },
    ZoneForecast(ZoneView),
    SlagLanded {
        zone: u32,
        pile: u32,
        x: i32,
        y: i32,
        size: u32,
    },
    SlagCooled {
        pile: u32,
        x: i32,
        y: i32,
        heat: u32,
        rare_metal: u32,
        rare_metal_lost: u32,
    },
    ShieldPlaced {
        shield: u32,
        x: i32,
        y: i32,
        ready_at_step: u32,
    },
    ShieldReady {
        shield: u32,
        x: i32,
        y: i32,
    },
    ShieldHeld {
        shield: u32,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
        damage: u32,
        health: u32,
    },
    ShieldFailed {
        shield: u32,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
        damage: u32,
    },
    /// Slag landed beside the shield, which kept its blast from something. It broke if `health`
    /// is 0.
    ShieldTookBlast {
        shield: u32,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
        damage: u32,
        health: u32,
    },
    ShieldRepaired {
        shield: u32,
        crew: u32,
        x: i32,
        y: i32,
        health: u32,
    },
    PadDamaged {
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
        damage: u32,
        health: u32,
        cover: Cover,
        shield: Option<u32>,
    },
    PadSaved {
        shield: u32,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
    },
    PadRepaired {
        crew: u32,
        x: i32,
        y: i32,
        health: u32,
    },
    CrewOrdered {
        crew: u32,
        task: TaskKind,
        x: i32,
        y: i32,
    },
    CrewArrived {
        crew: u32,
        task: TaskKind,
        x: i32,
        y: i32,
    },
    CrewFinished {
        crew: u32,
        reason: FinishedReason,
        x: i32,
        y: i32,
    },
    /// By itself, because its work is done and slag is near.
    CrewSeeksShelter {
        crew: u32,
        x: i32,
        y: i32,
    },
    ShelterAloneSet {
        on: bool,
    },
    CrewHurt {
        crew: u32,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
        damage: u32,
        health: u32,
        cover: Cover,
        shield: Option<u32>,
    },
    CrewSaved {
        crew: u32,
        reason: SavedReason,
        shield: Option<u32>,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
    },
    CrewAwaitsTreatment {
        crew: u32,
        x: i32,
        y: i32,
        rare_metal_cost: u32,
    },
    CrewRecovered {
        crew: u32,
        x: i32,
        y: i32,
        rare_metal_paid: u32,
    },
    MetalGathered {
        crew: u32,
        pile: u32,
        x: i32,
        y: i32,
        metal: u32,
        rare_metal: u32,
    },
    OrderRefused {
        reason: RefusedReason,
    },
    RunEnded {
        outcome: Outcome,
        fall: u32,
        rare_metal: u32,
        rare_metal_gathered: u32,
        /// What cost the run, if the pad was lost. Left out while lasting upgrades are off.
        #[serde(skip_serializing_if = "Option::is_none")]
        lost_to: Option<Cause>,
    },
    #[serde(untagged)]
    Scouting(ScoutingEvent),
    #[serde(untagged)]
    Stages(StageEvent),
    #[serde(untagged)]
    Buildings(BuildingEvent),
    #[serde(untagged)]
    Machines(MachineEvent),
    #[serde(untagged)]
    People(PeopleEvent),
    #[serde(untagged)]
    Upgrades(UpgradeEvent),
    #[serde(untagged)]
    Fetching(FetchingEvent),
    #[serde(untagged)]
    Beacon(BeaconEvent),
    #[serde(untagged)]
    Hive(HiveEvent),
    #[serde(untagged)]
    Walls(WallEvent),
    #[serde(untagged)]
    Weather(WeatherEvent),
    #[serde(untagged)]
    Chains(ChainEvent),
    #[serde(untagged)]
    Questions(QuestionEvent),
    #[serde(untagged)]
    Power(PowerEvent),
    #[serde(untagged)]
    Roads(RoadEvent),
    #[serde(untagged)]
    Trucks(TruckEvent),
    #[serde(untagged)]
    Charges(ChargeEvent),
    #[serde(untagged)]
    Loss(LossEvent),
    #[serde(untagged)]
    Waves(WaveEvent),
    #[serde(untagged)]
    Guns(GunEvent),
    #[serde(untagged)]
    Shape(ShapeEvent),
    #[serde(untagged)]
    Carry(CarryEvent),
    #[serde(untagged)]
    Hiring(HiringEvent),
    #[serde(untagged)]
    Levels(LevelEvent),
    #[serde(untagged)]
    Supplies(SupplyEvent),
    #[serde(untagged)]
    Fighters(FighterEvent),
    #[serde(untagged)]
    Rams(RamEvent),
    #[serde(untagged)]
    Trainings(TrainingEvent),
    #[serde(untagged)]
    Lobbers(LobberEvent),
    #[serde(untagged)]
    Menders(MenderEvent),
    #[serde(untagged)]
    Mortars(MortarEvent),
    #[serde(untagged)]
    Rough(RoughEvent),
    #[serde(untagged)]
    Stores(StoreEvent),
    #[serde(untagged)]
    Scrap(ScrapEvent),
    #[serde(untagged)]
    Uncovered(UncoveredEvent),
    #[serde(untagged)]
    Vent(VentEvent),
    #[serde(untagged)]
    Lasting(LastingEvent),
    #[serde(untagged)]
    Mines(MineEvent),
}

/// Why a shield did not save something.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Cover {
    /// No shield reached that far.
    None,
    /// A shield was there, but had been broken earlier.
    Broken,
    /// A shield was there, but was still being set up.
    SettingUp,
    /// This piece of slag broke through.
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SavedReason {
    Shelter,
    Shield,
    Wall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FinishedReason {
    PileEmpty,
    Repaired,
    /// A wall is as strong as it can be.
    Raised,
    /// More would make the wall trap blasts with the one across the pad. The same order again
    /// goes on.
    WouldTrap,
    NoMetal,
    BuildingRemoved,
    /// The crew it went to fetch is up again.
    NobodyToFetch,
    /// It carried another crew to the pad.
    BroughtHome,
    BeltRemoved,
    NoWayThere,
    ChargeTaken,
    /// The crew broke a site, or finished a visit to turn one.
    WorkDone,
    /// Something else broke the site, or turned it, before the crew was done.
    SiteEnded,
    /// Another crew finished the visit for this fall.
    TurnedThisFall,
    /// The machines came out before the crew was done.
    SiteGuarded,
    /// The crew is weak from working at the hive. It can be sent back.
    TooHurt,
    /// Another crew drives it now.
    TruckTaken,
    TruckBroken,
    /// The gun is ready to shoot.
    SetUp,
    /// Another crew took the gun away.
    BuildingMoved,
    /// Something else stands where the gun should go. It is packed up and stays where it was.
    PlaceTaken,
    /// A later order to another crew says otherwise about this gun.
    OtherOrder,
    /// The memorial stands.
    Built,
    /// A landing zone ahead came to light after the crew set off. The same order again goes on.
    SlagAhead,
    MineLaid,
    MineDugUp,
    /// The mine it was to dig up went off, or another crew has it.
    MineGone,
    /// The goods for a mine went elsewhere before the crew was done.
    NoGoods,
    /// An enemy came so near that a mine would go off under the crew's hands.
    EnemyNear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Survived,
    PadLost,
    /// The pad stands, but the region never got as far as a proving fall.
    NotSecured,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RefusedReason {
    NotUnderstood,
    WrongStep,
    RunOver,
    OutsideMap,
    NoSuchCrew,
    NoSuchPile,
    NoSuchShield,
    NoSuchSide,
    CrewDown,
    CrewNotDown,
    NotCalm,
    /// There is no level after this one.
    TopLevel,
    NothingToRepair,
    /// A crew has to mend the belt before it can move.
    BeltIsCut,
    /// Others leave it.
    BeltSplits,
    /// A belt runs that way already.
    SameBelt,
    NotEnoughMetal,
    NotEnoughRareMetal,
    /// Nobody has seen that ground yet.
    NotSeen,
    /// The region has not reached the secure stage.
    NotSecuredYet,
    /// More waves have to be over before the proving fall can be called.
    WavesToCome,
    NoSuchKind,
    NoSuchBuilding,
    TileTaken,
    MoltenSlag,
    TooSteep,
    NoSuchUpgrade,
    AlreadyFitted,
    NeedsFirstStep,
    /// The building is broken or not finished.
    OutOfUse,
    NotAtPad,
    AlreadyHome,
    AlreadyFetched,
    /// The time in the loop when this could be done has passed, or has not come yet.
    TooLate,
    /// The feature is off in this run.
    SwitchedOff,
    NoDeposit,
    NoSuchBelt,
    WrongGoods,
    NoRoute,
    /// Belts are not laid during a fall or the salvage.
    NotNow,
    NoWayThere,
    NoSuchSite,
    /// It is broken or turned already.
    SiteEnded,
    /// The second visit to turn a site must wait for the next fall.
    TurnedThisFall,
    /// A site cannot be turned while its machines are out.
    SiteGuarded,
    NoSuchQuestion,
    NoSuchAnswer,
    NoSuchRoad,
    NothingToLay,
    NoSuchTruck,
    TruckTaken,
    TruckBroken,
    NotDriving,
    AlreadySetUp,
    /// This kind of building stays where it is.
    CannotMove,
    HasCharge,
    /// The crew has had nothing to eat for too long.
    CrewResting,
    /// A relief crew that is on its way out.
    CrewLeaving,
    /// Nothing can be fitted to a crew that is only borrowed.
    ReliefCrew,
    /// No order can be filled before this fall.
    TooEarly,
    /// This calm's order is filled.
    OneOrderAFall,
    NoSuchMemorial,
    /// The memorial has a place.
    AlreadyPlaced,
    /// The memorial has no place yet.
    NotPlaced,
    AlreadyBuilt,
    NoSuchFighter,
    /// The command center has as many as it can lead, with those on order.
    TooManyFighters,
    /// This training is not one the player can choose now.
    NotOnCard,
    /// The governor has as many trainings as fit in one run.
    TooManyTrainings,
    /// It takes a training that the governor does not have.
    NotTrained,
    /// Crews rally once a fall.
    AlreadyRallied,
    /// Nobody is left to do it.
    AllCrewsDown,
    /// A rally is for the warning, the fall and the salvage.
    NoRallyInCalm,
    /// The player sees no such enemy.
    NoSuchEnemy,
    /// There is no mark to take away.
    NothingMarked,
    /// Only one crew a run goes to foreman school.
    AlreadySchooled,
    /// That is for the crews that a run starts with.
    NotFromStart,
    NotEnoughGoods,
    NoSuchMender,
    /// Those on order and those that are down count too.
    TooManyMenders,
    /// No wave that the player knows of is coming or here.
    NoWaveAnnounced,
    /// No wave that the player knows of comes by here.
    NotOnTheWay,
    TooCloseToPad,
    /// As many lie ready, or are being buried, as there can be.
    TooManyMines,
    EnemyNear,
    NoSuchMine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Calm,
    Warning,
    Fall,
    Salvage,
}

/// What a crew is doing, or on its way to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskKind {
    Idle,
    Move,
    Defend,
    Shelter,
    Gather,
    RepairPad,
    RepairShield,
    RepairBuilding,
    Fetch,
    Carry,
    BreakSite,
    TurnSite,
    RepairBelt,
    RaiseWall,
    RepairRoad,
    BreakNest,
    BreakPods,
    TakeTruck,
    RepairTruck,
    RepairMender,
    SetUpBuilding,
    /// Packing it up, and then on the way with it and setting it up again.
    MoveBuilding,
    FetchCharge,
    BuildMemorial,
    Deliver,
    LayMine,
    DigUpMine,
}

/// How long this calm is, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct CalmView {
    pub seconds: u32,
    /// What a calm this late in the run lasts, before anything below changes it.
    pub usual_seconds: u32,
    pub land_percent: u32,
    /// Added because the last fall was hard, or 0.
    pub hard_fall_seconds: u32,
}

/// Everything needed to draw the region. It holds only what the player may know.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Snapshot {
    /// Signed, like the engine's own numbers, and text, because some JSON readers round
    /// large numbers.
    pub seed: String,
    pub step: u32,
    pub map_size: i32,
    pub phase: Phase,
    pub fall: u32,
    pub last_fall: u32,
    /// Left out while every run is as long as the others.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<RunLength>,
    pub phase_ends_at_step: u32,
    /// Only during calm.
    pub calm: Option<CalmView>,
    pub outcome: Option<Outcome>,
    /// Whether `finish_run` is allowed. Left out while it is not.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub can_finish: bool,
    pub metal: u32,
    pub rare_metal: u32,
    /// Since the start, spent or not.
    pub rare_metal_gathered: u32,
    pub shield_metal_cost: u32,
    pub shield_rare_metal_cost: u32,
    pub treatment_cost: u32,
    pub repair_metal_per_second: u32,
    pub repair_health_per_second: u32,
    pub damage_per_size: DamageView,
    pub pad: PadView,
    pub shields: Vec<ShieldView>,
    pub crews: Vec<CrewView>,
    /// What is known about the coming fall, if falls come in kinds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_fall: Option<FallNews>,
    pub zones: Vec<ZoneView>,
    pub piles: Vec<PileView>,
    /// Left out while scouting is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scouting: Option<ScoutingView>,
    /// Left out while region stages are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stages: Option<StagesView>,
    /// `None` while buildings are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buildings: Option<BuildingsView>,
    /// `None` while machine sites are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sites: Option<Vec<SiteView>>,
    /// `None` while people are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub people: Option<Vec<PersonView>>,
    /// `None` while upgrades are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upgrades: Option<UpgradesView>,
    /// `None` while beacons are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beacon: Option<BeaconView>,
    /// `None` while the hive is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hive: Option<HiveView>,
    /// `None` while walls are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub walls: Option<WallsView>,
    /// What is here or has been announced, if anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weather: Option<WeatherView>,
    /// `None` while chains are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chains: Option<ChainsView>,
    /// `None` while questions are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub questions: Option<QuestionsView>,
    /// `None` while power is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub power: Option<PowerView>,
    /// `None` while roads are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roads: Option<RoadsView>,
    /// `None` while trucks are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trucks: Option<TrucksView>,
    /// `None` while charges are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub charges: Option<ChargesView>,
    /// `None` while loss is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memorials: Option<Vec<MemorialView>>,
    /// `None` while waves are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waves: Option<WavesView>,
    /// `None` while hiring is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hiring: Option<HiringView>,
    /// `None` while levels are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub levels: Option<LevelsView>,
    /// `None` while orders for supplies are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supply_orders: Option<SupplyOrdersView>,
    /// `None` while fighters are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fighters: Option<FightersView>,
    /// `None` while rams are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rams: Option<RamsView>,
    /// `None` while mortars are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mortars: Option<MortarsView>,
    /// `None` while trainings are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trainings: Option<TrainingsView>,
    /// `None` while lobbers don't throw.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lobbers: Option<LobbersView>,
    /// `None` while lasting upgrades are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lasting: Option<LastingView>,
    /// `None` while vents are off, or there are none on this land.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vents: Option<VentsView>,
    /// `None` while menders are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub menders: Option<MendersView>,
    /// `None` while mines are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mines: Option<MinesView>,
}

/// Harm done by slag of size 1. Size 2 does twice as much, and so on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DamageView {
    pub pad: u32,
    pub shield: u32,
    pub crew: u32,
    /// What a shield loses when it keeps a blast from what it covers. 0 while it does so for free.
    pub shield_by_blast: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PadView {
    pub x: i32,
    pub y: i32,
    pub radius: i32,
    pub health: u32,
    pub max_health: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ShieldView {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub radius: i32,
    pub health: u32,
    pub max_health: u32,
    pub ready_at_step: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CrewView {
    pub id: u32,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub target_x: i32,
    pub target_y: i32,
    /// The straight lines still ahead, by where each one ends. The last is the target. Left out
    /// when the crew is there, and while crews walk straight over everything.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub route: Vec<Corner>,
    pub task: TaskKind,
    /// The crew is down, and an order to treat it would be allowed if there is metal for it.
    pub can_be_treated: bool,
    pub health: u32,
    pub max_health: u32,
    /// The crew is down, and was brought home to the pad. `None` while fetching is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub home: Option<bool>,
    /// What treating this crew costs. `None` while fetching is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub treatment_cost: Option<u32>,
    /// The next fall could kill somebody in the crew. `None` while loss is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub in_danger: Option<bool>,
    /// `None` while carrying is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub load: Option<LoadView>,
    /// Only for a crew that was hired.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub food: Option<Food>,
    /// The next calm has nothing for it, as things are now. Only for a crew that was hired.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub food_runs_out: Option<bool>,
    /// Only for a crew that came with a level or went to foreman school.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub specialist: Option<Specialist>,
    /// Only for a relief crew, which is borrowed for one fall.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relief: Option<ReliefStage>,
}

/// Where a crew turns, or stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Corner {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ZoneView {
    pub zone: u32,
    pub x: i32,
    pub y: i32,
    pub radius: i32,
    pub likely_size: u32,
    /// How far from where it lands slag of the likely size does harm.
    pub blast_radius: i32,
    /// Whether nobody can tell its size, as in a dust storm. The two fields above then hold the
    /// worst case. Left out for all other zones.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub size_unknown: bool,
    /// Where the middle of the zone would be if a gale carried the slag as far as it can. The slag
    /// lands within `radius` of some place between here and there. Left out when there is no gale.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drifts_to: Option<Corner>,
    /// Whether the zone is only known to lie somewhere within `radius`. Left out for all others.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub rough: bool,
    /// Only for an exact zone in a fall whose zones start out rough.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lands_at_step: Option<u32>,
    /// Only for a zone that a watch mast made exact.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by_mast: Option<MastSight>,
    /// Only for the zone that Tally has checked in this fall, with Checked twice.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by_check: Option<CheckSight>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PileView {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub size: u32,
    pub metal: u32,
    pub rare_metal: u32,
    /// Cooling steps left, down to 0 when cold.
    pub heat: u32,
    pub heat_percent: u32,
    /// When the next drop in heat comes, or `None` when cold or the run is over.
    pub cools_at_step: Option<u32>,
    /// What will be left at that drop if nobody gathers any before then.
    pub rare_metal_after_cooling: u32,
    /// Whether it landed in a cold snap, which changed how fast it cools and is gathered. Left
    /// out for all other piles.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cracked: bool,
    /// Whether it landed in a dust storm, which keeps it hot for longer. Left out for all other
    /// piles.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dusted: bool,
    /// Whether it is what a shield left of slag. Left out for all other piles.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub scrap: bool,
    /// Whether slag uncovered it. Left out for all other piles.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub uncovered: bool,
    /// Whether it is what the open vent holds. Left out for all other piles.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub vent: bool,
}
