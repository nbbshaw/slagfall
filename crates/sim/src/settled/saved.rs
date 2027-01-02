//! Writing a settled region out and reading it back. The land is made again from the seed.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{LAST_START, Priority, Settled};
use crate::chains::Chains;
use crate::falls::Zone;
use crate::pad::Pad;
use crate::point::Point;
use crate::save::{self, Core, ensure, is_on_map};
use crate::{Land, LoadError, Rules, STEPS_PER_SECOND};

const FORMAT: &str = "slagfall-settled";

/// The fields of [`Settled`] that cannot be worked out again.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    step: u32,
    last_fall: u32,
    shields: Vec<Point>,
    chains: Chains,
    fall_starts: Option<u32>,
    fall_ends: u32,
    landings: Vec<Zone>,
    metal: u32,
    saved_metal: u32,
    next_mending: Option<u32>,
    priority_now: Priority,
    priority: Priority,
    grown: u32,
}

impl Settled {
    /// The region as text. `build` names the build of the game, for a log. `land` must be what
    /// the run was started on.
    pub fn save(&self, build: &str, land: Land) -> String {
        let Self {
            step,
            seed,
            rules,
            last_fall,
            region,
            pad: _,
            shields,
            chains,
            fall_starts,
            fall_ends,
            landings,
            metal,
            saved_metal,
            next_mending,
            priority_now,
            priority,
            grown,
        } = self.clone();
        let core = Core {
            seed,
            land,
            region_checksum: region.checksum(),
        };
        let state = State {
            step,
            last_fall,
            shields,
            chains,
            fall_starts,
            fall_ends,
            landings,
            metal,
            saved_metal,
            next_mending,
            priority_now,
            priority,
            grown,
        };
        let state = serde_json::to_value(state).expect("a settled region always serialises");
        let mut out = Map::new();
        save::write(&mut out, "core", save::VERSION, &(), &core);
        // Each file of rules has the version of its feature, as in the save of a run.
        let rules = serde_json::to_value(rules).expect("rules always serialise");
        for (name, rules) in rules.as_object().into_iter().flatten() {
            let state = if name == "settled" {
                &state
            } else {
                &Value::Null
            };
            save::write(&mut out, name, save::version_of(name), rules, state);
        }
        save::with_header(
            FORMAT,
            save::VERSION,
            &Value::Object(out).to_string(),
            build,
        )
    }

    /// Reads a region back. It goes on exactly as the saved one would.
    pub fn load(text: &str) -> Result<(Self, Land), LoadError> {
        let (build, saved) = save::sections(FORMAT, save::VERSION, text)?;
        Self::from_sections(saved).map_err(|why| why.naming_build(&build))
    }

    fn from_sections(mut saved: Map<String, Value>) -> Result<(Self, Land), LoadError> {
        let damaged = |why: serde_json::Error| LoadError::Damaged(why.to_string());
        let ((), core) = save::read::<_, Core>(&mut saved, "core", save::VERSION)?;
        let mut rules = Map::new();
        let mut state = Value::Null;
        for name in Rules::FILES {
            let found = save::read_if_there(&mut saved, name, save::version_of(name))?;
            if let Some((these, its_state)) = found {
                rules.insert(name.to_owned(), these);
                if name == "settled" {
                    state = its_state;
                } else {
                    ensure(
                        its_state.is_null(),
                        "the state of a feature that has none here",
                    )
                    .map_err(LoadError::Damaged)?;
                }
            }
        }
        save::nothing_left(&saved)?;
        let region = core.region()?;
        let rules: Rules = serde_json::from_value(rules.into()).map_err(damaged)?;
        rules.check().map_err(LoadError::Damaged)?;
        let state: State = serde_json::from_value(state).map_err(damaged)?;
        let State {
            step,
            last_fall,
            shields,
            chains,
            fall_starts,
            fall_ends,
            landings,
            metal,
            saved_metal,
            next_mending,
            priority_now,
            priority,
            grown,
        } = state;
        let settled = Self {
            step,
            seed: core.seed,
            last_fall,
            pad: Pad::new(&rules, &region).at,
            region,
            rules,
            shields,
            chains,
            fall_starts,
            fall_ends,
            landings,
            metal,
            saved_metal,
            next_mending,
            priority_now,
            priority,
            grown,
        };
        settled.check_saved().map_err(LoadError::Damaged)?;
        Ok((settled, core.land))
    }

    /// Refuses any state that the rest of the code could not go on from. The rules are checked.
    fn check_saved(&self) -> Result<(), String> {
        let (Some(rules), Some(chain_rules)) = (&self.rules.settled, &self.rules.chains) else {
            return Err("a settled region needs rules for belts and for itself".into());
        };
        ensure(
            (1..=self.rules.last_fall()).contains(&self.last_fall),
            "the fall it was settled after",
        )?;
        ensure(self.shields.iter().all(|&at| is_on_map(at)), "a shield")?;
        let store_rules = self.rules.stores.as_ref();
        self.chains
            .check_settled(chain_rules, store_rules, self.step)?;

        let fall_steps = self.rules.phases.fall_seconds * STEPS_PER_SECOND;
        let fall_fits = match self.fall_starts {
            Some(starts) => {
                starts > self.step && starts <= LAST_START && self.fall_ends == starts + fall_steps
            }
            None => self.fall_ends <= LAST_START + fall_steps,
        };
        ensure(fall_fits, "the time of a fall")?;
        // While one fall is coming down, the next may be known already.
        let zones = self.rules.most_pieces(self.last_fall) as usize;
        let next_starts = self.fall_starts.unwrap_or(u32::MAX);
        let coming = (self.landings.iter())
            .filter(|zone| zone.lands_on_step > next_starts)
            .count();
        let sizes = 1..=self.rules.largest_piece();
        ensure(
            coming <= zones
                && self.landings.len() - coming <= zones
                && self.landings.is_sorted_by_key(|zone| zone.lands_on_step)
                && self.landings.iter().all(|zone| {
                    is_on_map(zone.centre)
                        && is_on_map(zone.lands_at)
                        && sizes.contains(&zone.likely_size)
                        && sizes.contains(&zone.size)
                        && zone.lands_on_step > self.step
                        && zone.lands_on_step <= self.fall_ends
                }),
            "a landing zone",
        )?;

        // They come one after another. Each costs metal, or is free and then mends a whole belt.
        let now = rules.of(self.priority_now);
        let repairs = now.metal_a_fall + rules.most_saved() + self.chains.count_belts();
        let wait = rules.seconds_between_belts * STEPS_PER_SECOND;
        let first = LAST_START + fall_steps + rules.mending_waits_seconds * STEPS_PER_SECOND;
        let last = first.saturating_add(repairs.saturating_mul(wait));
        ensure(
            self.metal <= now.metal_a_fall
                && self.saved_metal <= rules.most_saved()
                && self
                    .next_mending
                    .is_none_or(|step| step > self.step && step <= last),
            "the mending",
        )?;
        ensure(self.grown <= rules.most_grown(), "what it grew from")
    }
}
