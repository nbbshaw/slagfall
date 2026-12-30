//! The named people in each crew, and what they remember. They change no other rule.

mod messages;
mod rules;

use serde::{Deserialize, Serialize};

pub use messages::{PeopleEvent, PersonView};
pub use rules::PeopleRules;

use crate::crews::Crew;
use crate::random::Random;
use crate::save::ensure;
use crate::sim::Sim;
use crate::weather::WeatherEvent;
use crate::{EventKind, Rules};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 1;

/// The names, the job, the reason and the habit count from 1 in the lists of words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Person {
    id: u32,
    crew: u32,
    given_name: u32,
    family_name: u32,
    job: u32,
    reason: u32,
    habit: u32,
    /// The fall that put the crew down, for the one who was hurt worst, until the crew is up again.
    down_in_fall: Option<u32>,
    /// The oldest first.
    moments: Vec<Moment>,
}

/// Something that happened to a person, to be told in their own words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Moment {
    /// Hit in this fall, and stayed standing.
    Hit { fall: u32 },
    /// Went down in this fall, and got up again.
    Down { fall: u32 },
}

impl Moment {
    fn fall(self) -> u32 {
        let (Self::Hit { fall } | Self::Down { fall }) = self;
        fall
    }
}

impl Person {
    /// Keeps the news. The oldest hit makes room first, because it is the smallest news.
    fn remember(&mut self, moment: Moment, most: usize) {
        if self.moments.len() >= most {
            let is_hit = |moment: &Moment| matches!(moment, Moment::Hit { .. });
            let oldest_hit = self.moments.iter().position(is_hit);
            self.moments.remove(oldest_hit.unwrap_or(0));
        }
        self.moments.push(moment);
    }
}

/// `None` while the feature is off.
pub(crate) fn starting_people(seed: u64, rules: &Rules, crews: &[Crew]) -> Option<Vec<Person>> {
    let rules = rules.people.as_ref()?;
    let mut random = Random::for_people(seed, 0);
    let mut people: Vec<Person> = Vec::new();
    for crew in crews {
        for _ in 0..rules.crew_size {
            let mut pick = |length, of: fn(&Person) -> u32| {
                least_used(&mut random, length, people.iter().map(of))
            };
            let person = Person {
                given_name: pick(rules.given_names, |person| person.given_name),
                family_name: pick(rules.family_names, |person| person.family_name),
                job: pick(rules.jobs, |person| person.job),
                reason: pick(rules.reasons, |person| person.reason),
                habit: pick(rules.habits, |person| person.habit),
                id: people.len() as u32 + 1,
                crew: crew.id,
                down_in_fall: None,
                moments: Vec::new(),
            };
            people.push(person);
        }
    }
    Some(people)
}

/// A number from 1 to `length` that is not `used` yet, or is used least once all are.
fn least_used(random: &mut Random, length: u32, used: impl Iterator<Item = u32>) -> u32 {
    let mut uses = vec![0; length as usize];
    for word in used {
        uses[word as usize - 1] += 1;
    }
    let least = uses.iter().min().copied();
    let free: Vec<u32> = (1..)
        .zip(&uses)
        .filter(|&(_, count)| Some(*count) == least)
        .map(|(word, _)| word)
        .collect();
    free[random.below(free.len() as u32) as usize]
}

impl Sim {
    /// What this event means to the people it happened to, and who to name for it.
    pub(crate) fn tell_people(&mut self, kind: &EventKind) -> Option<EventKind> {
        let (crew, zone, x, y, down) = match *kind {
            EventKind::CrewHurt {
                crew,
                zone,
                x,
                y,
                health,
                ..
            } => (crew, Some(zone), x, y, health == 0),
            // It hurts every second, so only the end of it is news.
            EventKind::Weather(WeatherEvent::FogHurtCrew {
                crew,
                x,
                y,
                health: 0,
                ..
            }) => (crew, None, x, y, true),
            EventKind::CrewRecovered { crew, .. } => {
                self.get_up(crew);
                return None;
            }
            _ => return None,
        };
        let person = self.hurt_person(crew, down)?;
        Some(EventKind::People(PeopleEvent::PersonHurt {
            person,
            crew,
            zone,
            x,
            y,
            down,
        }))
    }

