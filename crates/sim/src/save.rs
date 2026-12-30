//! Writing a run out and reading it back.
//!
//! A save is two lines of text: a [`Header`], and then the whole state as JSON. The state holds
//! the rules the run started with, so tuning the content files never changes a run in progress.
//! The land is not in it. The caller makes that again, and it must be the same land.

use serde::{Deserialize, Serialize};
use slagfall_planet::Region;

use crate::checksum::Fnv;
use crate::crews::Task;
use crate::point::Point;
use crate::sim::pad_of;
use crate::{MAP_SIZE, Outcome, Phase, STEPS_PER_SECOND, Sim};

const FORMAT: &str = "slagfall-save";

/// Raise this when the saved state changes shape.
const VERSION: u32 = 1;

/// More metal than the heaviest rules can give, with room to add without overflow.
const MOST_METAL: u32 = 2_000_000_000;

/// Keeps the price of the next shield far from overflow.
const MOST_SHIELDS: usize = 10_000;

#[derive(Serialize, Deserialize)]
struct Header {
    format: String,
    version: u32,
    /// Of the second line, as 16 hexadecimal digits. It catches damage, not deliberate edits.
    checksum: String,
}

impl Sim {
    /// The whole run as text. Loading it gives a run that goes on exactly as this one would.
    pub fn save(&self) -> String {
        with_header(&serde_json::to_string(self).expect("simulation state always serialises"))
    }

    /// Reads a run back, on the land it was played on. The error is for a developer or a log.
    pub fn load(text: &str, region: Region) -> Result<Self, String> {
        let (header, state) = text.split_once('\n').ok_or("the save is cut short")?;
        let header: Header =
            serde_json::from_str(header).map_err(|why| format!("not a save: {why}"))?;
        if header.format != FORMAT {
            return Err("not a save".into());
        }
        if header.version != VERSION {
            return Err(format!(
                "the save has version {}, but this game reads version {VERSION}",
                header.version
            ));
        }
        if header.checksum != checksum(state) {
            return Err("the save is damaged".into());
        }
        let mut sim: Self = serde_json::from_str(state).map_err(|why| why.to_string())?;
        if sim.region_checksum != region.checksum() {
            return Err("the land is not the land this run was played on".into());
        }
        sim.region = region;
        sim.check()?;
        Ok(sim)
    }

    /// Refuses any state the rest of the code could not go on from. A checksum is easy to
    /// work out again, so an edited save must not be able to cause a crash.
    fn check(&self) -> Result<(), String> {
        self.rules.check()?;
        self.check_clock()?;
        self.check_ground()?;
        self.check_crews()
    }

    fn check_clock(&self) -> Result<(), String> {
        let phases = &self.rules.phases;
        ensure(
            (1..=self.rules.falls.count).contains(&self.fall),
            "the fall is not one of this run's",
        )?;
        let lengths = [
            (Phase::Calm, phases.calm_seconds),
            (Phase::Warning, phases.warning_seconds),
            (Phase::Fall, phases.fall_seconds),
            (Phase::Salvage, phases.salvage_seconds),
        ]
        .map(|(phase, seconds)| (phase, seconds * STEPS_PER_SECOND));
        let cycle: u32 = lengths.iter().map(|(_, steps)| steps).sum();
        let mut starts = cycle * (self.fall - 1);
        for (phase, steps) in lengths {
            if phase == self.phase {
                ensure(self.phase_ends == starts + steps, "the phase is mistimed")?;
                break;
            }
            starts += steps;
        }
        let over = self.outcome.is_some();
        ensure(
            self.step >= starts
                && (self.step < self.phase_ends || over && self.step == self.phase_ends),
            "the step is outside its phase",
        )?;
        let survived =
            self.step == self.phase_ends && self.phase == Phase::Salvage && self.pad_health > 0;
        ensure(
            match self.outcome {
                None => self.pad_health > 0,
                Some(Outcome::PadLost) => self.pad_health == 0,
                Some(Outcome::Survived) => survived && self.fall == self.rules.falls.count,
            },
            "the outcome does not fit the state",
        )
    }

