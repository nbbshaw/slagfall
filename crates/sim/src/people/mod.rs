//! The named people in each crew, and what they remember. They change no other rule.

mod messages;
mod rules;

use serde::{Deserialize, Serialize};

pub use messages::{PeopleEvent, PersonView};
pub use rules::PeopleRules;

use crate::crews::Crew;
use crate::fetching::FetchingEvent;
use crate::lasting::Face;
use crate::loss::Death;
use crate::random::Random;
use crate::save::ensure;
use crate::sim::Sim;
use crate::stores::StoreEvent;
use crate::trainings::TrainingEvent;
use crate::waves::WaveEvent;
use crate::weather::WeatherEvent;
use crate::{EventKind, HiveEvent, Rules};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 1;

/// The names, the job, the reason and the habit count from 1 in the lists of words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Person {
    pub(crate) id: u32,
    crew: u32,
    pub(crate) given_name: u32,
    pub(crate) family_name: u32,
    pub(crate) job: u32,
    pub(crate) reason: u32,
    pub(crate) habit: u32,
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
    /// Went down, and was brought home by this crew.
    Carried { fall: u32, crew: u32 },
    /// Helped to bring this crew home.
    CarriedOther { fall: u32, crew: u32 },
    /// Somebody else in the crew died.
    LostSomeone {
        fall: u32,
        given_name: u32,
        family_name: u32,
    },
    /// Came to this crew in place of somebody who died.
    Joined { fall: u32, crew: u32 },
}

impl Moment {
    fn fall(self) -> u32 {
        let (Self::Hit { fall }
        | Self::Down { fall }
        | Self::Carried { fall, .. }
        | Self::CarriedOther { fall, .. }
        | Self::LostSomeone { fall, .. }
        | Self::Joined { fall, .. }) = self;
        fall
    }

    /// The largest news stays longest.
    fn weight(self) -> u32 {
        match self {
            Self::Hit { .. } => 0,
            Self::Down { .. } | Self::Carried { .. } | Self::CarriedOther { .. } => 1,
            Self::LostSomeone { .. } | Self::Joined { .. } => 2,
        }
    }
}

impl From<Face> for Person {
    /// Whoever calls this sets the id and the crew.
    fn from(face: Face) -> Self {
        Self {
            id: 0,
            crew: 0,
            given_name: face.given_name,
            family_name: face.family_name,
            job: face.job,
            reason: face.reason,
            habit: face.habit,
            down_in_fall: None,
            moments: Vec::new(),
        }
    }
}

impl Person {
    /// Keeps the news. The oldest of the smallest news makes room, even for a hit, so that a
    /// person knows of the last fall. But a death or a new start never does for anything smaller.
    fn remember(&mut self, moment: Moment, most: usize) {
        if self.moments.len() >= most {
            let weights = self.moments.iter().map(|moment| moment.weight());
            let smallest = weights.min().unwrap_or(0);
            if smallest == 2 && moment.weight() < 2 {
                return;
            }
            let oldest = |old: &Moment| old.weight() == smallest;
            let oldest = self.moments.iter().position(oldest);
            self.moments.remove(oldest.unwrap_or(0));
        }
        self.moments.push(moment);
        // News of an earlier fall can come late, such as of a crew that lay out for a while.
        self.moments.sort_by_key(|moment| moment.fall());
    }
}

/// `None` while the feature is off. The first of them is `back` from the last run, if anybody is.
pub(crate) fn starting_people(
    seed: u64,
    rules: &Rules,
    crews: &[Crew],
    back: Option<Face>,
) -> Option<Vec<Person>> {
    let rules = rules.people.as_ref()?;
    let mut random = Random::for_people(seed, 0);
    let mut people: Vec<Person> = Vec::new();
    for crew in crews {
        for _ in 0..rules.crew_size {
            let back = back.filter(|_| people.is_empty());
            let mut person = back.map_or_else(
                || new_person(&mut random, rules, &people, &[], &[]),
                Person::from,
            );
            person.id = people.len() as u32 + 1;
            person.crew = crew.id;
            people.push(person);
        }
    }
    Some(people)
}

