//! Whole runs under random orders, many of them wrong or badly timed, to find what tests
//! written for one rule at a time miss. Every failure names the seed that repeats it.

mod fall_loop;
mod shipped;

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZero;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

use fall_loop::{content, fall_loop_rules};
use serde::{Deserialize, Serialize};
use shipped::shipped_rules;
use slagfall_sim::{
    BeaconEvent, BeaconOrder, BeaconRules, BeltView, BuildingEvent, BuildingKind, BuildingOrder,
    BuildingRules, Carried, CarryEvent, CarryRules, ChainEvent, ChainOrder, ChainRules, Changes,
    ChargeEvent, ChargeOrder, ChargeRules, ColdRules, Command, CrewSight, CrewView, DustRules,
    EnemyKind, EnemyKindsRules, EnemyRules, Event, EventKind, Face, FallKind, FetchingEvent,
    FetchingOrder, FetchingRules, FighterEvent, FighterOrder, FighterRules, FighterView,
    FinishedReason, FirstPrice, FittedView, FlareRules, FogRules, Food, GaleRules, GoodsDiscount,
    GoodsPrice, GunEvent, GunKind, GunOrder, GunRules, HeavyFallRules, HeavySizes, HiringEvent,
    HiringOrder, HiringRules, HiveEvent, HiveOrder, HiveRules, HiveView, HomeReason, Land,
    LastingEvent, LastingUpgrade, LearningRules, LengthRules, LevelEvent, LevelOrder, LevelPrice,
    LevelRules, LobberEvent, LobberRules, LossEvent, LossOrder, LossRules, MAP_SIZE, MachineEvent,
    MachineOrder, MachineRules, MapRules, MastRules, MenderEvent, MenderHomeReason, MenderJob,
    MenderOrder, MenderRules, MenderView, Mends, MineEvent, MineOrder, MineRules, MortarEvent,
    MortarRules, NestRules, Order, Outcome, Pay, PeopleRules, Phase, PileView, PowderRules,
    PowerEvent, PowerRules, Price, ProvingReason, Question, QuestionEvent, QuestionOrder,
    QuestionRules, RamEvent, RamOrder, RamRules, RamView, RefusedReason, RegionWeather, RoadEvent,
    RoadOrder, RoadRules, RoughEvent, RoughRules, Rules, ScoutingEvent, ScoutingRules, ScrapEvent,
    ShapeEvent, ShapeRules, Sim, SiteRules, SiteView, Snapshot, Specialist, SpecialistRules,
    SplitRules, StageEvent, StageOrder, StageRules, StoreEvent, StoreRules, StoreView,
    SupplyCommand, SupplyEvent, SupplyOrderRules, SupplyReward, TaskKind, Training, TrainingEvent,
    TrainingOrder, TrainingRules, TruckEvent, TruckOrder, TruckRules, UncoveredEvent,
    UncoveredRules, UpgradeEvent, UpgradeOrder, UpgradeRules, UpgradeTarget, UpgradesView,
    VentEvent, VentRules, WallEvent, WallOrder, WallRules, WallView, WatcherRules, WaveEvent,
    WaveRules, WeatherEvent, WeatherKind, WeatherRules, WorkView, ZoneView,
};

const RUNS: u64 = 48;
/// More runs, with machine sites. They are apart so that they change nothing in the others.
const RUNS_WITH_SITES: u64 = 16;
/// The same for waves of enemies. Half of them also have sites.
const RUNS_WITH_WAVES: u64 = 12;
/// The same for charges, which take powder away from where the other runs want to see it.
const RUNS_WITH_CHARGES: u64 = 12;
/// The same for waves and goods together, so that guns load with powder.
const RUNS_WITH_LOADS: u64 = 8;
/// The same with storehouses, always with charges. A quarter of them also have fighters.
const RUNS_WITH_STORES: u64 = 12;
/// The same for fighters, always with waves.
const RUNS_WITH_FIGHTERS: u64 = 8;
/// The same for trainings, always with zones that start out rough.
const RUNS_WITH_TRAININGS: u64 = 12;
/// The same with lasting upgrades, and a pad weak enough that Grace period is used.
const RUNS_WITH_LASTING: u64 = 8;
/// The same for menders, with belts, guns and walls for them. One mends a belt in only every fourth.
const RUNS_WITH_MENDERS: u64 = 24;
/// The same for mines that cost metal, which is seldom short as goods are. Half of them also have
/// fighters.
const RUNS_WITH_MINES: u64 = 8;
/// The same for orders, and for levels that goods make cheaper. Half of them also have waves.
const RUNS_WITH_ORDERS: u64 = 8;
const HIVE_RUNS: u64 = 12;

/// SplitMix64. The simulation keeps its own to itself.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn one_in(&mut self, chance: u64) -> bool {
        self.next().is_multiple_of(chance)
    }

    fn between(&mut self, low: i32, high: i32) -> i32 {
        low + (self.next() % (high - low + 1) as u64) as i32
    }

    /// An id from the list, or now and then one that may not exist.
    fn id(&mut self, ids: impl Iterator<Item = u32>) -> u32 {
        let ids: Vec<u32> = ids.collect();
        if ids.is_empty() || self.one_in(20) {
            self.between(0, 99) as u32
        } else {
            ids[(self.next() % ids.len() as u64) as usize]
        }
    }

    /// Mostly near the pad, sometimes at the very edge of the map or outside it.
    fn place(&mut self, now: &Snapshot) -> (i32, i32) {
        match self.between(0, 9) {
            0 => (self.between(-1, 0), self.between(MAP_SIZE - 1, MAP_SIZE)),
            1 => (i32::MIN, i32::MAX),
            2 => (now.pad.x, now.pad.y),
            _ => (
                now.pad.x + self.between(-3000, 3000),
                now.pad.y + self.between(-3000, 3000),
            ),
        }
    }

    fn belt(&mut self, now: &Snapshot, bend: (i32, i32)) -> ChainOrder {
        let works = || now.chains.iter().flat_map(|all| &all.works);
        let from = self.id(works().map(|work| work.building));
        // Mostly a belt that can carry something, or powder would hardly ever be made.
        let is_drill = works().any(|work| work.building == from && work.makes == "sulphur");
        let any = self.one_in(4);
        let shops = works().filter(|work| any || work.makes == "powder");
        let placed = now.buildings.iter().flat_map(|all| &all.placed);
        let mortars = placed.filter(|building| building.mortar.is_some());
        let ends = shops.map(|work| work.building);
        let to = self.id(ends.chain(mortars.map(|mortar| mortar.id)));
        let to_pad = self.one_in(
            if is_drill && now.menders.is_none() && now.supply_orders.is_none() {
                8
            } else {
                2
            },
        );
        let stores = stores(now).unwrap_or_default();
        let to = if !stores.is_empty() && !self.one_in(8) {
            self.id(stores.iter().map(|store| store.building))
        } else {
            to
        };
        let bend = self.one_in(3).then_some(bend);
        ChainOrder::LayBelt {
            from,
            to: (!to_pad).then_some(to),
            bend_x: bend.map(|(x, _)| x),
            bend_y: bend.map(|(_, y)| y),
        }
    }

    fn command(&mut self, now: &Snapshot) -> Command {
        // Errands take long, so a crew on one is mostly left alone.
        let errand =
            |crew: &&CrewView| matches!(crew.task, TaskKind::RepairBelt | TaskKind::FetchCharge);
        let free = now.crews.iter().filter(|crew| !errand(crew));
        let crew = if self.one_in(10) {
            self.id(now.crews.iter().map(|crew| crew.id))
        } else {
            self.id(free.map(|crew| crew.id))
        };
        let shield = self.id(now.shields.iter().map(|shield| shield.id));
        let pile = self.id(now.piles.iter().map(|pile| pile.id));
        let other = self.id(now
            .crews
            .iter()
            .filter(|crew| crew.health == 0)
            .map(|crew| crew.id));
        let memorials = now.memorials.iter().flatten();
        let memorial = self.id(memorials.map(|memorial| memorial.id));
        let (x, y) = self.place(now);
        let building = {
            let placed = now.buildings.iter().flat_map(|all| &all.placed);
            self.id(placed.map(|building| building.id))
        };
        let full_stores = stores(now).unwrap_or_default().iter();
        let full_stores: Vec<u32> = full_stores
            .filter(|store| store.stocks.iter().any(|stock| stock.count > 0))
            .map(|store| store.building)
            .collect();
        // They are of use against waves and against the hive.
        let has_guns = {
            let mut kinds = now.buildings.iter().flat_map(|all| &all.kinds);
            kinds.any(|one| one.kind == "ground_gun")
        };
        let has_mortars = now.mortars.is_some();
        let has_masts = {
            let mut kinds = now.buildings.iter().flat_map(|all| &all.kinds);
            kinds.any(|one| one.mast.is_some())
        };
        let kind = [
            "shed",
            "hall",
            "castle",
            "power_generator",
            "sulphur_drill",
            "powder_workshop",
        ];
        let kind = kind[self.between(0, if now.chains.is_some() { 5 } else { 2 }) as usize];
        // Charges need a drill and a workshop at the same time, so one that is missing often comes
        // first.
        let has = |goods: &str| {
            let mut works = now.chains.iter().flat_map(|all| &all.works);
            works.any(|work| work.makes == goods)
        };
        let kind = match now.charges {
            Some(_) if !has("sulphur") && self.one_in(2) => "sulphur_drill",
            Some(_) if !has("powder") && self.one_in(2) => "powder_workshop",
            _ if now.menders.is_some() && !has("sulphur") && self.one_in(2) => "sulphur_drill",
            _ if now.supply_orders.is_some() && !has("sulphur") && self.one_in(2) => {
                "sulphur_drill"
            }
            _ if has_mortars && self.one_in(2) => "mortar",
            _ if stores(now).is_some() && self.one_in(3) => "storehouse",
            _ if has_guns && self.one_in(2) => "ground_gun",
            _ if has_masts && self.one_in(3) => "watch_mast",
            _ => kind,
        }
        .to_owned();
        let belts = now.chains.iter().flat_map(|all| &all.belts);
        let cut_belt = belts.clone().find(|belt| !belt.cuts.is_empty());
        let cut_belt = cut_belt.map(|belt| belt.id);
        let belts: Vec<u32> = belts.map(|belt| belt.id).collect();
        // A question is open only for a moment, so it is answered more often then.
        let asked = now.questions.as_ref().is_some_and(|all| all.open.is_some());
        let order = match self.between(0, 14) {
            // Few belts are cut, so without this hardly any would be mended. Menders need some too.
            _ if cut_belt.is_some() && self.one_in(if now.menders.is_some() { 20 } else { 6 }) => {
                Order::Chains(ChainOrder::RepairBelt {
                    crew,
                    belt: cut_belt.unwrap_or_default(),
                })
            }
            _ if self.one_in(if now.can_finish { 80 } else { 400 }) => Order::FinishRun,
            _ if self.one_in(50) => Order::SetShelterAlone { on: self.one_in(2) },
            _ if now.sites.is_some() && self.one_in(3) => {
                let site = self.id(now.sites.iter().flatten().map(|site| site.id));
                Order::Machines(if self.one_in(8) {
                    MachineOrder::BreakSite { crew, site }
                } else {
                    MachineOrder::TurnSite { crew, site }
                })
            }
            _ if now.hiring.is_some() && self.one_in(16) => {
                Order::Hiring(match self.between(0, 5) {
                    0 => HiringOrder::BuyRations {
                        amount: self.between(0, 3) as u32,
                    },
                    1 | 2 => HiringOrder::KeepCrewsFed { on: self.one_in(3) },
                    _ => HiringOrder::HireCrew,
                })
            }
            // Few storehouses have anything in them, and not for long.
            _ if !full_stores.is_empty() && self.one_in(8) => {
                Order::Charges(ChargeOrder::FetchCharge {
                    crew,
                    building: Some(self.id(full_stores.into_iter())),
                })
            }
            _ if now.levels.is_some() && self.one_in(32) => {
                let specialist = if self.one_in(2) {
                    Specialist::Gatherer
                } else {
                    Specialist::Builder
                };
                let levels = now.levels.as_ref();
                let cheaper = levels.and_then(|levels| levels.next.as_ref()?.with_goods.as_ref());
                let pay = if cheaper.is_some() && self.one_in(2) {
                    Pay::Goods
                } else {
                    Pay::Metal
                };
                Order::Levels(LevelOrder::BuyLevel { specialist, pay })
            }
            _ if now.supply_orders.is_some() && self.one_in(6) => {
                let reward = if self.one_in(3) {
                    SupplyReward::Metal
                } else {
                    SupplyReward::ReliefCrew
                };
                Order::Supplies(SupplyCommand::FillSupplyOrder { reward })
            }
            _ if now.questions.is_some() && self.one_in(if asked { 2 } else { 16 }) => {
                let question = Question::Audit;
                let answers = ["stake", "neither", "maybe"];
                let answer = answers[self.between(0, 2) as usize].to_owned();
                Order::Questions(QuestionOrder::AnswerQuestion { question, answer })
            }
            _ if now.roads.is_some() && self.one_in(5) => {
                let (to_x, to_y) = self.place(now);
                let bend = self.one_in(4).then(|| self.place(now));
                let cut = now.roads.as_ref().map_or(&[][..], |roads| &roads.cut);
                let (cut_x, cut_y) = match cut {
                    _ if self.one_in(10) => (x, y),
                    [] => (x, y),
                    [first, ..] => ((first % 64) as i32 * 256, (first / 64) as i32 * 256),
                };
                Order::Roads(if self.one_in(2) {
                    RoadOrder::LayRoad {
                        x,
                        y,
                        to_x,
                        to_y,
                        bend_x: bend.map(|(x, _)| x),
                        bend_y: bend.map(|(_, y)| y),
                    }
                } else {
                    let (x, y) = (cut_x, cut_y);
                    RoadOrder::RepairRoad { crew, x, y }
                })
            }
            _ if now.hive.is_some() && self.one_in(3) => Order::Hive(if self.one_in(4) {
                HiveOrder::BreakPods { crew }
            } else {
                let nests = now.hive.iter().flat_map(|hive| &hive.nests);
                let nest = self.id(nests.map(|nest| nest.id));
                HiveOrder::BreakNest { crew, nest }
            }),
            _ if now.trainings.is_some() && self.one_in(8) => {
                let card = now.trainings.iter().flat_map(|all| &all.card);
                let card: Vec<Training> = card.copied().collect();
                let all = if card.is_empty() || self.one_in(4) {
                    &Training::ALL[..]
                } else {
                    &card
                };
                let training = all[self.between(0, all.len() as i32 - 1) as usize];
                let pay = if self.one_in(3) {
                    Pay::Goods
                } else {
                    Pay::Metal
                };
                let enemies = now.waves.iter().flat_map(|waves| &waves.enemies);
                let enemy = self.id(enemies.map(|one| one.id));
                let can_mark = (now.trainings.iter()).any(|all| all.focus_fire.is_some());
                Order::Trainings(match self.between(0, 4) {
                    _ if can_mark && self.one_in(2) => TrainingOrder::MarkEnemy {
                        enemy: (!self.one_in(5)).then_some(enemy),
                    },
                    0..=2 => TrainingOrder::Train { training, pay },
                    3 => TrainingOrder::Rally,
                    _ => TrainingOrder::SchoolCrew {
                        crew,
                        specialist: if self.one_in(2) {
                            Specialist::Gatherer
                        } else {
                            Specialist::Builder
                        },
                    },
                })
            }
            _ if now.trucks.is_some() && self.one_in(5) => {
                // Drawn only here, so that runs without trucks stay as they were.
                let placed = now.trucks.iter().flat_map(|all| &all.placed);
                let truck = self.id(placed.map(|truck| truck.id));
                Order::Trucks(match self.between(0, 6) {
                    0 => TruckOrder::BuildTruck {},
                    1..=3 => TruckOrder::TakeTruck { crew, truck },
                    4 => TruckOrder::LeaveTruck { crew },
                    _ => TruckOrder::RepairTruck { crew, truck },
                })
            }
            _ if now.buildings.is_some() && self.one_in(4) => {
                Order::Buildings(match self.between(0, 9) {
                    0..=4 => {
                        // Few places would do for a drill.
                        let near = now.chains.iter().flat_map(|all| &all.deposits).next();
                        let (x, y) = match near {
                            Some(at) if kind == "sulphur_drill" => (at.x + 99, at.y),
                            _ => (x, y),
                        };
                        BuildingOrder::PlaceBuilding { kind, x, y }
                    }
                    5..=8 => BuildingOrder::RepairBuilding { crew, building },
                    _ => BuildingOrder::RemoveBuilding { building },
                })
            }
            _ if has_guns && self.one_in(4) => {
                // Mostly near the last place, because packing and walking far take long.
                let gun = now.buildings.iter().flat_map(|all| &all.placed);
                let gun = gun.clone().find(|one| one.id == building);
                let (x, y) = match gun {
                    Some(gun) if !self.one_in(4) => (gun.x + 700, gun.y + self.between(-700, 700)),
                    _ => (x, y),
                };
                let has_powder = now.buildings.iter().flat_map(|all| &all.placed);
                let has_powder = has_powder
                    .flat_map(|one| &one.gun)
                    .any(|gun| gun.powder.is_some());
                Order::Guns(if has_powder && self.one_in(6) {
                    GunOrder::SetGunPowder {
                        building,
                        on: !self.one_in(4),
                    }
                } else if self.one_in(3) {
                    GunOrder::MoveBuilding {
                        crew,
                        building,
                        x,
                        y,
                    }
                } else {
                    GunOrder::SetUpBuilding { crew, building }
                })
            }
            _ if now.rams.is_some() && self.one_in(8) => Order::Rams(RamOrder::BuyRam),
            _ if now.fighters.is_some() && self.one_in(4) => {
                let all = now.fighters.iter().flat_map(|all| &all.all);
                let one = self.id(all.clone().map(|one| one.id));
                // Half of the time to where an enemy is, or few would meet.
                let enemy = now.waves.iter().flat_map(|waves| &waves.enemies).next();
                let (x, y) = match enemy {
                    Some(enemy) if self.one_in(2) => (enemy.x, enemy.y),
                    _ => (x, y),
                };
                Order::Fighters(if self.one_in(3) {
                    FighterOrder::BuyFighter
                } else {
                    let fighters = match self.between(0, 3) {
                        0 => vec![one],
                        1 => vec![one, one + 1],
                        _ => all.map(|one| one.id).collect(),
                    };
                    FighterOrder::SendFighters { fighters, x, y }
                })
            }
            _ if now.menders.is_some() && self.one_in(6) => {
                let all = now.menders.iter().flat_map(|all| &all.all);
                let down = all.clone().find(|one| one.down).map(|one| one.id);
                let mender = self.id(all.map(|one| one.id));
                let jobs = [MenderJob::Belts, MenderJob::Guns, MenderJob::Walls];
                let job = match jobs[self.between(0, 2) as usize] {
                    // Few belts are cut, so the others leave theirs for one.
                    _ if cut_belt.is_some() && self.one_in(2) => MenderJob::Belts,
                    job => job,
                };
                Order::Menders(match self.between(0, 5) {
                    0 => MenderOrder::BuyMender { job },
                    1 => MenderOrder::SetMenderJob {
                        mender,
                        job: (!self.one_in(4)).then_some(job),
                    },
                    _ => MenderOrder::RepairMender {
                        crew,
                        mender: down.unwrap_or(mender),
                    },
                })
            }
            _ if now.upgrades.is_some() && self.one_in(4) => {
                let UpgradesView { parts, fitted, .. } = now.upgrades.as_ref().unwrap();
                // Chance alone hardly ever finds the one thing that can have a second step.
                let mut target = None;
                if now.fighters.is_some() && self.one_in(2) {
                    target = Some((UpgradeTarget::Fighter, 0));
                } else if !fitted.is_empty() && self.one_in(2) {
                    let one = &fitted[self.between(0, fitted.len() as i32 - 1) as usize];
                    target = Some((one.on, one.id));
                }
                if let Some((on, id)) = target {
                    let has = fitted.iter().find(|one| (one.on, one.id) == (on, id));
                    let has = has.and_then(|has| parts.iter().find(|p| p.upgrade == has.upgrade));
                    let first = has.map(|has| has.needs.as_ref().unwrap_or(&has.upgrade));
                    let next: Vec<_> = parts
                        .iter()
                        .filter(|part| part.on == on && part.needs.as_ref() == first)
                        .collect();
                    if !next.is_empty() {
                        let part = next[self.between(0, next.len() as i32 - 1) as usize];
                        let upgrade = part.upgrade.clone();
                        return Command {
                            step: now.step,
                            order: Order::Upgrades(UpgradeOrder::FitUpgrade { upgrade, id }),
                        };
                    }
                }
                let part = self.between(0, parts.len() as i32) as usize;
                let part = parts.get(part);
                let upgrade = part.map_or("horn", |part| &part.upgrade);
                // Few buildings are of the right kind.
                let kind = part.and_then(|part| part.kind.as_ref());
                let placed = now.buildings.iter().flat_map(|all| &all.placed);
                let mut placed = placed.filter(|building| Some(&building.kind) == kind);
                let building_to_fit = placed.next_back().map(|building| building.id);
                // The outpost itself sells what is for the beacon.
                let at_outpost = part
                    .is_some_and(|part| part.on == UpgradeTarget::Beacon && part.kind.is_none());
                let for_fighter = part.is_some_and(|part| part.on == UpgradeTarget::Fighter);
                let building_to_fit = if at_outpost {
                    Some(0)
                } else if for_fighter {
                    // Sometimes it asks for one alone, which is refused.
                    Some(u32::from(self.one_in(4)))
                } else {
                    building_to_fit
                };
                Order::Upgrades(UpgradeOrder::FitUpgrade {
                    upgrade: upgrade.to_owned(),
                    id: match self.between(0, 4) {
                        0 => crew,
                        1 => shield,
                        _ => building_to_fit.unwrap_or(crew),
                    },
                })
            }
            _ if now.beacon.is_some() && self.one_in(6) => {
                Order::Beacon(BeaconOrder::PlaceBeacon { x, y })
            }
            // Only a cut belt can be mended, and few are cut.
            _ if now.charges.is_some() && cut_belt.is_some() && self.one_in(6) => {
                Order::Chains(ChainOrder::RepairBelt {
                    crew,
                    belt: cut_belt.unwrap(),
                })
            }
            _ if now.chains.iter().any(|all| all.split_metal.is_some()) && self.one_in(8) => {
                let on = || now.chains.iter().flat_map(|all| &all.belts);
                // One that goods move on, or hardly any split would ever share them.
                let any = on().all(|belt| belt.goods_an_hour == 0);
                let on = on().filter(|belt| any || belt.goods_an_hour > 0);
                let belt = self.id(on.map(|belt| belt.id));
                let ChainOrder::LayBelt { to, .. } = self.belt(now, (x, y)) else {
                    unreachable!("it lays a belt");
                };
                Order::Chains(if self.one_in(4) {
                    let on = !self.one_in(4);
                    ChainOrder::SetBeltFirst { belt, on }
                } else {
                    ChainOrder::SplitBelt {
                        belt,
                        x,
                        y,
                        to,
                        bend_x: None,
                        bend_y: None,
                    }
                })
            }
            _ if now.chains.is_some() && self.one_in(4) => {
                Order::Chains(match self.between(0, 9) {
                    0..=4 => self.belt(now, (x, y)),
                    5..=8 => ChainOrder::RepairBelt {
                        crew,
                        belt: self.id(belts.into_iter()),
                    },
                    _ => ChainOrder::RemoveBelt {
                        belt: self.id(belts.into_iter()),
                    },
                })
            }
            _ if now.charges.is_some() && self.one_in(5) => {
                let works = now.chains.iter().flat_map(|all| &all.works);
                let shops: Vec<_> = works.filter(|work| work.makes == "powder").collect();
                // Few workshops ever have any, so those are chosen first.
                let has_some = |work: &&&WorkView| {
                    let mut stocks = work.stocks.iter();
                    stocks.any(|stock| stock.goods == "powder" && stock.count > 0)
                };
                let any = !shops.iter().any(|work| has_some(&work));
                let shops = shops.iter().filter(|work| any || has_some(work));
                let building = self.id(shops.map(|work| work.building));
                let stores = stores(now).unwrap_or_default();
                let building = if !stores.is_empty() && !self.one_in(8) {
                    self.id(stores.iter().map(|store| store.building))
                } else {
                    building
                };
                Order::Charges(ChargeOrder::FetchCharge {
                    crew,
                    building: (!self.one_in(3)).then_some(building),
                })
            }
            _ if now.mines.is_some() && self.one_in(5) => {
                let laid = now.mines.iter().flat_map(|all| &all.laid);
                let mine = self.id(laid.map(|mine| mine.id));
                // Anywhere else, hardly any place would be on the way of a wave.
                let waves = now.waves.iter().flat_map(|all| [&all.here, &all.coming]);
                let route = waves.flatten().next().map_or(&[][..], |wave| &wave.route);
                let (x, y) = match route {
                    [.., from, to] if !self.one_in(8) => {
                        let part = self.between(50, 99);
                        let along = |from: i32, to: i32| from + (to - from) * part / 100;
                        (along(from.x, to.x), along(from.y, to.y))
                    }
                    _ => (x, y),
                };
                Order::Mines(if self.one_in(6) {
                    MineOrder::DigUpMine { crew, mine }
                } else {
                    MineOrder::LayMine { crew, x, y }
                })
            }
            _ if now.walls.is_some() && self.one_in(6) => {
                let side = self.between(0, 8) as u32;
                Order::Walls(WallOrder::RaiseWall { crew, side })
            }
            0 => Order::MoveCrew { crew, x, y },
            1 => Order::ShelterCrew { crew },
            2 => Order::TreatCrew { crew },
            3 => Order::RepairPad { crew },
            4 => Order::RepairShield { crew, shield },
            5 => Order::BuildShield { x, y },
            6 => Order::MoveShield { shield, x, y },
            7 | 8 => Order::Fetching(FetchingOrder::FetchCrew { crew, other }),
            // Seldom, so that some runs wait until the fall is called for them.
            9 if self.one_in(8) => Order::Stages(StageOrder::CallProvingFall),
            10 => Order::Loss(LossOrder::PlaceMemorial { memorial, x, y }),
            11 => Order::Loss(LossOrder::BuildMemorial { crew, memorial }),
            _ => Order::Gather { crew, pile },
        };
        let late = u32::from(self.one_in(40));
        Command {
            step: now.step + late,
            order,
        }
    }
}

