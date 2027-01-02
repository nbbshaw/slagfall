//! Writing a run out and reading it back.
//!
//! A save is two lines of JSON: a [`Header`], and then one [`Section`] for each feature. A
//! section holds the feature's state and the rules the run started with, so tuning the content
//! files never changes a run in progress. The land is not in it, only how to make it again.

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::change_a_number;

use std::fmt;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use slagfall_planet::{Region, RegionPos};

use crate::checksum::Fnv;
use crate::paths::{HomeWays, Ways};
use crate::point::Point;
use crate::sim::on_map;
use crate::weather::Weather;
use crate::{
    Rules, Sim, beacon, blueprints, buildings, carry, chains, charges, clock, crews, falls,
    fetching, fighters, guns, hiring, lasting, lengths, levels, lobbers, loss, machines, masts,
    menders, mines, mortars, opponents, pad, people, power, questions, rams, roads, salvage,
    scouting, settled, shields, stages, stores, supply_orders, trainings, trucks, upgrades, walls,
    waves, weather,
};

const FORMAT: &str = "slagfall-save";

/// Raise this when the header, or something no feature owns, changes shape.
pub(crate) const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Header {
    format: String,
    version: u32,
    /// The build of the game that made it, for a log.
    build: String,
    /// Of the second line, as 16 hexadecimal digits. It catches damage, not deliberate edits.
    checksum: String,
}

/// What no feature owns.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Core {
    pub(crate) seed: u64,
    pub(crate) land: Land,
    /// Tells whether the land that is made again is still the same.
    pub(crate) region_checksum: u64,
}

impl Core {
    /// Makes the land again.
    pub(crate) fn region(&self) -> Result<Region, LoadError> {
        let region = self.land.region(self.seed);
        if self.region_checksum == region.checksum() {
            Ok(region)
        } else {
            let why = "this version makes different land for the run".into();
            Err(LoadError::OtherVersion(why))
        }
    }
}

/// How the land of a run is made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Land {
    #[default]
    Flat,
    /// From the seed of the run.
    Generated,
}

impl Land {
    pub fn region(self, seed: u64) -> Region {
        match self {
            Self::Flat => Region::flat(),
            Self::Generated => Region::generate(seed, RegionPos { x: 0, y: 0 }),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Section<R, S> {
    /// Each feature has its own, so that two features can change at the same time.
    version: u32,
    rules: R,
    state: S,
}

/// Why a save could not be opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    /// Nothing is wrong with it, but this version of the game cannot go on with it.
    OtherVersion(String),
    /// It was cut short, damaged or edited into something impossible.
    Damaged(String),
}

impl LoadError {
    /// Adds to a log which build made the save.
    pub(crate) fn naming_build(self, build: &str) -> Self {
        match self {
            Self::OtherVersion(why) => {
                Self::OtherVersion(format!("{why}. The save is from build {build}"))
            }
            damaged @ Self::Damaged(_) => damaged,
        }
    }
}

/// For a log. The player gets plainer words from the interface.
impl fmt::Display for LoadError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (Self::OtherVersion(why) | Self::Damaged(why)) = self;
        out.write_str(why)
    }
}

