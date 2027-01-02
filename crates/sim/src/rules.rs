//! The numbers that shape the game, read from content files in `game/data/`. Each feature has
//! its own file, and its own `rules.rs` that says what the numbers mean.
//!
//! Distances are in position units. "Per size" numbers are multiplied by the size of the slag.

use std::fmt::{self, Display};

use serde::de::{DeserializeOwned, Error, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use crate::beacon::BeaconRules;
use crate::blueprints::BlueprintRules;
use crate::buildings::BuildingRules;
use crate::carry::CarryRules;
use crate::chains::{ChainRules, SplitRules};
use crate::charges::ChargeRules;
use crate::clock::PhaseRules;
use crate::crews::CrewRules;
use crate::falls::{FallRules, ShapeRules};
use crate::fetching::FetchingRules;
use crate::fighters::FighterRules;
use crate::guns::GunRules;
use crate::hiring::HiringRules;
use crate::lasting::LastingRules;
use crate::lengths::LengthRules;
use crate::levels::LevelRules;
use crate::lobbers::LobberRules;
use crate::loss::LossRules;
use crate::machines::MachineRules;
use crate::masts::MastRules;
use crate::menders::MenderRules;
use crate::mines::MineRules;
use crate::mortars::MortarRules;
use crate::opponents::HiveRules;
use crate::pad::PadRules;
use crate::people::PeopleRules;
use crate::power::PowerRules;
use crate::questions::QuestionRules;
use crate::rams::RamRules;
use crate::roads::RoadRules;
use crate::salvage::SalvageRules;
use crate::scouting::ScoutingRules;
use crate::settled::SettledRules;
use crate::shields::ShieldRules;
use crate::stages::StageRules;
use crate::stores::StoreRules;
use crate::supply_orders::SupplyOrderRules;
use crate::trainings::TrainingRules;
use crate::trucks::TruckRules;
use crate::upgrades::UpgradeRules;
use crate::walls::WallRules;
use crate::waves::{EnemyKindsRules, WaveRules};
use crate::weather::WeatherRules;

/// Each field is the content file of the same name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub phases: PhaseRules,
    pub falls: FallRules,
    pub pad: PadRules,
    pub shields: ShieldRules,
    pub crews: CrewRules,
    pub salvage: SalvageRules,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scouting: Option<ScoutingRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stages: Option<StageRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buildings: Option<BuildingRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machines: Option<MachineRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub people: Option<PeopleRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upgrades: Option<UpgradeRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fetching: Option<FetchingRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beacon: Option<BeaconRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hive: Option<HiveRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub walls: Option<WallRules>,
    /// Off if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather: Option<WeatherRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chains: Option<ChainRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub questions: Option<QuestionRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<PowerRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roads: Option<RoadRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trucks: Option<TruckRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settled: Option<SettledRules>,
    /// Needs people and buildings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loss: Option<LossRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charges: Option<ChargeRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waves: Option<WaveRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guns: Option<GunRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shapes: Option<ShapeRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blueprints: Option<BlueprintRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carry: Option<CarryRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hiring: Option<HiringRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub levels: Option<LevelRules>,
    /// Needs goods.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supply_orders: Option<SupplyOrderRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lengths: Option<LengthRules>,
    /// Needs buildings and goods.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stores: Option<StoreRules>,
    /// Needs waves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fighters: Option<FighterRules>,
    /// Needs fighters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rams: Option<RamRules>,
    /// Needs buildings, waves and chains.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mortars: Option<MortarRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub splits: Option<SplitRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trainings: Option<TrainingRules>,
    /// Kinds of enemies besides the marcher. Needs waves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enemies: Option<EnemyKindsRules>,
    /// Needs the lobber among the kinds of enemies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lobbers: Option<LobberRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lasting: Option<LastingRules>,
    /// Needs buildings, and zones that start out rough.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub masts: Option<MastRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menders: Option<MenderRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mines: Option<MineRules>,
}

/// Large enough for any sensible rule. With the tighter limits below, no sum can overflow:
/// even gathering everything from the heaviest falls gives about 1.1 billion metal.
pub(crate) const MOST: u32 = 10_000;

/// How much danger may add to a number, in percent of it. The sums above have room for that.
pub(crate) const MOST_FROM_DANGER: u32 = 200;

