//! The examples that `FORMATS.md` shows, taken from the recordings.

use serde::Serialize;
use slagfall_sim::{RECORDINGS, Replay};

/// A step in the first fall when slag is both waiting and on the ground.
const SNAPSHOT_AT: u32 = 2100;

/// The first message of each type, with the name of its type.
#[derive(Default)]
pub struct Guide {
    pub commands: Vec<(String, String)>,
    pub events: Vec<(String, String)>,
    pub snapshot: String,
    /// The part of the snapshot that is there only while buildings are on.
    pub buildings: String,
    /// One site of the snapshot, which has them only while machines are on.
    pub site: String,
    /// One person of the snapshot, which has them only while people are on.
    pub person: String,
    /// The part of the snapshot that is there only while upgrades are on.
    pub upgrades: String,
    /// The part of the snapshot about the beacon.
    pub beacon: String,
    /// The same for chains.
    pub chains: String,
    /// The part of the snapshot about slag walls, with one of the eight sides.
    pub walls: String,
    /// The part of the snapshot that is there only while questions are on.
    pub questions: String,
    /// The same for power.
    pub power: String,
    /// The same for roads.
    pub roads: String,
    /// The part of the snapshot about the hive.
    pub hive: String,
    /// The same for trucks.
    pub trucks: String,
    /// The same for vents, once one is open.
    pub vents: String,
    /// The same for charges.
    pub charges: String,
    /// One memorial, which the snapshot has only while loss is on.
    pub memorial: String,
    /// The same for waves, once an enemy is on its way.
    pub waves: String,
    /// What a crew of the snapshot carries, which it has only while carrying is on.
    pub load: String,
    /// The part of the snapshot that is there only while hiring is on.
    pub hiring: String,
    /// The same for levels, once one was bought.
    pub levels: String,
    /// The same for fighters, once one shoots.
    pub fighters: String,
    /// The same for rams, once one has shoved.
    pub rams: String,
    /// A mortar of the snapshot, as a building, while it has powder.
    pub mortar: String,
    /// The part of the snapshot about shells, while one is in the air.
    pub mortars: String,
    /// The same for trainings, during a rally.
    pub trainings: String,
    /// The same for lobbers, once one has thrown.
    pub lobbers: String,
    /// The same for the upgrades that last from run to run.
    pub lasting: String,
    /// The same for menders, once one has something to mend.
    pub menders: String,
    /// The same for orders for supplies, once one can be filled.
    pub supply_orders: String,
    /// The same for mines, once one lies ready.
    pub mines: String,
}

pub fn to_text(message: &impl Serialize) -> String {
    serde_json::to_string(message).unwrap()
}

/// The type of a command or an event, or `None` for any other line.
pub fn type_of(text: &str) -> Option<&str> {
    let rest = text.strip_prefix("{\"step\":")?;
    rest.split('"').nth(3)
}

fn first_of_each_type(list: &mut Vec<(String, String)>, text: String) {
    let kind = type_of(&text).unwrap().to_owned();
    if !list.iter().any(|(known, _)| *known == kind) {
        list.push((kind, text));
    }
}