    fn check_ground(&self) -> Result<(), String> {
        let rules = &self.rules;
        ensure(self.pad == pad_of(&self.region), "the pad has moved")?;
        ensure(self.pad_health <= rules.pad.health, "the pad's health")?;
        ensure(
            self.metal <= MOST_METAL
                && self.rare_metal <= self.rare_metal_gathered
                && self.rare_metal_gathered <= MOST_METAL,
            "the amount of metal",
        )?;

        // The code finds a shield by its place in the list.
        ensure(
            (rules.shields.start.len()..=MOST_SHIELDS).contains(&self.shields.len()),
            "the number of shields",
        )?;
        for (id, shield) in (1..).zip(&self.shields) {
            ensure(
                shield.id == id
                    && on_map(shield.at)
                    && shield.health <= rules.shields.health
                    && shield.ready_on_step
                        <= self.step + rules.shields.setup_seconds * STEPS_PER_SECOND,
                "a shield",
            )?;
        }

        let salvage = &rules.salvage;
        let zones: u32 = (1..=self.fall).map(|fall| rules.falls.zones_in(fall)).sum();
        ensure(
            self.last_pile <= salvage.old_piles + zones,
            "the number of piles",
        )?;
        let mut last = 0;
        for pile in &self.piles {
            let (metal, rare_metal) = match pile.size {
                0 => (salvage.old_pile_metal, 0),
                size => (
                    size.saturating_mul(salvage.metal_per_size),
                    size.saturating_mul(salvage.rare_metal_per_size[0]),
                ),
            };
            ensure(
                pile.id > last
                    && pile.id <= self.last_pile
                    && on_map(pile.at)
                    && pile.size <= rules.falls.largest_size
                    && pile.metal <= metal
                    && pile.rare_metal <= rare_metal
                    && pile.landed_on_step <= self.step,
                "a pile",
            )?;
            last = pile.id;
        }

        ensure(
            self.zones.is_empty() || matches!(self.phase, Phase::Warning | Phase::Fall),
            "slag is falling in a quiet phase",
        )?;
        let fall_ends = match self.phase {
            Phase::Warning => self.phase_ends + rules.phases.fall_seconds * STEPS_PER_SECOND,
            _ => self.phase_ends,
        };
        let sizes = 1..=rules.falls.largest_size;
        ensure(
            self.zones.len() <= rules.falls.zones_in(self.fall) as usize,
            "the number of landing zones",
        )?;
        for zone in &self.zones {
            ensure(
                on_map(zone.centre)
                    && on_map(zone.lands_at)
                    && sizes.contains(&zone.likely_size)
                    && sizes.contains(&zone.size)
                    && (self.outcome.is_some() || zone.lands_on_step > self.step)
                    && zone.lands_on_step <= fall_ends,
                "a landing zone",
            )?;
        }
        Ok(())
    }

    fn check_crews(&self) -> Result<(), String> {
        let rules = &self.rules.crews;
        ensure(self.crews.len() == rules.start.len(), "the number of crews")?;
        for (id, crew) in (1..).zip(&self.crews) {
            let task_fits = match crew.task {
                Task::Idle => crew.arrived_on_step.is_some(),
                Task::Move => crew.arrived_on_step.is_none(),
                Task::Shelter | Task::RepairPad => crew.target == self.pad,
                // Another crew may have just emptied the pile. This one notices a step later.
                Task::Gather { pile } => (1..=self.last_pile).contains(&pile),
                Task::RepairShield { shield } => self
                    .shields
                    .iter()
                    .any(|other| other.id == shield && other.at == crew.target),
            };
            ensure(
                crew.id == id
                    && on_map(crew.at)
                    && on_map(crew.target)
                    && on_map(crew.set_off_from)
                    && crew.health <= rules.health
                    && (crew.health > 0 || crew.task == Task::Idle)
                    && crew.set_off_on_step <= self.step
                    && crew
                        .arrived_on_step
                        .is_none_or(|step| step <= self.step && crew.at == crew.target)
                    && task_fits,
                "a crew",
            )?;
        }
        Ok(())
    }
}

fn ensure(fine: bool, what: &str) -> Result<(), String> {
    if fine {
        Ok(())
    } else {
        Err(format!("the save makes no sense: {what}"))
    }
}

fn on_map(at: Point) -> bool {
    let map = 0..MAP_SIZE;
    map.contains(&at.x) && map.contains(&at.y)
}

fn with_header(state: &str) -> String {
    let header = Header {
        format: FORMAT.into(),
        version: VERSION,
        checksum: checksum(state),
    };
    let header = serde_json::to_string(&header).expect("a header always serialises");
    format!("{header}\n{state}")
}