/// This many percent more, to the nearest whole number. Half a one counts as one.
pub(crate) fn more_by(percent: u32, number: u32) -> u32 {
    number + (number * percent + 50) / 100
}

pub(crate) fn is_zero(number: &u32) -> bool {
    *number == 0
}

impl Rules {
    /// The content files, without `.json`.
    pub const FILES: [&str; 46] = [
        "phases",
        "falls",
        "pad",
        "shields",
        "crews",
        "salvage",
        "scouting",
        "stages",
        "buildings",
        "machines",
        "people",
        "upgrades",
        "fetching",
        "beacon",
        "hive",
        "walls",
        "weather",
        "chains",
        "questions",
        "power",
        "roads",
        "trucks",
        "carry",
        "settled",
        "charges",
        "loss",
        "waves",
        "guns",
        "shapes",
        "blueprints",
        "hiring",
        "levels",
        "supply_orders",
        "lengths",
        "stores",
        "fighters",
        "rams",
        "mortars",
        "splits",
        "trainings",
        "enemies",
        "lobbers",
        "lasting",
        "masts",
        "menders",
        "mines",
    ];

    /// Puts the rules together from the content files. `read` gives the text of the file with
    /// this name. A file with `"on": false` switches off its feature, if the game can do
    /// without it.
    pub fn from_files(read: impl Fn(&str) -> String) -> Result<Self, String> {
        let rules = Self {
            phases: from_file("phases", &read)?,
            falls: from_file("falls", &read)?,
            pad: from_file("pad", &read)?,
            shields: from_file("shields", &read)?,
            crews: from_file("crews", &read)?,
            salvage: from_file("salvage", &read)?,
            scouting: from_file("scouting", &read)?,
            stages: from_file("stages", &read)?,
            buildings: from_file("buildings", &read)?,
            machines: from_file("machines", &read)?,
            people: from_file("people", &read)?,
            upgrades: from_file("upgrades", &read)?,
            fetching: from_file("fetching", &read)?,
            beacon: from_file("beacon", &read)?,
            hive: from_file("hive", &read)?,
            walls: from_file("walls", &read)?,
            weather: from_file("weather", &read)?,
            chains: from_file("chains", &read)?,
            questions: from_file("questions", &read)?,
            power: from_file("power", &read)?,
            roads: from_file("roads", &read)?,
            trucks: from_file("trucks", &read)?,
            carry: from_file("carry", &read)?,
            settled: from_file("settled", &read)?,
            charges: from_file("charges", &read)?,
            loss: from_file("loss", &read)?,
            waves: from_file("waves", &read)?,
            guns: from_file("guns", &read)?,
            shapes: from_file("shapes", &read)?,
            blueprints: from_file("blueprints", &read)?,
            hiring: from_file("hiring", &read)?,
            levels: from_file("levels", &read)?,
            supply_orders: from_file("supply_orders", &read)?,
            lengths: from_file("lengths", &read)?,
            stores: from_file("stores", &read)?,
            fighters: from_file("fighters", &read)?,
            rams: from_file("rams", &read)?,
            mortars: from_file("mortars", &read)?,
            splits: from_file("splits", &read)?,
            trainings: from_file("trainings", &read)?,
            enemies: from_file("enemies", &read)?,
            lobbers: from_file("lobbers", &read)?,
            lasting: from_file("lasting", &read)?,
            masts: from_file("masts", &read)?,
            menders: from_file("menders", &read)?,
            mines: from_file("mines", &read)?,
        };
        rules.check()?;
        Ok(rules)
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        for (name, result) in [
            ("phases", self.phases.check()),
            ("falls", self.falls.check(self.last_fall())),
            ("pad", self.pad.check()),
            ("shields", self.shields.check()),
            ("crews", self.crews.check()),
            ("salvage", self.salvage.check()),
            (
                "scouting",
                self.scouting.as_ref().map_or(Ok(()), ScoutingRules::check),
            ),
            (
                "stages",
                self.stages.as_ref().map_or(Ok(()), StageRules::check),
            ),
            (
                "buildings",
                self.buildings.as_ref().map_or(Ok(()), BuildingRules::check),
            ),
            (
                "machines",
                self.machines.as_ref().map_or(Ok(()), MachineRules::check),
            ),
            (
                "people",
                self.people.as_ref().map_or(Ok(()), PeopleRules::check),
            ),
            (
                "upgrades",
                self.upgrades.as_ref().map_or(Ok(()), |all| {
                    all.check(self.chains.as_ref(), self.guns.as_ref())
                }),
            ),
            (
                "fetching",
                self.fetching.as_ref().map_or(Ok(()), FetchingRules::check),
            ),
            (
                "beacon",
                self.beacon.as_ref().map_or(Ok(()), BeaconRules::check),
            ),
            ("hive", self.hive.as_ref().map_or(Ok(()), HiveRules::check)),
            (
                "walls",
                self.walls.as_ref().map_or(Ok(()), WallRules::check),
            ),
            (
                "weather",
                self.weather.as_ref().map_or(Ok(()), WeatherRules::check),
            ),
            (
                "chains",
                (self.chains.as_ref()).map_or(Ok(()), |all| all.check(self.buildings.as_ref())),
            ),
            (
                "power",
                (self.power.as_ref()).map_or(Ok(()), |all| all.check(self.building_names())),
            ),
            ("salvage", self.check_vents()),
            ("roads", self.check_roads()),
            ("trucks", self.check_trucks()),
            (
                "carry",
                self.carry.as_ref().map_or(Ok(()), CarryRules::check),
            ),
            (
                "settled",
                self.settled.as_ref().map_or(Ok(()), SettledRules::check),
            ),
            ("loss", self.check_loss()),
            (
                "charges",
                (self.charges.as_ref()).map_or(Ok(()), |all| all.check(self.chains.as_ref())),
            ),
            (
                "waves",
                self.waves.as_ref().map_or(Ok(()), WaveRules::check),
            ),
            ("guns", self.check_guns()),
            ("mortars", self.check_mortars()),
            ("stores", self.check_stores()),
            ("masts", self.check_masts()),
            (
                "mines",
                (self.mines.as_ref()).map_or(Ok(()), |all| {
                    all.check(self.waves.as_ref(), self.chains.as_ref())
                }),
            ),
            (
                "blueprints",
                (self.blueprints.as_ref()).map_or(Ok(()), BlueprintRules::check),
            ),
            (
                "hiring",
                self.hiring.as_ref().map_or(Ok(()), HiringRules::check),
            ),
            (
                "levels",
                (self.levels.as_ref()).map_or(Ok(()), |all| all.check(self.chains.as_ref())),
            ),
            (
                "supply_orders",
                (self.supply_orders.as_ref()).map_or(Ok(()), |all| {
                    let start = self.crews.start.iter().map(|crew| &crew.name);
                    let levels = self.levels.iter().flat_map(|rules| &rules.names);
                    let hired = self.hiring.iter().flat_map(|rules| &rules.names);
                    all.check(self.chains.as_ref(), start.chain(levels).chain(hired))
                }),
            ),
            ("fighters", self.check_fighters()),
            ("rams", self.check_rams()),
            (
                "splits",
                (self.splits.as_ref()).map_or(Ok(()), |all| all.check(self.chains.is_some())),
            ),
            (
                "trainings",
                (self.trainings.as_ref()).map_or(Ok(()), |all| {
                    all.check(self.chains.as_ref(), self.falls.rough.as_ref())
                }),
            ),
            (
                "lasting",
                self.lasting.as_ref().map_or(Ok(()), LastingRules::check),
            ),
            (
                "menders",
                self.menders.as_ref().map_or(Ok(()), MenderRules::check),
            ),
        ] {
            result.map_err(|why| format!("{name}.json: {why}"))?;
        }
        // Only once the others are fine, because its sums count on their limits.
        let enemies = self.check_enemies();
        enemies.map_err(|why| format!("enemies.json: {why}"))?;
        let lobbers = self.check_lobbers();
        lobbers.map_err(|why| format!("lobbers.json: {why}"))?;
        if let Some(questions) = &self.questions {
            let result = questions.check(self);
            result.map_err(|why| format!("questions.json: {why}"))?;
        }
        if self.hive.is_some() && self.machines.is_some() {
            // Their sites are the same places.
            return Err("hive.json: a region holds machines or the hive, not both".to_owned());
        }
        if let Some(hive) = &self.hive
            && hive.watcher.home_before_fall_seconds >= self.phases.warning_seconds
        {
            return Err("hive.json: the watcher has no time to fly in the warning".to_owned());
        }
        // Last, because it adds up numbers that the check of the falls keeps small.
        if let Some(shapes) = &self.shapes {
            let result = shapes.check(&self.falls, self.last_fall());
            result.map_err(|why| format!("shapes.json: {why}"))?;
        }
        if let Some(lengths) = &self.lengths {
            let result = lengths.check(self);
            result.map_err(|why| format!("lengths.json: {why}"))?;
        }
        if let Some(lasting) = &self.lasting {
            let result = lasting.check_danger(self);
            result.map_err(|why| format!("lasting.json: {why}"))?;
        }
        Ok(())
    }

