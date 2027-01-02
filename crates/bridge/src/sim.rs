//! `SlagfallSim`, the class through which the game plays the simulation. `FORMATS.md` in
//! `crates/sim` describes every message.

use std::path::PathBuf;

use godot::classes::{FileAccess, ProjectSettings};
use godot::prelude::*;
use serde_json::{Map, Number, Value};
use slagfall_planet::{GENERATOR_VERSION, REGION_SIZE, Region};
use slagfall_sim::{Carried, Event, Land, LoadError, Rules, STEPS_PER_SECOND, Sim, platform_check};

use crate::progress::SlagfallProgress;
use crate::save_file;
use crate::to_godot::{to_dictionaries, to_dictionary};

/// The commit this was built from, which `builds/build_library.py` gives.
pub(crate) const BUILD: &str = match option_env!("SLAGFALL_BUILD") {
    Some(commit) => commit,
    None => "local",
};

/// Reads the rules that ship with the game.
pub(crate) fn read_rules() -> Result<Rules, String> {
    Rules::from_files(|name| {
        FileAccess::get_file_as_string(&format!("res://data/{name}.json")).to_string()
    })
}

#[derive(GodotClass)]
#[class(init, base = RefCounted)]
pub(crate) struct SlagfallSim {
    sim: Option<Sim>,
    /// What the run is played on, so that a save can say it.
    land: Land,
}

impl SlagfallSim {
    pub(crate) fn sim(&self) -> Option<&Sim> {
        self.sim.as_ref()
    }

    /// `carry` gives what the run has from earlier ones.
    fn start_on(
        &mut self,
        seed: i64,
        land: Land,
        carry: impl Fn(&Rules) -> Result<Carried, String>,
    ) -> GString {
        let seed = seed.cast_unsigned();
        let started = read_rules().and_then(|rules| {
            let carried = carry(&rules)?;
            Sim::start_with(seed, rules, land.region(seed), carried)
        });
        match started {
            Ok(sim) => {
                self.sim = Some(sim);
                self.land = land;
                GString::new()
            }
            Err(why) => {
                self.sim = None;
                GString::from(&why)
            }
        }
    }
}

#[godot_api]
impl SlagfallSim {
    /// Starts a new run on flat land. Returns an empty text, or what went wrong.
    #[func]
    fn start(&mut self, seed: i64) -> GString {
        self.start_on(seed, Land::Flat, |_| Ok(Carried::default()))
    }

    /// The same as `start`, but on land made from the seed.
    #[func]
    fn start_on_land(&mut self, seed: i64) -> GString {
        self.start_on(seed, Land::Generated, |_| Ok(Carried::default()))
    }

    /// The same as `start`, with the upgrades the player has kept and the danger they chose.
    #[func]
    fn start_with(&mut self, seed: i64, progress: Gd<SlagfallProgress>, danger: u32) -> GString {
        let progress = progress.bind();
        self.start_on(seed, Land::Flat, |rules| progress.carry(rules, danger))
    }

    /// The same, but on land made from the seed.
    #[func]
    fn start_on_land_with(
        &mut self,
        seed: i64,
        progress: Gd<SlagfallProgress>,
        danger: u32,
    ) -> GString {
        let progress = progress.bind();
        self.start_on(seed, Land::Generated, |rules| progress.carry(rules, danger))
    }

    /// How long a run on this seed is, for the player to see before the start: `kind` and
    /// `falls`. Empty while every run is as long as the others.
    #[func]
    fn run_length(&self, seed: i64) -> VarDictionary {
        let length = match read_rules() {
            Ok(rules) => rules.run_length(seed.cast_unsigned()),
            Err(why) => {
                godot_error!("{why}");
                None
            }
        };
        length.map_or_else(VarDictionary::new, |length| to_dictionary(&length))
    }

    /// The land of this run, which never changes. `crates/sim/FORMATS.md` lists its fields.
    #[func]
    fn region(&self) -> VarDictionary {
        self.sim
            .as_ref()
            .map_or_else(VarDictionary::new, |sim| land(sim.region(), self.land))
    }

    /// One byte for each tile, 1 once the player has seen it, in the order of the lists in
    /// `region`. It changes only when `seen_tiles` in the snapshot does.
    #[func]
    fn seen(&self) -> PackedByteArray {
        let seen = self.sim.as_ref().map(Sim::seen);
        PackedByteArray::from(seen.unwrap_or_default())
    }

