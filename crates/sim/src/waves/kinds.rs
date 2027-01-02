//! Which kinds of enemies a wave is made of. A wave is worth as much as the marchers it would have,
//! and other kinds take the place of some of those. The numbers are in `game/data/enemies.json`.

use serde::{Deserialize, Serialize};

use super::halved;
use super::messages::{EnemyCount, EnemyKind, EnemyKindView, EnemyTarget, WaveTiming};
use super::roofs::RoofRules;
use super::rules::{EnemyRules, WaveRules};
use crate::random::Random;
use crate::rules::{if_on, in_range};

/// Raise this when the rules in a save change shape or meaning.
pub(crate) const VERSION: u32 = 2;

/// The price of a marcher in points, so that a kind can cost half as much.
const MARCHER: u32 = 2;

/// Kinds besides the marcher, whose numbers are in `waves.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnemyKindsRules {
    /// How much of a wave's points goes to other kinds than the marcher. One always comes, even
    /// if it costs more.
    pub points_percent: u32,
    /// How many of these kinds come in one run.
    pub most_in_a_run: u32,
    #[serde(
        default,
        deserialize_with = "if_on",
        skip_serializing_if = "Option::is_none"
    )]
    pub climber: Option<EnemyKindRules>,
    #[serde(
        default,
        deserialize_with = "if_on",
        skip_serializing_if = "Option::is_none"
    )]
    pub roofback: Option<EnemyKindRules>,
    #[serde(
        default,
        deserialize_with = "if_on",
        skip_serializing_if = "Option::is_none"
    )]
    pub lobber: Option<EnemyKindRules>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnemyKindRules {
    /// What it costs. A marcher costs 2. A kind with an odd price comes in pairs.
    pub points: u32,
    /// How long after the one before it one sets off. The first of a wave sets off on time.
    pub gap_seconds: u32,
    /// Whether it also comes in waves that march through a fall. Marchers take its place there.
    pub comes_through_a_fall: bool,
    /// What it neither stops for nor hits.
    pub ignores: Vec<EnemyTarget>,
    /// How long it stands on top of a wall that it climbs over. Needs `wall` in `ignores`. Without
    /// it, a kind that ignores walls passes them as if they were not there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub climb_seconds: Option<u32>,
    /// What it does for those near it, if it has a roof.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roof: Option<RoofRules>,
    pub numbers: EnemyRules,
}

impl EnemyKindRules {
    /// How many come together, so that what is left of a wave always buys whole marchers.
    fn group(&self) -> u32 {
        1 + self.points % 2
    }

    fn comes_in(&self, timing: WaveTiming) -> bool {
        self.comes_through_a_fall || timing == WaveTiming::InCalm
    }

    fn price_of_group(&self) -> u32 {
        self.group() * self.points
    }
}

impl EnemyKindsRules {
    /// Those that are on.
    fn all(&self) -> impl Iterator<Item = (EnemyKind, &EnemyKindRules)> {
        let all = [
            (EnemyKind::Climber, &self.climber),
            (EnemyKind::Roofback, &self.roofback),
            (EnemyKind::Lobber, &self.lobber),
        ];
        (all.into_iter()).filter_map(|(kind, rules)| Some((kind, rules.as_ref()?)))
    }

    /// `None` for a marcher, and for a kind that is off.
    pub(super) fn of(&self, kind: EnemyKind) -> Option<&EnemyKindRules> {
        let mut all = self.all();
        all.find(|(one, _)| *one == kind).map(|(_, rules)| rules)
    }

    pub(crate) fn check(&self, waves: &WaveRules) -> Result<(), String> {
        in_range("points_percent", self.points_percent, 1, 100)?;
        in_range("most_in_a_run", self.most_in_a_run, 1, 10)?;
        // The second wave is the first with another kind. None may be too small for that.
        let least = halved(waves.count(1)) * MARCHER;
        for (kind, rules) in self.all() {
            let named = |why: String| format!("{kind:?}: {why}");
            in_range("points", rules.points, 1, least).map_err(named)?;
            in_range("points of a pair", rules.price_of_group(), 1, least).map_err(named)?;
            in_range("gap_seconds", rules.gap_seconds, 1, 60).map_err(named)?;
            if let Some(seconds) = rules.climb_seconds {
                in_range("climb_seconds", seconds, 1, 60).map_err(named)?;
                if !rules.ignores.contains(&EnemyTarget::Wall) {
                    return Err(named("it must ignore the wall that it climbs".into()));
                }
            }
            if let Some(roof) = &rules.roof {
                roof.check().map_err(named)?;
            }
            rules.numbers.check().map_err(named)?;
        }
        Ok(())
    }

