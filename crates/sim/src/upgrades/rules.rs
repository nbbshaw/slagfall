//! The numbers in `game/data/upgrades.json`.

use serde::{Deserialize, Serialize};

use crate::UpgradeTarget;
use crate::chains::ChainRules;
use crate::guns::GunRules;
use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpgradeRules {
    /// Every part that can be fitted, to anything.
    pub parts: Vec<Upgrade>,
}

/// What a crew, a shield, a building, a fighter or the beacon can be given. The first step is one
/// plain improvement, and the second a choice between parts that need it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Upgrade {
    /// What orders and the snapshot call it, such as `wide_dome`. Players never see it.
    pub name: String,
    /// Whether anybody is offered it. Left out for a part that is on.
    #[serde(default = "yes", skip_serializing_if = "Clone::clone")]
    pub on: bool,
    /// The first step that this one is built on. Left out for a first step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs: Option<String>,
    pub metal: u32,
    pub rare_metal: u32,
    pub changes: Changes,
}

/// What it fits, and what it does there. Each number is a share of the usual one, in percent. A
/// second step replaces the numbers of the first instead of adding to them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Changes {
    Crew {
        speed_percent: i32,
        damage_percent: u32,
        /// How fast it gathers from slag that is still hot. Left out where nothing changes.
        #[serde(default = "usual", skip_serializing_if = "is_usual")]
        hot_gather_percent: u32,
    },
    Shield {
        radius_percent: i32,
        damage_percent: u32,
    },
    /// Only for buildings of this kind, which must be one in `chains.json`. While chains are off,
    /// nobody is offered the part.
    Building {
        kind: String,
        /// How fast it makes goods.
        work_percent: u32,
        /// How much it uses for the same goods, rounded up. Left out where nothing changes.
        #[serde(default = "usual", skip_serializing_if = "is_usual")]
        takes_percent: u32,
        damage_percent: u32,
    },
    /// Only for guns of this kind in `guns.json`.
    Gun {
        kind: String,
        /// What a shot takes off an enemy, also when it is loaded.
        shot_percent: u32,
        reach_percent: i32,
        health_percent: u32,
    },
    Fighter {
        health_percent: u32,
        reach_percent: i32,
    },
    /// Counts for every beacon from then on. Bought at a building of this kind, and kept if that
    /// building is lost. Without a kind it is bought at the outpost.
    Beacon {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bought_at: Option<String>,
        reach_percent: i32,
        /// How much more forecast size a beacon holds.
        #[serde(default)]
        extra_hold: u32,
    },
}

fn yes() -> bool {
    true
}

fn usual() -> u32 {
    100
}

fn is_usual(percent: &u32) -> bool {
    *percent == usual()
}

impl UpgradeRules {
    /// The place of this part in the list, if it is a first step for such things.
    pub(crate) fn first_step_for(&self, on: UpgradeTarget, name: &str) -> Option<usize> {
        let mut parts = self.parts.iter();
        parts.position(|part| part.name == name && part.needs.is_none() && part.changes.on() == on)
    }

    /// Leaves out the parts that no run can have.
    pub(crate) fn drop_parts_that_are_off(&mut self) {
        self.parts.retain(|part| part.on);
    }

    pub(crate) fn check(
        &self,
        chains: Option<&ChainRules>,
        guns: Option<&GunRules>,
    ) -> Result<(), String> {
        in_range("the number of parts", self.parts.len(), 0, 100)?;
        for (index, part) in self.parts.iter().enumerate() {
            part.check()
                .map_err(|why| format!("{}: {why}", part.name))?;
            // While a feature is off, its file says nothing of what it has.
            let (file, is_there) = match &part.changes {
                Changes::Gun { kind, .. } => {
                    let has =
                        |all: &GunRules| all.guns.iter().any(|one| one.building.name == *kind);
                    ("guns", guns.is_none_or(has))
                }
                changes => {
                    let has = |kind: &String, all: &ChainRules| {
                        all.kinds.iter().any(|one| one.building.name == *kind)
                    };
                    let kind = changes.kind().zip(chains);
                    ("chains", kind.is_none_or(|(kind, all)| has(kind, all)))
                }
            };
            if !is_there {
                let (name, kind) = (&part.name, part.changes.kind().map_or("", String::as_str));
                return Err(format!(
                    "{name} is for {kind}, which {file}.json does not have"
                ));
            }
            if self.parts[..index]
                .iter()
                .any(|other| other.name == part.name)
            {
                return Err(format!("the part {} is given twice", part.name));
            }
            if let Some(needs) = &part.needs {
                let first = self.parts[..index].iter().find(|other| {
                    other.name == *needs
                        && other.needs.is_none()
                        && other.changes.on() == part.changes.on()
                        && other.changes.kind() == part.changes.kind()
                });
                if first.is_none() {
                    let name = &part.name;
                    return Err(format!(
                        "{name} needs {needs}, which must be a first step for the same thing, given before it"
                    ));
                }
            }
        }
        Ok(())
    }
}

impl Upgrade {
    fn check(&self) -> Result<(), String> {
        let plain = |letter: char| letter.is_ascii_lowercase() || letter == '_';
        if self.name.is_empty() || !self.name.chars().all(plain) {
            return Err("the name of a part must be small letters and _".into());
        }
        in_range("metal", self.metal, 0, MOST)?;
        in_range("rare_metal", self.rare_metal, 0, MOST)?;
        let (reach, damage) = match self.changes {
            Changes::Building {
                work_percent,
                takes_percent,
                damage_percent,
                ..
            } => {
                // Never more, or a batch might not fit inside.
                in_range("takes_percent", takes_percent, 1, usual())?;
                in_range("work_percent", work_percent, 1, 1000)?;
                return in_range("damage_percent", damage_percent, 0, 1000);
            }
            Changes::Beacon {
                reach_percent,
                extra_hold,
                ..
            } => {
                in_range("extra_hold", extra_hold, 0, 20)?;
                return in_range("reach_percent", reach_percent, 1, 1000);
            }
            Changes::Gun {
                shot_percent,
                reach_percent,
                health_percent,
                ..
            } => {
                in_range("shot_percent", shot_percent, 1, 1000)?;
                in_range("health_percent", health_percent, usual(), 1000)?;
                return in_range("reach_percent", reach_percent, 1, 1000);
            }
            Changes::Fighter {
                health_percent,
                reach_percent,
            } => {
                // Never less, or it might always be too weak to leave the outpost.
                in_range("health_percent", health_percent, usual(), 1000)?;
                return in_range("reach_percent", reach_percent, 1, 1000);
            }
            Changes::Crew {
                speed_percent,
                damage_percent,
                hot_gather_percent,
            } => {
                // Never less, or a crew that gathers 1 a second would gather nothing.
                in_range("hot_gather_percent", hot_gather_percent, usual(), 1000)?;
                (("speed_percent", speed_percent), damage_percent)
            }
            Changes::Shield {
                radius_percent,
                damage_percent,
            } => (("radius_percent", radius_percent), damage_percent),
        };
        in_range(reach.0, reach.1, 1, 1000)?;
        in_range("damage_percent", damage, 0, 1000)
    }
}