    /// Chooses who in the crew was hurt worst: the one already hit in this fall, or else one
    /// with the least to tell, so that everybody gets a story.
    fn hurt_person(&mut self, crew: u32, down: bool) -> Option<u32> {
        let most = self.rules.people.as_ref()?.most_moments;
        let fall = self.clock.fall;
        let hit = Moment::Hit { fall };
        let key = (u64::from(self.clock.step) << 32) | u64::from(crew);
        let mut random = Random::for_people(self.seed, key);
        let mut crew: Vec<&mut Person> = self
            .people
            .as_mut()?
            .iter_mut()
            .filter(|person| person.crew == crew)
            .collect();
        if !crew.iter().any(|person| person.moments.contains(&hit)) {
            let least = crew.iter().map(|person| person.moments.len()).min()?;
            crew.retain(|person| person.moments.len() == least);
        } else {
            crew.retain(|person| person.moments.contains(&hit));
        }
        let person = crew.swap_remove(random.below(crew.len() as u32) as usize);
        person.moments.retain(|moment| *moment != hit);
        if down {
            person.down_in_fall = Some(fall);
        } else {
            person.remember(hit, most);
        }
        Some(person.id)
    }

    /// Only a crew that was down has someone who gets up.
    fn get_up(&mut self, crew: u32) {
        let (Some(rules), Some(people)) = (&self.rules.people, &mut self.people) else {
            return;
        };
        for person in people.iter_mut().filter(|person| person.crew == crew) {
            if let Some(fall) = person.down_in_fall.take() {
                person.remember(Moment::Down { fall }, rules.most_moments);
            }
        }
    }

    pub(crate) fn people_view(&self) -> Option<Vec<PersonView>> {
        let view = |person: &Person| PersonView {
            id: person.id,
            crew: person.crew,
            given_name: person.given_name,
            family_name: person.family_name,
            job: person.job,
            reason: person.reason,
            habit: person.habit,
            hurt_worst: person.down_in_fall.is_some(),
            moments: person.moments.clone(),
        };
        Some(self.people.as_ref()?.iter().map(view).collect())
    }

    pub(crate) fn check_saved_people(&self) -> Result<(), String> {
        let (rules, people) = match (&self.rules.people, &self.people) {
            (Some(rules), Some(people)) => (rules, people),
            (rules, people) => {
                return ensure(rules.is_none() && people.is_none(), "people without rules");
            }
        };
        let size = rules.crew_size as usize;
        ensure(
            people.len() == self.crews.len() * size,
            "the number of people",
        )?;
        let in_list = |word: u32, length: u32| (1..=length).contains(&word);
        let past = |fall: u32| (1..=self.clock.fall).contains(&fall);
        for (index, person) in people.iter().enumerate() {
            let falls = person.moments.iter().map(|moment| moment.fall());
            ensure(
                person.id as usize == index + 1
                    && person.crew == self.crews[index / size].id
                    && in_list(person.given_name, rules.given_names)
                    && in_list(person.family_name, rules.family_names)
                    && in_list(person.job, rules.jobs)
                    && in_list(person.reason, rules.reasons)
                    && in_list(person.habit, rules.habits)
                    && person.moments.len() <= rules.most_moments
                    && falls.clone().all(past)
                    && falls.is_sorted()
                    && person.down_in_fall.is_none_or(past),
                "a person",
            )?;
        }
        for (crew, people) in self.crews.iter().zip(people.chunks(size)) {
            let down = people
                .iter()
                .filter(|person| person.down_in_fall.is_some())
                .count();
            ensure(
                down == usize::from(crew.health == 0),
                "who in a crew is down",
            )?;
        }
        Ok(())
    }
}