    /// The same for what the player sees right now: 1 near a crew that stands, the pad or a
    /// building, on ground that has been seen. Changes only when `view_number` does.
    #[func]
    fn in_view(&self) -> PackedByteArray {
        let in_view = self.sim.as_ref().map(Sim::in_view);
        PackedByteArray::from(in_view.unwrap_or_default())
    }

    /// Keeps the run in one file, such as `user://run.save`. Returns an empty text, or what went
    /// wrong. Works at any time, and a write that is cut off never loses the save before it.
    #[func]
    fn save_run(&self, path: GString) -> GString {
        let Some(sim) = &self.sim else {
            return GString::from("nothing is running");
        };
        problem(save_file::write(
            &on_disk(&path),
            &sim.save(BUILD, self.land),
        ))
    }

    /// Goes on with the run in that file, from the step where it was saved. Returns an empty text,
    /// or `no_save`, `other_version` or `damaged`, and then leaves the current run alone.
    #[func]
    fn load_run(&mut self, path: GString) -> GString {
        // Each new build may try a new rule, so for now a run does not outlive the rules of the
        // game. That ends with the first build that has more than one region.
        let load = |text: &str| {
            let (sim, land) = Sim::load(text)?;
            match read_rules() {
                Ok(rules) if sim.plays_by(&rules) => Ok((sim, land)),
                _ => Err(LoadError::OtherVersion("the rules have changed".into())),
            }
        };
        let reason = match save_file::read(&on_disk(&path), load) {
            Some(Ok((sim, land))) => {
                self.sim = Some(sim);
                self.land = land;
                ""
            }
            Some(Err(why)) => {
                godot_warn!("{path} was not loaded: {why}");
                match why {
                    LoadError::OtherVersion(_) => "other_version",
                    LoadError::Damaged(_) => "damaged",
                }
            }
            None => "no_save",
        };
        GString::from(reason)
    }

    /// Removes the file, for when its run is over. Returns an empty text, or what went wrong.
    #[func]
    fn remove_run(&self, path: GString) -> GString {
        problem(save_file::remove(&on_disk(&path)))
    }

    /// Carries out one player action at once and returns what it caused. Takes typed dictionaries
    /// too, because Godot would stop the game over one that did not match.
    #[func]
    fn send(&mut self, command: AnyDictionary) -> Array<VarDictionary> {
        let text = to_json(&command).to_string();
        self.sim
            .as_mut()
            .map_or_else(Array::new, |sim| to_dictionaries(&sim.command_json(&text)))
    }

    /// Moves time on and returns everything that happened, oldest first.
    #[func]
    fn advance(&mut self, steps: u32) -> Array<VarDictionary> {
        let Some(sim) = &mut self.sim else {
            return Array::new();
        };
        let events: Vec<Event> = (0..steps).flat_map(|_| sim.advance()).collect();
        to_dictionaries(&events)
    }

    #[func]
    fn step(&self) -> u32 {
        self.sim.as_ref().map_or(0, Sim::step)
    }

    #[func]
    fn steps_per_second(&self) -> u32 {
        STEPS_PER_SECOND
    }

    #[func]
    fn snapshot(&self) -> VarDictionary {
        self.sim
            .as_ref()
            .map_or_else(VarDictionary::new, |sim| to_dictionary(&sim.snapshot()))
    }

    /// Where a building of this kind would go, and whether it would be allowed. Changes nothing.
    /// Empty if there is no such kind.
    #[func]
    fn building_spot(&self, kind: GString, x: i32, y: i32) -> VarDictionary {
        self.sim
            .as_ref()
            .and_then(|sim| sim.building_spot(&kind.to_string(), x, y))
            .map_or_else(VarDictionary::new, |spot| to_dictionary(&spot))
    }

    /// Where a gun that stands already would go if it were moved here, and whether that would be
    /// allowed. Changes nothing. Empty if this building cannot be moved.
    #[func]
    fn move_spot(&self, building: u32, x: i32, y: i32) -> VarDictionary {
        self.sim
            .as_ref()
            .and_then(|sim| sim.move_spot(building, x, y))
            .map_or_else(VarDictionary::new, |spot| to_dictionary(&spot))
    }