    fn check_roads(&self) -> Result<(), String> {
        let Some(roads) = &self.roads else {
            return Ok(());
        };
        // Otherwise the straight way over a cliff would be quicker than the road around it.
        if !self.crews.walk_around {
            return Err("roads need walk_around in crews.json to be true".into());
        }
        roads.check()
    }

    fn check_vents(&self) -> Result<(), String> {
        let Some(vents) = &self.salvage.vents else {
            return Ok(());
        };
        // How far out they are only matters if crews go round obstacles and bring home what they find.
        if !self.crews.walk_around {
            return Err("the vents need walk_around in crews.json to be true".into());
        }
        match &self.carry {
            Some(carry) if carry.from_fall <= vents.from_fall => Ok(()),
            _ => Err("the vents need carrying to start by the fall that opens one".into()),
        }
    }

    fn check_trucks(&self) -> Result<(), String> {
        let Some(trucks) = &self.trucks else {
            return Ok(());
        };
        // Off the road a truck gains too little to be worth its price.
        let Some(roads) = &self.roads else {
            return Err("trucks need roads to be on".into());
        };
        if trucks.road_speed_percent < roads.speed_percent {
            return Err("a truck must not be slower on a road than a crew on foot".into());
        }
        trucks.check()
    }
}

impl Rules {
    fn check_guns(&self) -> Result<(), String> {
        let Some(guns) = &self.guns else {
            return Ok(());
        };
        guns.check(
            self.names_with_generators(),
            self.waves.is_some() || self.hive.is_some(),
            self.chains.as_ref(),
        )
    }