impl Sim {
    /// The whole run as text. Loading it gives a run that goes on exactly as this one would.
    /// Any time between two calls is a good time to save.
    ///
    /// `build` names the build of the game, for a log. `land` must be what the run was started on.
    pub fn save(&self, build: &str, land: Land) -> String {
        // Naming every field makes a new one fail to compile until it is saved.
        let Self {
            rules,
            region: _,
            ways: _,
            ram_ways: _,
            to_scout: _,
            home_ways: _,
            region_checksum,
            seed,
            clock,
            pad,
            shields,
            crews,
            shelter_alone,
            zones,
            salvage,
            scouting,
            stages,
            buildings,
            machines,
            people,
            upgrades,
            fetching,
            beacon,
            hive,
            walls,
            weather: weather_state,
            chains,
            questions,
            power,
            roads,
            trucks,
            charges,
            loss,
            waves,
            loads,
            hiring,
            levels,
            supply_orders: supply_state,
            guns,
            fighters: fighters_state,
            rams: rams_state,
            mortars: mortars_state,
            trainings: trainings_state,
            lobbers: lobbers_state,
            lasting: lasting_state,
            masts,
            menders: menders_state,
            mines,
            events: _,
        } = self;
        let mut out = Map::new();
        let core = Core {
            seed: *seed,
            land,
            region_checksum: *region_checksum,
        };
        write(&mut out, "core", VERSION, &(), &core);
        write(&mut out, "clock", clock::VERSION, &rules.phases, clock);
        write(&mut out, "pad", pad::VERSION, &rules.pad, pad);
        write(
            &mut out,
            "shields",
            shields::VERSION,
            &rules.shields,
            shields,
        );
        write(&mut out, "crews", crews::VERSION, &rules.crews, crews);
        if shelter_alone.is_some() {
            write(&mut out, "shelter_alone", VERSION, &(), shelter_alone);
        }
        write(&mut out, "falls", falls::VERSION, &rules.falls, zones);
        write(
            &mut out,
            "salvage",
            salvage::VERSION,
            &rules.salvage,
            salvage,
        );
        if let Some(state) = scouting {
            write(
                &mut out,
                "scouting",
                scouting::VERSION,
                &rules.scouting,
                state,
            );
        }
        if let Some(state) = stages {
            write(&mut out, "stages", stages::VERSION, &rules.stages, state);
        }
        if buildings.is_some() {
            write(
                &mut out,
                "buildings",
                buildings::VERSION,
                &rules.buildings,
                buildings,
            );
        }
        if let Some(state) = machines {
            write(
                &mut out,
                "machines",
                machines::VERSION,
                &rules.machines,
                state,
            );
        }
        if let Some(state) = people {
            write(&mut out, "people", people::VERSION, &rules.people, state);
        }
        if let Some(state) = upgrades {
            write(
                &mut out,
                "upgrades",
                upgrades::VERSION,
                &rules.upgrades,
                state,
            );
        }
        if let Some(state) = fetching {
            write(
                &mut out,
                "fetching",
                fetching::VERSION,
                &rules.fetching,
                state,
            );
        }
        if let Some(beacon) = beacon {
            write(&mut out, "beacon", beacon::VERSION, &rules.beacon, beacon);
        }
        if let Some(walls) = walls {
            write(&mut out, "walls", walls::VERSION, &rules.walls, walls);
        }
        if questions.is_some() {
            write(
                &mut out,
                "questions",
                questions::VERSION,
                &rules.questions,
                questions,
            );
        }
        if let Some(state) = hive {
            write(&mut out, "hive", opponents::VERSION, &rules.hive, state);
        }
        if let Some(state) = waves {
            write(&mut out, "waves", waves::VERSION, &rules.waves, state);
        }
        if let Some(state) = guns {
            write(&mut out, "guns", guns::VERSION, &rules.guns, state);
        }
        if let Some(state) = masts {
            write(&mut out, "masts", masts::VERSION, &rules.masts, state);
        }
        if let Some(state) = mines {
            write(&mut out, "mines", mines::VERSION, &rules.mines, state);
        }
        if let Some(rules) = &rules.weather {
            write(&mut out, "weather", weather::VERSION, rules, weather_state);
        }
        if let Some(state) = chains {
            write(&mut out, "chains", chains::VERSION, &rules.chains, state);
        }
        if let Some(state) = power {
            write(&mut out, "power", power::VERSION, &rules.power, state);
        }
        if let Some(state) = roads {
            write(&mut out, "roads", roads::VERSION, &rules.roads, state);
        }
        if let Some(state) = trucks {
            write(&mut out, "trucks", trucks::VERSION, &rules.trucks, state);
        }
        if let Some(state) = loads {
            write(&mut out, "carry", carry::VERSION, &rules.carry, state);
        }
        // Only the rules: a settled region has no part in the run that won it.
        if let Some(rules) = &rules.settled {
            write(&mut out, "settled", settled::VERSION, rules, &());
        }
        if let Some(shapes) = &rules.shapes {
            write(&mut out, "shapes", falls::VERSION, shapes, &());
        }
        if let Some(state) = charges {
            write(&mut out, "charges", charges::VERSION, &rules.charges, state);
        }
        if let Some(rules) = &rules.splits {
            write(&mut out, "splits", chains::SPLITS_VERSION, rules, &());
        }
        if let Some(rules) = &rules.blueprints {
            write(&mut out, "blueprints", blueprints::VERSION, rules, &());
        }
        if let Some(state) = loss {
            write(&mut out, "loss", loss::VERSION, &rules.loss, state);
        }
        if let Some(state) = hiring {
            write(&mut out, "hiring", hiring::VERSION, &rules.hiring, state);
        }
        if let Some(state) = levels {
            write(&mut out, "levels", levels::VERSION, &rules.levels, state);
        }
        if let Some(state) = supply_state {
            let rules = &rules.supply_orders;
            write(
                &mut out,
                "supply_orders",
                supply_orders::VERSION,
                rules,
                state,
            );
        }
        if let Some(state) = fighters_state {
            let rules = &rules.fighters;
            write(&mut out, "fighters", fighters::VERSION, rules, state);
        }
        if let Some(state) = rams_state {
            write(&mut out, "rams", rams::VERSION, &rules.rams, state);
        }
        if let Some(state) = mortars_state {
            write(&mut out, "mortars", mortars::VERSION, &rules.mortars, state);
        }
        if let Some(state) = trainings_state {
            let rules = &rules.trainings;
            write(&mut out, "trainings", trainings::VERSION, rules, state);
        }
        if let Some(state) = lobbers_state {
            write(&mut out, "lobbers", lobbers::VERSION, &rules.lobbers, state);
        }
        if let Some(kinds) = &rules.enemies {
            write(&mut out, "enemies", waves::KINDS_VERSION, kinds, &());
        }
        if let Some(state) = lasting_state {
            let rules = &rules.lasting;
            write(&mut out, "lasting", lasting::VERSION, rules, state);
        }
        if let Some(state) = menders_state {
            let rules = &rules.menders;
            write(&mut out, "menders", menders::VERSION, rules, state);
        }
        if let Some(lengths) = &rules.lengths {
            write(&mut out, "lengths", lengths::VERSION, lengths, &());
        }
        // Only the rules: the goods are in the chains.
        if let Some(rules) = &rules.stores {
            write(&mut out, "stores", stores::VERSION, rules, &());
        }
        with_header(FORMAT, VERSION, &Value::Object(out).to_string(), build)
    }