    /// Where a memorial would go, and whether it would be allowed. Changes nothing. Empty while loss
    /// is off.
    #[func]
    fn memorial_spot(&self, x: i32, y: i32) -> VarDictionary {
        self.sim
            .as_ref()
            .and_then(|sim| sim.memorial_spot(x, y))
            .map_or_else(VarDictionary::new, |spot| to_dictionary(&spot))
    }

    /// What placing the beacon here now would do, for a preview. Changes nothing. Empty while
    /// beacons are off.
    #[func]
    fn beacon_spot(&self, x: i32, y: i32) -> VarDictionary {
        self.sim
            .as_ref()
            .and_then(|sim| sim.beacon_spot(x, y))
            .map_or_else(VarDictionary::new, |spot| to_dictionary(&spot))
    }

    /// Where a belt would go, what it would cost, and whether it would be allowed. `to` is a
    /// building, or `null` for the landing pad, and `bend` is a `Vector2i` or `null`. Changes
    /// nothing. Empty while there are no belts, or if `to` or `bend` is anything else.
    #[func]
    fn belt_route(&self, from: u32, to: Variant, bend: Variant) -> VarDictionary {
        let (Some(sim), Some((to, bend))) = (&self.sim, belt_end(&to, &bend)) else {
            return VarDictionary::new();
        };
        sim.belt_route(from, to, bend)
            .map_or_else(VarDictionary::new, |route| to_dictionary(&route))
    }

    /// The same for a belt that leaves another one at its tile nearest to `at`. Empty while belts
    /// cannot split.
    #[func]
    fn split_route(&self, belt: u32, at: Vector2i, to: Variant, bend: Variant) -> VarDictionary {
        let (Some(sim), Some((to, bend))) = (&self.sim, belt_end(&to, &bend)) else {
            return VarDictionary::new();
        };
        sim.split_route(belt, (at.x, at.y), to, bend)
            .map_or_else(VarDictionary::new, |route| to_dictionary(&route))
    }

    /// Everything that a belt from this building could go to: the ids of buildings, and `null`
    /// for the landing pad.
    #[func]
    fn belt_ends(&self, from: u32) -> VarArray {
        let ends = self.sim.iter().flat_map(|sim| sim.belt_ends(from));
        ends.map(|end| end.map_or_else(Variant::nil, |id| id.to_variant()))
            .collect()
    }

    /// Where the parts of a blueprint would go here, what they would cost together, and whether it
    /// would be allowed. Changes nothing. Empty while blueprints are off, or if this is not one.
    #[func]
    fn blueprint_spot(&self, blueprint: AnyDictionary, x: i32, y: i32) -> VarDictionary {
        let blueprint = serde_json::from_value(to_json(&blueprint)).ok();
        self.sim
            .as_ref()
            .zip(blueprint)
            .and_then(|(sim, blueprint)| sim.blueprint_spot(&blueprint, x, y))
            .map_or_else(VarDictionary::new, |spot| to_dictionary(&spot))
    }

    /// The blueprint of these buildings and the belts between them, to place again elsewhere.
    /// Empty while blueprints are off, or if a building does not exist or there are too many.
    #[func]
    fn blueprint_of(&self, buildings: PackedInt64Array) -> VarDictionary {
        let ids = buildings.as_slice().iter().map(|&id| u32::try_from(id));
        let ids: Option<Vec<u32>> = ids.collect::<Result<_, _>>().ok();
        self.sim
            .as_ref()
            .zip(ids)
            .and_then(|(sim, ids)| sim.blueprint_of(&ids))
            .map_or_else(VarDictionary::new, |blueprint| to_dictionary(&blueprint))
    }

    /// The road that `lay_road` would lay from one place to the other, its price, and whether it
    /// would be allowed. `bend` is the `Vector2i` it goes through, or `null`. Changes nothing.
    /// Empty while roads are off, and for a `bend` that is anything else.
    #[func]
    fn road_plan(&self, x: i32, y: i32, to_x: i32, to_y: i32, bend: Variant) -> VarDictionary {
        let bend = if bend.is_nil() {
            None
        } else if let Ok(bend) = bend.try_to::<Vector2i>() {
            Some((bend.x, bend.y))
        } else {
            return VarDictionary::new();
        };
        self.sim
            .as_ref()
            .and_then(|sim| sim.road_plan((x, y), (to_x, to_y), bend))
            .map_or_else(VarDictionary::new, |plan| to_dictionary(&plan))
    }

