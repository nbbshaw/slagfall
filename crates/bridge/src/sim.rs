//! `SlagfallSim`, the class through which the game plays the simulation. `FORMATS.md` in
//! `crates/sim` describes every message.

use std::path::PathBuf;

use godot::classes::{FileAccess, ProjectSettings};
use godot::prelude::*;
use serde::Serialize;
use serde_json::{Map, Number, Value};
use slagfall_planet::Region;
use slagfall_sim::{Event, Rules, STEPS_PER_SECOND, Sim, platform_check};

use crate::save_file;

const RULES_PATH: &str = "res://data/fall_loop.json";

#[derive(GodotClass)]
#[class(init, base = RefCounted)]
struct SlagfallSim {
    sim: Option<Sim>,
}

#[godot_api]
impl SlagfallSim {
    /// Starts a new run on flat land. Returns an empty text, or what went wrong.
    #[func]
    fn start(&mut self, seed: i64) -> GString {
        let text = FileAccess::get_file_as_string(RULES_PATH).to_string();
        let started = Rules::from_json(&text)
            .and_then(|rules| Sim::new(seed.cast_unsigned(), rules, Region::flat()));
        match started {
            Ok(sim) => {
                self.sim = Some(sim);
                GString::new()
            }
            Err(why) => {
                self.sim = None;
                GString::from(&format!("{RULES_PATH}: {why}"))
            }
        }
    }

    /// Keeps the run in one file, such as `user://run.save`. Returns an empty text, or what went
    /// wrong. Safe to call at any time, and a write that is cut off never loses the run.
    #[func]
    fn save_run(&self, path: GString) -> GString {
        let Some(sim) = &self.sim else {
            return GString::from("nothing is running");
        };
        said(save_file::write(&on_disk(&path), &sim.save()).map_err(|why| why.to_string()))
    }

    /// Goes on with the run in that file, at the step where it was saved. Returns an empty text,
    /// or what went wrong, and then leaves the current run alone.
    #[func]
    fn load_run(&mut self, path: GString) -> GString {
        let found = save_file::read(&on_disk(&path), |text| Sim::load(text, Region::flat()));
        said(match found {
            None => Err("there is no save".into()),
            Some(Err(why)) => Err(why),
            Some(Ok(sim)) => {
                self.sim = Some(sim);
                Ok(())
            }
        })
    }

    /// Removes the file, once its run is over. Returns an empty text, or what went wrong.
    #[func]
    fn remove_run(&self, path: GString) -> GString {
        said(save_file::remove(&on_disk(&path)).map_err(|why| why.to_string()))
    }

    /// Carries out one player action at once and returns what it caused.
    #[func]
    fn send(&mut self, command: VarDictionary) -> Array<VarDictionary> {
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

/// Rust cannot read Godot's `user://` paths.
fn on_disk(path: &GString) -> PathBuf {
    let path = ProjectSettings::singleton().globalize_path(path);
    PathBuf::from(path.to_string())
}

fn said(result: Result<(), String>) -> GString {
    GString::from(&result.err().unwrap_or_default())
}

fn to_dictionaries(events: &[Event]) -> Array<VarDictionary> {
    events.iter().map(to_dictionary).collect()
}

fn to_dictionary(message: &impl Serialize) -> VarDictionary {
    let value = serde_json::to_value(message).expect("every message can be written as JSON");
    to_variant(&value).to()
}

fn to_variant(value: &Value) -> Variant {
    match value {
        Value::Null => Variant::nil(),
        Value::Bool(value) => value.to_variant(),
        // No message holds a fraction or a number past the signed range.
        Value::Number(number) => number.as_i64().expect("a whole number").to_variant(),
        Value::String(text) => text.to_variant(),
        Value::Array(items) => items
            .iter()
            .map(to_variant)
            .collect::<VarArray>()
            .to_variant(),
        Value::Object(fields) => {
            let mut dictionary = VarDictionary::new();
            for (key, value) in fields {
                dictionary.set(key.as_str(), &to_variant(value));
            }
            dictionary.to_variant()
        }
    }
}

/// Anything a command cannot hold becomes null, which the simulation refuses.
fn to_json(command: &VarDictionary) -> Value {
    let fields = command.iter_shared().map(|(key, value)| {
        let value = match value.get_type() {
            VariantType::INT => Value::from(value.to::<i64>()),
            VariantType::FLOAT => Number::from_f64(value.to()).map_or(Value::Null, Value::Number),
            VariantType::STRING | VariantType::STRING_NAME => Value::from(value.to_string()),
            _ => Value::Null,
        };
        (key.to_string(), value)
    });
    Value::Object(fields.collect::<Map<_, _>>())
}