    fn check_mortars(&self) -> Result<(), String> {
        let Some(mortars) = &self.mortars else {
            return Ok(());
        };
        let mut others = self.names_with_guns_and_stores();
        if let (Some(others), Some(masts)) = (&mut others, &self.masts) {
            others.extend(masts.masts.iter().map(|kind| kind.building.name.as_str()));
        }
        mortars.check(others, self.waves.is_some(), self.chains.as_ref())
    }

    fn check_masts(&self) -> Result<(), String> {
        let Some(masts) = &self.masts else {
            return Ok(());
        };
        masts.check(self.names_with_guns_and_stores(), self.falls.rough.as_ref())
    }

    /// Every kind of building but the masts and the mortar. `None` while buildings are off.
    fn names_with_guns_and_stores(&self) -> Option<Vec<&str>> {
        let mut names = self.names_with_generators()?;
        let guns = self.guns.iter().flat_map(|all| &all.guns);
        names.extend(guns.map(|kind| kind.building.name.as_str()));
        let stores = self.stores.iter().flat_map(|all| &all.kinds);
        names.extend(stores.map(|kind| kind.building.name.as_str()));
        Some(names)
    }

    /// Every kind of building but the guns, storehouses, masts and the mortar. `None` while
    /// buildings are off.
    fn names_with_generators(&self) -> Option<Vec<&str>> {
        let mut names = self.building_names()?;
        let generators = self.power.iter().flat_map(|all| &all.generators);
        names.extend(generators.map(|kind| kind.building.name.as_str()));
        Some(names)
    }

    /// Every kind of building but the generators, guns, storehouses, masts and the mortar. `None`
    /// while buildings are off.
    pub(crate) fn building_names(&self) -> Option<Vec<&str>> {
        let plain = self.buildings.as_ref()?.kinds.iter();
        let works = self.chains.iter().flat_map(|all| &all.kinds);
        let kinds = plain.chain(works.map(|kind| &kind.building));
        Some(kinds.map(|kind| kind.name.as_str()).collect())
    }

    fn check_fighters(&self) -> Result<(), String> {
        let Some(fighters) = &self.fighters else {
            return Ok(());
        };
        if self.waves.is_none() {
            return Err("waves.json must be on too, or there is nobody to fight".to_owned());
        }
        fighters.check(self.levels.as_ref().map(|_| 1))
    }