    /// Reads a run back, and makes the land it was played on again. The run keeps the rules it
    /// started with, which may not be the ones that ship with this build.
    pub fn load(text: &str) -> Result<(Self, Land), LoadError> {
        let (build, saved) = sections(FORMAT, VERSION, text)?;
        Self::from_sections(saved).map_err(|why| why.naming_build(&build))
    }

    fn from_sections(mut saved: Map<String, Value>) -> Result<(Self, Land), LoadError> {
        let ((), core) = read::<_, Core>(&mut saved, "core", VERSION)?;
        let (phases, clock) = read(&mut saved, "clock", clock::VERSION)?;
        let (pad_rules, pad) = read(&mut saved, "pad", pad::VERSION)?;
        let (shield_rules, shields) = read(&mut saved, "shields", shields::VERSION)?;
        let (crew_rules, crews) = read(&mut saved, "crews", crews::VERSION)?;
        let shelter_alone = read_if_there::<(), _>(&mut saved, "shelter_alone", VERSION)?;
        let (fall_rules, zones) = read(&mut saved, "falls", falls::VERSION)?;
        let (salvage_rules, salvage) = read(&mut saved, "salvage", salvage::VERSION)?;
        let (scouting_rules, scouting) =
            read_if_there(&mut saved, "scouting", scouting::VERSION)?.unzip();
        let (stage_rules, stages) = read_if_there(&mut saved, "stages", stages::VERSION)?.unzip();
        let (building_rules, buildings) = if saved.contains_key("buildings") {
            read(&mut saved, "buildings", buildings::VERSION)?
        } else {
            (None, None)
        };
        let (machine_rules, machines) =
            read_if_there(&mut saved, "machines", machines::VERSION)?.unzip();
        let (people_rules, people) = read_if_there(&mut saved, "people", people::VERSION)?.unzip();
        let (upgrade_rules, upgrades) =
            read_if_there(&mut saved, "upgrades", upgrades::VERSION)?.unzip();
        let (fetching_rules, fetching) =
            read_if_there(&mut saved, "fetching", fetching::VERSION)?.unzip();
        let (beacon_rules, beacon) = read_if_there(&mut saved, "beacon", beacon::VERSION)?.unzip();
        let (wall_rules, walls) = read_if_there(&mut saved, "walls", walls::VERSION)?.unzip();
        let (question_rules, questions) = if saved.contains_key("questions") {
            read(&mut saved, "questions", questions::VERSION)?
        } else {
            (None, None)
        };
        let (hive_rules, hive) = read_if_there(&mut saved, "hive", opponents::VERSION)?.unzip();
        let (weather_rules, weather) = if saved.contains_key("weather") {
            let (rules, weather) = read(&mut saved, "weather", weather::VERSION)?;
            (Some(rules), weather)
        } else {
            (None, Weather::default())
        };
        let (loss_rules, loss) = read_if_there(&mut saved, "loss", loss::VERSION)?.unzip();
        let (chain_rules, chains) = read_if_there(&mut saved, "chains", chains::VERSION)?.unzip();
        let (power_rules, power) = read_if_there(&mut saved, "power", power::VERSION)?.unzip();
        let (road_rules, roads) = read_if_there(&mut saved, "roads", roads::VERSION)?.unzip();
        let (truck_rules, trucks) = read_if_there(&mut saved, "trucks", trucks::VERSION)?.unzip();
        let (carry_rules, loads) = read_if_there(&mut saved, "carry", carry::VERSION)?.unzip();
        let (settled_rules, _) =
            read_if_there::<_, ()>(&mut saved, "settled", settled::VERSION)?.unzip();
        let shapes =
            read_if_there::<_, ()>(&mut saved, "shapes", falls::VERSION)?.map(|(rules, ())| rules);
        let (charge_rules, charges) =
            read_if_there(&mut saved, "charges", charges::VERSION)?.unzip();
        let lengths = read_if_there::<_, ()>(&mut saved, "lengths", lengths::VERSION)?
            .map(|(rules, ())| rules);
        let (wave_rules, waves) = read_if_there(&mut saved, "waves", waves::VERSION)?.unzip();
        let (gun_rules, guns) = read_if_there(&mut saved, "guns", guns::VERSION)?.unzip();
        let (split_rules, _) =
            read_if_there::<_, ()>(&mut saved, "splits", chains::SPLITS_VERSION)?.unzip();
        let (mast_rules, masts) = read_if_there(&mut saved, "masts", masts::VERSION)?.unzip();
        let (mine_rules, mines) = read_if_there(&mut saved, "mines", mines::VERSION)?.unzip();
        let (blueprint_rules, _) =
            read_if_there::<_, ()>(&mut saved, "blueprints", blueprints::VERSION)?.unzip();
        let (hiring_rules, hiring) = read_if_there(&mut saved, "hiring", hiring::VERSION)?.unzip();
        let (kinds, _) =
            read_if_there::<_, ()>(&mut saved, "enemies", waves::KINDS_VERSION)?.unzip();
        let (store_rules, _) =
            read_if_there::<_, ()>(&mut saved, "stores", stores::VERSION)?.unzip();
        let (level_rules, levels) = read_if_there(&mut saved, "levels", levels::VERSION)?.unzip();
        let (supply_rules, supply_orders) =
            read_if_there(&mut saved, "supply_orders", supply_orders::VERSION)?.unzip();
        let (fighter_rules, fighters) =
            read_if_there(&mut saved, "fighters", fighters::VERSION)?.unzip();
        let (ram_rules, rams) = read_if_there(&mut saved, "rams", rams::VERSION)?.unzip();
        let (mortar_rules, mortars) =
            read_if_there(&mut saved, "mortars", mortars::VERSION)?.unzip();
        let (training_rules, trainings) =
            read_if_there(&mut saved, "trainings", trainings::VERSION)?.unzip();
        let (lobber_rules, lobbers) =
            read_if_there(&mut saved, "lobbers", lobbers::VERSION)?.unzip();
        let (lasting_rules, lasting) =
            read_if_there(&mut saved, "lasting", lasting::VERSION)?.unzip();
        let (mender_rules, menders) =
            read_if_there(&mut saved, "menders", menders::VERSION)?.unzip();
        nothing_left(&saved)?;
        let region = core.region()?;
        let mut sim = Self {
            ways: None,
            ram_ways: None,
            to_scout: Vec::new(),
            home_ways: None,
            rules: Rules {
                phases,
                falls: fall_rules,
                pad: pad_rules,
                shields: shield_rules,
                crews: crew_rules,
                salvage: salvage_rules,
                scouting: scouting_rules,
                stages: stage_rules,
                buildings: building_rules,
                machines: machine_rules,
                people: people_rules,
                upgrades: upgrade_rules,
                fetching: fetching_rules,
                beacon: beacon_rules,
                hive: hive_rules,
                walls: wall_rules,
                weather: weather_rules,
                chains: chain_rules,
                questions: question_rules,
                power: power_rules,
                roads: road_rules,
                trucks: truck_rules,
                carry: carry_rules,
                settled: settled_rules,
                charges: charge_rules,
                loss: loss_rules,
                waves: wave_rules,
                guns: gun_rules,
                shapes,
                blueprints: blueprint_rules,
                hiring: hiring_rules,
                levels: level_rules,
                supply_orders: supply_rules,
                lengths,
                stores: store_rules,
                fighters: fighter_rules,
                rams: ram_rules,
                mortars: mortar_rules,
                splits: split_rules,
                trainings: training_rules,
                enemies: kinds,
                lobbers: lobber_rules,
                lasting: lasting_rules,
                masts: mast_rules,
                menders: mender_rules,
                mines: mine_rules,
            },
            region,
            region_checksum: core.region_checksum,
            seed: core.seed,
            clock,
            pad,
            shields,
            crews,
            shelter_alone: shelter_alone.map(|((), on)| on),
            zones,
            salvage,
            scouting,
            stages,
            buildings,
            machines,
            people,
            upgrades,
            fetching,
            beacon,
            hive,
            walls,
            weather,
            chains,
            questions,
            power,
            roads,
            trucks,
            charges,
            loss,
            waves,
            loads,
            hiring,
            levels,
            supply_orders,
            guns,
            fighters,
            rams,
            mortars,
            trainings,
            lobbers,
            lasting,
            masts,
            menders,
            mines,
            events: Vec::new(),
        };
        sim.check_saved().map_err(LoadError::Damaged)?;
        sim.ways = Ways::for_rules(&sim.rules, &sim.region);
        sim.find_ram_ways();
        let ways = sim.ways.as_ref();
        sim.home_ways = ways.map(|ways| HomeWays::new(ways, sim.pad.at));
        let home = sim.home_ways.as_ref().map(HomeWays::on_foot);
        sim.to_scout = scouting::ground_to_scout(home);
        sim.find_ways_home();
        sim.check_saved_vents().map_err(LoadError::Damaged)?;
        sim.find_saved_routes().map_err(LoadError::Damaged)?;
        sim.find_saved_drives().map_err(LoadError::Damaged)?;
        sim.find_wave_routes();
        sim.check_saved_waves().map_err(LoadError::Damaged)?;
        sim.check_saved_lobbers().map_err(LoadError::Damaged)?;
        Ok((sim, core.land))
    }