/// The metal, the rare metal, and the rare metal gathered so far that `events` should leave.
fn stores_after(before: &Snapshot, events: &[Event], rules: &Rules) -> (u32, u32, u32) {
    let (mut metal, mut rare, mut gathered) =
        (before.metal, before.rare_metal, before.rare_metal_gathered);
    // Whoever starts a phase does so after the work of that step.
    let from = rules
        .carry
        .as_ref()
        .map_or(u32::MAX, |carry| carry.from_fall);
    let carries = before.fall >= from;
    for event in events {
        match event.kind {
            EventKind::Questions(QuestionEvent::QuestionAnswered { metal_paid, .. }) => {
                metal -= metal_paid;
            }
            EventKind::Buildings(BuildingEvent::BuildingPlaced { ref kind, .. }) => {
                let kinds = &before.buildings.as_ref().unwrap().kinds;
                let price = &kinds
                    .iter()
                    .find(|other| other.kind == *kind)
                    .unwrap()
                    .price;
                metal -= price.metal;
                rare -= price.rare_metal;
            }
            EventKind::Roads(
                RoadEvent::RoadLaid { metal: paid, .. }
                | RoadEvent::RoadRepaired { metal: paid, .. },
            )
            | EventKind::Fighters(FighterEvent::FighterBought { metal: paid, .. })
            | EventKind::Rams(RamEvent::RamBought { metal: paid, .. })
            | EventKind::Mines(MineEvent::MineLaid { metal: paid, .. }) => metal -= paid,
            EventKind::Trucks(TruckEvent::TruckBuilt {
                metal: paid,
                rare_metal: too,
                ..
            }) => {
                metal -= paid;
                rare -= too;
            }
            EventKind::Mines(MineEvent::MineDugUp { metal: back, .. })
            | EventKind::Supplies(SupplyEvent::SupplyOrderFilled { metal: back, .. }) => {
                metal += back;
            }
            EventKind::Menders(MenderEvent::MenderBought { metal: paid, .. }) => metal -= paid,
            EventKind::Menders(MenderEvent::MenderMended {
                metal: used,
                pile: None,
                ..
            }) => {
                metal -= used;
                assert!(metal >= rules.menders.as_ref().unwrap().metal_floor);
            }
            EventKind::Trucks(TruckEvent::TruckRepaired { .. })
            | EventKind::Menders(MenderEvent::MenderRepaired { .. }) => {
                metal -= rules.crews.repair_metal_per_second;
            }
            EventKind::Buildings(BuildingEvent::BuildingRemoved { metal: back, .. }) => {
                metal += back;
            }
            EventKind::Buildings(BuildingEvent::BuildingRepaired { .. }) => {
                metal -= rules.crews.repair_metal_per_second;
            }
            EventKind::Chains(ChainEvent::BeltLaid { metal: paid, .. }) => metal -= paid,
            EventKind::Chains(ChainEvent::BeltMoved {
                metal: paid,
                refund,
                ..
            }) => metal = metal - paid + refund,
            EventKind::Chains(ChainEvent::BeltRemoved { metal: back, .. }) => metal += back,
            EventKind::Chains(ChainEvent::BeltMended { .. }) => {
                metal -= rules.chains.as_ref().unwrap().belts.mend_metal;
            }
            EventKind::MetalGathered {
                metal: more,
                rare_metal,
                ..
            } if !carries => {
                metal += more;
                rare += rare_metal;
                gathered += rare_metal;
            }
            EventKind::Carry(CarryEvent::LoadDelivered {
                metal: more,
                rare_metal,
                ..
            }) => {
                metal += more;
                rare += rare_metal;
                gathered += rare_metal;
            }
            EventKind::Machines(MachineEvent::SiteBroken {
                metal: more,
                rare_metal,
                ..
            }) => {
                metal += more;
                rare += rare_metal;
                gathered += rare_metal;
            }
            EventKind::PadRepaired { .. } | EventKind::ShieldRepaired { .. } => {
                metal -= rules.crews.repair_metal_per_second;
            }
            EventKind::CrewRecovered {
                rare_metal_paid, ..
            } => rare -= rare_metal_paid,
            EventKind::Hiring(HiringEvent::CrewHired {
                metal: paid,
                rare_metal,
                ..
            })
            | EventKind::Trainings(TrainingEvent::Trained {
                metal: paid,
                rare_metal,
                ..
            })
            | EventKind::Levels(LevelEvent::LevelBought {
                metal: paid,
                rare_metal,
                ..
            }) => {
                metal -= paid;
                rare -= rare_metal;
            }
            EventKind::Hiring(HiringEvent::RationsBought { metal: paid, .. }) => metal -= paid,
            EventKind::Loss(LossEvent::MemorialPlaced { .. }) => {
                metal -= rules.loss.as_ref().unwrap().memorial_metal;
            }
            EventKind::Upgrades(UpgradeEvent::UpgradeFitted {
                metal: price,
                rare_metal,
                ..
            }) => {
                metal -= price;
                rare -= rare_metal;
            }
            EventKind::ShieldPlaced { shield, .. }
                if before.shields.iter().all(|other| other.id != shield) =>
            {
                metal -= before.shield_metal_cost;
                rare -= before.shield_rare_metal_cost;
            }
            EventKind::Beacon(BeaconEvent::BeaconPlaced { metal_paid, .. }) => metal -= metal_paid,
            EventKind::Walls(WallEvent::WallRaised {
                metal: used,
                pile: None,
                ..
            }) => metal -= used,
            _ => {}
        }
    }
    (metal, rare, gathered)
}

/// What the runs got to, so that rules nobody reached do not pass unnoticed.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Reached {
    survived: u32,
    pads_lost: u32,
    shields_built: usize,
    treatments_paid: u32,
    free_returns: u32,
    blasts_taken: u32,
    landed_unseen: u32,
    piles_found: u32,
    proving_called: u32,
    proving_waited: u32,
    buildings_placed: u32,
    buildings_broken: u32,
    buildings_repaired: u32,
    buildings_removed: u32,
    first_steps: u32,
    second_steps: u32,
    works_upgraded: u32,
    fighters_upgraded: u32,
    /// By the name of a second step for a gun or a fighter. No number, so `play_all` joins it by
    /// itself.
    #[serde(skip)]
    choices_fitted: BTreeSet<String>,
    magnets: u32,
    brought_home: u32,
    put_down: u32,
    cheaper_treatments: u32,
    beacons_answered: u32,
    beacons_unanswered: u32,
    beacons_destroyed: u32,
    walls_raised: u32,
    walls_raised_from_slag: u32,
    walls_held: u32,
    walls_fallen: u32,
    walls_crumbled: u32,
    blasts_trapped: u32,
    traps_avoided: u32,
    stops_before_slag: u32,
    fogs: u32,
    downed_by_fog: u32,
    sites_broken_by_crews: u32,
    sites_broken_by_slag: u32,
    sites_half_turned: u32,
    sites_turned: u32,
    cracked_and_gathered: u32,
    dusted_and_cooled: u32,
    landed_in_a_gale: u32,
    zones_exact: u32,
    zones_exact_by_mast: u32,
    scrap_left: u32,
    metal_uncovered: u32,
    vents_opened: u32,
    vents_closed: u32,
    gathered_at_vents: u32,
    scrap_gathered: u32,
    gathered_both: u32,
    finished_early: u32,
    crews_in_zones: u32,
    short_in_a_flare: u32,
    stopped_by_a_flare: u32,
    went_to_defend: u32,
    belts_laid: u32,
    belts_moved: u32,
    belts_waited: u32,
    belts_cut: u32,
    belts_mended: u32,
    belts_split: u32,
    splits_to_stores: u32,
    belts_first: u32,
    belts_passed: u32,
    powder_at_pad: u32,
    audits_taken: u32,
    audits_failed: u32,
    power_short: u32,
    power_back: u32,
    roads_laid: u32,
    roads_cut: u32,
    roads_repaired: u32,
    nests_broken_by_crews: u32,
    nests_broken_by_slag: u32,
    nests_shot: u32,
    nests_healed: u32,
    eaten_by_nests: u32,
    downed_by_hive: u32,
    watchers_stopped: u32,
    pods_broken: u32,
    answers_hatched: u32,
    trucks_built: u32,
    trucks_taken: u32,
    trucks_left: u32,
    trucks_broken: u32,
    trucks_repaired: u32,
    walls_struck: u32,
    guns_set_up: u32,
    guns_moved: u32,
    guns_loaded: u32,
    guns_not_loaded: u32,
    shells: u32,
    shells_from_stores: u32,
    shells_landed: u32,
    mortars_empty: u32,
    charges_from_stores: u32,
    stores_lost: u32,
    belts_cut_by_explosions: u32,
    hurt_by_explosions: u32,
    shots: u32,
    buildings_hit: u32,
    charges_from_pad: u32,
    charges_fetched: u32,
    charges_used: u32,
    mines_laid: u32,
    mines_dug_up: u32,
    mines_set_off_by_enemies: u32,
    mines_set_off_by_slag: u32,
    wrecked_by_mines: u32,
    deaths: u32,
    joined: u32,
    grieved: u32,
    memorials_built: u32,
    waves_beaten: u32,
    waves_left: u32,
    downed_by_enemies: u32,
    wrecked_by_crews: u32,
    wrecked_by_slag: u32,
    huge_pieces: u32,
    loads_delivered: u32,
    loads_dropped: u32,
    loads_too_late: u32,
    loads_went_on: u32,
    hired: u32,
    levels: u32,
    fed: u32,
    hungry: u32,
    rested: u32,
    wrecked_by_fighters: u32,
    other_kinds_wrecked: u32,
    walls_climbed: u32,
    shots_bounced: u32,
    lobber_hits: u32,
    lobber_misses: u32,
    lobbers_left: u32,
    fighters_bought: u32,
    fighters_lost: u32,
    fighters_lost_to_slag: u32,
    fighters_saved: u32,
    fighters_in_zones: u32,
    fighters_mended: u32,
    fighters_sent_home: u32,
    rams_bought: u32,
    shoved_back: u32,
    shoved_to_zones: u32,
    shoved_into_slag: u32,
    trained: u32,
    rallies_over: u32,
    crews_evacuated: u32,
    outposts_spared: u32,
    zones_checked: u32,
    property_found: u32,
    property_destroyed: u32,
    property_expired: u32,
    belts_mended_by_menders: u32,
    guns_mended_by_menders: u32,
    walls_mended_by_menders: u32,
    walls_mended_from_slag: u32,
    menders_without_metal: u32,
    menders_sheltered: u32,
    menders_down: u32,
    menders_saved: u32,
    menders_repaired: u32,
    crews_schooled: u32,
    got_up: u32,
    marked: u32,
    marks_ended: u32,
    hit_from_afar: u32,
    orders_for_metal: u32,
    relief_arrived: u32,
    relief_left: u32,
    relief_left_down: u32,
    relief_walked_home: u32,
    levels_with_goods: u32,
}

