//! A recorded run, used to check that two devices agree.

use serde::{Deserialize, Serialize};
use slagfall_planet::{Region, RegionPos};

use crate::checksum::Fnv;
use crate::{Command, Event, Rules, Sim};

/// Played on flat land. Holds its own rules, so tuning the content files does not change an old recording.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replay {
    /// Signed, as the snapshot and the game engine show it.
    pub seed: i64,
    pub steps: u32,
    pub rules: Rules,
    /// In the order they were given.
    pub commands: Vec<Command>,
    /// Covers a generated region, every event and the state after every step, as 16 hexadecimal digits.
    pub checksum: String,
}

/// Plays a fixed recording and returns the checksum this device reaches. Every platform must
/// return the same text.
pub fn platform_check() -> String {
    let replay = Replay::from_json(include_str!("../tests/platform_check.json"));
    replay
        .and_then(|replay| replay.play())
        .expect("the built-in recording always plays")
}

impl Replay {
    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|error| error.to_string())
    }

    /// Plays the recording and returns the checksum this device reaches. The checksum also
    /// covers one generated region, so that a single number compares the land too.
    pub fn play(&self) -> Result<String, String> {
        let mut hash = Fnv::new();
        let land = Region::generate(self.seed.cast_unsigned(), RegionPos { x: 0, y: 0 });
        hash.add(&land.checksum());
        self.watch(|sim, events| {
            hash.add(&events);
            hash.add(sim);
        })?;
        Ok(format!("{:016x}", hash.finish()))
    }

    /// Plays the recording, showing `see` the start, and then every command and every step
    /// with the events it caused.
    pub fn watch(&self, mut see: impl FnMut(&Sim, &[Event])) -> Result<(), String> {
        let mut sim = Sim::new(
            self.seed.cast_unsigned(),
            self.rules.clone(),
            Region::flat(),
        )?;
        let mut commands = self.commands.iter().peekable();
        see(&sim, &[]);
        loop {
            while let Some(command) = commands.next_if(|command| command.step == sim.step()) {
                let events = sim.command(command);
                see(&sim, &events);
            }
            if sim.step() == self.steps || sim.outcome().is_some() {
                break;
            }
            let events = sim.advance();
            see(&sim, &events);
        }
        match commands.next() {
            Some(command) => Err(format!("this command was never reached: {command:?}")),
            None => Ok(()),
        }
    }
}