    /// Refuses any state that the rest of the code could not go on from. Working out a checksum
    /// again is easy, so an edited save must not be able to cause a crash.
    fn check_saved(&self) -> Result<(), String> {
        // The rules come first, because the other checks count on them.
        self.rules.check()?;
        self.check_saved_length()?;
        self.check_saved_held_steps()?;
        self.check_saved_clock()?;
        self.check_saved_pad()?;
        self.check_saved_shields()?;
        self.check_saved_salvage()?;
        self.check_saved_falls()?;
        // Before anything that asks what has been seen.
        self.check_saved_scouting()?;
        self.check_saved_buildings()?;
        self.check_saved_chains()?;
        self.check_saved_machines()?;
        self.check_saved_questions()?;
        self.check_saved_power()?;
        self.check_saved_roads()?;
        self.check_saved_trucks()?;
        self.check_saved_guns()?;
        self.check_saved_mortars()?;
        self.check_saved_masts()?;
        // Before all that counts crews or people.
        self.check_saved_supply_orders()?;
        self.check_saved_charges()?;
        self.check_saved_loads()?;
        self.check_saved_crews()?;
        self.check_saved_mines()?;
        self.check_saved_people()?;
        self.check_saved_upgrades()?;
        self.check_saved_fetching()?;
        self.check_saved_beacon()?;
        self.check_saved_hive()?;
        self.check_saved_stages()?;
        self.check_saved_walls()?;
        self.check_saved_weather()?;
        self.check_saved_loss()?;
        self.check_saved_hiring()?;
        self.check_saved_levels()?;
        self.check_saved_rams()?;
        self.check_saved_fighters()?;
        self.check_saved_trainings()?;
        self.check_saved_lasting()?;
        self.check_saved_menders()
    }
}