/// The shipped ones, switched on, with a stake that random orders can pay. They hardly ever
/// win the audit, so `questions.json` and the tests in `rules/` cover that.
fn questions() -> Option<QuestionRules> {
    let on = |name: &str| match name {
        "questions" => content(name).replacen("\"on\": false", "\"on\": true", 1),
        _ => content(name),
    };
    let mut rules = Rules::from_files(on).unwrap().questions?;
    rules.audit.falls = 1;
    rules.audit.stake_metal = 5;
    Some(rules)
}

/// Random orders lose the shipped rules early and poor. These let a run last, and pay for
/// shields and treatment, while crews still go down. Shorter phases keep the test quick.
fn easier(mut rules: Rules) -> Rules {
    rules.phases.calm_seconds = vec![60];
    rules.phases.warning_seconds = 15;
    rules.phases.salvage_seconds = 30;
    rules.pad.health = 10_000;
    rules.crews.speed_per_second = 2_000;
    rules.crews.gather_per_second = 10;
    rules.crews.treatment_cost = 30;
    rules.crews.damage_per_size = 100;
    rules.falls.first_zones += 5;
    rules.falls.first_slag += 6;
    rules.falls.count = 8;
    rules.shields.metal_cost = 60;
    rules.shields.metal_cost_rise = 10;
    rules.shields.rare_metal_cost = 10;
    rules.shields.rare_metal_cost_rise = 5;
    rules.shields.blast_damage_per_size = Some(15);
    let kind = |name: &str, width, depth, metal, rare_metal| BuildingKind {
        name: name.into(),
        width,
        depth,
        price: Price { metal, rare_metal },
        build_seconds: 5,
        health: 60,
        damage_per_size: 25,
    };
    rules.buildings = Some(BuildingRules {
        refund_percent: 50,
        steepest: 192,
        kinds: vec![kind("shed", 1, 1, 5, 0), kind("hall", 3, 2, 10, 2)],
    });
    let text = content("upgrades").replacen("\"on\": false,", "", 1);
    let mut upgrades: UpgradeRules = serde_json::from_str(&text).unwrap();
    for part in &mut upgrades.parts {
        part.on = true;
        part.metal /= 5;
        part.rare_metal /= 5;
    }
    rules.upgrades = Some(upgrades);
    rules.fetching = Some(FetchingRules {
        fetched_treatment_cost: 20,
        carry_speed_percent: 50,
    });
    rules.beacon = Some(BeaconRules {
        metal_cost: 5,
        reach: 1500,
        hold: 5,
    });
    rules.walls = Some(WallRules {
        health: 60,
        distance: 768,
        damage_per_size: 15,
        metal_per_second: 3,
        health_per_metal: 3,
        health_per_slag_metal: 6,
        slag_reach: 2560,
        trapped_sizes: 2,
        traps_from_health: 21,
        crumbles: 20,
        tells_side: true,
    });
    rules.questions = questions();
    rules.shapes = Some(ShapeRules {
        kinds: vec![FallKind::Shower, FallKind::Hammer, FallKind::Ordinary],
        shower_large_size: 4,
        hammer_size: 4,
    });
    rules.hiring = Some(HiringRules {
        metal_cost: 10,
        metal_cost_rise: 5,
        rare_metal_cost: 2,
        rare_metal_cost_rise: 1,
        rare_metal_cost_before_carrying: 3,
        rare_metal_cost_rise_before_carrying: 1,
        rations_at_start: 2,
        rations_each_calm: 0,
        rations_per_crew: 1,
        ration_metal_cost: 5,
        hungry_work_percent: 50,
        hungry_calms: 1,
        names: vec!["Slate".into()],
    });
    let specialist = |gather_percent, build_percent| SpecialistRules {
        gather_percent,
        build_percent,
    };
    rules.levels = Some(LevelRules {
        goods_discount: None,
        prices: vec![
            LevelPrice {
                metal: 10,
                rare_metal: 0,
            },
            LevelPrice {
                metal: 10,
                rare_metal: 2,
            },
        ],
        gatherer: specialist(200, 50),
        builder: specialist(50, 200),
        names: vec!["Comet".into()],
    });
    rules.loss = Some(LossRules {
        memorial_metal: 40,
        memorial_seconds: 6,
        memorial_tiles: 2,
    });
    rules.people = Some(PeopleRules {
        crew_size: 3,
        most_moments: 3,
        given_names: 40,
        family_names: 40,
        jobs: 20,
        reasons: 12,
        habits: 16,
    });
    rules.weather = Some(WeatherRules {
        first_fall: 2,
        falls_between: 1,
        chance_percent: 80,
        regions: RegionWeather {
            flat: vec![WeatherKind::AcidFog, WeatherKind::ColdSnap],
            canyon: vec![WeatherKind::DustStorm, WeatherKind::Gale],
            ..RegionWeather::default()
        },
        acid_fog: FogRules {
            crew_damage_per_second: 3,
            crew_warned_at_seconds: 15,
        },
        cold_snap: ColdRules {
            cools_times_faster: 2,
            gathered_times_faster: 2,
        },
        dust_storm: DustRules {
            cooling_percent: 150,
        },
        gale: GaleRules { most_drift: 1_536 },
        solar_flare: FlareRules {
            outpost_power_percent: 50,
            zone_radius_percent: 50,
        },
    });
    rules
}

fn with_sites(mut rules: Rules) -> Rules {
    let small_site = SiteRules {
        health: 100,
        damage_per_size: 100,
        metal: 40,
        rare_metal: 0,
    };
    rules.machines = Some(MachineRules {
        break_seconds: 3,
        turn_seconds: 1,
        hit_radius: 2560,
        factory: SiteRules {
            damage_per_size: 34,
            rare_metal: 10,
            ..small_site.clone()
        },
        small_site,
    });
    rules
}

fn with_waves(mut rules: Rules) -> Rules {
    rules.waves = Some(WaveRules {
        first_fall: 2,
        falls_between: 1,
        through_a_fall_every: 2,
        first_count: 4,
        extra_count: 2,
        last_stand_extra: 4,
        most_enemies: 40,
        sets_off_after_seconds: 5,
        gap_seconds: 1,
        reaches_pad_at_fall_percent: 50,
        rest_seconds: 20,
        longest_wait_seconds: 20,
        crew_hits_for_per_second: 30,
        idle_crews_defend: true,
        defends_from_health: 50,
        marcher: EnemyRules {
            health: 60,
            speed_per_second: 1_000,
            reach: 1_500,
            pad_damage_per_second: 1,
            crew_damage_per_second: 10,
            wall_damage_per_second: 10,
            building_damage_per_second: 10,
            damage_per_size: 50,
        },
        danger_percent: 0,
    });
    rules.guns = Some(GunRules {
        guns: vec![GunKind {
            building: BuildingKind {
                name: "ground_gun".into(),
                width: 2,
                depth: 2,
                price: Price {
                    metal: 5,
                    rare_metal: 0,
                },
                build_seconds: 1,
                health: 40,
                damage_per_size: 20,
            },
            setup_seconds: 3,
            reach: 3_000,
            damage_per_second: 20,
        }],
        powder: None,
    });
    rules
}

fn with_fighters(mut rules: Rules) -> Rules {
    let text = content("fighters").replacen("\"on\": false,", "", 1);
    let mut fighters: FighterRules = serde_json::from_str(&text).unwrap();
    (fighters.metal_cost, fighters.metal_cost_rise) = (10, 5);
    fighters.health = 60;
    fighters.speed_per_second = 1_000;
    fighters.reach = 1_500;
    fighters.goes_home_under = 40;
    rules.fighters = Some(fighters);
    // One is seldom home in calm for long, so nothing else may stand in the way of a part.
    for part in rules.upgrades.iter_mut().flat_map(|all| &mut all.parts) {
        if matches!(part.changes, Changes::Fighter { .. }) {
            (part.metal, part.rare_metal) = (0, 0);
        }
    }
    rules
}

fn with_rams(mut rules: Rules) -> Rules {
    let text = content("rams").replacen("\"on\": false,", "", 1);
    let mut rams: RamRules = serde_json::from_str(&text).unwrap();
    // They shove often and from afar, and enemies walk slowly, so that slag gets to wreck some.
    (rams.metal_cost, rams.health, rams.damage) = (10, 80, 1);
    (rams.reach, rams.shove, rams.zone_within) = (10_000, 2_000, 6_000);
    (rams.shove_every_seconds, rams.again_after_seconds) = (1, 4);
    rules.waves.as_mut().unwrap().marcher.speed_per_second = 300;
    rules.rams = Some(rams);
    rules
}

/// Cheap ones from the second fall on.
fn with_trainings(mut rules: Rules) -> Rules {
    let text = content("trainings").replacen("\"on\": false,", "", 1);
    let mut trainings: TrainingRules = serde_json::from_str(&text).unwrap();
    trainings.metal = 5;
    trainings.rare_metal = vec![0, 1];
    trainings.instead_of_metal.as_mut().unwrap().count = 1;
    rules.trainings = Some(trainings);
    rules
}

/// The shipped ones, all switched on, as quick and weak as the marchers here.
fn with_kinds(mut rules: Rules) -> Rules {
    let text = content("enemies").replace("\"on\": false,", "");
    let mut kinds: EnemyKindsRules = serde_json::from_str(&text).unwrap();
    let marcher = &rules.waves.as_ref().unwrap().marcher;
    for kind in [&mut kinds.climber, &mut kinds.roofback, &mut kinds.lobber] {
        kind.as_mut().unwrap().numbers = marcher.clone();
    }
    // So that other kinds than marchers often come to a wall.
    kinds.points_percent = 100;
    if let Some(walls) = &mut rules.walls {
        (walls.health, walls.health_per_metal, walls.crumbles) = (200, 60, 0);
    }
    rules.enemies = Some(kinds);
    let text = content("lobbers").replacen("\"on\": false,", "", 1);
    let mut lobbers: LobberRules = serde_json::from_str(&text).unwrap();
    // In such short phases, or few would throw.
    (lobbers.throws_every_seconds, lobbers.shells) = (1, 5);
    rules.lobbers = Some(lobbers);
    rules
}

fn with_menders(mut rules: Rules, shelters_from_slag: bool) -> Rules {
    let text = content("menders").replacen("\"on\": false,", "", 1);
    let mut menders: MenderRules = serde_json::from_str(&text).unwrap();
    menders.metal_cost = 10;
    menders.metal_floor = 10;
    menders.most = 3;
    menders.shelters_from_slag = shelters_from_slag;
    rules.menders = Some(menders);
    rules
}

/// Short sight, so that much stays hidden.
fn with_scouting(mut rules: Rules) -> Rules {
    rules.scouting = Some(ScoutingRules {
        pad_sight: 5,
        crew_sight: CrewSight {
            glass_desert: 3,
            slag_sea: 3,
            fungus_forest: 3,
            polar_ice: 3,
            canyon: 3,
            megastructure: 3,
            caves: 3,
        },
        building_sight: 2,
        goal_percent: 10,
        stops_for_slag: true,
    });
    rules.stages = Some(StageRules {
        falls_to_call: 2,
        last_fall: 7,
        waves_to_call: 1,
        player_calls: true,
    });
    let map = |falls, extra_zones, extra_slag| MapRules {
        falls,
        extra_zones,
        extra_slag,
    };
    rules.lengths = Some(LengthRules {
        short: map(4, 1, 2),
        normal: map(6, 1, 2),
        hard: map(8, 2, 4),
        heavy_falls: None,
    });
    rules
}

/// The shipped chains, cheaper and with belts that are easier to hit.
fn with_chains(mut rules: Rules) -> Rules {
    let shipped = fall_loop::content("chains").replace("\"on\": false,", "");
    let mut chains: ChainRules = serde_json::from_str(&shipped).unwrap();
    for kind in &mut chains.kinds {
        kind.building.price.metal = 5;
    }
    chains.belts.cut_radius_per_size = 512;
    chains.belts.wait_and_move = true;
    chains.first_price = None;
    rules.chains = Some(chains);
    rules
}

/// Orders, and levels that the same goods make cheaper, for what comes straight from a drill. Only
/// the first drill is as cheap as the runs need.
fn with_supply_orders(rules: Rules) -> Rules {
    let mut rules = with_chains(rules);
    let chains = rules.chains.as_mut().unwrap();
    chains.pad.goods.push("sulphur".into());
    chains.first_price = Some(FirstPrice {
        metal: 1,
        kinds: vec!["sulphur_drill".into()],
    });
    let text = content("supply_orders").replacen("\"on\": false,", "", 1);
    let mut orders: SupplyOrderRules = serde_json::from_str(&text).unwrap();
    (orders.goods, orders.count) = ("sulphur".into(), 1);
    rules.supply_orders = Some(orders);
    rules.levels.as_mut().unwrap().goods_discount = Some(GoodsDiscount {
        goods: "sulphur".into(),
        count: 1,
        metal: 5,
    });
    rules
}

/// The shipped mast, for so little that many get built.
fn cheap_masts() -> MastRules {
    let shipped = fall_loop::content("masts").replace("\"on\": false,", "");
    let mut masts: MastRules = serde_json::from_str(&shipped).unwrap();
    masts.masts[0].building.price.metal = 1;
    masts
}

/// The shipped ones, for less powder and on every pile that has any rare metal.
fn with_charges(mut rules: Rules) -> Rules {
    let shipped = fall_loop::content("charges").replace("\"on\": false,", "");
    let mut charges: ChargeRules = serde_json::from_str(&shipped).unwrap();
    charges.goods_each = 1;
    charges.least_rare_metal = 1;
    rules.charges = Some(charges);
    rules
}

/// So weak that slag and enemies break some, and for what comes straight from a drill.
fn with_stores(mut rules: Rules) -> Rules {
    let shipped = fall_loop::content("stores").replace("\"on\": false,", "");
    let mut stores: StoreRules = serde_json::from_str(&shipped).unwrap();
    let kind = &mut stores.kinds[0];
    kind.goods = vec!["sulphur".into()];
    (kind.building.price.metal, kind.building.health) = (5, 10);
    (kind.holds, kind.reach) = (10, MAP_SIZE);
    stores.explosion.goods = "sulphur".into();
    (stores.explosion.radius, stores.explosion.damage_each) = (MAP_SIZE, 30);
    // It must outlast every explosion.
    for gun in rules.guns.iter_mut().flat_map(|all| &mut all.guns) {
        gun.building.health = 400;
    }
    if let Some(mortar) = &mut rules.mortars {
        mortar.building.health = 400;
    }
    // Long belts are cheap and everything is quick, so that there is something in those that break.
    let chains = rules.chains.as_mut().unwrap();
    (
        chains.belts.tiles_per_metal,
        chains.belts.tiles_laid_per_second,
    ) = (100, 100);
    for kind in &mut chains.kinds {
        kind.work.batch_seconds = 1;
    }
    rules.stores = Some(stores);
    // Metal spent on them means fewer storehouses and belts, and the other runs have them.
    for part in rules.upgrades.iter_mut().flat_map(|all| &mut all.parts) {
        if matches!(part.changes, Changes::Gun { .. } | Changes::Fighter { .. }) {
            part.on = false;
        }
    }
    rules
}

/// `None` while storehouses are off.
fn stores(now: &Snapshot) -> Option<&[StoreView]> {
    now.chains.as_ref()?.stores.as_deref()
}

/// The shipped ones, for sulphur straight from a drill, and easier for slag to hit.
fn with_mines(mut rules: Rules) -> Rules {
    let shipped = fall_loop::content("mines").replace("\"on\": false,", "");
    let mut mines: MineRules = serde_json::from_str(&shipped).unwrap();
    mines.goods = "sulphur".into();
    (mines.metal, mines.goods_each, mines.slag_reach) = (0, 1, 1024);
    rules.mines = Some(mines);
    rules
}

/// The eight sides, or none while walls are off.
fn walls(now: &Snapshot) -> &[WallView] {
    now.walls.as_ref().map_or(&[], |walls| &walls.sides)
}

/// The shipped power, with a generator so cheap that some get built.
fn with_power(mut rules: Rules) -> Rules {
    let shipped = fall_loop::content("power").replace("\"on\": false,", "");
    let mut power: PowerRules = serde_json::from_str(&shipped).unwrap();
    power.outpost_powers = 1;
    power.generators[0].building.price.metal = 5;
    rules.power = Some(power);
    rules
}

/// Searching for ways takes most of the time of a run, so only some runs have roads and trucks.
fn with_roads(mut rules: Rules) -> Rules {
    rules.crews.walk_around = true;
    rules.roads = Some(RoadRules {
        metal_per_tile: 1,
        speed_percent: 250,
        cut_radius_per_size: 256,
        repair_metal_per_tile: 1,
    });
    rules.trucks = Some(TruckRules {
        metal_cost: 5,
        metal_cost_rise: 5,
        rare_metal_cost: 1,
        road_speed_percent: 400,
        open_speed_percent: 150,
        health: 60,
        damage_per_size: 30,
    });
    rules
}