/// Somebody who shares as little as possible with the others, and no name with those who are
/// `gone`. Whoever calls this sets the id and the crew.
fn new_person(
    random: &mut Random,
    rules: &PeopleRules,
    people: &[Person],
    gone_given: &[u32],
    gone_family: &[u32],
) -> Person {
    let mut pick = |length, of: fn(&Person) -> u32, gone: &[u32]| {
        least_used(
            random,
            length,
            people.iter().map(of).chain(gone.iter().copied()),
        )
    };
    Person {
        given_name: pick(rules.given_names, |person| person.given_name, gone_given),
        family_name: pick(rules.family_names, |person| person.family_name, gone_family),
        job: pick(rules.jobs, |person| person.job, &[]),
        reason: pick(rules.reasons, |person| person.reason, &[]),
        habit: pick(rules.habits, |person| person.habit, &[]),
        id: 0,
        crew: 0,
        down_in_fall: None,
        moments: Vec::new(),
    }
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
            // These hurt every second, so only the end of it is news.
            EventKind::Weather(WeatherEvent::FogHurtCrew {
                crew,
                x,
                y,
                health: 0,
                ..
            })
            | EventKind::Hive(HiveEvent::HiveHurtCrew {
                crew,
                x,
                y,
                health: 0,
                ..
            })
            | EventKind::Waves(WaveEvent::EnemyHitCrew {
                crew,
                x,
                y,
                health: 0,
                ..
            }) => (crew, None, x, y, true),
            EventKind::Stores(StoreEvent::ExplosionHurtCrew {
                crew, x, y, health, ..
            }) => (crew, None, x, y, health == 0),
            EventKind::CrewRecovered { crew, .. }
            | EventKind::Trainings(TrainingEvent::CrewGotUp { crew, .. }) => {
                self.get_up(crew);
                return None;
            }
            EventKind::Fetching(FetchingEvent::CrewBroughtHome { crew, other, .. }) => {
                self.remember_fetching(crew, other);
                return None;
            }
            _ => return None,
        };
        // Nobody knows the people of a relief crew, so they give no person here.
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

    /// The one who was hurt worst in `other` remembers who came for them, and one person in
    /// `crew` remembers bringing them home.
    fn remember_fetching(&mut self, crew: u32, other: u32) {
        // A relief crew has nobody with a name, and is gone before anyone could tell of it.
        if self.is_relief(crew) || self.is_relief(other) {
            return;
        }
        let key = (u64::from(self.clock.step) << 32) | u64::from(crew);
        let mut random = Random::for_people(self.seed, key);
        let (Some(rules), Some(people)) = (&self.rules.people, &mut self.people) else {
            return;
        };
        let mut hurt = people.iter_mut().filter(|person| person.crew == other);
        let hurt = hurt.find_map(|person| Some((person.down_in_fall?, person)));
        let Some((fall, person)) = hurt else { return };
        person.remember(Moment::Carried { fall, crew }, rules.most_moments);

        let carriers = || people.iter().filter(|person| person.crew == crew);
        let least = carriers().map(|person| person.moments.len()).min();
        let least: Vec<u32> = carriers()
            .filter(|person| Some(person.moments.len()) == least)
            .map(|person| person.id)
            .collect();
        let chosen = least[random.below(least.len() as u32) as usize];
        let moment = Moment::CarriedOther { fall, crew: other };
        if let Some(person) = people.iter_mut().find(|person| person.id == chosen) {
            person.remember(moment, rules.most_moments);
        }
    }

    pub(crate) fn people_in(&self, crew: u32) -> usize {
        let people = self.people.iter().flatten();
        people.filter(|person| person.crew == crew).count()
    }

    /// Who was hurt worst in a crew that is down, and in which fall.
    pub(crate) fn hurt_worst(&self, crew: u32) -> Option<(u32, u32)> {
        let mut people = self.people.iter().flatten();
        people.find_map(|person| (person.crew == crew).then_some((person.id, person.down_in_fall?)))
    }

    /// The one who was hurt worst dies. The others remember them, and one of those with the
    /// least to tell is now the one who was hurt worst. Gives the id and the names.
    pub(crate) fn remove_hurt_worst(&mut self, crew: u32) -> Option<(u32, u32, u32)> {
        let (id, _) = self.hurt_worst(crew)?;
        let fall = self.clock.fall;
        let mut random = Random::for_people(self.seed, u64::from(id) << 32 | u64::from(fall));
        let most = self.rules.people.as_ref()?.most_moments;
        let people = self.people.as_mut()?;
        let index = people.iter().position(|person| person.id == id)?;
        let dead = people.remove(index);
        let mut left: Vec<&mut Person> = people
            .iter_mut()
            .filter(|person| person.crew == crew)
            .collect();
        let least = left.iter().map(|person| person.moments.len()).min()?;
        let mut likely: Vec<usize> = (0..left.len()).collect();
        likely.retain(|&index| left[index].moments.len() == least);
        let next = likely[random.below(likely.len() as u32) as usize];
        left[next].down_in_fall = Some(fall);
        let moment = Moment::LostSomeone {
            fall,
            given_name: dead.given_name,
            family_name: dead.family_name,
        };
        for person in left {
            person.remember(moment, most);
        }
        Some((id, dead.given_name, dead.family_name))
    }

    /// Every crew but relief crews.
    fn crews_with_people(&self) -> u32 {
        (self.crews.len() - self.relief_here()) as u32
    }

    /// Somebody new joins the crew. Gives their id. No name comes back from the dead while
    /// there are others left.
    pub(crate) fn add_person(&mut self, crew: u32) -> u32 {
        let joined = self.deaths().iter().filter(|death| death.replaced).count();
        let size = self
            .rules
            .people
            .as_ref()
            .map_or(0, |rules| rules.crew_size);
        let id = self.crews_with_people() * size + joined as u32 + 1;
        let fall = self.clock.fall;
        self.bring_in(id, crew, vec![Moment::Joined { fall, crew }]);
        id
    }

    /// The people of the last crew in the list, which was just hired.
    pub(crate) fn add_people(&mut self, crew: u32) {
        let joined = self.deaths().iter().filter(|death| death.replaced).count();
        let size = self
            .rules
            .people
            .as_ref()
            .map_or(0, |rules| rules.crew_size);
        let first = (self.crews_with_people() - 1) * size + joined as u32 + 1;
        for id in first..first + size {
            self.bring_in(id, crew, Vec::new());
        }
    }

    fn bring_in(&mut self, id: u32, crew: u32, moments: Vec<Moment>) {
        let names = |of: fn(&Death) -> u32| self.deaths().iter().map(of).collect::<Vec<u32>>();
        let given = names(|death| death.given_name);
        let family = names(|death| death.family_name);
        let (Some(rules), Some(people)) = (&self.rules.people, &mut self.people) else {
            return;
        };
        let mut random = Random::for_people(self.seed, u64::from(id));
        let mut person = new_person(&mut random, rules, people, &given, &family);
        (person.id, person.crew, person.moments) = (id, crew, moments);
        people.push(person);
    }

    /// Only a crew that was down has someone who gets up.
    fn get_up(&mut self, crew: u32) {
        let (Some(rules), Some(people)) = (&self.rules.people, &mut self.people) else {
            return;
        };
        for person in people.iter_mut().filter(|person| person.crew == crew) {
            if let Some(fall) = person.down_in_fall.take()
                && !person.moments.iter().any(
                    |moment| matches!(moment, Moment::Carried { fall: same, .. } if *same == fall),
                )
            {
                person.remember(Moment::Down { fall }, rules.most_moments);
            }
        }
    }

    fn knows_crews_of(&self, moment: Moment) -> bool {
        match moment {
            Moment::Hit { .. } | Moment::Down { .. } | Moment::LostSomeone { .. } => true,
            Moment::Carried { crew, .. }
            | Moment::CarriedOther { crew, .. }
            | Moment::Joined { crew, .. } => {
                self.crews.iter().any(|one| one.id == crew) && !self.is_relief(crew)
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
        // Everyone who was ever here has a number, and the dead keep theirs.
        let replaced = self.deaths().iter().filter(|death| death.replaced).count();
        let everyone = self.crews_with_people() as usize * rules.crew_size as usize + replaced;
        let mut ids: Vec<u32> = self.deaths().iter().map(|death| death.person).collect();
        ids.extend(people.iter().map(|person| person.id));
        ids.sort_unstable();
        ensure(
            ids.into_iter().eq(1..=everyone as u32) && people.is_sorted_by_key(|person| person.id),
            "the number of people",
        )?;
        let in_list = |word: u32, length: u32| (1..=length).contains(&word);
        let past = |fall: u32| (1..=self.clock.fall).contains(&fall);
        for person in people {
            let falls = person.moments.iter().map(|moment| moment.fall());
            ensure(
                in_list(person.given_name, rules.given_names)
                    && in_list(person.family_name, rules.family_names)
                    && in_list(person.job, rules.jobs)
                    && in_list(person.reason, rules.reasons)
                    && in_list(person.habit, rules.habits)
                    && person.moments.len() <= rules.most_moments
                    && falls.clone().all(past)
                    && falls.is_sorted()
                    && person
                        .moments
                        .iter()
                        .all(|moment| self.knows_crews_of(*moment))
                    && person.down_in_fall.is_none_or(past),
                "a person",
            )?;
        }
        for crew in self.crews.iter().filter(|crew| !self.is_relief(crew.id)) {
            let missing = self
                .deaths()
                .iter()
                .filter(|death| death.crew == crew.id && !death.replaced)
                .count();
            let size = self.people_in(crew.id);
            ensure(
                size > 0 && size + missing == rules.crew_size as usize,
                "how many are in a crew",
            )?;
            let theirs = people.iter().filter(|person| person.crew == crew.id);
            let down = theirs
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

#[cfg(test)]
mod tests {
    use slagfall_planet::Region;

    use super::*;
    use crate::{RECORDINGS, Replay};

    #[test]
    fn the_carrier_with_the_least_to_tell_remembers_a_fetch() {
        let (_, text) = RECORDINGS
            .iter()
            .find(|(name, _)| *name == "fetching.json")
            .unwrap();
        let rules = Replay::from_json(text).unwrap().rules;
        for step in 0..20 {
            let mut sim = Sim::new(1, rules.clone(), Region::flat()).unwrap();
            sim.clock.step = step;
            let people = sim.people.as_mut().unwrap();
            // The crews are three each, in order. Crew 2 brings crew 1 home.
            people[0].down_in_fall = Some(1);
            for person in [3, 5] {
                people[person].moments = vec![Moment::Hit { fall: 1 }];
            }
            sim.remember_fetching(2, 1);
            let told = Moment::CarriedOther { fall: 1, crew: 1 };
            assert_eq!(sim.people.unwrap()[4].moments, [told]);
        }
    }

    #[test]
    fn the_oldest_hit_makes_room_and_otherwise_the_oldest() {
        use Moment::{CarriedOther, Down, Hit};
        let after = |moments: &[Moment], moment| {
            let mut person = Person {
                id: 1,
                crew: 1,
                given_name: 1,
                family_name: 1,
                job: 1,
                reason: 1,
                habit: 1,
                down_in_fall: None,
                moments: moments.to_vec(),
            };
            person.remember(moment, 2);
            person.moments
        };
        let (down, hit) = (|fall| Down { fall }, |fall| Hit { fall });
        assert_eq!(after(&[down(1), hit(2)], hit(3)), [down(1), hit(3)]);
        assert_eq!(after(&[hit(1), hit(2)], down(3)), [hit(2), down(3)]);
        assert_eq!(after(&[down(1), down(2)], hit(3)), [down(2), hit(3)]);
        // Late news goes where it belongs.
        let carried = CarriedOther { fall: 1, crew: 2 };
        assert_eq!(after(&[hit(2)], carried), [carried, hit(2)]);
        let joined = |fall| Moment::Joined { fall, crew: 1 };
        assert_eq!(after(&[joined(1), down(2)], hit(3)), [joined(1), hit(3)]);
        assert_eq!(
            after(&[joined(1), joined(2)], down(3)),
            [joined(1), joined(2)]
        );
        assert_eq!(
            after(&[joined(1), joined(2)], joined(3)),
            [joined(2), joined(3)]
        );
    }
}