pub(crate) fn ensure(fine: bool, what: &str) -> Result<(), String> {
    if fine {
        Ok(())
    } else {
        Err(format!("the save makes no sense: {what}"))
    }
}

pub(crate) fn is_on_map(at: Point) -> bool {
    on_map(at.x, at.y).is_ok()
}

pub(crate) fn write(
    out: &mut Map<String, Value>,
    name: &str,
    version: u32,
    rules: &impl Serialize,
    state: &impl Serialize,
) {
    let section = Section {
        version,
        rules,
        state,
    };
    let section = serde_json::to_value(section).expect("simulation state always serialises");
    out.insert(name.to_owned(), section);
}

pub(crate) fn read<R: DeserializeOwned, S: DeserializeOwned>(
    saved: &mut Map<String, Value>,
    name: &str,
    version: u32,
) -> Result<(R, S), LoadError> {
    // The checksum is right, so a section that is not there never was.
    let section = saved
        .remove(name)
        .ok_or_else(|| LoadError::OtherVersion(format!("the save is from before {name}")))?;
    let found = section["version"].as_u64();
    if found.is_some_and(|found| found != u64::from(version)) {
        let why = format!("{name} has another version than {version}");
        return Err(LoadError::OtherVersion(why));
    }
    let section: Section<R, S> = serde_json::from_value(section)
        .map_err(|why| LoadError::Damaged(format!("{name}: {why}")))?;
    Ok((section.rules, section.state))
}