fn with_carrying(mut rules: Rules) -> Rules {
    rules.carry = Some(CarryRules {
        from_fall: 2,
        load: 30,
        loaded_speed_percent: 25,
        truck_load: 90,
        trucks_fill_up: false,
    });
    rules
}

/// What must hold after every command and every step.
/// Every crew that is there before and after. Only a relief crew ever leaves.
fn same_crews<'a>(
    before: &'a Snapshot,
    after: &'a Snapshot,
) -> impl Iterator<Item = (&'a CrewView, &'a CrewView)> {
    let same = |was: &CrewView| after.crews.iter().find(|is| is.id == was.id);
    (before.crews.iter()).filter_map(move |was| Some((was, same(was)?)))
}

/// Crews come and go only with an event, and goods that the outpost pays with were there.
fn check_supply_orders(before: &Snapshot, after: &Snapshot, events: &[Event], seed: u64) {
    let has = |now: &Snapshot, id: u32| now.crews.iter().any(|crew| crew.id == id);
    for event in events {
        match &event.kind {
            EventKind::Supplies(SupplyEvent::ReliefArrived { crew, .. }) => {
                assert!(!has(before, *crew) && has(after, *crew), "seed {seed}");
            }
            EventKind::Supplies(SupplyEvent::ReliefLeft { crew, .. }) => {
                let was = before.crews.iter().find(|one| one.id == *crew);
                assert!(was.unwrap().relief.is_some(), "seed {seed}");
                assert!(!has(after, *crew), "seed {seed}");
            }
            EventKind::Supplies(SupplyEvent::SupplyOrderFilled { goods, count, .. })
            | EventKind::Levels(LevelEvent::LevelBought {
                goods: Some(GoodsPrice { goods, count, .. }),
                ..
            }) => {
                let pad = &before.chains.as_ref().unwrap().pad;
                let had = pad.iter().find(|stock| stock.goods == *goods).unwrap();
                assert!(had.count >= *count, "seed {seed}: {event:?}");
            }
            _ => {}
        }
    }
    for crew in &before.crews {
        let left = events.iter().any(|event| {
            matches!(event.kind, EventKind::Supplies(SupplyEvent::ReliefLeft { crew: id, .. })
                if id == crew.id)
        });
        assert_eq!(has(after, crew.id), !left, "seed {seed}: {crew:?}");
    }
}

fn check(before: &Snapshot, after: &Snapshot, events: &[Event], rules: &Rules, seed: u64) {
    let step = after.step;
    assert!(
        events.iter().all(|event| event.step == step),
        "seed {seed}, step {step}: an event has another step: {events:?}"
    );
    assert_eq!(
        stores_after(before, events, rules),
        (after.metal, after.rare_metal, after.rare_metal_gathered),
        "seed {seed}, step {step}: metal came or went without an event: {events:?}"
    );
    for (was, is) in same_crews(before, after) {
        let told = events.iter().any(|event| {
            matches!(event.kind, EventKind::CrewHurt { crew, .. }
                | EventKind::CrewRecovered { crew, .. }
                | EventKind::Hive(HiveEvent::HiveHurtCrew { crew, .. })
                | EventKind::Trainings(TrainingEvent::CrewGotUp { crew, .. })
                | EventKind::Waves(WaveEvent::EnemyHitCrew { crew, .. })
                | EventKind::Stores(StoreEvent::ExplosionHurtCrew { crew, .. })
                | EventKind::Weather(WeatherEvent::FogHurtCrew { crew, .. }) if crew == is.id)
        });
        assert!(
            told || is.health >= was.health && (was.health > 0 || is.health == 0),
            "seed {seed}, step {step}: a crew was hurt or brought back without an event: {is:?}"
        );
    }
    for (was, is) in before.shields.iter().zip(&after.shields) {
        let told = events.iter().any(|event| {
            matches!(event.kind, EventKind::ShieldHeld { shield, .. }
                | EventKind::ShieldFailed { shield, .. }
                | EventKind::Stores(StoreEvent::ExplosionHurtShield { shield, .. })
                | EventKind::ShieldTookBlast { shield, .. } if shield == is.id)
        });
        assert!(
            told || is.health >= was.health,
            "seed {seed}, step {step}: a shield lost health without an event: {is:?}"
        );
    }
    check_buildings(before, after, events, seed);
    check_upgrades(before, after, events, seed);
    check_sites(before, after, events, seed);
    let prices = after.crews.iter().map(|crew| crew.treatment_cost);
    let prices = prices.map(|price| price.unwrap_or(after.treatment_cost));
    let cheapest = prices.min().unwrap();
    check_chains(before, after, events, seed);
    for wall in walls(after) {
        assert!(
            wall.slag
                .is_none_or(|slag| after.piles.iter().any(|pile| pile.id == slag)),
            "seed {seed}, step {step}: a wall gives away slag nobody has found: {wall:?}"
        );
    }
    for (was, is) in walls(before).iter().zip(walls(after)) {
        let told = events.iter().any(|event| {
            matches!(event.kind, EventKind::Walls(
                WallEvent::WallRaised { side, .. }
                | WallEvent::WallHeld { side, .. }
                | WallEvent::WallFell { side, .. }
                | WallEvent::WallStruck { side, .. }
                | WallEvent::WallCrumbled { side, .. })
                | EventKind::Menders(MenderEvent::MenderMended { mends: Mends::Wall(side), .. })
                if side == is.side)
        });
        assert!(
            told || was.health == is.health,
            "seed {seed}, step {step}: a wall changed without an event: {is:?}"
        );
    }
    check_power(before, after, events, seed);
    check_roads(before, after, events, seed);
    check_hive(before, after, events, seed);
    check_trucks(before, after, events, seed);
    check_charges(before, after, events, seed);
    check_loads(before, after, events, seed);
    check_fighters(before, after, events, seed);
    check_shoves(before, after, events, seed);
    // Only its events ever change what the pad has left, apart from repairs.
    let told = events.iter().rev().find_map(|event| match event.kind {
        EventKind::PadDamaged { health, .. }
        | EventKind::Waves(WaveEvent::EnemyHitPad { health, .. })
        | EventKind::Lasting(LastingEvent::OutpostSpared { health, .. }) => Some(health),
        _ => None,
    });
    assert!(
        after.pad.health >= told.unwrap_or(before.pad.health),
        "seed {seed}, step {step}: the pad lost health without an event"
    );
    check_supply_orders(before, after, events, seed);
    check_menders(before, after, events, seed);
    check_mines(before, after, events, seed);
    check_marks(before, after, events, seed);
    let all_down = after.crews.iter().all(|crew| crew.health == 0);
    assert!(
        after.phase != Phase::Calm || !all_down || after.rare_metal >= cheapest,
        "seed {seed}, step {step}: calm, but no crew and no way to treat one"
    );
    for pile in &after.piles {
        let known = before.piles.iter().any(|other| other.id == pile.id);
        let told = events.iter().any(|event| {
            matches!(event.kind, EventKind::SlagLanded { pile: id, .. }
                | EventKind::Scrap(ScrapEvent::ScrapLeft { pile: id, .. })
                | EventKind::Uncovered(UncoveredEvent::MetalUncovered { pile: id, .. })
                | EventKind::Vent(VentEvent::VentOpened { pile: id, .. })
                | EventKind::Carry(CarryEvent::LoadDropped { pile: id, .. })
                | EventKind::Hive(HiveEvent::NestBroken { pile: Some(id), .. })
                | EventKind::Fighters(FighterEvent::WreckLeft { pile: id, .. })
                | EventKind::Scouting(ScoutingEvent::PileFound { pile: id, .. }) if id == pile.id)
        });
        assert!(
            known || told,
            "seed {seed}, step {step}: a pile came without an event: {pile:?}"
        );
    }
    for pile in &before.piles {
        let cooled = events.iter().any(|event| {
            matches!(event.kind, EventKind::SlagCooled { pile: id, rare_metal, .. }
                if id == pile.id && rare_metal == pile.rare_metal_after_cooling)
        });
        assert_eq!(
            cooled,
            before.step < step && pile.cools_at_step == Some(step),
            "seed {seed}, step {step}: a pile did not cool as the snapshot said: {pile:?}"
        );
    }
}

/// The events alone say which tiles have a road, and where it is cut.
fn check_roads(before: &Snapshot, after: &Snapshot, events: &[Event], seed: u64) {
    let (Some(before), Some(after)) = (&before.roads, &after.roads) else {
        assert_eq!(before.roads, after.roads, "seed {seed}");
        return;
    };
    let mut open: BTreeSet<usize> = before.open.iter().copied().collect();
    let mut cut: BTreeSet<usize> = before.cut.iter().copied().collect();
    for event in events {
        match &event.kind {
            EventKind::Roads(RoadEvent::RoadLaid { tiles, .. }) => {
                for &tile in tiles {
                    assert!(!cut.contains(&tile) && open.insert(tile), "seed {seed}");
                }
            }
            EventKind::Roads(RoadEvent::RoadCut { tiles, .. }) => {
                for &tile in tiles {
                    assert!(open.remove(&tile) && cut.insert(tile), "seed {seed}");
                }
            }
            EventKind::Roads(RoadEvent::RoadRepaired { tile, .. }) => {
                assert!(cut.remove(tile) && open.insert(*tile), "seed {seed}");
            }
            _ => {}
        }
    }
    assert!(
        open.iter().eq(&after.open) && cut.iter().eq(&after.cut),
        "seed {seed}: a road changed without an event: {events:?}"
    );
}

/// The events alone say who drives, and a truck never moves by itself.
fn check_trucks(before: &Snapshot, after: &Snapshot, events: &[Event], seed: u64) {
    let (Some(was), Some(is)) = (&before.trucks, &after.trucks) else {
        assert_eq!(before.trucks, after.trucks, "seed {seed}");
        return;
    };
    let mut drivers: Vec<Option<u32>> = was.placed.iter().map(|truck| truck.driver).collect();
    let mut health: Vec<u32> = was.placed.iter().map(|truck| truck.health).collect();
    for event in events {
        let EventKind::Trucks(event) = &event.kind else {
            continue;
        };
        match *event {
            TruckEvent::TruckBuilt { .. } => {
                drivers.push(None);
                health.push(is.placed[health.len()].max_health);
            }
            TruckEvent::TruckTaken { truck, crew, .. } => {
                assert_eq!(drivers[truck as usize - 1].replace(crew), None);
            }
            TruckEvent::TruckLeft { truck, crew, .. } => {
                assert_eq!(drivers[truck as usize - 1].take(), Some(crew));
            }
            TruckEvent::TruckDamaged { truck, damage, .. } => {
                health[truck as usize - 1] -= damage;
            }
            TruckEvent::TruckRepaired {
                truck, health: now, ..
            } => health[truck as usize - 1] = now,
            TruckEvent::TruckSaved { .. } => {}
        }
    }
    assert!(
        is.placed.iter().map(|truck| truck.driver).eq(drivers)
            && is.placed.iter().map(|truck| truck.health).eq(health),
        "seed {seed}: a truck changed without an event: {events:?}"
    );
    for (index, truck) in is.placed.iter().enumerate() {
        match truck.driver {
            Some(driver) => {
                let driver = &after.crews[driver as usize - 1];
                assert_eq!((truck.x, truck.y), (driver.x, driver.y), "seed {seed}");
                assert!(driver.health > 0 && truck.health > 0, "seed {seed}");
            }
            None => {
                let old = was.placed.get(index).filter(|old| old.driver.is_none());
                assert!(
                    old.is_none_or(|old| (old.x, old.y) == (truck.x, truck.y)),
                    "seed {seed}: a truck moved without a driver"
                );
            }
        }
    }
}

/// The events alone say how many fighters there are, and how much health each has lost. Those in
/// the shelter are never harmed.
fn check_fighters(before: &Snapshot, after: &Snapshot, events: &[Event], seed: u64) {
    let (Some(was), Some(is)) = (&before.fighters, &after.fighters) else {
        assert_eq!(before.fighters, after.fighters, "seed {seed}");
        return;
    };
    let mut all: BTreeMap<u32, u32> = was.all.iter().map(|one| (one.id, one.health)).collect();
    let sheltered = was.all.iter().filter(|one| one.sheltered);
    let mut hidden: BTreeSet<u32> = sheltered.map(|one| one.id).collect();
    let mut on_order = was.ready_at_steps.clone();
    let on_order_of = |now: &Snapshot| now.rams.as_ref().map(|rams| rams.ready_at_steps.clone());
    let mut rams_on_order = on_order_of(before).unwrap_or_default();
    let mut full: BTreeMap<u32, u32> = was.all.iter().map(|one| (one.id, one.max_health)).collect();
    let all_rams = before.rams.iter().flat_map(|rams| &rams.all);
    let mut rams: BTreeSet<u32> = all_rams.map(|ram| ram.fighter).collect();
    // A new one has the part too.
    let part = before.upgrades.as_ref().and_then(|all| {
        let mut fitted = all.fitted.iter();
        let has = fitted.find(|one| one.on == UpgradeTarget::Fighter)?;
        all.parts.iter().find(|part| part.upgrade == has.upgrade)
    });
    let mut of_new = part.map_or(is.max_health, |part| part.max_health.unwrap());
    for event in events {
        if let EventKind::Upgrades(UpgradeEvent::UpgradeFitted {
            upgrade,
            on: UpgradeTarget::Fighter,
            ..
        }) = &event.kind
        {
            // It is for every one but the rams, and what it adds is whole.
            let parts = &after.upgrades.as_ref().unwrap().parts;
            let part = parts.iter().find(|part| part.upgrade == *upgrade).unwrap();
            let now = part.max_health.unwrap();
            for (id, left) in all.iter_mut().filter(|(id, _)| !rams.contains(*id)) {
                let old = full.insert(*id, now).unwrap();
                *left = (*left + now.saturating_sub(old)).min(now);
            }
            of_new = now;
        }
        if let EventKind::Fighters(
            FighterEvent::EnemyHitFighter {
                fighter,
                damage,
                health,
                ..
            }
            | FighterEvent::FighterHurt {
                fighter,
                damage,
                health,
                ..
            },
        )
        | EventKind::Stores(StoreEvent::ExplosionHurtFighter {
            fighter,
            damage,
            health,
            ..
        }) = event.kind
        {
            let left = all.get_mut(&fighter).unwrap();
            // It may have mended a little in the same step.
            assert!((*left..=*left + is.mends_per_second).contains(&(health + damage)));
            *left = health;
            assert!(!hidden.contains(&fighter), "seed {seed}: {event:?}");
        }
        let said = match &event.kind {
            EventKind::Fighters(said) => said,
            EventKind::Rams(RamEvent::RamBought { ready_at_step, .. }) => {
                rams_on_order.push(*ready_at_step);
                continue;
            }
            EventKind::Rams(RamEvent::RamReady { fighter, .. }) => {
                assert_eq!(rams_on_order.remove(0), event.step, "seed {seed}");
                let health = after.rams.as_ref().unwrap().max_health;
                assert_eq!(all.insert(*fighter, health), None, "seed {seed}");
                full.insert(*fighter, health);
                rams.insert(*fighter);
                continue;
            }
            _ => continue,
        };
        match *said {
            FighterEvent::FighterBought { ready_at_step, .. } => on_order.push(ready_at_step),
            FighterEvent::FighterReady { fighter, .. } => {
                assert_eq!(on_order.remove(0), event.step, "seed {seed}");
                assert_eq!(all.insert(fighter, of_new), None, "seed {seed}");
                full.insert(fighter, of_new);
            }
            FighterEvent::FighterLost { fighter, .. } => {
                assert_eq!(all.remove(&fighter), Some(0), "seed {seed}");
            }
            // It comes out, perhaps to meet an enemy in the same step.
            FighterEvent::FighterReturns { fighter, .. }
            | FighterEvent::FighterOrdered { fighter, .. } => {
                hidden.remove(&fighter);
            }
            _ => {}
        }
    }
    assert_eq!(on_order, is.ready_at_steps, "seed {seed}");
    let ready_at_steps = on_order_of(after).unwrap_or_default();
    assert_eq!(rams_on_order, ready_at_steps, "seed {seed}");
    assert!(is.all.len() + on_order.len() + rams_on_order.len() <= is.most as usize);
    let is_there = |ram: &RamView| is.all.iter().any(|one| one.id == ram.fighter);
    let mut still = after.rams.iter().flat_map(|rams| &rams.all);
    assert!(still.all(is_there), "seed {seed}");
    assert!(
        is.all.iter().map(|one| &one.id).eq(all.keys()),
        "seed {seed}"
    );
    for one in &is.all {
        let mended = all[&one.id] + is.mends_per_second;
        assert!(
            one.health > 0 && (all[&one.id]..=mended).contains(&one.health),
            "seed {seed}: health changed without an event: {one:?}"
        );
        let most = &full[&one.id];
        assert!(
            one.max_health == *most && one.health <= *most,
            "seed {seed}: {one:?}"
        );
        let at_home = |one: &FighterView| (one.x, one.y) == (after.pad.x, after.pad.y);
        assert!(!one.sheltered || at_home(one), "seed {seed}: {one:?}");
    }
}

/// An enemy moves further in a step than it can walk only if a ram shoved it, and then it is where
/// the event says.
fn check_shoves(before: &Snapshot, after: &Snapshot, events: &[Event], seed: u64) {
    let (Some(was), Some(is)) = (&before.waves, &after.waves) else {
        return;
    };
    for enemy in &is.enemies {
        let shoved = events.iter().find_map(|event| match event.kind {
            EventKind::Rams(RamEvent::EnemyShoved {
                enemy: id,
                to_x,
                to_y,
                ..
            }) if id == enemy.id => Some((to_x, to_y)),
            _ => None,
        });
        if let Some(to) = shoved {
            assert_eq!((enemy.x, enemy.y), to, "seed {seed}");
        } else if let Some(from) = was.enemies.iter().find(|one| one.id == enemy.id) {
            let (dx, dy) = (enemy.x - from.x, enemy.y - from.y);
            assert!(
                dx.abs().max(dy.abs()) < 200,
                "seed {seed}: {from:?} {enemy:?}"
            );
        }
    }
}