fn checksum(text: &str) -> String {
    let mut hash = Fnv::new();
    hash.add_text(text);
    format!("{:016x}", hash.finish())
}

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use slagfall_planet::Region;

    use super::{checksum, with_header};
    use crate::random::Random;
    use crate::{Command, Order, Replay, Sim};

    const CHECK: &str = include_str!("../tests/platform_check.json");

    fn reload(sim: &Sim) -> Sim {
        Sim::load(&sim.save(), Region::flat()).unwrap_or_else(|why| {
            panic!("step {}: {why}\n{}", sim.step(), sim.save());
        })
    }

    /// The recording has every kind of order and event. Saving after each order and each step,
    /// and going on from the copy, must change nothing up to the last checksum.
    #[test]
    fn a_run_reloaded_at_every_step_is_the_same_run() {
        let replay = Replay::from_json(CHECK).unwrap();
        let mut original = Vec::new();
        replay
            .watch(|sim, events| original.push((sim.checksum(), events.to_vec())))
            .unwrap();

        let seed = replay.seed.cast_unsigned();
        let mut sim = Sim::new(seed, replay.rules.clone(), Region::flat()).unwrap();
        let mut original = original.into_iter();
        let mut same = |sim: &Sim, events| {
            assert_eq!(Some((sim.checksum(), events)), original.next());
        };
        same(&sim, Vec::new());
        let mut commands = replay.commands.iter().peekable();
        while sim.outcome().is_none() {
            while let Some(command) = commands.next_if(|command| command.step == sim.step()) {
                sim = reload(&sim);
                let events = sim.command(command);
                same(&sim, events);
            }
            sim = reload(&sim);
            let events = sim.advance();
            same(&sim, events);
        }
        assert_eq!(reload(&sim), sim);
        assert_eq!(original.next(), None);
    }

    /// Orders at random reach states the recording does not, and every one must load.
    #[test]
    fn every_state_a_player_can_reach_loads() {
        let rules = Replay::from_json(CHECK).unwrap().rules;
        for seed in 0..40 {
            let mut sim = Sim::new(seed, rules.clone(), Region::flat()).unwrap();
            let mut random = Random::for_fall(seed, 1000);
            while sim.outcome().is_none() {
                play_at_random(&mut sim, &mut random);
                if random.below(10) == 0 {
                    assert_eq!(reload(&sim), sim);
                }
            }
            assert_eq!(reload(&sim), sim);
        }
    }

    fn play_at_random(sim: &mut Sim, random: &mut Random) {
        if random.below(20) == 0 {
            let crew = 1 + random.below(3);
            let shield = 1 + random.below(3);
            let pile = 1 + random.below(20);
            let (x, y) = (random.between(0, 16383), random.between(0, 16383));
            let order = match random.below(8) {
                0 => Order::MoveCrew { crew, x, y },
                1 => Order::ShelterCrew { crew },
                2 => Order::TreatCrew { crew },
                3 | 4 => Order::Gather { crew, pile },
                5 => Order::RepairPad { crew },
                6 => Order::RepairShield { crew, shield },
                _ if random.below(2) == 0 => Order::BuildShield { x, y },
                _ => Order::MoveShield { shield, x, y },
            };
            let step = sim.step();
            sim.command(&Command { step, order });
        }
        sim.advance();
    }

    #[test]
    fn damage_other_versions_and_other_land_are_refused() {
        let rules = Replay::from_json(CHECK).unwrap().rules;
        let sim = Sim::new(1, rules, Region::flat()).unwrap();
        let text = sim.save();
        let refused = |text: &str, part: &str| {
            let why = Sim::load(text, Region::flat()).unwrap_err();
            assert!(why.contains(part), "{why}");
        };
        for end in 0..text.len() {
            assert!(Sim::load(&text[..end], Region::flat()).is_err());
        }
        refused(&text.replace("Anvil", "Bnvil"), "damaged");
        refused(&text.replace("\"version\":1", "\"version\":2"), "version 2");
        refused(&text.replace("slagfall-save", "other"), "not a save");
        let at = slagfall_planet::RegionPos { x: 0, y: 0 };
        let elsewhere = Sim::load(&text, Region::generate(1, at));
        assert!(elsewhere.unwrap_err().contains("land"));
    }

    /// Changes numbers in good saves and gives them a good checksum. Each must be refused or
    /// be playable to the end. Overflow panics in tests, so this finds that too.
    #[test]
    fn an_edited_save_never_causes_a_crash() {
        let replay = Replay::from_json(CHECK).unwrap();
        let mut states = Vec::new();
        replay
            .watch(|sim, _| {
                if sim.step().is_multiple_of(97) {
                    states.push(serde_json::to_value(sim).unwrap());
                }
            })
            .unwrap();
        let mut random = Random::for_fall(5, 5);
        let mut accepted = 0;
        for _ in 0..EDITS {
            let mut state = states[random.below(states.len() as u32) as usize].clone();
            for _ in 0..=random.below(2) {
                let mut numbers = Vec::new();
                find_numbers(&mut state, &mut numbers);
                let pick = random.below(numbers.len() as u32) as usize;
                let old = numbers[pick].as_i64().unwrap_or(0);
                *numbers[pick] = match random.below(9) {
                    0 => 0.into(),
                    1 => 1.into(),
                    2 => (-1).into(),
                    3 => u32::MAX.into(),
                    4 => i32::MAX.into(),
                    5 => (old.wrapping_add(1)).into(),
                    6 => (old.wrapping_sub(1)).into(),
                    7 => (old.wrapping_mul(2)).into(),
                    _ => random.below(20_000).into(),
                };
            }
            let text = with_header(&state.to_string());
            if let Ok(mut sim) = Sim::load(&text, Region::flat()) {
                accepted += 1;
                for _ in 0..12_000 {
                    play_at_random(&mut sim, &mut random);
                }
                sim.snapshot();
            }
        }
        assert!(accepted > EDITS / 20, "only {accepted} edits were accepted");
    }

    const EDITS: u32 = 1000;

    fn find_numbers<'a>(value: &'a mut Value, found: &mut Vec<&'a mut Value>) {
        match value {
            Value::Number(_) => found.push(value),
            Value::Array(items) => items.iter_mut().for_each(|item| find_numbers(item, found)),
            Value::Object(fields) => fields
                .values_mut()
                .for_each(|field| find_numbers(field, found)),
            _ => {}
        }
    }

    #[test]
    fn the_checksum_is_of_the_second_line_only() {
        assert_eq!(checksum(""), "cbf29ce484222325");
    }
}