/// Between them, the recordings give and cause at least one of everything.
pub fn guide() -> Guide {
    let mut guide = Guide::default();
    for (_, text) in RECORDINGS {
        let recording = Replay::from_json(text).unwrap();
        for command in &recording.commands {
            first_of_each_type(&mut guide.commands, to_text(command));
        }
        recording
            .watch(|sim, seen| {
                for event in seen {
                    first_of_each_type(&mut guide.events, to_text(event));
                }
                if sim.step() == SNAPSHOT_AT && guide.snapshot.is_empty() {
                    // One of each is enough to show. The last pile is the newest slag.
                    let mut view = sim.snapshot();
                    view.crews.truncate(1);
                    view.zones.truncate(1);
                    view.piles.drain(..view.piles.len() - 1);
                    guide.snapshot = to_text(&view);
                }
                if let Some(power) = sim.snapshot().power
                    && power.is_short
                    && guide.power.is_empty()
                {
                    guide.power = to_text(&power);
                }
                if let Some(questions) = sim.snapshot().questions
                    && questions.open.is_some()
                    && guide.questions.is_empty()
                {
                    guide.questions = to_text(&questions);
                }
                if let Some(waves) = sim.snapshot().waves
                    && !waves.enemies.is_empty()
                    && waves.coming.is_some()
                    && guide.waves.is_empty()
                {
                    guide.waves = to_text(&waves);
                }
                if let Some(buildings) = sim.snapshot().buildings
                    && !buildings.placed.is_empty()
                    && guide.buildings.is_empty()
                {
                    guide.buildings = to_text(&buildings);
                }
                let buildings = sim.snapshot().buildings;
                let mut placed = buildings.into_iter().flat_map(|all| all.placed);
                if guide.mortar.is_empty()
                    && let Some(mortar) = placed.find(|one| {
                        let mortar = one.mortar.as_ref();
                        mortar.is_some_and(|mortar| mortar.has_powder)
                    })
                {
                    guide.mortar = to_text(&mortar);
                }
                if let Some(mortars) = sim.snapshot().mortars
                    && !mortars.shells.is_empty()
                    && guide.mortars.is_empty()
                {
                    guide.mortars = to_text(&mortars);
                }
                let mut sites = sim.snapshot().sites.into_iter().flatten();
                if guide.site.is_empty()
                    && let Some(site) = sites.find(|site| site.half_turned)
                {
                    guide.site = to_text(&site);
                }
                if let Some(fighters) = sim.snapshot().fighters
                    && fighters.all.iter().any(|one| one.enemy.is_some())
                    && fighters.all.len() > 1
                    && guide.fighters.is_empty()
                {
                    guide.fighters = to_text(&fighters);
                }
                if let Some(rams) = sim.snapshot().rams
                    && rams.all.iter().any(|one| one.shoves_from_step > sim.step())
                    && guide.rams.is_empty()
                {
                    guide.rams = to_text(&rams);
                }
                if let Some(trainings) = sim.snapshot().trainings
                    && (trainings.rally.as_ref()).is_some_and(|rally| rally.ends_at_step.is_some())
                    && guide.trainings.is_empty()
                {
                    guide.trainings = to_text(&trainings);
                }
                if let Some(lobbers) = sim.snapshot().lobbers
                    && !lobbers.shells.is_empty()
                    && lobbers.all.iter().any(|one| one.throws_at_step.is_some())
                    && guide.lobbers.is_empty()
                {
                    guide.lobbers = to_text(&lobbers);
                }
                if let Some(lasting) = sim.snapshot().lasting
                    && guide.lasting.is_empty()
                {
                    guide.lasting = to_text(&lasting);
                }
                if let Some(menders) = sim.snapshot().menders
                    && menders.all.iter().any(|one| one.mends.is_some())
                    && guide.menders.is_empty()
                {
                    guide.menders = to_text(&menders);
                }
                if let Some(hiring) = sim.snapshot().hiring
                    && hiring.eaten_each_calm > 0
                    && guide.hiring.is_empty()
                {
                    guide.hiring = to_text(&hiring);
                }
                if let Some(levels) = sim.snapshot().levels
                    && levels.level > 1
                    && guide.levels.is_empty()
                {
                    guide.levels = to_text(&levels);
                }
                let mut memorials = sim.snapshot().memorials.into_iter().flatten();
                if guide.memorial.is_empty()
                    && let Some(memorial) = memorials.next()
                {
                    guide.memorial = to_text(&memorial);
                }
                let mut people = sim.snapshot().people.into_iter().flatten();
                if guide.person.is_empty()
                    && let Some(person) = people.find(|person| !person.moments.is_empty())
                {
                    guide.person = to_text(&person);
                }
                if let Some(upgrades) = sim.snapshot().upgrades
                    && upgrades.fitted.len() > 1
                    && guide.upgrades.is_empty()
                {
                    guide.upgrades = to_text(&upgrades);
                }
                if let Some(beacon) = sim.snapshot().beacon
                    && let Some(standing) = &beacon.standing
                    && !standing.call.takes.is_empty()
                    && guide.beacon.is_empty()
                {
                    guide.beacon = to_text(&beacon);
                }
                if let Some(chains) = sim.snapshot().chains
                    && chains.belts.iter().any(|belt| !belt.cuts.is_empty())
                    && guide.chains.is_empty()
                {
                    guide.chains = to_text(&chains);
                }
                if let Some(mut walls) = sim.snapshot().walls
                    && guide.walls.is_empty()
                {
                    walls.sides.retain(|wall| wall.traps_with.is_some());
                    walls.sides.truncate(1);
                    if !walls.sides.is_empty() {
                        guide.walls = to_text(&walls);
                    }
                }
                if let Some(roads) = sim.snapshot().roads
                    && !roads.cut.is_empty()
                    && guide.roads.is_empty()
                {
                    guide.roads = to_text(&roads);
                }
                if let Some(hive) = sim.snapshot().hive
                    && hive.pods.is_some()
                    && guide.hive.is_empty()
                {
                    guide.hive = to_text(&hive);
                }
                if let Some(trucks) = sim.snapshot().trucks
                    && trucks.placed.iter().any(|truck| truck.driver.is_some())
                    && guide.trucks.is_empty()
                {
                    guide.trucks = to_text(&trucks);
                }
                if let Some(vents) = sim.snapshot().vents
                    && vents.pile.is_some()
                    && guide.vents.is_empty()
                {
                    guide.vents = to_text(&vents);
                }
                if let Some(charges) = sim.snapshot().charges
                    && !charges.crews.is_empty()
                    && guide.charges.is_empty()
                {
                    guide.charges = to_text(&charges);
                }
                if let Some(orders) = sim.snapshot().supply_orders
                    && orders.refused.is_none()
                    && guide.supply_orders.is_empty()
                {
                    guide.supply_orders = to_text(&orders);
                }
                if let Some(mines) = sim.snapshot().mines
                    && !mines.laid.is_empty()
                    && guide.mines.is_empty()
                {
                    guide.mines = to_text(&mines);
                }
                let crews = sim.snapshot().crews;
                let mut loads = crews.iter().filter_map(|crew| crew.load.as_ref());
                if guide.load.is_empty()
                    && let Some(load) =
                        loads.find(|load| load.metal > 0 && load.leave_by_step.is_some())
                {
                    guide.load = to_text(load);
                }
            })
            .unwrap();
    }
    assert!(!guide.load.is_empty(), "no recording shows a load");
    guide
}