/// The events alone say how many menders there are, and who is down. Those in the shelter are never
/// harmed.
fn check_menders(before: &Snapshot, after: &Snapshot, events: &[Event], seed: u64) {
    let (Some(was), Some(is)) = (&before.menders, &after.menders) else {
        assert_eq!(before.menders, after.menders, "seed {seed}");
        return;
    };
    let mut down: BTreeMap<u32, bool> = was.all.iter().map(|one| (one.id, one.down)).collect();
    let mut on_order = was.on_order.len();
    for event in events {
        let EventKind::Menders(said) = &event.kind else {
            continue;
        };
        match *said {
            MenderEvent::MenderBought { .. } => on_order += 1,
            MenderEvent::MenderReady { mender, .. } => {
                assert_eq!(was.on_order[0].ready_at_step, event.step, "seed {seed}");
                assert_eq!(down.insert(mender, false), None, "seed {seed}");
                on_order -= 1;
            }
            MenderEvent::MenderHurt { mender, health, .. } => {
                let hidden = was.all.iter().any(|one| one.id == mender && one.sheltered);
                let set_off = events.iter().any(|event| {
                    matches!(event.kind, EventKind::Menders(MenderEvent::MenderSetsOff {
                        mender: id, .. }) if id == mender)
                });
                assert!(!hidden || set_off, "seed {seed}: {said:?}");
                assert_eq!(down.insert(mender, health == 0), Some(false));
            }
            MenderEvent::MenderRepaired { mender, health, .. } => {
                let fell = down.insert(mender, health < is.max_health);
                assert_eq!(fell, Some(true), "seed {seed}");
            }
            _ => {}
        }
    }
    assert_eq!(on_order, is.on_order.len(), "seed {seed}");
    assert!(is.all.len() + on_order <= is.most as usize, "seed {seed}");
    let now: BTreeMap<u32, bool> = is.all.iter().map(|one| (one.id, one.down)).collect();
    assert_eq!(now, down, "seed {seed}");
    for (index, one) in is.all.iter().enumerate() {
        // Two belts can be cut in the same place.
        let shares = |other: &MenderView| {
            one.mends.is_some()
                && other.mends == one.mends
                && (other.target_x, other.target_y) == (one.target_x, one.target_y)
        };
        assert!(
            !is.all[..index].iter().any(shares),
            "seed {seed}: two mend the same: {is:?}"
        );
        let at_home = |one: &MenderView| (one.x, one.y) == (after.pad.x, after.pad.y);
        assert!(!one.sheltered || at_home(one), "seed {seed}: {one:?}");
        assert!(!one.sheltered || one.health == is.max_health, "{one:?}");
        assert!(!(one.down && one.mends.is_some()), "seed {seed}: {one:?}");
    }
}

/// The events alone say what each crew carries.
fn check_loads(before: &Snapshot, after: &Snapshot, events: &[Event], seed: u64) {
    for (was, is) in same_crews(before, after) {
        let (Some(was_load), Some(load)) = (&was.load, &is.load) else {
            let started = events
                .iter()
                .any(|event| event.kind == EventKind::Carry(CarryEvent::CarryingStarted));
            assert_eq!(
                (was.load.is_none(), is.load.is_some()),
                (true, started),
                "seed {seed}"
            );
            continue;
        };
        let mut held = (was_load.metal, was_load.rare_metal);
        for event in events {
            match event.kind {
                EventKind::MetalGathered {
                    crew,
                    metal,
                    rare_metal,
                    ..
                } if crew == is.id => {
                    assert!(metal + rare_metal > 0, "seed {seed}: gathered nothing");
                    held = (held.0 + metal, held.1 + rare_metal);
                }
                EventKind::Carry(
                    CarryEvent::LoadDelivered {
                        crew,
                        metal,
                        rare_metal,
                        ..
                    }
                    | CarryEvent::LoadDropped {
                        crew,
                        metal,
                        rare_metal,
                        ..
                    },
                ) if crew == is.id => held = (held.0 - metal, held.1 - rare_metal),
                _ => {}
            }
        }
        assert_eq!(
            held,
            (load.metal, load.rare_metal),
            "seed {seed}: a load changed without an event: {events:?}"
        );
        assert!(held.0 + held.1 <= load.most, "seed {seed}: {is:?}");
        assert!(is.health > 0 || held == (0, 0), "seed {seed}: {is:?}");
    }
}

/// Buildings come, go and lose health only with an event, and never share a tile.
fn check_buildings(before: &Snapshot, after: &Snapshot, events: &[Event], seed: u64) {
    let (Some(before), Some(after)) = (&before.buildings, &after.buildings) else {
        assert_eq!(before.buildings, after.buildings, "seed {seed}");
        return;
    };
    let told = |id: u32| {
        events.iter().any(|event| {
            matches!(event.kind, EventKind::Buildings(
                BuildingEvent::BuildingPlaced { building, .. }
                | BuildingEvent::BuildingRemoved { building, .. }
                | BuildingEvent::BuildingDamaged { building, .. })
                | EventKind::Waves(WaveEvent::EnemyHitBuilding { building, .. })
                | EventKind::Stores(StoreEvent::ExplosionHurtBuilding { other: building, .. })
                if building == id)
                // A weaker part than the one before it holds less.
                || matches!(event.kind, EventKind::Upgrades(
                    UpgradeEvent::UpgradeFitted { on: UpgradeTarget::Building, id: on, .. })
                    if on == id)
        })
    };
    let packed = |id: u32| {
        events.iter().any(|event| {
            matches!(event.kind, EventKind::Guns(GunEvent::BuildingPacked { building, .. })
                if building == id)
        })
    };
    let mut tiles = BTreeSet::new();
    for is in &after.placed {
        let was = before.placed.iter().find(|other| other.id == is.id);
        assert!(
            was.is_some_and(|was| is.health >= was.health) || told(is.id),
            "seed {seed}: a building came or was hurt without an event: {is:?}"
        );
        assert!(
            was.is_none_or(|was| (was.x, was.y) == (is.x, is.y)) || packed(is.id),
            "seed {seed}: a building moved without an event: {is:?}"
        );
        for x in is.tile_x..is.tile_x + is.width {
            for y in is.tile_y..is.tile_y + is.depth {
                assert!((0..64).contains(&x) && (0..64).contains(&y), "{is:?}");
                assert!(tiles.insert((x, y)), "seed {seed}: two on a tile: {is:?}");
            }
        }
    }
    for event in events {
        if let EventKind::Buildings(BuildingEvent::BuildingRemoved {
            building, metal, ..
        }) = event.kind
        {
            let was = before.placed.iter().find(|was| was.id == building);
            assert_eq!(was.unwrap().refund, metal, "seed {seed}: another refund");
        }
    }
    for was in &before.placed {
        let stands = after.placed.iter().any(|other| other.id == was.id);
        assert!(stands || told(was.id), "seed {seed}: gone: {was:?}");
    }
}

/// What is fitted changes only with an event, and only one step at a time.
fn check_upgrades(before: &Snapshot, after: &Snapshot, events: &[Event], seed: u64) {
    let (Some(before), Some(after)) = (&before.upgrades, &after.upgrades) else {
        assert_eq!(before.upgrades, after.upgrades, "seed {seed}");
        return;
    };
    let mut expected = before.fitted.clone();
    for event in events {
        if let EventKind::Buildings(BuildingEvent::BuildingRemoved { building, .. }) = event.kind {
            expected.retain(|one| (one.on, one.id) != (UpgradeTarget::Building, building));
        }
        if let EventKind::Upgrades(UpgradeEvent::UpgradeFitted {
            upgrade, on, id, ..
        }) = &event.kind
        {
            let part = after.parts.iter().find(|part| part.upgrade == *upgrade);
            let needs = &part.unwrap().needs;
            match expected
                .iter_mut()
                .find(|one| (one.on, one.id) == (*on, *id))
            {
                Some(one) => {
                    let was = after.parts.iter().find(|part| part.upgrade == one.upgrade);
                    assert!(
                        needs.as_ref() == Some(&one.upgrade) || was.unwrap().needs == *needs,
                        "seed {seed}: {event:?} after {one:?}"
                    );
                    one.upgrade.clone_from(upgrade);
                }
                None => {
                    assert_eq!(*needs, None, "seed {seed}: skipped a step: {event:?}");
                    expected.push(FittedView {
                        on: *on,
                        id: *id,
                        upgrade: upgrade.clone(),
                    });
                }
            }
        }
    }
    assert_eq!(expected, after.fitted, "seed {seed}");
}

/// Sites are found, lose health and change sides only with an event, and never go away.
fn check_sites(before: &Snapshot, after: &Snapshot, events: &[Event], seed: u64) {
    let (Some(before), Some(after)) = (&before.sites, &after.sites) else {
        assert_eq!(before.sites, after.sites, "seed {seed}");
        return;
    };
    for is in after {
        let told = events.iter().any(|event| {
            matches!(event.kind, EventKind::Machines(
                MachineEvent::SiteFound { site, .. }
                | MachineEvent::SiteHalfTurned { site, .. }
                | MachineEvent::SiteTurned { site, .. }
                | MachineEvent::SiteBroken { site, .. }
                | MachineEvent::SiteDamaged { site, .. }) if site == is.id)
        });
        let was = before.iter().find(|other| other.id == is.id);
        let same = was.is_some_and(|was| {
            (was.health, was.state, was.half_turned) == (is.health, is.state, is.half_turned)
        });
        assert!(
            told || same,
            "seed {seed}: changed without an event: {is:?}"
        );
    }
    let kept = |was: &SiteView| after.iter().any(|is| is.id == was.id);
    assert!(before.iter().all(kept), "seed {seed}: a site is gone");
}

/// Nests change only with an event, never go away, and the player only hears of pods and answers
/// that the snapshot then shows.
fn check_hive(before: &Snapshot, after: &Snapshot, events: &[Event], seed: u64) {
    let (Some(before), Some(after)) = (&before.hive, &after.hive) else {
        assert_eq!(before.hive, after.hive, "seed {seed}");
        return;
    };
    for is in &after.nests {
        let told = events.iter().any(|event| {
            matches!(event.kind, EventKind::Hive(
                HiveEvent::NestFound { nest, .. }
                | HiveEvent::NestWorked { nest, .. }
                | HiveEvent::NestShot { nest, .. }
                | HiveEvent::NestHitBySlag { nest, .. }
                | HiveEvent::NestHealed { nest, .. }) if nest == is.id)
        });
        let was = before.nests.iter().find(|other| other.id == is.id);
        let same = was.is_some_and(|was| was.health == is.health);
        assert!(told || same, "seed {seed}: no event for {is:?}");
    }
    let kept = |id: u32| after.nests.iter().any(|is| is.id == id);
    assert!(
        before.nests.iter().all(|was| kept(was.id)),
        "seed {seed}: a nest is gone"
    );
    let answered = |hive: &HiveView| {
        let mut tactics = hive.tactics.iter().filter(|view| view.answered);
        let answered = tactics.next().map(|view| view.tactic);
        assert_eq!(tactics.next(), None, "seed {seed}: two answers");
        answered
    };
    let hatched = events.iter().find_map(|event| match event.kind {
        EventKind::Hive(HiveEvent::HiveHatched { tactic }) => Some(tactic),
        _ => None,
    });
    assert_eq!(answered(after), hatched.or(answered(before)), "seed {seed}");
}

/// A hive that is broken easily.
fn quick_hive() -> HiveRules {
    let small_nest = NestRules {
        health: 150,
        metal: 40,
        rare_metal: 0,
    };
    HiveRules {
        first_nest: NestRules {
            health: 200,
            metal: 80,
            rare_metal: 10,
        },
        small_nest,
        heal_each_calm: 20,
        breaking_per_second: 3,
        gun_percent: 50,
        crew_damage_per_second: 4,
        crew_stops_at: 20,
        pod_health: 20,
        hit_radius: 2048,
        slag_damage_per_size: 40,
        beacon_within: 2560,
        beacon_reach: 5000,
        eats_after_seconds: 5,
        eats_percent: 25,
        watcher: WatcherRules {
            nearest: 512,
            furthest: 2560,
            speed_per_second: 256,
            home_before_fall_seconds: 2,
            stopped_within: 512,
        },
        learning: LearningRules {
            answered_percent: 50,
            opened_percent: 150,
        },
    }
}

/// What is still to come down in this fall.
struct Falling {
    /// The forecast size of each piece, by its zone.
    waiting: BTreeMap<u32, (u32, u32)>,
    /// Where each may land, apart from what a beacon calls.
    places: BTreeMap<u32, ZoneView>,
    /// How much heavier the forecast was than what has come down, or `None` once some came down
    /// that was never shown.
    left: Option<i64>,
    /// The size of the huge piece that a shower still hides.
    hidden: Option<u32>,
}

/// The player is told each time power runs short or is back.
fn check_power(before: &Snapshot, after: &Snapshot, events: &[Event], seed: u64) {
    let (Some(was), Some(is)) = (before.power, after.power) else {
        assert_eq!(before.power, after.power, "seed {seed}");
        return;
    };
    assert_eq!(is.is_short, is.needed > is.supply, "seed {seed}");
    let told = events.iter().any(|event| {
        let short = PowerEvent::PowerShort {
            supply: is.supply,
            needed: is.needed,
        };
        let back = PowerEvent::PowerBack {
            supply: is.supply,
            needed: is.needed,
        };
        event.kind == EventKind::Power(if is.is_short { short } else { back })
    });
    assert!(
        told || was.is_short == is.is_short || after.outcome.is_some(),
        "seed {seed}: nobody said so: {was:?}, {is:?}"
    );
}

/// A mark comes and goes only with an event, and is on an enemy that the player sees. The guns that
/// can hit it do so.
fn check_marks(before: &Snapshot, after: &Snapshot, events: &[Event], seed: u64) {
    let focus = |now: &Snapshot| now.trainings.as_ref()?.focus_fire.clone();
    let mut marked = focus(before).and_then(|focus| focus.marked);
    for event in events {
        match event.kind {
            EventKind::Trainings(TrainingEvent::EnemyMarked { enemy, .. }) => {
                assert!(marked.is_none_or(|before| before == enemy), "seed {seed}");
                marked = Some(enemy);
            }
            EventKind::Trainings(TrainingEvent::MarkEnded { enemy }) => {
                assert_eq!(marked.take(), Some(enemy), "seed {seed}");
            }
            _ => {}
        }
    }
    let Some(focus) = focus(after) else {
        assert_eq!(marked, None, "seed {seed}");
        return;
    };
    assert_eq!(marked, focus.marked, "seed {seed}: another mark");
    let mut enemies = after.waves.iter().flat_map(|waves| &waves.enemies);
    assert!(
        marked.is_none_or(|marked| enemies.any(|one| one.id == marked)),
        "seed {seed}: a mark on nobody"
    );
    let placed = after.buildings.iter().flat_map(|all| &all.placed);
    let on_it = placed.filter(|one| {
        let target = one.gun.as_ref().and_then(|gun| gun.target);
        marked.is_some() && target == marked
    });
    let on_it: Vec<u32> = on_it.map(|one| one.id).collect();
    assert_eq!(on_it, focus.guns, "seed {seed}: other guns");
}

/// Mines come and go only with an event, and there are never too many.
fn check_mines(before: &Snapshot, after: &Snapshot, events: &[Event], seed: u64) {
    let laid = |now: &Snapshot| -> Option<Vec<u32>> {
        let mines = now.mines.as_ref()?;
        assert!(mines.laid.len() <= mines.most as usize, "seed {seed}");
        Some(mines.laid.iter().map(|mine| mine.id).collect())
    };
    let mut expected = laid(before);
    for event in events {
        let EventKind::Mines(event) = &event.kind else {
            continue;
        };
        let expected = expected.as_mut().unwrap();
        match *event {
            MineEvent::MineLaid { mine, ready, .. } => {
                expected.push(mine);
                assert_eq!(ready as usize, expected.len(), "seed {seed}");
            }
            MineEvent::MineDugUp { mine, .. } | MineEvent::MineSetOff { mine, .. } => {
                assert!(expected.contains(&mine), "seed {seed}: no such mine");
                expected.retain(|other| *other != mine);
            }
        }
    }
    assert_eq!(expected, laid(after), "seed {seed}: other mines");
}

/// A crew has a charge from when it takes one until it uses it.
fn check_charges(before: &Snapshot, after: &Snapshot, events: &[Event], seed: u64) {
    let carried = |now: &Snapshot| now.charges.as_ref().map(|all| all.crews.clone());
    let mut crews = carried(before);
    for event in events {
        let EventKind::Charges(event) = &event.kind else {
            continue;
        };
        let crews = crews.as_mut().unwrap();
        match *event {
            ChargeEvent::ChargeTaken { crew, .. } => {
                assert!(!crews.contains(&crew), "seed {seed}: two charges");
                crews.push(crew);
                crews.sort_unstable();
            }
            ChargeEvent::ChargeUsed { crew, .. } => {
                assert!(crews.contains(&crew), "seed {seed}: no charge to use");
                crews.retain(|other| *other != crew);
            }
        }
    }
    assert_eq!(crews, carried(after), "seed {seed}: another charge");
}