    /// The kinds of a wave that is worth this many marchers, in the order in which they set off.
    /// Empty if they are all marchers.
    ///
    /// The first wave is all marchers. Each one after it brings one kind that is new, and no other
    /// but marchers. If none is left that can come in it, it mixes those that are known. The last
    /// stand brings nothing new, because the player can call it before the wave that would have.
    pub(super) fn line_up(
        &self,
        waves: &WaveRules,
        seed: u64,
        fall: u32,
        last_stand: bool,
        worth: u32,
    ) -> Vec<EnemyKind> {
        let mut kinds: Vec<(EnemyKind, &EnemyKindRules)> = self.all().collect();
        Random::for_kinds(seed, 0).shuffle(&mut kinds);
        kinds.truncate(self.most_in_a_run as usize);
        let number = waves.waves_before(fall);
        let mut known = Vec::new();
        for earlier in 1..number {
            known.extend(take_new(&mut kinds, waves.timing(earlier)));
            if kinds.is_empty() {
                break;
            }
        }
        let timing = if last_stand {
            WaveTiming::ThroughTheFall
        } else {
            waves.timing(number)
        };
        let new = (number > 0 && !last_stand).then(|| take_new(&mut kinds, timing));
        let can_come = new.flatten().map_or(known, |new| vec![new]);
        let all = worth * MARCHER;
        let share = all * self.points_percent / 100;
        let mut random = Random::for_kinds(seed, fall);
        // Each of these is a group, which stays together.
        let (mut picked, mut spent) = (Vec::new(), 0);
        let mut free = waves.most_enemies;
        loop {
            let most = if spent == 0 { all } else { share };
            let fits = |(_, rules): &&(EnemyKind, &EnemyKindRules)| {
                rules.comes_in(timing)
                    && spent + rules.price_of_group() <= most
                    && rules.group() <= free
            };
            let fitting: Vec<_> = can_come.iter().filter(fits).collect();
            if fitting.is_empty() {
                break;
            }
            let (kind, rules) = fitting[random.below(fitting.len() as u32) as usize];
            picked.push(vec![*kind; rules.group() as usize]);
            spent += rules.price_of_group();
            free -= rules.group();
        }
        if picked.is_empty() {
            return Vec::new();
        }
        let marchers = ((all - spent) / MARCHER).min(free);
        spread(&picked, marchers as usize)
    }

    /// What the player can know of each kind that can come.
    pub(super) fn views(&self) -> Vec<EnemyKindView> {
        let view = |(kind, rules): (EnemyKind, &EnemyKindRules)| EnemyKindView {
            kind,
            ignores: rules.ignores.clone(),
            climb_seconds: rules.climb_seconds,
            roof: rules.roof.clone(),
            max_health: rules.numbers.health,
            speed_per_second: rules.numbers.speed_per_second,
            reach: rules.numbers.reach,
            pad_damage_per_second: rules.numbers.pad_damage_per_second,
            crew_damage_per_second: rules.numbers.crew_damage_per_second,
            wall_damage_per_second: rules.numbers.wall_damage_per_second,
            building_damage_per_second: rules.numbers.building_damage_per_second,
            damage_per_size: rules.numbers.damage_per_size,
        };
        self.all().map(view).collect()
    }
}

/// The first of these that can come in such a wave. It is then no longer among them.
fn take_new<'a>(
    kinds: &mut Vec<(EnemyKind, &'a EnemyKindRules)>,
    timing: WaveTiming,
) -> Option<(EnemyKind, &'a EnemyKindRules)> {
    let place = (kinds.iter()).position(|(_, rules)| rules.comes_in(timing))?;
    Some(kinds.remove(place))
}

/// These groups among marchers, as evenly as that goes. A marcher leads, if there is one.
fn spread(groups: &[Vec<EnemyKind>], marchers: usize) -> Vec<EnemyKind> {
    let (mut all, mut sent) = (Vec::new(), 0);
    for (index, group) in groups.iter().enumerate() {
        // How many marchers go ahead of this one.
        let ahead = (marchers * (2 * index + 1)).div_ceil(2 * groups.len());
        all.resize(all.len() + ahead - sent, EnemyKind::Marcher);
        all.extend(group);
        sent = ahead;
    }
    all.resize(all.len() + marchers - sent, EnemyKind::Marcher);
    all
}

/// How long after the one before it one of this kind sets off.
pub(super) fn gap_seconds(
    waves: &WaveRules,
    kinds: Option<&EnemyKindsRules>,
    kind: EnemyKind,
) -> u32 {
    let other = kinds.and_then(|all| all.of(kind));
    other.map_or(waves.gap_seconds, |rules| rules.gap_seconds)
}

/// How many of each there are. Empty if they are all marchers.
pub(super) fn counts(line_up: &[EnemyKind]) -> Vec<EnemyCount> {
    let mut all: Vec<EnemyCount> = Vec::new();
    for &kind in line_up {
        match all.iter_mut().find(|one| one.kind == kind) {
            Some(one) => one.count += 1,
            None => all.push(EnemyCount { kind, count: 1 }),
        }
    }
    all.sort_by_key(|one| one.kind);
    all
}
