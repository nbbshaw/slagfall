//! A recorded run, used to check that two devices agree.

use serde::{Deserialize, Serialize};

use crate::checksum::Fnv;
use crate::{Command, Rules, Sim};

/// Holds its own rules, so tuning the content files does not change an old recording.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replay {
    pub seed: u64,
    pub steps: u32,
    pub rules: Rules,
    /// In the order they were given.
    pub commands: Vec<Command>,
    /// Covers every event and the state after every step, as 16 hexadecimal digits.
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

    /// Plays the recording and returns the checksum this device reaches.
    pub fn play(&self) -> Result<String, String> {
        let mut sim = Sim::new(self.seed, self.rules.clone())?;
        let mut hash = Fnv::new();
        let mut commands = self.commands.iter().peekable();
        loop {
            while let Some(command) = commands.next_if(|command| command.step == sim.step()) {
                hash.add(&sim.command(command));
            }
            hash.add(&sim);
            if sim.step() == self.steps {
                break;
            }
            hash.add(&sim.advance());
        }
        match commands.next() {
            Some(command) => Err(format!("this command was never reached: {command:?}")),
            None => Ok(format!("{:016x}", hash.finish())),
        }
    }
}