/// Belts come, go and are cut only with an event, join buildings that stand, and carry nothing
/// while they are cut. What is dug up is never more than the ground held.
fn check_chains(before: &Snapshot, after: &Snapshot, events: &[Event], seed: u64) {
    let (Some(was), Some(is)) = (&before.chains, &after.chains) else {
        assert_eq!(before.chains, after.chains, "seed {seed}");
        return;
    };
    let told = |id: u32| {
        events.iter().any(|event| {
            matches!(event.kind, EventKind::Chains(
                ChainEvent::BeltLaid { belt, .. }
                | ChainEvent::BeltMoved { belt, .. }
                | ChainEvent::BeltRemoved { belt, .. }
                | ChainEvent::BeltCut { belt, .. }
                | ChainEvent::BeltMended { belt, .. })
                | EventKind::Stores(StoreEvent::ExplosionCutBelt { belt, .. })
                | EventKind::Menders(MenderEvent::MenderMended { mends: Mends::Belt(belt), .. })
                if belt == id)
        })
    };
    let works = |id: u32| is.works.iter().any(|work| work.building == id);
    let is_mortar = |id: u32| {
        let mut placed = after.buildings.iter().flat_map(|all| &all.placed);
        placed.any(|one| one.id == id && one.mortar.is_some())
    };
    let keeps = |id: u32| stores(after).is_some_and(|all| all.iter().any(|one| one.building == id));
    for belt in &is.belts {
        let same = was.belts.iter().find(|other| other.id == belt.id);
        assert!(
            told(belt.id)
                || same.is_some_and(|same| (same.cuts == belt.cuts && same.route == belt.route)
                    || same.split != belt.split),
            "seed {seed}: {belt:?}"
        );
        assert!(
            works(belt.from)
                && belt
                    .to
                    .is_none_or(|id| works(id) || keeps(id) || is_mortar(id)),
            "{belt:?}"
        );
        let may_wait = after.phase == Phase::Salvage && belt.cuts.is_empty();
        assert!(!belt.waits || may_wait, "{belt:?}");
        // Another belt may share the way up to a split, and be cut there or not finished.
        let mut shared = Vec::new();
        let mut split = belt.split;
        while let Some(at) = split {
            let before = is.belts.iter().find(|other| other.id == at.belt).unwrap();
            shared.push((before, at));
            split = before.split;
        }
        let stands_still = belt.waits
            || !belt.cuts.is_empty()
            || belt.ready_at_step > after.step
            || shared.iter().any(|&(before, at)| {
                before.ready_at_step > after.step
                    || before.cuts.iter().any(|cut| (cut.x, cut.y) == (at.x, at.y))
            });
        assert!(!stands_still || belt.goods_an_hour == 0, "{belt:?}");
    }
    let removed = |event: &&Event| {
        matches!(
            event.kind,
            EventKind::Chains(ChainEvent::BeltRemoved { .. })
        )
    };
    // Where belts split, the first that goes leaves more to the next.
    let only_one = events.iter().filter(removed).count() == 1;
    for event in events
        .iter()
        .filter(|_| only_one || is.split_metal.is_none())
    {
        if let EventKind::Chains(ChainEvent::BeltRemoved { belt, metal, .. }) = event.kind {
            let was = was.belts.iter().find(|was| was.id == belt);
            assert_eq!(was.unwrap().refund, metal, "seed {seed}: another refund");
        }
    }
    for belt in &was.belts {
        let stays = is.belts.iter().any(|other| other.id == belt.id);
        assert!(stays || told(belt.id), "seed {seed}: gone: {belt:?}");
    }
    for was in &was.deposits {
        let is = is.deposits.iter().find(|is| is.id == was.id).unwrap();
        assert!(is.left <= was.left, "seed {seed}: {is:?}");
    }
    let shelves = stores(after).unwrap_or_default().iter();
    let shelves = shelves.flat_map(|store| &store.stocks);
    let works = is.works.iter().flat_map(|work| &work.stocks);
    for stock in works.chain(&is.pad).chain(shelves) {
        assert!(stock.count <= stock.holds, "seed {seed}: {stock:?}");
    }
    check_stores(before, after, events, seed);
}

/// A broken storehouse is empty, and the events say what was in it. It never harms another.
fn check_stores(before: &Snapshot, after: &Snapshot, events: &[Event], seed: u64) {
    let placed = || after.buildings.iter().flat_map(|all| &all.placed);
    for store in stores(after).unwrap_or_default() {
        let stands = placed().any(|one| one.id == store.building && one.health > 0);
        let count: u32 = store.stocks.iter().map(|stock| stock.count).sum();
        assert!(stands || count == 0, "seed {seed}: {store:?}");
    }
    for event in events {
        match &event.kind {
            EventKind::Stores(StoreEvent::StoreLost {
                building, goods, ..
            }) => {
                let was = stores(before).unwrap().iter();
                let mut was = was.filter(|was| was.building == *building);
                let had = was.next().unwrap().stocks[0].count;
                // A little can come in or be taken in the same step.
                assert!(goods[0].count <= had + 1, "seed {seed}: {event:?}");
            }
            EventKind::Stores(StoreEvent::ExplosionHurtBuilding { other, .. }) => {
                let mut stores = stores(after).unwrap().iter();
                assert!(stores.all(|store| store.building != *other), "{event:?}");
            }
            _ => {}
        }
    }
}

/// How far a place is from the line along which a gale may carry the middle of a zone.
fn distance_from_strip(zone: &ZoneView, x: i32, y: i32) -> f64 {
    let (x, y) = (f64::from(x - zone.x), f64::from(y - zone.y));
    let end = zone.drifts_to.map_or((0.0, 0.0), |end| {
        (f64::from(end.x - zone.x), f64::from(end.y - zone.y))
    });
    let length = end.0 * end.0 + end.1 * end.1;
    let along = if length == 0.0 {
        0.0
    } else {
        ((x * end.0 + y * end.1) / length).clamp(0.0, 1.0)
    };
    (x - along * end.0).hypot(y - along * end.1)
}

/// Every piece in the forecast comes down once, and together they weigh what was forecast.
/// Only the announced huge piece of a shower may be more than one size away. A piece that was
/// never shown harms nothing. Its size stays unknown, so then nothing is weighed.
fn check_fall(falling: &mut Falling, events: &[Event], seed: u64) {
    let Falling {
        waiting,
        places,
        left,
        hidden,
    } = falling;
    for event in events {
        match &event.kind {
            EventKind::Shape(ShapeEvent::FallAnnounced(news)) => {
                assert_eq!(*hidden, None, "seed {seed}: a huge piece never came");
                *hidden = news.hidden_size;
                let extra = hidden.map_or(0, |size| i64::from(size) - 1);
                *left = left.map(|left| left + extra);
            }
            EventKind::ZoneForecast(zone) => {
                places.insert(zone.zone, zone.clone());
                if zone.size_unknown {
                    waiting.insert(zone.zone, (zone.likely_size, zone.likely_size - 1));
                    *left = None;
                    continue;
                }
                waiting.insert(zone.zone, (zone.likely_size, 1));
                *left = left.map(|left| left + i64::from(zone.likely_size));
            }
            EventKind::Rough(RoughEvent::ZoneExact(zone)) => {
                let area = places.insert(zone.zone, zone.clone()).unwrap();
                assert!(area.rough && !zone.rough, "seed {seed}: {area:?} {event:?}");
                let off = distance_from_strip(&area, zone.x, zone.y);
                let room = f64::from(area.radius - zone.radius) + 2.0;
                assert!(off <= room, "seed {seed}: {area:?} {event:?}");
            }
            // They come down as one, and each may still be one size away from the forecast.
            EventKind::Beacon(BeaconEvent::BeaconAnswered {
                zone, zones, size, ..
            }) => {
                let (mut likely, mut off_by) = (0, 0);
                for zone in zones {
                    places.remove(zone);
                    let (one, by) = waiting.remove(zone).unwrap();
                    (likely, off_by) = (likely + one, off_by + by);
                }
                let more = size.abs_diff(likely);
                let has_hidden =
                    hidden.is_some_and(|size| size - 1 == more) && hidden.take().is_some();
                assert!(has_hidden || more <= off_by, "seed {seed}: {event:?}");
                waiting.insert(*zone, (*size, 1));
            }
            EventKind::SlagLanded {
                zone, size, x, y, ..
            }
            | EventKind::ShieldHeld {
                zone, size, x, y, ..
            } => {
                if let Some(place) = places.remove(zone) {
                    let off = distance_from_strip(&place, *x, *y);
                    assert!(
                        off <= f64::from(place.radius) + 2.0,
                        "seed {seed}: {place:?} {event:?}"
                    );
                }
                let likely = waiting.remove(zone);
                // The one way in which slag that was never shown is seen as it lands.
                let hits_an_enemy = events.iter().any(|event| {
                    matches!(&event.kind, EventKind::Waves(WaveEvent::EnemyHurt { zone: Some(id), .. }
                        | WaveEvent::EnemyWrecked { zone: Some(id), .. }) if id == zone)
                });
                if likely.is_none() && hits_an_enemy {
                    *left = None;
                    continue;
                }
                assert!(
                    likely.is_some_and(|(likely, off_by)| likely.abs_diff(*size) <= off_by)
                        || hidden.take() == Some(*size),
                    "seed {seed}: not as forecast: {event:?}"
                );
                *left = left.map(|left| left - i64::from(*size));
            }
            EventKind::Scouting(ScoutingEvent::SlagLandedUnseen { zone }) => {
                assert!(!waiting.contains_key(zone), "seed {seed}: it was shown");
                let harm = events.iter().any(|event| {
                    matches!(&event.kind, EventKind::PadDamaged { zone: id, .. }
                        | EventKind::PadSaved { zone: id, .. }
                        | EventKind::CrewHurt { zone: id, .. }
                        | EventKind::CrewSaved { zone: id, .. }
                        | EventKind::Fighters(FighterEvent::FighterHurt { zone: id, .. }
                            | FighterEvent::FighterSaved { zone: id, .. })
                        | EventKind::Menders(MenderEvent::MenderHurt { zone: id, .. }
                            | MenderEvent::MenderSaved { zone: id, .. })
                        | EventKind::ShieldFailed { zone: id, .. }
                        | EventKind::ShieldTookBlast { zone: id, .. }
                        | EventKind::Roads(RoadEvent::RoadCut { zone: id, .. })
                        | EventKind::Lasting(LastingEvent::LostPropertyDestroyed { zone: id, .. })
                        | EventKind::Buildings(BuildingEvent::BuildingDamaged { zone: id, .. }
                            | BuildingEvent::BuildingSaved { zone: id, .. })
                        | EventKind::Machines(MachineEvent::SiteDamaged { zone: id, .. }
                            | MachineEvent::SiteBroken { zone: Some(id), .. }) if id == zone)
                });
                assert!(!harm, "seed {seed}: harm without a warning: {events:?}");
                *left = None;
            }
            EventKind::PhaseStarted {
                phase: Phase::Salvage,
                ..
            } => {
                assert!(
                    waiting.is_empty() && left.is_none_or(|left| left == 0),
                    "seed {seed}: the fall was not as heavy as forecast: {event:?}"
                );
                if left.is_none() {
                    // The huge piece may have been among those that nobody saw.
                    *hidden = None;
                }
                *left = Some(0);
            }
            _ => {}
        }
    }
}

