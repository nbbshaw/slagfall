//! A recorded run, used to check that two devices agree.

use serde::{Deserialize, Serialize};

use crate::checksum::Fnv;
use crate::{Carried, Command, Event, Land, Rules, Sim};

/// Holds its own rules, so tuning the content files does not change an old recording.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replay {
    /// Signed, as the snapshot and the game engine show it.
    pub seed: i64,
    pub steps: u32,
    /// Flat unless it says otherwise.
    #[serde(default, skip_serializing_if = "is_flat")]
    pub land: Land,
    pub rules: Rules,
    /// What the run is started with from earlier runs. Nothing unless it says so.
    #[serde(default, skip_serializing_if = "has_nothing")]
    pub carried: Carried,
    /// In the order they were given.
    pub commands: Vec<Command>,
    /// Covers a generated region, every event and the state after every step, as 16 hexadecimal digits.
    pub checksum: String,
}

/// Every recording, by its path in `tests/`. The first is the fall loop itself, and the others
/// each cover one feature that the fall loop does without.
pub const RECORDINGS: [(&str, &str); 63] = [
    (
        "platform_check.json",
        include_str!("../tests/platform_check.json"),
    ),
    (
        "shield_blast.json",
        include_str!("../tests/shield_blast.json"),
    ),
    ("scouting.json", include_str!("../tests/scouting.json")),
    ("stages.json", include_str!("../tests/stages.json")),
    ("buildings.json", include_str!("../tests/buildings.json")),
    ("machines.json", include_str!("../tests/machines.json")),
    ("people.json", include_str!("../tests/people.json")),
    ("upgrades.json", include_str!("../tests/upgrades.json")),
    ("fetching.json", include_str!("../tests/fetching.json")),
    ("beacon.json", include_str!("../tests/beacon.json")),
    ("hive.json", include_str!("../tests/hive.json")),
    ("hive_guns.json", include_str!("../tests/hive_guns.json")),
    ("walls.json", include_str!("../tests/walls.json")),
    ("weather.json", include_str!("../tests/weather.json")),
    ("chains.json", include_str!("../tests/chains.json")),
    ("blueprints.json", include_str!("../tests/blueprints.json")),
    (
        "walk_around.json",
        include_str!("../tests/walk_around.json"),
    ),
    ("questions.json", include_str!("../tests/questions.json")),
    (
        "questions_lost.json",
        include_str!("../tests/questions_lost.json"),
    ),
    ("cold_snap.json", include_str!("../tests/cold_snap.json")),
    ("dust_storm.json", include_str!("../tests/dust_storm.json")),
    ("gale.json", include_str!("../tests/gale.json")),
    (
        "solar_flare.json",
        include_str!("../tests/solar_flare.json"),
    ),
    (
        "questions_lapsed.json",
        include_str!("../tests/questions_lapsed.json"),
    ),
    ("power.json", include_str!("../tests/power.json")),
    ("roads.json", include_str!("../tests/roads.json")),
    ("loss.json", include_str!("../tests/loss.json")),
    ("trucks.json", include_str!("../tests/trucks.json")),
    ("charges.json", include_str!("../tests/charges.json")),
    ("waves.json", include_str!("../tests/waves.json")),
    ("carry.json", include_str!("../tests/carry.json")),
    ("fill_up.json", include_str!("../tests/fill_up.json")),
    ("defend.json", include_str!("../tests/defend.json")),
    (
        "waves_weakened.json",
        include_str!("../tests/waves_weakened.json"),
    ),
    ("shapes.json", include_str!("../tests/shapes.json")),
    ("hiring.json", include_str!("../tests/hiring.json")),
    ("levels.json", include_str!("../tests/levels.json")),
    ("lengths.json", include_str!("../tests/lengths.json")),
    ("powder.json", include_str!("../tests/powder.json")),
    ("belts.json", include_str!("../tests/belts.json")),
    ("rough.json", include_str!("../tests/rough.json")),
    ("scrap.json", include_str!("../tests/scrap.json")),
    ("uncovered.json", include_str!("../tests/uncovered.json")),
    ("vents.json", include_str!("../tests/vents.json")),
    ("fighters.json", include_str!("../tests/fighters.json")),
    ("rams.json", include_str!("../tests/rams.json")),
    ("mortars.json", include_str!("../tests/mortars.json")),
    ("splits.json", include_str!("../tests/splits.json")),
    ("trainings.json", include_str!("../tests/trainings.json")),
    (
        "supply_orders.json",
        include_str!("../tests/supply_orders.json"),
    ),
    ("enemies.json", include_str!("../tests/enemies.json")),
    ("climbers.json", include_str!("../tests/climbers.json")),
    ("roofbacks.json", include_str!("../tests/roofbacks.json")),
    ("lobbers.json", include_str!("../tests/lobbers.json")),
    ("stores.json", include_str!("../tests/stores.json")),
    ("lasting.json", include_str!("../tests/lasting.json")),
    (
        "lasting_expired.json",
        include_str!("../tests/lasting_expired.json"),
    ),
    (
        "lasting_fetched.json",
        include_str!("../tests/lasting_fetched.json"),
    ),
    ("masts.json", include_str!("../tests/masts.json")),
    ("menders.json", include_str!("../tests/menders.json")),
    ("mines.json", include_str!("../tests/mines.json")),
    ("first_aid.json", include_str!("../tests/first_aid.json")),
    (
        "foreman_school.json",
        include_str!("../tests/foreman_school.json"),
    ),
];

/// Plays every recording. Returns the checksum this device reaches for the fall loop, so every
/// platform must return the same text. If another recording goes wrong, names that one instead.
pub fn platform_check() -> String {
    let mut results = RECORDINGS.iter().map(|&(name, text)| {
        let recording = Replay::from_json(text).expect(name);
        let checksum = recording.play().expect(name);
        let right = checksum == recording.checksum;
        (name, checksum, right)
    });
    let (_, fall_loop, _) = results.next().expect("there is always one recording");
    match results.find(|(_, _, right)| !right) {
        Some((name, checksum, _)) => format!("{name} gave {checksum}"),
        None => fall_loop,
    }
}

fn has_nothing(carried: &Carried) -> bool {
    *carried == Carried::default()
}

fn is_flat(land: &Land) -> bool {
    *land == Land::Flat
}

impl Replay {
    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|error| error.to_string())
    }

    /// Plays the recording and returns the checksum this device reaches. The checksum also
    /// covers one generated region, so that a single number compares the land too.
    pub fn play(&self) -> Result<String, String> {
        let mut hash = Fnv::new();
        let land = Land::Generated.region(self.seed.cast_unsigned());
        hash.add(&land.checksum());
        self.watch(|sim, events| {
            hash.add(&events);
            hash.add(sim);
        })?;
        Ok(format!("{:016x}", hash.finish()))
    }

    /// The run before anything has happened.
    pub fn start(&self) -> Result<Sim, String> {
        let seed = self.seed.cast_unsigned();
        let (rules, region) = (self.rules.clone(), self.land.region(seed));
        Sim::start_with(seed, rules, region, self.carried.clone())
    }

    /// Plays the recording, showing `see` the start, and then every command and every step
    /// with the events it caused.
    pub fn watch(&self, mut see: impl FnMut(&Sim, &[Event])) -> Result<(), String> {
        let mut sim = self.start()?;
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