/// For a feature that can be off. Then it has no section.
pub(crate) fn read_if_there<R: DeserializeOwned, S: DeserializeOwned>(
    saved: &mut Map<String, Value>,
    name: &str,
    version: u32,
) -> Result<Option<(R, S)>, LoadError> {
    if !saved.contains_key(name) {
        return Ok(None);
    }
    read(saved, name, version).map(Some)
}

/// Once every section that this version knows has been read.
pub(crate) fn nothing_left(saved: &Map<String, Value>) -> Result<(), LoadError> {
    match saved.keys().next() {
        None => Ok(()),
        Some(name) => {
            let why = format!("this version does not know {name}");
            Err(LoadError::OtherVersion(why))
        }
    }
}

/// The version of the feature whose rules are in this content file.
pub(crate) fn version_of(file: &str) -> u32 {
    match file {
        "phases" => clock::VERSION,
        "falls" => falls::VERSION,
        "pad" => pad::VERSION,
        "shields" => shields::VERSION,
        "crews" => crews::VERSION,
        "salvage" => salvage::VERSION,
        "scouting" => scouting::VERSION,
        "stages" => stages::VERSION,
        "buildings" => buildings::VERSION,
        "machines" => machines::VERSION,
        "people" => people::VERSION,
        "fetching" => fetching::VERSION,
        "beacon" => beacon::VERSION,
        "hive" => opponents::VERSION,
        "weather" => weather::VERSION,
        "chains" => chains::VERSION,
        "questions" => questions::VERSION,
        "power" => power::VERSION,
        "roads" => roads::VERSION,
        "settled" => settled::VERSION,
        "trucks" => trucks::VERSION,
        "carry" => carry::VERSION,
        "upgrades" => upgrades::VERSION,
        "walls" => walls::VERSION,
        "loss" => loss::VERSION,
        "hiring" => hiring::VERSION,
        "levels" => levels::VERSION,
        "supply_orders" => supply_orders::VERSION,
        "waves" => waves::VERSION,
        "guns" => guns::VERSION,
        "masts" => masts::VERSION,
        "shapes" => falls::VERSION,
        "charges" => charges::VERSION,
        "blueprints" => blueprints::VERSION,
        "lengths" => lengths::VERSION,
        "stores" => stores::VERSION,
        "fighters" => fighters::VERSION,
        "rams" => rams::VERSION,
        "mortars" => mortars::VERSION,
        "splits" => chains::SPLITS_VERSION,
        "trainings" => trainings::VERSION,
        "enemies" => waves::KINDS_VERSION,
        "lobbers" => lobbers::VERSION,
        "lasting" => lasting::VERSION,
        "menders" => menders::VERSION,
        "mines" => mines::VERSION,
        _ => panic!("{file} needs a version here"),
    }
}