fn count(events: &[Event], before: &Snapshot, reached: &mut Reached) {
    for event in events {
        match event.kind {
            EventKind::Rough(RoughEvent::ZoneExact(ref zone)) => {
                reached.zones_exact += 1;
                reached.zones_exact_by_mast += u32::from(zone.by_mast.is_some());
            }
            EventKind::Menders(ref event) => match event {
                MenderEvent::MenderMended { mends, pile, .. } => {
                    reached.walls_mended_from_slag += u32::from(pile.is_some());
                    match mends {
                        Mends::Belt(_) => reached.belts_mended_by_menders += 1,
                        Mends::Building(_) => reached.guns_mended_by_menders += 1,
                        Mends::Wall(_) => reached.walls_mended_by_menders += 1,
                    }
                }
                MenderEvent::MenderLacksMetal { .. } => reached.menders_without_metal += 1,
                MenderEvent::MenderGoesHome {
                    reason: MenderHomeReason::Slag,
                    ..
                } => reached.menders_sheltered += 1,
                MenderEvent::MenderHurt { health: 0, .. } => reached.menders_down += 1,
                MenderEvent::MenderSaved { .. } => reached.menders_saved += 1,
                MenderEvent::MenderRepaired { .. } => reached.menders_repaired += 1,
                _ => {}
            },
            EventKind::Scrap(_) => reached.scrap_left += 1,
            EventKind::Uncovered(_) => reached.metal_uncovered += 1,
            EventKind::Vent(VentEvent::VentsStir { .. }) => {}
            EventKind::Vent(VentEvent::VentOpened { .. }) => reached.vents_opened += 1,
            EventKind::Vent(VentEvent::VentClosed { .. }) => reached.vents_closed += 1,
            EventKind::MetalGathered {
                pile,
                metal,
                rare_metal,
                ..
            } => {
                let is_scrap = |one: &PileView| one.id == pile && one.scrap;
                reached.scrap_gathered += u32::from(before.piles.iter().any(is_scrap));
                reached.gathered_both += u32::from(metal > 0 && rare_metal > 0);
                let is_vent = |one: &PileView| one.id == pile && one.vent;
                reached.gathered_at_vents += u32::from(before.piles.iter().any(is_vent));
            }
            EventKind::Rough(RoughEvent::CrewInZone { .. }) => reached.crews_in_zones += 1,
            // Healed in the shelter, or back for free as the last crew standing.
            EventKind::CrewRecovered {
                rare_metal_paid: 0, ..
            } => {}
            EventKind::CrewRecovered {
                crew,
                rare_metal_paid,
                ..
            } => {
                let mut crews = before.crews.iter().filter(|one| one.id == crew);
                // Only fetching gives a crew a price of its own.
                let own = crews.next().unwrap().treatment_cost;
                let price = own.unwrap_or(before.treatment_cost);
                assert_eq!(rare_metal_paid, price);
                assert!(price <= before.treatment_cost, "home, and yet dearer");
                if price < before.treatment_cost {
                    reached.cheaper_treatments += 1;
                } else {
                    reached.treatments_paid += 1;
                }
            }
            EventKind::Roads(ref event) => match event {
                RoadEvent::RoadLaid { .. } => reached.roads_laid += 1,
                RoadEvent::RoadCut { .. } => reached.roads_cut += 1,
                RoadEvent::RoadRepaired { .. } => reached.roads_repaired += 1,
            },
            EventKind::Carry(ref event) => match event {
                CarryEvent::LoadDelivered { .. } => reached.loads_delivered += 1,
                CarryEvent::LoadDropped { .. } => reached.loads_dropped += 1,
                CarryEvent::LoadTooLate { .. } => reached.loads_too_late += 1,
                CarryEvent::LoadGoesOn { .. } => reached.loads_went_on += 1,
                CarryEvent::CarryingStarted | CarryEvent::LoadSetOff { .. } => {}
            },
            EventKind::Trucks(ref event) => match event {
                TruckEvent::TruckBuilt { .. } => reached.trucks_built += 1,
                TruckEvent::TruckTaken { .. } => reached.trucks_taken += 1,
                TruckEvent::TruckLeft { .. } => reached.trucks_left += 1,
                TruckEvent::TruckDamaged { health: 0, .. } => reached.trucks_broken += 1,
                TruckEvent::TruckRepaired { .. } => reached.trucks_repaired += 1,
                _ => {}
            },
            EventKind::ShieldTookBlast { .. } => reached.blasts_taken += 1,
            EventKind::Scouting(ScoutingEvent::SlagLandedUnseen { .. }) => {
                reached.landed_unseen += 1;
            }
            EventKind::Scouting(ScoutingEvent::PileFound { .. }) => reached.piles_found += 1,
            EventKind::Questions(ref event) => match event {
                QuestionEvent::QuestionAnswered { answer, .. } if answer == "stake" => {
                    reached.audits_taken += 1;
                }
                QuestionEvent::AuditFailed { .. } => reached.audits_failed += 1,
                _ => {}
            },
            EventKind::Buildings(ref event) => match event {
                BuildingEvent::BuildingPlaced { .. } => reached.buildings_placed += 1,
                BuildingEvent::BuildingDamaged { health: 0, .. } => reached.buildings_broken += 1,
                BuildingEvent::BuildingRepaired { .. } => reached.buildings_repaired += 1,
                BuildingEvent::BuildingRemoved { .. } => reached.buildings_removed += 1,
                _ => {}
            },
            EventKind::Upgrades(UpgradeEvent::UpgradeFitted {
                on: UpgradeTarget::Building,
                ref upgrade,
                ..
            }) => {
                reached.works_upgraded += 1;
                reached.choices_fitted.insert(upgrade.clone());
            }
            EventKind::Upgrades(UpgradeEvent::UpgradeFitted {
                on: UpgradeTarget::Fighter,
                ref upgrade,
                ..
            }) => {
                reached.fighters_upgraded += 1;
                reached.choices_fitted.insert(upgrade.clone());
            }
            EventKind::Upgrades(UpgradeEvent::UpgradeFitted {
                on: UpgradeTarget::Beacon,
                ..
            }) => reached.magnets += 1,
            EventKind::Upgrades(UpgradeEvent::UpgradeFitted { rare_metal: 0, .. }) => {
                reached.first_steps += 1;
            }
            EventKind::Upgrades(_) => reached.second_steps += 1,
            EventKind::Fetching(FetchingEvent::CrewBroughtHome { .. }) => reached.brought_home += 1,
            EventKind::Fetching(FetchingEvent::CrewPutDown { .. }) => reached.put_down += 1,
            EventKind::Beacon(ref event) => match event {
                BeaconEvent::BeaconPlaced { .. } => {}
                BeaconEvent::BeaconAnswered { .. } => reached.beacons_answered += 1,
                BeaconEvent::BeaconUnanswered { .. } => reached.beacons_unanswered += 1,
                BeaconEvent::BeaconDestroyed { .. } => reached.beacons_destroyed += 1,
            },
            EventKind::Mortars(ref event) => match event {
                MortarEvent::MortarFired { storehouse, .. } => {
                    reached.shells += 1;
                    reached.shells_from_stores += u32::from(storehouse.is_some());
                }
                MortarEvent::ShellLanded { .. } => reached.shells_landed += 1,
                MortarEvent::MortarEmpty { .. } => reached.mortars_empty += 1,
            },
            EventKind::Guns(ref event) => match event {
                GunEvent::BuildingSetUp { .. } => reached.guns_set_up += 1,
                GunEvent::BuildingPacked { .. } => reached.guns_moved += 1,
                GunEvent::GunFired {
                    building,
                    x,
                    y,
                    enemy_x,
                    enemy_y,
                    ..
                } => {
                    reached.shots += 1;
                    let placed = before.buildings.iter().flat_map(|all| &all.placed);
                    let mut gun = placed.filter(|one| one.id == *building);
                    let gun = gun.next().and_then(|one| one.gun.as_ref());
                    let away = i64::from(x - enemy_x).pow(2) + i64::from(y - enemy_y).pow(2);
                    let is_far = gun.is_some_and(|gun| away > i64::from(gun.reach).pow(2));
                    reached.hit_from_afar += u32::from(is_far);
                }
                GunEvent::GunPowderSet { .. } => {}
                GunEvent::GunLoaded { .. } => reached.guns_loaded += 1,
                GunEvent::GunNotLoaded { .. } => reached.guns_not_loaded += 1,
            },
            EventKind::Walls(ref event) => match event {
                WallEvent::FallLeans { .. } => {}
                WallEvent::WallRaised { pile: None, .. } => reached.walls_raised += 1,
                WallEvent::WallRaised { .. } => reached.walls_raised_from_slag += 1,
                WallEvent::WallHeld { .. } => reached.walls_held += 1,
                WallEvent::WallFell { .. } => reached.walls_fallen += 1,
                WallEvent::WallStruck { .. } => reached.walls_struck += 1,
                WallEvent::WallCrumbled { .. } => reached.walls_crumbled += 1,
                WallEvent::BlastTrapped { .. } => reached.blasts_trapped += 1,
            },
            EventKind::CrewFinished {
                reason: FinishedReason::WouldTrap,
                ..
            } => reached.traps_avoided += 1,
            EventKind::CrewFinished {
                reason: FinishedReason::SlagAhead,
                ..
            } => reached.stops_before_slag += 1,
            EventKind::Weather(WeatherEvent::WeatherStarted { .. }) => reached.fogs += 1,
            EventKind::Weather(WeatherEvent::FogHurtCrew { health: 0, .. }) => {
                reached.downed_by_fog += 1;
            }
            EventKind::Machines(ref event) => match event {
                MachineEvent::SiteBroken { crew: Some(_), .. } => {
                    reached.sites_broken_by_crews += 1;
                }
                MachineEvent::SiteBroken { .. } => reached.sites_broken_by_slag += 1,
                MachineEvent::SiteHalfTurned { .. } => reached.sites_half_turned += 1,
                MachineEvent::SiteTurned { .. } => reached.sites_turned += 1,
                _ => {}
            },
            EventKind::Hiring(HiringEvent::CrewHired { .. }) => reached.hired += 1,
            EventKind::Levels(LevelEvent::LevelBought { ref goods, .. }) => {
                reached.levels += 1;
                reached.levels_with_goods += u32::from(goods.is_some());
            }
            EventKind::Hiring(HiringEvent::CrewFoodChanged { food, .. }) => match food {
                Food::Fed => reached.fed += 1,
                Food::Resting => reached.rested += 1,
                Food::Hungry => reached.hungry += 1,
            },
            EventKind::Loss(LossEvent::PersonDied { .. }) => reached.deaths += 1,
            EventKind::Loss(LossEvent::PersonJoined { .. }) => reached.joined += 1,
            EventKind::Loss(LossEvent::CrewGrieves { .. }) => reached.grieved += 1,
            EventKind::Loss(LossEvent::MemorialBuilt { .. }) => reached.memorials_built += 1,
            EventKind::Chains(ref event) => match event {
                ChainEvent::BeltLaid { .. } => {
                    reached.belts_laid += 1;
                    reached.belts_waited += u32::from(before.phase == Phase::Salvage);
                }
                ChainEvent::BeltMoved { .. } => reached.belts_moved += 1,
                ChainEvent::BeltCut { .. } => reached.belts_cut += 1,
                ChainEvent::BeltMended { .. } => reached.belts_mended += 1,
                ChainEvent::BeltFirstSet { on, .. } => reached.belts_first += u32::from(*on),
                ChainEvent::BeltPassedBy { .. } => reached.belts_passed += 1,
                _ => {}
            },
            EventKind::Hive(ref event) => match event {
                HiveEvent::NestBroken { crew: Some(_), .. } => reached.nests_broken_by_crews += 1,
                HiveEvent::NestBroken { zone: Some(_), .. } => reached.nests_broken_by_slag += 1,
                HiveEvent::NestShot { .. } => reached.nests_shot += 1,
                HiveEvent::NestHealed { .. } => reached.nests_healed += 1,
                HiveEvent::NestAte { .. } => reached.eaten_by_nests += 1,
                HiveEvent::HiveHurtCrew { health: 0, .. } => reached.downed_by_hive += 1,
                HiveEvent::HiveWatcherStopped { .. } => reached.watchers_stopped += 1,
                HiveEvent::HivePodsBroken { .. } => reached.pods_broken += 1,
                HiveEvent::HiveHatched { .. } => reached.answers_hatched += 1,
                _ => {}
            },
            EventKind::Power(PowerEvent::PowerShort { .. }) => reached.power_short += 1,
            EventKind::Power(PowerEvent::PowerBack { .. }) => reached.power_back += 1,
            EventKind::Charges(ref event) => match event {
                ChargeEvent::ChargeTaken { building: None, .. } => reached.charges_from_pad += 1,
                ChargeEvent::ChargeTaken {
                    building: Some(building),
                    ..
                } => {
                    reached.charges_fetched += 1;
                    let mut stores = stores(before).unwrap_or_default().iter();
                    let from_store = stores.any(|store| store.building == *building);
                    reached.charges_from_stores += u32::from(from_store);
                }
                ChargeEvent::ChargeUsed { .. } => reached.charges_used += 1,
            },
            EventKind::Mines(ref event) => match event {
                MineEvent::MineLaid { .. } => reached.mines_laid += 1,
                MineEvent::MineDugUp { .. } => reached.mines_dug_up += 1,
                MineEvent::MineSetOff { enemy: Some(_), .. } => {
                    reached.mines_set_off_by_enemies += 1;
                }
                MineEvent::MineSetOff { .. } => reached.mines_set_off_by_slag += 1,
            },
            EventKind::Waves(WaveEvent::EnemyWrecked { kind, .. })
                if kind != EnemyKind::Marcher =>
            {
                reached.other_kinds_wrecked += 1;
            }
            EventKind::Waves(ref event) => match event {
                WaveEvent::EnemyHitBuilding { .. } => reached.buildings_hit += 1,
                WaveEvent::WaveBeaten { .. } => reached.waves_beaten += 1,
                WaveEvent::WaveLeft { .. } => reached.waves_left += 1,
                WaveEvent::EnemyClimbs { .. } => reached.walls_climbed += 1,
                WaveEvent::ShotBounced { .. } => reached.shots_bounced += 1,
                WaveEvent::EnemyHitCrew { health: 0, .. } => reached.downed_by_enemies += 1,
                WaveEvent::EnemyWrecked { crew: Some(_), .. } => reached.wrecked_by_crews += 1,
                WaveEvent::EnemyWrecked { mine: Some(_), .. } => reached.wrecked_by_mines += 1,
                WaveEvent::EnemyWrecked {
                    fighter: Some(_), ..
                } => reached.wrecked_by_fighters += 1,
                WaveEvent::EnemyWrecked { zone: Some(_), .. } => reached.wrecked_by_slag += 1,
                _ => {}
            },
            EventKind::Lobbers(ref event) => match event {
                LobberEvent::LobberShellLanded { hit: true, .. } => reached.lobber_hits += 1,
                LobberEvent::LobberShellLanded { .. } => reached.lobber_misses += 1,
                LobberEvent::LobberLeft { .. } => reached.lobbers_left += 1,
                _ => {}
            },
            EventKind::Fighters(ref event) => match event {
                FighterEvent::FighterBought { .. } => reached.fighters_bought += 1,
                FighterEvent::FighterLost { .. } => reached.fighters_lost += 1,
                FighterEvent::FighterHurt { health: 0, .. } => reached.fighters_lost_to_slag += 1,
                FighterEvent::FighterSaved { .. } => reached.fighters_saved += 1,
                FighterEvent::FighterInZone { .. } => reached.fighters_in_zones += 1,
                FighterEvent::FighterMended { .. } => reached.fighters_mended += 1,
                FighterEvent::FighterGoesHome {
                    reason: HomeReason::Damage,
                    ..
                } => reached.fighters_sent_home += 1,
                _ => {}
            },
            EventKind::Rams(ref event) => match event {
                RamEvent::RamBought { .. } => reached.rams_bought += 1,
                RamEvent::EnemyShoved { zone: None, .. } => reached.shoved_back += 1,
                RamEvent::EnemyShoved { .. } => reached.shoved_to_zones += 1,
                RamEvent::ShovedEnemyWrecked { .. } => reached.shoved_into_slag += 1,
                RamEvent::RamReady { .. } => {}
            },
            EventKind::Trainings(ref event) => match event {
                TrainingEvent::Trained { .. } => reached.trained += 1,
                TrainingEvent::CrewsRested => reached.rallies_over += 1,
                TrainingEvent::CrewEvacuated { .. } => reached.crews_evacuated += 1,
                TrainingEvent::CrewSchooled { .. } => reached.crews_schooled += 1,
                TrainingEvent::CrewGotUp { .. } => reached.got_up += 1,
                TrainingEvent::EnemyMarked { .. } => reached.marked += 1,
                TrainingEvent::MarkEnded { .. } => reached.marks_ended += 1,
                _ => {}
            },
            EventKind::Stores(ref event) => match event {
                StoreEvent::StoreLost { .. } => reached.stores_lost += 1,
                StoreEvent::StoreExploded { .. } => {}
                StoreEvent::ExplosionCutBelt { .. } => reached.belts_cut_by_explosions += 1,
                _ => reached.hurt_by_explosions += 1,
            },
            EventKind::Supplies(ref event) => match event {
                SupplyEvent::SupplyOrderFilled { metal: 1.., .. } => reached.orders_for_metal += 1,
                SupplyEvent::ReliefArrived { .. } => reached.relief_arrived += 1,
                SupplyEvent::ReliefGoesHome { .. } => reached.relief_walked_home += 1,
                SupplyEvent::ReliefLeft { down, .. } => {
                    reached.relief_left += 1;
                    reached.relief_left_down += u32::from(*down);
                }
                _ => {}
            },
            EventKind::SlagLanded { size: 4, .. } => reached.huge_pieces += 1,
            EventKind::RunEnded { outcome, .. } => match outcome {
                Outcome::Survived if event.step < before.phase_ends_at_step => {
                    reached.finished_early += 1;
                }
                Outcome::Survived => reached.survived += 1,
                Outcome::PadLost => reached.pads_lost += 1,
                Outcome::NotSecured => {}
            },
            EventKind::Lasting(ref event) => match event {
                LastingEvent::OutpostSpared { .. } => reached.outposts_spared += 1,
                LastingEvent::LargestZoneChecked(_) => reached.zones_checked += 1,
                LastingEvent::LostPropertyFound { .. } => reached.property_found += 1,
                LastingEvent::LostPropertyDestroyed { .. } => reached.property_destroyed += 1,
                LastingEvent::LostPropertyExpired { .. } => reached.property_expired += 1,
            },
            EventKind::Stages(StageEvent::ProvingFallCalled { reason, .. }) => match reason {
                ProvingReason::Order => reached.proving_called += 1,
                ProvingReason::Waited => reached.proving_waited += 1,
            },
            _ => {}
        }
    }
}

