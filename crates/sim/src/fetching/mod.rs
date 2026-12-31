//! Bringing home a crew that is down. There it is safe, and treating it costs less.

mod messages;
mod rules;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

pub use messages::{FetchingEvent, FetchingOrder};
pub use rules::FetchingRules;

use crate::crews::{Crew, Task};
use crate::point::Point;
use crate::save::ensure;
use crate::sim::Sim;
use crate::{EventKind, FinishedReason, Phase, RefusedReason, Rules};

/// Raise this when what a save holds of this feature changes shape.
pub(crate) const VERSION: u32 = 1;

/// Who fetches whom is in the crews' tasks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fetching {
    /// The crews that are down and lie at the pad.
    home: Vec<Home>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Home {
    crew: u32,
    /// Whether it was home as a calm began, which makes treating it cheaper.
    before_calm: bool,
}

impl Fetching {
    /// `None` while the feature is off.
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        rules.fetching.as_ref()?;
        Some(Self { home: Vec::new() })
    }
}

/// The crew that somebody with this task fetches or carries.
fn fetched(task: Task) -> Option<u32> {
    match task {
        Task::Fetch { crew } | Task::Carry { crew } => Some(crew),
        _ => None,
    }
}

impl Sim {
    pub(crate) fn order_fetching(&mut self, order: &FetchingOrder) -> Result<(), RefusedReason> {
        let FetchingOrder::FetchCrew { crew, other } = *order;
        if self.fetching.is_none() {
            return Err(RefusedReason::NotUnderstood);
        }
        let found = self.crews.iter().find(|one| one.id == other);
        let found = found.ok_or(RefusedReason::NoSuchCrew)?;
        if found.health > 0 {
            return Err(RefusedReason::CrewNotDown);
        }
        if self.is_home(other) {
            return Err(RefusedReason::AlreadyHome);
        }
        let at = found.at;
        match self
            .crews
            .iter()
            .find(|one| fetched(one.task) == Some(other))
        {
            Some(busy) if busy.id != crew => Err(RefusedReason::AlreadyFetched),
            // The same order again must not make it put down whom it carries.
            Some(busy) => self.order_crew(crew, busy.task, busy.target),
            None => self.order_crew(crew, Task::Fetch { crew: other }, at),
        }
    }

    pub(crate) fn is_home(&self, crew: u32) -> bool {
        let home = self.fetching.iter().flat_map(|fetching| &fetching.home);
        home.into_iter().any(|home| home.crew == crew)
    }

    /// The price of treating this crew. During calm it counts what was home as the calm began.
    /// At other times it is the price in the next calm if nothing changes.
    pub(crate) fn treatment_price(&self, crew: u32) -> u32 {
        let usual = self.rules.crews.treatment_cost;
        let (Some(rules), Some(fetching)) = (&self.rules.fetching, &self.fetching) else {
            return usual;
        };
        let cheaper = fetching
            .home
            .iter()
            .any(|home| home.crew == crew && (home.before_calm || self.clock.phase != Phase::Calm));
        if cheaper {
            // Bringing a crew home never makes it dearer.
            rules.fetched_treatment_cost.min(usual)
        } else {
            usual
        }
    }

    /// How fast this crew walks with this task.
    pub(crate) fn walking_speed(&self, crew: u32, task: Task) -> i64 {
        let speed = i64::from(self.crew_speed(crew));
        match (task, &self.rules.fetching) {
            (Task::Carry { .. }, Some(rules)) => {
                (speed * i64::from(rules.carry_speed_percent) / 100).max(1)
            }
            _ => speed,
        }
    }

    /// Those who are carried move along. Whoever has reached a crew lifts it, and whoever has
    /// reached the pad has brought it home.
    pub(crate) fn carry_crews(&mut self) {
        for index in 0..self.crews.len() {
            let Crew { id, at, task, .. } = self.crews[index];
            let Some(other) = fetched(task) else {
                continue;
            };
            let there = self.crews[index].arrived_on_step.is_some();
            let Point { x, y } = at;
            let event = match task {
                Task::Fetch { .. } if there => {
                    // It can always walk home, because that is where every crew has come from.
                    self.crews[index].task = Task::Carry { crew: other };
                    self.send_on(index, self.pad.at);
                    FetchingEvent::CrewLifted {
                        crew: id,
                        other,
                        x,
                        y,
                    }
                }
                Task::Carry { .. } => {
                    let carried = self.crews.iter_mut().find(|one| one.id == other);
                    if let Some(carried) = carried {
                        carried.at = at;
                        carried.target = at;
                    }
                    if !there {
                        continue;
                    }
                    if let Some(fetching) = &mut self.fetching {
                        fetching.home.push(Home {
                            crew: other,
                            before_calm: false,
                        });
                    }
                    FetchingEvent::CrewBroughtHome {
                        crew: id,
                        other,
                        x,
                        y,
                        treatment_cost: self.treatment_price(other),
                    }
                }
                _ => continue,
            };
            self.say(EventKind::Fetching(event));
            if matches!(task, Task::Carry { .. }) {
                self.finish(index, FinishedReason::BroughtHome);
            }
            // One who was due may have waited for this crew to be safe.
            self.welcome_new_people();
        }
    }

    /// The crew no longer does `task`, so whoever it carried lies there now.
    pub(crate) fn put_down(&mut self, crew: u32, task: Task) {
        if let Task::Carry { crew: other } = task
            && let Some(lying) = self.crews.iter().find(|one| one.id == other)
        {
            let Point { x, y } = lying.at;
            self.say(EventKind::Fetching(FetchingEvent::CrewPutDown {
                crew,
                other,
                x,
                y,
            }));
        }
    }

    /// Treating a crew that lies at the pad is cheaper from now on.
    pub(crate) fn calm_finds_home(&mut self) {
        for home in self.fetching.iter_mut().flat_map(|all| &mut all.home) {
            home.before_calm = true;
        }
    }

    /// This crew is up again, so nobody needs to fetch it.
    pub(crate) fn no_longer_down(&mut self, crew: u32) {
        if let Some(fetching) = &mut self.fetching {
            fetching.home.retain(|home| home.crew != crew);
        }
        for index in 0..self.crews.len() {
            if fetched(self.crews[index].task) == Some(crew) {
                self.finish(index, FinishedReason::NobodyToFetch);
            }
        }
        // One who was due may have waited for this crew to be up.
        self.welcome_new_people();
    }

    pub(crate) fn check_saved_fetching(&self) -> Result<(), String> {
        let on = self.rules.fetching.is_some();
        ensure(on == self.fetching.is_some(), "fetching without rules")?;
        let down = |id: u32| {
            let found = self.crews.iter().find(|one| one.id == id);
            found.filter(|one| one.health == 0)
        };
        let home = self.fetching.iter().flat_map(|all| &all.home);
        for (index, home) in home.clone().enumerate() {
            ensure(
                down(home.crew).is_some_and(|crew| crew.at == self.pad.at),
                "a crew that is home",
            )?;
            let twice = self.fetching.iter().flat_map(|all| &all.home[..index]);
            ensure(
                twice.into_iter().all(|other| other.crew != home.crew),
                "a crew is home twice",
            )?;
        }
        let mut others = Vec::new();
        for crew in &self.crews {
            let Some(other) = fetched(crew.task) else {
                continue;
            };
            let place = match crew.task {
                Task::Carry { .. } => crew.at,
                _ => crew.target,
            };
            ensure(
                on && !others.contains(&other)
                    && !self.is_home(other)
                    && down(other).is_some_and(|other| other.at == place),
                "who fetches whom",
            )?;
            others.push(other);
        }
        Ok(())
    }
}