    /// Writes every message of every recorded run for Godot, also of features that are switched off
    /// in the game, and returns how many states there were. It is for checks: a message with
    /// something that `to_godot` does not know makes it fail. Not in the builds that players get.
    #[cfg(debug_assertions)]
    #[func]
    fn write_recordings(&self) -> u32 {
        let mut states = 0;
        for (name, text) in slagfall_sim::RECORDINGS {
            let see = |sim: &Sim, events: &[Event]| {
                to_dictionaries(events);
                to_dictionary(&sim.snapshot());
                states += 1;
            };
            slagfall_sim::Replay::from_json(text)
                .expect(name)
                .watch(see)
                .expect(name);
        }
        states
    }

    /// As 16 hexadecimal digits, because Godot's whole numbers are signed.
    #[func]
    fn checksum(&self) -> GString {
        let text = self
            .sim
            .as_ref()
            .map(|sim| format!("{:016x}", sim.checksum()));
        GString::from(&text.unwrap_or_default())
    }

    /// Plays the built-in recording. Leaves the current run alone.
    #[func]
    fn platform_check(&self) -> GString {
        GString::from(&platform_check())
    }
}

/// Rust cannot open Godot's `user://` paths.
pub(crate) fn on_disk(path: &GString) -> PathBuf {
    let path = ProjectSettings::singleton().globalize_path(path);
    PathBuf::from(path.to_string())
}

pub(crate) fn problem(result: std::io::Result<()>) -> GString {
    let text = result.err().map(|why| why.to_string());
    GString::from(&text.unwrap_or_default())
}

/// Packed, because there are 4096 tiles.
fn land(region: &Region, made: Land) -> VarDictionary {
    // Flat land counts as a glass desert in the rules, but does not look like one.
    let biome = match made {
        Land::Flat => "",
        Land::Generated => region.kind().name(),
    };
    let heights: PackedInt32Array = region
        .heights()
        .iter()
        .map(|&height| height.into())
        .collect();
    let ground: PackedByteArray = region.ground().iter().map(|&ground| ground as u8).collect();
    let fall_risk = PackedByteArray::from(region.fall_risk());
    vdict! {
        "size" => REGION_SIZE as i64,
        "generator_version" => GENERATOR_VERSION,
        "heights" => &heights,
        "ground" => &ground,
        "fall_risk" => &fall_risk,
        "biome" => biome,
    }
}

type Place = (i32, i32);

/// Where a belt ends and where it bends. `null` stands for the landing pad, or for no bend.
/// `None` if they are anything else.
fn belt_end(to: &Variant, bend: &Variant) -> Option<(Option<u32>, Option<Place>)> {
    let to = if to.is_nil() {
        None
    } else {
        Some(to.try_to::<u32>().ok()?)
    };
    let bend = if bend.is_nil() {
        None
    } else {
        Some(bend.try_to::<Vector2i>().ok()?)
    };
    Some((to, bend.map(|at| (at.x, at.y))))
}

/// More than any command needs. A dictionary can hold itself, and must not go round for ever.
const DEEPEST: u32 = 4;

/// Anything a command cannot hold becomes null, which the simulation refuses.
fn to_json(command: &AnyDictionary) -> Value {
    fields_to_json(command, DEEPEST)
}

fn fields_to_json(fields: &AnyDictionary, deepest: u32) -> Value {
    let fields = fields
        .iter_shared()
        .map(|(key, value)| (key.to_string(), value_to_json(&value, deepest)));
    Value::Object(fields.collect::<Map<_, _>>())
}

fn value_to_json(value: &Variant, deepest: u32) -> Value {
    match value.get_type() {
        VariantType::BOOL => Value::from(value.to::<bool>()),
        VariantType::INT => Value::from(value.to::<i64>()),
        VariantType::FLOAT => Number::from_f64(value.to()).map_or(Value::Null, Value::Number),
        VariantType::STRING | VariantType::STRING_NAME => Value::from(value.to_string()),
        VariantType::DICTIONARY if deepest > 0 => {
            fields_to_json(&value.to::<AnyDictionary>(), deepest - 1)
        }
        VariantType::ARRAY if deepest > 0 => {
            let items = value.to::<AnyArray>();
            let items = items.iter_shared();
            Value::Array(
                items
                    .map(|item| value_to_json(&item, deepest - 1))
                    .collect(),
            )
        }
        _ => Value::Null,
    }
}