fn play(seed: u64, against_hive: bool, reached: &mut Reached) {
    let fall_loop = fall_loop_rules();
    // Pairs of seeds, so that both kinds of rules meet both kinds of land.
    let charges_end = RUNS + RUNS_WITH_SITES + RUNS_WITH_WAVES + RUNS_WITH_CHARGES;
    let loads_end = charges_end + RUNS_WITH_LOADS;
    let fighters_end = loads_end + RUNS_WITH_FIGHTERS;
    let stores_end = fighters_end + RUNS_WITH_STORES;
    let has_stores = (fighters_end..stores_end).contains(&seed);
    let lasting_end = stores_end + RUNS_WITH_LASTING;
    let trainings_end = lasting_end + RUNS_WITH_TRAININGS;
    let menders_end = trainings_end + RUNS_WITH_MENDERS;
    let mines_end = menders_end + RUNS_WITH_MINES;
    let mut rules = if seed >= mines_end && !against_hive {
        let rules = with_supply_orders(easier(fall_loop));
        if (seed / 2).is_multiple_of(2) {
            with_kinds(with_waves(rules))
        } else {
            rules
        }
    } else if seed >= menders_end && !against_hive {
        let mut rules = with_mines(with_waves(easier(fall_loop)));
        let mines = rules.mines.as_mut().unwrap();
        (mines.metal, mines.goods_each) = (1, 0);
        if seed.is_multiple_of(2) {
            rules = with_kinds(with_fighters(rules));
        }
        rules
    } else if seed >= trainings_end && !against_hive {
        let mut rules = with_waves(with_chains(easier(fall_loop)));
        rules.guns.as_mut().unwrap().powder = None;
        // Straight from a drill, as with the loads below.
        let pad = &mut rules.chains.as_mut().unwrap().pad;
        pad.goods.push("sulphur".into());
        // Few belts are laid, so nearly all of them are cut.
        rules.chains.as_mut().unwrap().belts.cut_radius_per_size = 4_000;
        // Cheap, so that there are many to mend.
        rules.guns.as_mut().unwrap().guns[0].building.price.metal = 5;
        with_menders(rules, seed.is_multiple_of(4))
    } else if seed >= lasting_end && !against_hive {
        let mut rules = with_trainings(with_roads(with_chains(easier(fall_loop))));
        // Focus fire is only for those with guns and lobbers. It is the one training there, so that
        // it is often bought in time.
        if (seed / 2).is_multiple_of(2) {
            let trainings = rules.trainings.as_mut().unwrap();
            (trainings.rally, trainings.evacuation_drill) = (None, None);
            (trainings.first_aid_course, trainings.foreman_school) = (None, false);
            with_kinds(with_waves(rules))
        } else {
            rules
        }
    } else if seed >= loads_end && !has_stores && !against_hive {
        let rules = with_kinds(with_fighters(with_waves(easier(fall_loop))));
        // Half of them have fighters alone.
        if (seed / 2).is_multiple_of(2) {
            with_rams(rules)
        } else {
            rules
        }
    } else if seed >= charges_end && !against_hive {
        let mut rules = with_waves(with_chains(easier(fall_loop)));
        // Straight from a drill, because a workshop and two belts are seldom ready in time.
        let pad = &mut rules.chains.as_mut().unwrap().pad;
        pad.goods.push("sulphur".into());
        // A line that is that short is also the one most likely to split while goods move on it.
        rules.splits = Some(SplitRules { metal: 1 });
        rules.guns.as_mut().unwrap().powder = Some(PowderRules {
            goods: "sulphur".into(),
            goods_each: 1,
            damage_percent: 200,
        });
        // The shipped one, but easy to pay, and it shoots more often.
        let text = content("mortars").replacen("\"on\": false,", "", 1);
        let mut mortars: MortarRules = serde_json::from_str(&text).unwrap();
        (mortars.building.price.metal, mortars.setup_seconds) = (5, 3);
        (mortars.nearest, mortars.reach) = (500, MAP_SIZE);
        (mortars.shot_every_seconds, mortars.goods_each) = (2, 1);
        mortars.goods = "sulphur".into();
        rules.mortars = Some(mortars);
        if has_stores {
            rules = with_stores(rules);
            // Quick to use, or none shoots while a storehouse has something.
            let mortars = rules.mortars.as_mut().unwrap();
            (
                mortars.setup_seconds,
                mortars.nearest,
                mortars.shot_every_seconds,
            ) = (1, 0, 1);
            if seed % 4 == 1 {
                rules = with_fighters(rules);
            }
        }
        // In half of them, and wherever there are storehouses, crews want the same goods for
        // charges, and leave guns their share.
        if has_stores || seed.is_multiple_of(2) {
            rules = with_charges(rules);
            let charges = rules.charges.as_mut().unwrap();
            charges.goods = "sulphur".into();
            // Where a charge takes more, crews leave something for mortars.
            charges.goods_each = if has_stores && seed.is_multiple_of(2) {
                4
            } else {
                1
            };
        } else {
            rules = with_mines(rules);
        }
        rules
    } else if seed >= RUNS + RUNS_WITH_SITES + RUNS_WITH_WAVES && !against_hive {
        let mut rules = with_charges(with_power(with_chains(easier(fall_loop))));
        rules.splits = Some(SplitRules { metal: 1 });
        rules
    } else if seed >= RUNS + RUNS_WITH_SITES && !against_hive {
        let rules = with_waves(easier(fall_loop));
        if (seed / 2).is_multiple_of(2) {
            with_sites(rules)
        } else {
            // For flares, and slow enough that some machines are caught outside by one.
            let mut rules = with_power(rules);
            rules.waves.as_mut().unwrap().marcher.speed_per_second = 300;
            rules
        }
    } else if seed >= RUNS && !against_hive {
        with_sites(easier(fall_loop))
    } else if (seed / 2).is_multiple_of(2) && !against_hive {
        shipped_rules()
    } else {
        let mut rules = easier(fall_loop);
        if !(seed / 4).is_multiple_of(2) {
            rules = with_power(with_chains(rules));
        }
        if (seed / 4).is_multiple_of(3) {
            rules = with_roads(rules);
        }
        rules
    };
    if let Some(weather) = &mut rules.weather
        && (seed / 8).is_multiple_of(2)
    {
        weather.regions.canyon = vec![WeatherKind::Gale];
    }
    if rules.power.is_some()
        && let Some(weather) = &mut rules.weather
    {
        weather.regions.flat = vec![WeatherKind::SolarFlare, WeatherKind::AcidFog];
        if rules.waves.is_some() {
            weather.regions.flat = vec![WeatherKind::SolarFlare];
            weather.regions.canyon = vec![WeatherKind::SolarFlare];
        }
    }
    // For two of every five, zones start out rough, from the first or the second fall.
    if seed % 5 < 2 || rules.trainings.is_some() {
        rules.falls.rough = Some(RoughRules {
            first_fall: 1 + (seed % 5) as u32,
            radius: 1_536,
            exact_seconds: 10,
        });
        if rules.buildings.is_some() {
            rules.masts = Some(cheap_masts());
        }
    }
    // In half of the runs shields leave scrap, and crews take metal beside rare metal.
    if seed % 2 == 1 {
        rules.salvage.scrap_percent = 60;
        rules.salvage.metal_beside_rare_percent = 100;
    }
    // In a quarter, and not always with those two, each of the first falls uncovers metal.
    if seed % 8 < 2 {
        rules.salvage.uncovered = Some(UncoveredRules {
            first_piles: 8,
            piles_after_fall: vec![2, 1, 2, 2],
            distance: 1_024,
        });
    }
    // In a quarter, with and without those, the last falls of longer maps are heavy.
    if (seed / 2).is_multiple_of(4)
        && let Some(lengths) = &mut rules.lengths
    {
        lengths.heavy_falls = Some(HeavyFallRules {
            last_falls: 2,
            extra_slag: HeavySizes {
                short: 0,
                normal: 4,
                hard: 6,
            },
        });
    }
    // In a third of the runs few can pay for treatment, so that crews also come back for free.
    if seed % 3 == 1 {
        rules.crews.treatment_cost = 200;
    }
    // Half of the runs with belts see all the land, or too few belts would be laid.
    let sees_all = rules.chains.is_some() && !(seed / 8).is_multiple_of(2);
    let rules = if (seed / 4).is_multiple_of(2) || sees_all {
        rules
    } else {
        with_scouting(rules)
    };
    let mut rules = if seed.is_multiple_of(3) {
        with_carrying(rules)
    } else {
        rules
    };
    // Wherever loads and ways round obstacles are on. Close enough for a crew that wanders about.
    if rules.crews.walk_around && rules.carry.is_some() {
        rules.salvage.vents = Some(VentRules {
            count: 2,
            apart: 512,
            from_fall: 2,
            least_distance: 1_024,
            most_distance: 2_560,
            rare_metal: 30,
        });
    }
    // In half of the runs with both loads and trucks.
    if let Some(carry) = &mut rules.carry {
        carry.trucks_fill_up = (seed / 24).is_multiple_of(2);
        // In half, loads are so slow that some are still on their way as the run ends.
        if seed.is_multiple_of(2) {
            carry.loaded_speed_percent = 3;
        }
        if let Some(trucks) = rules.trucks.as_mut().filter(|_| carry.trucks_fill_up) {
            // Filling up is rare enough without trucks that are hard to pay.
            trucks.rare_metal_cost = 0;
        }
    }
    // Three of every eight, so that it meets every other choice above.
    rules.crews.walk_around = rules.roads.is_some() || seed % 8 % 3 == 1;
    if against_hive {
        rules.machines = None;
        rules.hive = Some(quick_hive());
        // Guns in three of every four runs, whichever way they differ otherwise, and waves in two.
        let has_waves = (seed / 2).is_multiple_of(2);
        if has_waves || !(seed / 4).is_multiple_of(2) {
            rules = with_waves(rules);
            if !has_waves {
                rules.waves = None;
            }
            // Few guns are ever set up, and hardly one beside a nest.
            for gun in rules.guns.iter_mut().flat_map(|all| &mut all.guns) {
                gun.reach = MAP_SIZE;
            }
        }
    }
    let mut carried = Carried::default();
    if (stores_end..lasting_end).contains(&seed) && !against_hive {
        let text = content("lasting").replacen("\"on\": false,", "", 1);
        rules.lasting = Some(serde_json::from_str(&text).unwrap());
        // Lost property can lie anywhere, and ordinary blasts hardly ever reach it.
        rules.falls.blast_radius_per_size = 1536;
        rules.pad.health = 250;
        // In every other run Handover notes have something to pass on.
        if (seed / 2).is_multiple_of(2) {
            rules = with_trainings(rules);
            carried.trainings = vec![Training::Rally];
        } else {
            // Most of it is found or destroyed before the second fall is over.
            let all = &mut rules.lasting.as_mut().unwrap().lost_property;
            all[0].gone_after_fall = 1;
        }
        carried.upgrades = LastingUpgrade::ALL.map(|upgrade| (upgrade, 1)).into();
        carried.danger = 3;
        // Among the first words of each list, so that they are in any of them.
        carried.face = rules.people.is_some().then_some(Face {
            given_name: 3,
            family_name: 4,
            job: 2,
            reason: 1,
            habit: 2,
        });
    }
    let mut random = Random(seed);
    // Seeds from both ends of the range, on flat and on generated land.
    let run_seed = if seed.is_multiple_of(3) { !seed } else { seed };
    let land = if seed.is_multiple_of(2) {
        Land::Flat
    } else {
        Land::Generated
    };
    let region = land.region(run_seed);
    let start = || Sim::start_with(run_seed, rules.clone(), region.clone(), carried.clone());
    let mut sim = start().unwrap();
    // Gets the same orders as JSON, is saved and loaded now and then, and must stay the same.
    let mut twin = start().unwrap();
    let mut falling = Falling {
        places: BTreeMap::new(),
        waiting: BTreeMap::new(),
        left: Some(0),
        hidden: None,
    };
    let mut before = sim.snapshot();
    while sim.outcome().is_none() {
        while random.one_in(8) {
            let command = random.command(&before);
            let state = sim.checksum();
            let events = sim.command(&command);
            let text = serde_json::to_string(&command).unwrap();
            assert_eq!(events, twin.command_json(&text), "seed {seed}: {text}");
            assert!(!events.is_empty(), "seed {seed}: no answer to {text}");
            if matches!(events[0].kind, EventKind::OrderRefused { .. }) {
                assert_eq!(state, sim.checksum(), "seed {seed}: refused {text}");
            }
            let after = sim.snapshot();
            check(&before, &after, &events, &rules, seed);
            // Placing a shield can bring a zone into view.
            check_fall(&mut falling, &events, seed);
            count(&events, &before, reached);
            before = after;
        }
        if before.step.is_multiple_of(31) {
            let loaded = Sim::load(&twin.save("test", land));
            (twin, _) =
                loaded.unwrap_or_else(|why| panic!("seed {seed}, step {}: {why}", before.step));
        }
        let events = sim.advance();
        assert_eq!(events, twin.advance(), "seed {seed}");
        let after = sim.snapshot();
        check(&before, &after, &events, &rules, seed);
        check_fall(&mut falling, &events, seed);
        count(&events, &before, reached);
        // Nobody can treat a crew between steps, so one that was down came back for free.
        reached.free_returns += same_crews(&before, &after)
            .filter(|(was, is)| was.health == 0 && is.health > 0)
            .count() as u32;
        let cracked = before.piles.iter().filter(|pile| pile.cracked);
        reached.cracked_and_gathered += cracked
            .filter(|pile| {
                events.iter().any(|event| {
                    matches!(event.kind, EventKind::MetalGathered { pile: id, .. } if id == pile.id)
                })
            })
            .count() as u32;
        let is_gale = |zone: &ZoneView| zone.drifts_to.is_some();
        if before.zones.iter().any(is_gale) {
            let landed = |event: &&Event| matches!(event.kind, EventKind::SlagLanded { .. });
            reached.landed_in_a_gale += events.iter().filter(landed).count() as u32;
        }
        let power = after.power.as_ref();
        reached.short_in_a_flare +=
            u32::from(power.is_some_and(|power| power.is_short && power.weakened_by_flare));
        let belts = after.chains.iter().flat_map(|all| &all.belts);
        let split: Vec<_> = belts.filter(|belt| belt.split.is_some()).collect();
        reached.belts_split += split.len() as u32;
        let kept = stores(&after).unwrap_or_default();
        let to_store = |belt: &&&BeltView| kept.iter().any(|one| Some(one.building) == belt.to);
        reached.splits_to_stores += split.iter().filter(to_store).count() as u32;
        let waves = after.waves.as_ref();
        reached.went_to_defend += events
            .iter()
            .filter(|event| matches!(event.kind, EventKind::Waves(WaveEvent::CrewDefends { .. })))
            .count() as u32;
        reached.stopped_by_a_flare +=
            u32::from(waves.is_some_and(|waves| waves.enemies.iter().any(|one| one.stopped)));
        let dusted = after.piles.iter().filter(|pile| pile.dusted);
        reached.dusted_and_cooled += dusted
            .filter(|pile| {
                events.iter().any(|event| {
                    matches!(event.kind, EventKind::SlagCooled { pile: id, .. } if id == pile.id)
                })
            })
            .count() as u32;
        before = after;
    }
    let pad = before.chains.iter().flat_map(|all| &all.pad);
    reached.powder_at_pad += pad.map(|stock| stock.count).sum::<u32>();
    reached.shields_built += before.shields.len() - rules.shields.start.len();

    let end = sim.checksum();
    for _ in 0..20 {
        let events = sim.command(&random.command(&before));
        let kinds: Vec<&EventKind> = events.iter().map(|event| &event.kind).collect();
        let reason = RefusedReason::RunOver;
        assert_eq!(kinds, [&EventKind::OrderRefused { reason }], "seed {seed}");
        assert!(sim.advance().is_empty(), "seed {seed}");
    }
    assert_eq!(end, sim.checksum(), "seed {seed}: changed after the end");
    assert_eq!(sim.checksum(), twin.checksum(), "seed {seed}");
}

/// Plays these runs, several at a time because each is slow, and adds up what they reached.
fn play_all(seeds: Range<u64>, against_hive: bool) -> Reached {
    let next = AtomicU64::new(seeds.start);
    let some = || {
        let mut reached = Reached::default();
        loop {
            let seed = next.fetch_add(1, Ordering::Relaxed);
            if seed >= seeds.end {
                return reached;
            }
            play(seed, against_hive, &mut reached);
        }
    };
    let threads = thread::available_parallelism().map_or(1, NonZero::get);
    let parts: Vec<Reached> = thread::scope(|scope| {
        let threads: Vec<_> = (0..threads).map(|_| scope.spawn(some)).collect();
        let parts = threads.into_iter().map(|thread| thread.join().unwrap());
        parts.collect()
    });
    // By way of JSON, so that a new number cannot be forgotten here.
    let mut sum: BTreeMap<String, u64> = BTreeMap::new();
    let mut choices_fitted = BTreeSet::new();
    for mut part in parts {
        choices_fitted.append(&mut part.choices_fitted);
        let part: BTreeMap<String, u64> =
            serde_json::from_value(serde_json::to_value(part).unwrap()).unwrap();
        for (name, count) in part {
            *sum.entry(name).or_default() += count;
        }
    }
    Reached {
        choices_fitted,
        ..serde_json::from_value(serde_json::to_value(sum).unwrap()).unwrap()
    }
}

#[test]
fn random_orders_never_break_a_run() {
    let others = RUNS_WITH_SITES + RUNS_WITH_WAVES + RUNS_WITH_CHARGES + RUNS_WITH_LOADS;
    let fighting = RUNS_WITH_FIGHTERS + RUNS_WITH_STORES;
    let all = RUNS + others + fighting + RUNS_WITH_LASTING + RUNS_WITH_TRAININGS;
    let reached = play_all(
        0..all + RUNS_WITH_MENDERS + RUNS_WITH_MINES + RUNS_WITH_ORDERS,
        false,
    );
    println!("{reached:?}");
    assert!(
        reached.survived > 0
            && reached.pads_lost > 0
            && reached.shields_built > 0
            && reached.treatments_paid > 0
            && reached.free_returns > 0
            && reached.blasts_taken > 0
            && reached.landed_unseen > 0
            && reached.piles_found > 0
            && reached.proving_called > 0
            && reached.proving_waited > 0
            && reached.buildings_placed > 0
            && reached.buildings_broken > 0
            && reached.buildings_repaired > 0
            && reached.buildings_removed > 0
            && reached.first_steps > 0
            && reached.second_steps > 0
            && reached.works_upgraded > 0
            && reached.magnets > 0
            && reached.brought_home > 0
            && reached.put_down > 0
            && reached.cheaper_treatments > 0
            && reached.beacons_answered > 0
            && reached.beacons_unanswered > 0
            && reached.beacons_destroyed > 0
            && reached.walls_raised > 0
            && reached.walls_raised_from_slag > 0
            && reached.walls_held > 0
            && reached.walls_fallen > 0
            && reached.walls_crumbled > 0
            && reached.blasts_trapped > 0
            && reached.traps_avoided > 0
            && reached.stops_before_slag > 0
            && reached.fogs > 0
            && reached.downed_by_fog > 0
            && reached.sites_broken_by_crews > 0
            && reached.sites_broken_by_slag > 0
            && reached.sites_half_turned > 0
            && reached.sites_turned > 0
            && reached.cracked_and_gathered > 0
            && reached.dusted_and_cooled > 0
            && reached.landed_in_a_gale > 0
            && reached.zones_exact > 0
            && reached.zones_exact_by_mast > 0
            && reached.scrap_left > 0
            && reached.metal_uncovered > 0
            && reached.vents_opened > 0
            && reached.vents_closed > 0
            && reached.gathered_at_vents > 0
            && reached.scrap_gathered > 0
            && reached.gathered_both > 0
            && reached.finished_early > 0
            && reached.crews_in_zones > 0
            && reached.short_in_a_flare > 0
            && reached.stopped_by_a_flare > 0
            && reached.went_to_defend > 0
            && reached.belts_laid > 0
            && reached.belts_moved > 0
            && reached.belts_waited > 0
            && reached.belts_cut > 0
            && reached.belts_mended > 0
            && reached.belts_split > 0
            && reached.splits_to_stores > 0
            && reached.belts_first > 0
            && reached.belts_passed > 0
            && reached.powder_at_pad > 0
            && reached.audits_taken > 0
            && reached.audits_failed > 0
            && reached.power_short > 0
            && reached.power_back > 0
            && reached.roads_laid > 0
            && reached.roads_cut > 0
            && reached.roads_repaired > 0
            && reached.trucks_built > 0
            && reached.trucks_taken > 0
            && reached.trucks_left > 0
            && reached.trucks_broken > 0
            && reached.trucks_repaired > 0
            && reached.walls_struck > 0
            && reached.guns_set_up > 0
            && reached.guns_moved > 0
            && reached.guns_loaded > 0
            && reached.guns_not_loaded > 0
            && reached.shells > 0
            && reached.shells_from_stores > 0
            && reached.shells_landed > 0
            && reached.mortars_empty > 0
            && reached.charges_from_stores > 0
            && reached.stores_lost > 0
            && reached.belts_cut_by_explosions > 0
            && reached.hurt_by_explosions > 0
            && reached.shots > 0
            && reached.buildings_hit > 0
            && reached.charges_from_pad > 0
            && reached.charges_fetched > 0
            && reached.charges_used > 0
            && reached.mines_laid > 0
            && reached.mines_dug_up > 0
            && reached.mines_set_off_by_enemies > 0
            && reached.mines_set_off_by_slag > 0
            && reached.wrecked_by_mines > 0
            && reached.deaths > 0
            && reached.joined > 0
            && reached.grieved > 0
            && reached.memorials_built > 0
            && reached.waves_beaten > 0
            && reached.waves_left > 0
            && reached.downed_by_enemies > 0
            && reached.wrecked_by_crews > 0
            && reached.wrecked_by_slag > 0
            && reached.huge_pieces > 0
            && reached.loads_delivered > 0
            && reached.loads_dropped > 0
            && reached.loads_too_late > 0
            && reached.loads_went_on > 0
            && reached.hired > 0
            && reached.levels > 0
            && reached.fed > 0
            && reached.hungry > 0
            && reached.rested > 0
            && reached.wrecked_by_fighters > 0
            && reached.other_kinds_wrecked > 0
            && reached.walls_climbed > 0
            && reached.shots_bounced > 0
            && reached.lobber_hits > 0
            && reached.lobber_misses > 0
            && reached.lobbers_left > 0
            && reached.fighters_bought > 0
            && reached.fighters_upgraded > 0
            && (["extra_plates", "long_gun", "long_barrel", "armored_mount"].iter())
                .all(|part| reached.choices_fitted.contains(*part))
            && reached.fighters_lost > 0
            && reached.fighters_lost_to_slag > 0
            && reached.fighters_saved > 0
            && reached.fighters_in_zones > 0
            && reached.fighters_mended > 0
            && reached.fighters_sent_home > 0
            && reached.rams_bought > 0
            && reached.shoved_back > 0
            && reached.shoved_to_zones > 0
            && reached.shoved_into_slag > 0
            && reached.trained > 0
            && reached.rallies_over > 0
            && reached.crews_evacuated > 0
            && reached.outposts_spared > 0
            && reached.zones_checked > 0
            && reached.property_found > 0
            && reached.property_destroyed > 0
            && reached.property_expired > 0
            && reached.belts_mended_by_menders > 0
            && reached.guns_mended_by_menders > 0
            && reached.walls_mended_by_menders > 0
            && reached.walls_mended_from_slag > 0
            && reached.menders_without_metal > 0
            && reached.menders_sheltered > 0
            && reached.menders_down > 0
            && reached.menders_saved > 0
            && reached.menders_repaired > 0
            && reached.crews_schooled > 0
            && reached.got_up > 0
            && reached.marked > 0
            && reached.marks_ended > 0
            && reached.hit_from_afar > 0
            && reached.orders_for_metal > 0
            && reached.relief_arrived > 0
            && reached.relief_left > 0
            && reached.relief_left_down > 0
            && reached.relief_walked_home > 0
            && reached.levels_with_goods > 0,
        "the runs no longer reach everything: {reached:?}"
    );
}

/// In runs of its own, because a region has the hive instead of machines.
#[test]
fn random_orders_never_break_a_run_against_the_hive() {
    let reached = play_all(0..HIVE_RUNS, true);
    println!("{reached:?}");
    assert!(
        reached.nests_broken_by_crews > 0
            && reached.nests_broken_by_slag > 0
            && reached.nests_shot > 0
            && reached.nests_healed > 0
            && reached.eaten_by_nests > 0
            && reached.downed_by_hive > 0
            && reached.watchers_stopped > 0
            && reached.pods_broken > 0
            && reached.answers_hatched > 0,
        "the runs no longer reach everything: {reached:?}"
    );
}