/// Checks everything outside the sections, and gives them with the build that made the save.
pub(crate) fn sections(
    format: &str,
    version: u32,
    text: &str,
) -> Result<(String, Map<String, Value>), LoadError> {
    let damaged = |why: &str| LoadError::Damaged(why.to_owned());
    let (header, body) = text
        .split_once('\n')
        .ok_or_else(|| damaged("the save is cut short"))?;
    let header: Header = serde_json::from_str(header).map_err(|why| damaged(&why.to_string()))?;
    if header.format != format {
        return Err(damaged("this is not a save"));
    }
    if header.checksum != checksum(body) {
        return Err(damaged("the save does not match its checksum"));
    }
    if header.version != version {
        let why = format!("the save as a whole has another version than {version}");
        return Err(LoadError::OtherVersion(why));
    }
    let saved = serde_json::from_str(body).map_err(|why| damaged(&why.to_string()))?;
    Ok((header.build, saved))
}

pub(crate) fn with_header(format: &str, version: u32, body: &str, build: &str) -> String {
    let header = Header {
        format: format.into(),
        version,
        build: build.into(),
        checksum: checksum(body),
    };
    let header = serde_json::to_string(&header).expect("a header always serialises");
    format!("{header}\n{body}")
}

fn checksum(text: &str) -> String {
    let mut hash = Fnv::new();
    hash.add_bytes(text.as_bytes());
    format!("{:016x}", hash.finish())
}