    fn check_rams(&self) -> Result<(), String> {
        let Some(rams) = &self.rams else {
            return Ok(());
        };
        let Some(fighters) = &self.fighters else {
            return Err("fighters.json must be on too, because a ram is one".to_owned());
        };
        rams.check(fighters.goes_home_under)
    }

    fn check_enemies(&self) -> Result<(), String> {
        let Some(enemies) = &self.enemies else {
            return Ok(());
        };
        let Some(waves) = &self.waves else {
            return Err("waves.json must be on too, because they come in waves".to_owned());
        };
        enemies.check(waves)
    }

    fn check_lobbers(&self) -> Result<(), String> {
        let Some(lobbers) = &self.lobbers else {
            return Ok(());
        };
        let Some(lobber) = self.enemies.as_ref().and_then(|all| all.lobber.as_ref()) else {
            return Err("the lobber in enemies.json must be on too, or none comes".to_owned());
        };
        // Walls hold it up too, and it must be able to throw from there.
        let ring = self.walls.as_ref().map_or(0, |walls| walls.distance);
        lobbers.check(&lobber.numbers, self.pad.radius.max(ring))
    }

    fn check_loss(&self) -> Result<(), String> {
        let Some(loss) = &self.loss else {
            return Ok(());
        };
        if self.people.is_none() {
            return Err("people.json must be on too".to_owned());
        }
        if self.buildings.is_none() {
            return Err(
                "buildings.json must be on too, for the ground a memorial needs".to_owned(),
            );
        }
        loss.check()
    }
}

/// `T` is an `Option` for a feature that can be switched off.
fn from_file<T: DeserializeOwned>(name: &str, read: &impl Fn(&str) -> String) -> Result<T, String> {
    let named = |why: serde_json::Error| format!("{name}.json: {why}");
    let Strict(mut content) = serde_json::from_str(&read(name)).map_err(named)?;
    let on = content.as_object_mut().and_then(|all| all.remove("on"));
    match on {
        None | Some(Value::Bool(true)) => serde_json::from_value(content).map_err(named),
        Some(Value::Bool(false)) => serde_json::from_value(Value::Null)
            .map_err(|_| format!("{name}.json: the game cannot do without this, so it must be on")),
        Some(_) => Err(format!("{name}.json: on must be true or false")),
    }
}

/// For part of a file that has a switch of its own, like a whole file.
pub(crate) fn if_on<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    from: D,
) -> Result<Option<T>, D::Error> {
    let mut content = Value::deserialize(from)?;
    let on = content.as_object_mut().and_then(|all| all.remove("on"));
    let rules = match on {
        None | Some(Value::Bool(true)) => serde_json::from_value(content),
        Some(Value::Bool(false)) => Ok(None),
        Some(_) => return Err(D::Error::custom("on must be true or false")),
    };
    rules.map_err(D::Error::custom)
}

/// Any JSON in which no name is given twice. `Value` alone would quietly keep the last one.
struct Strict(Value);

impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        from.deserialize_any(StrictVisitor).map(Self)
    }
}

struct StrictVisitor;

impl<'de> Visitor<'de> for StrictVisitor {
    type Value = Value;

    fn expecting(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str("a whole number, true, false, a text, a list or an object")
    }

    fn visit_bool<E>(self, value: bool) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_u64<E>(self, value: u64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_i64<E>(self, value: i64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_str<E>(self, value: &str) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut from: A) -> Result<Value, A::Error> {
        let mut list = Vec::new();
        while let Some(Strict(value)) = from.next_element()? {
            list.push(value);
        }
        Ok(list.into())
    }

    fn visit_map<A: MapAccess<'de>>(self, mut from: A) -> Result<Value, A::Error> {
        let mut object = Map::new();
        while let Some((name, Strict(value))) = from.next_entry::<String, _>()? {
            if object.contains_key(&name) {
                return Err(A::Error::custom(format!("{name} is given twice")));
            }
            object.insert(name, value);
        }
        Ok(object.into())
    }
}

pub(crate) fn in_range<T: PartialOrd + Display>(
    name: &str,
    value: T,
    low: T,
    high: T,
) -> Result<(), String> {
    if value < low || value > high {
        return Err(format!(
            "{name} is {value}, but must be from {low} to {high}"
        ));
    }
    Ok(())
}
