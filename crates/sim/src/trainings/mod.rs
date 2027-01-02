//! Trainings: what the governor learns during a run, and keeps until it ends. The player buys
//! them one at a time, each from a card that a calm brings.

mod aid;
mod messages;
mod rules;
mod school;

use serde::{Deserialize, Serialize};

pub use messages::{
    AidView, Pay, RallyView, SchoolView, Training, TrainingEvent, TrainingOrder, TrainingsView,
};
pub use rules::{AidRules, DrillRules, GoodsPrice, RallyRules, TrainingRules};

use school::Schooled;

use crate::crews::Task;
use crate::falls::Zone;
use crate::lasting::LastingUpgrade;
use crate::point::Point;
use crate::random::Random;
use crate::save::{ensure, is_on_map};
use crate::sim::Sim;
use crate::{EventKind, Phase, RefusedReason, Rules, STEPS_PER_SECOND};

/// Raise this when what a save holds of this feature changes shape.
pub(crate) const VERSION: u32 = 3;

/// Sixteen directions, each 256 long.
const DIRECTIONS: [(i32, i32); 16] = [
    (256, 0),
    (237, 98),
    (181, 181),
    (98, 237),
    (0, 256),
    (-98, 237),
    (-181, 181),
    (-237, 98),
    (-256, 0),
    (-237, -98),
    (-181, -181),
    (-98, -237),
    (0, -256),
    (98, -237),
    (181, -181),
    (237, -98),
];

/// How far apart the rings are in which a crew looks for a way out.
const RING: i32 = 128;

/// How many more rings it looks at after the first with a place to go, in case the way there is
/// a detour.
const MORE_RINGS: i32 = 4;

/// `None` in [`Sim`] while the feature is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Trainings {
    /// Those that were passed on, and then the others in the order they were bought.
    taken: Vec<Training>,
    /// What the player can choose from in this calm.
    card: Vec<Training>,
    rally: Option<Rally>,
    /// Since the last calm began.
    rally_used: bool,
    /// The crews that the drill has made leave since then, in that order.
    drilled: Vec<Drilled>,
    schooled: Option<Schooled>,
    /// The first crew that has gone down since the last calm began.
    first_down: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Drilled {
    crew: u32,
    /// Where it went.
    to: Point,
}

/// From the call until crews have caught their breath.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Rally {
    /// The last step on which they stand still.
    rested_on_step: u32,
}

impl Rally {
    /// The last step on which crews are fast.
    fn ends_on_step(self, rules: &RallyRules) -> u32 {
        self.rested_on_step - rules.rest_seconds * STEPS_PER_SECOND
    }
}

impl Trainings {
    /// The run begins with those that were passed on from the one before.
    pub(crate) fn new(rules: &Rules, passed_on: &[Training]) -> Option<Self> {
        rules.trainings.as_ref().map(|_| Self {
            taken: passed_on.to_vec(),
            ..Self::default()
        })
    }
}

impl Training {
    /// Whether a run with these rules can have it.
    pub(crate) fn can_be_had(self, rules: &Rules) -> bool {
        let trainings = rules.trainings.as_ref();
        trainings.is_some_and(|trainings| trainings.has(self, rules))
    }
}

/// Buying one.
impl Sim {
    /// As a calm begins. A calm brings one new choice, so there is no card beside a question.
    pub(crate) fn offer_training(&mut self) {
        let asked = self.question_is_open();
        let more = self.more_training_choices();
        let (seed, fall) = (self.seed, self.clock.fall);
        let (Some(rules), Some(all)) = (&self.rules.trainings, &mut self.trainings) else {
            return;
        };
        all.rally_used = false;
        all.drilled.clear();
        all.card.clear();
        if asked || fall < rules.first_card_fall || all.taken.len() >= rules.most() {
            return;
        }
        let mut card = Training::ALL.to_vec();
        card.retain(|&one| rules.has(one, &self.rules) && !all.taken.contains(&one));
        Random::for_trainings(seed, fall).shuffle(&mut card);
        card.truncate((rules.choices + more) as usize);
        card.sort_unstable();
        if card.is_empty() {
            return;
        }
        all.card.clone_from(&card);
        self.tell_training(TrainingEvent::TrainingOffered { card });
    }

    /// As the calm ends.
    pub(crate) fn drop_training_card(&mut self) {
        if let Some(all) = &mut self.trainings {
            all.card.clear();
        }
    }

    pub(crate) fn order_training(&mut self, order: &TrainingOrder) -> Result<(), RefusedReason> {
        match *order {
            TrainingOrder::Train { training, pay } => self.train(training, pay),
            TrainingOrder::Rally => self.rally(),
            TrainingOrder::SchoolCrew { crew, specialist } => self.school_crew(crew, specialist),
        }
    }

    fn train(&mut self, training: Training, pay: Pay) -> Result<(), RefusedReason> {
        let (Some(rules), Some(all)) = (&self.rules.trainings, &self.trainings) else {
            return Err(RefusedReason::SwitchedOff);
        };
        if self.clock.phase != Phase::Calm {
            return Err(RefusedReason::NotCalm);
        }
        let Some(&rare_metal) = rules.rare_metal.get(all.taken.len()) else {
            return Err(RefusedReason::TooManyTrainings);
        };
        if !all.card.contains(&training) {
            return Err(RefusedReason::NotOnCard);
        }
        let free = self.is_training_free();
        let rare_metal = if free { 0 } else { rare_metal };
        let goods = match pay {
            _ if free => None,
            Pay::Metal => None,
            Pay::Goods => {
                let price = rules.instead_of_metal.clone();
                Some(price.ok_or(RefusedReason::WrongGoods)?)
            }
        };
        let metal = if free || goods.is_some() {
            0
        } else {
            rules.metal
        };
        if self.salvage.metal < metal {
            return Err(RefusedReason::NotEnoughMetal);
        }
        if self.salvage.rare_metal < rare_metal {
            return Err(RefusedReason::NotEnoughRareMetal);
        }
        // Last, because it takes the goods if there are enough.
        if let Some(GoodsPrice { goods, count }) = &goods
            && !self.take_goods(None, goods, *count)
        {
            return Err(RefusedReason::NotEnoughGoods);
        }
        self.salvage.metal -= metal;
        self.salvage.rare_metal -= rare_metal;
        if let Some(all) = &mut self.trainings {
            all.taken.push(training);
            all.card.clear();
        }
        if free {
            self.count_for(LastingUpgrade::LongerForm, 1);
        }
        let Point { x, y } = self.pad.at;
        self.tell_training(TrainingEvent::Trained {
            training,
            x,
            y,
            metal,
            rare_metal,
            goods,
        });
        // The player may have just spent what a treatment would have cost.
        self.rescue_if_stuck();
        Ok(())
    }

    /// In the order the player got them.
    pub(crate) fn trainings_taken(&self) -> &[Training] {
        self.trainings.as_ref().map_or(&[], |all| &all.taken)
    }

    fn has_taken(&self, training: Training) -> bool {
        let all = self.trainings.as_ref();
        all.is_some_and(|all| all.taken.contains(&training))
    }

    fn tell_training(&mut self, event: TrainingEvent) {
        self.say(EventKind::Trainings(event));
    }
}

/// Rally. Crews on foot walk faster, and then not at all for a moment. Work goes on as usual.
impl Sim {
    fn rally(&mut self) -> Result<(), RefusedReason> {
        self.can_rally()?;
        let (Some(rules), Some(all)) = (self.rally_rules(), &self.trainings) else {
            return Err(RefusedReason::SwitchedOff);
        };
        let whole = (rules.seconds + rules.rest_seconds) * STEPS_PER_SECOND;
        let rally = Rally {
            rested_on_step: self.clock.step + whole,
        };
        let ends_at_step = rally.ends_on_step(rules);
        self.trainings = Some(Trainings {
            rally: Some(rally),
            rally_used: true,
            ..all.clone()
        });
        let Point { x, y } = self.pad.at;
        self.tell_training(TrainingEvent::Rallied {
            x,
            y,
            ends_at_step,
            rested_at_step: rally.rested_on_step,
        });
        self.pace_changes();
        Ok(())
    }

    fn can_rally(&self) -> Result<(), RefusedReason> {
        let all = self.trainings.as_ref().ok_or(RefusedReason::SwitchedOff)?;
        if !self.has_taken(Training::Rally) {
            return Err(RefusedReason::NotTrained);
        }
        if self.clock.phase == Phase::Calm {
            return Err(RefusedReason::NoRallyInCalm);
        }
        if all.rally_used || all.rally.is_some() {
            return Err(RefusedReason::AlreadyRallied);
        }
        if self.crews.iter().all(|crew| crew.health == 0) {
            return Err(RefusedReason::AllCrewsDown);
        }
        Ok(())
    }

    fn rally_rules(&self) -> Option<&RallyRules> {
        self.rules.trainings.as_ref()?.rally.as_ref()
    }

    /// Goes right after crews have walked, so that a whole step counts at the pace it began with.
    pub(crate) fn follow_rally(&mut self) {
        let rally = self.trainings.as_ref().and_then(|all| all.rally);
        let (Some(rally), Some(rules)) = (rally, self.rally_rules()) else {
            return;
        };
        let (step, ends_on_step) = (self.clock.step, rally.ends_on_step(rules));
        if step == ends_on_step {
            self.tell_training(TrainingEvent::RallyOver {
                rested_at_step: rally.rested_on_step,
            });
        }
        if step == rally.rested_on_step {
            if let Some(all) = &mut self.trainings {
                all.rally = None;
            }
            self.tell_training(TrainingEvent::CrewsRested);
        }
        if step == ends_on_step || step == rally.rested_on_step {
            self.pace_changes();
        }
    }

    /// Where a crew is follows from where it set off and its pace, so it sets off again with each
    /// new one.
    fn pace_changes(&mut self) {
        for index in 0..self.crews.len() {
            self.find_new_way(index);
        }
    }

    /// The rally and its rules, if it changes how this crew walks. Not for one that drives.
    fn rally_of(&self, index: usize) -> Option<(Rally, &RallyRules)> {
        let rally = self.trainings.as_ref()?.rally?;
        let drives = self.driver_rules(self.crews[index].id).is_some();
        (!drives).then_some((rally, self.rally_rules()?))
    }

    /// How far this crew gets in a second on open ground, at this moment.
    pub(crate) fn speed_now(&self, index: usize) -> i64 {
        let speed = self.loaded_speed(index);
        match self.rally_of(index) {
            None => speed,
            Some((rally, rules)) if self.clock.step <= rally.ends_on_step(rules) => {
                speed * i64::from(rules.speed_percent) / 100
            }
            Some(_) => 0,
        }
    }

    /// For how many steps from `start` this crew is fast, and then for how many it stands still.
    fn rally_left(&self, index: usize, start: u32) -> (u32, u32, i64) {
        let speed = self.loaded_speed(index);
        let Some((rally, rules)) = self.rally_of(index) else {
            return (0, 0, speed);
        };
        let fast = rally.ends_on_step(rules).saturating_sub(start);
        let still = rally.rested_on_step.saturating_sub(start + fast);
        (fast, still, speed * i64::from(rules.speed_percent) / 100)
    }

    /// How many steps this crew needs for a way as long as this over open ground, if it sets off
    /// on step `start`, which is now or later.
    pub(crate) fn steps_for(&self, index: usize, length: i64, start: u32) -> u32 {
        let (fast, still, fast_speed) = self.rally_left(index, start);
        let per_second = i64::from(STEPS_PER_SECOND);
        // In tenths, so that one step at a speed is as much as the speed itself.
        let length = length * per_second;
        let run = fast_speed * i64::from(fast);
        let steps = if length <= run {
            (length + fast_speed - 1) / fast_speed
        } else {
            let speed = self.loaded_speed(index);
            i64::from(fast + still) + (length - run + speed - 1) / speed
        };
        u32::try_from(steps).unwrap_or(u32::MAX)
    }

    /// The last step on which it can set off for such a way and be there by then. In a rally a step
    /// of waiting can cost the whole rest. If it is too late for that, a step that is over.
    pub(crate) fn last_start(&self, index: usize, length: i64, by: u32) -> u32 {
        let now = self.clock.step;
        let in_time = |start: u32| start.saturating_add(self.steps_for(index, length, start)) <= by;
        if !in_time(now) {
            return by.saturating_sub(self.steps_for(index, length, now));
        }
        // Who sets off later is never there earlier.
        let (mut good, mut late) = (now, by + 1);
        while late - good > 1 {
            let middle = good + (late - good) / 2;
            if in_time(middle) {
                good = middle;
            } else {
                late = middle;
            }
        }
        good
    }

    /// How far it gets in this many steps from now.
    pub(crate) fn length_in(&self, index: usize, steps: u32) -> i64 {
        let (fast, still, fast_speed) = self.rally_left(index, self.clock.step);
        let run = steps.min(fast);
        let walk = steps.saturating_sub(fast + still);
        let speed = self.loaded_speed(index);
        (fast_speed * i64::from(run) + speed * i64::from(walk)) / i64::from(STEPS_PER_SECOND)
    }
}

/// The evacuation drill. It knows no more than the player: where the exact zone is, when its
/// slag lands, and the likely size. In a shower it also knows the size of the huge piece, and that
/// any zone may bring it.
impl Sim {
    /// This crew leaves for good.
    pub(crate) fn drill_forgets(&mut self, crew: u32) {
        if let Some(all) = &mut self.trainings {
            all.drilled.retain(|one| one.crew != crew);
        }
    }

    /// Goes after crews have looked around, and before anything lands.
    pub(crate) fn evacuate(&mut self) {
        if !self.has_taken(Training::EvacuationDrill) {
            return;
        }
        let drill = self.rules.trainings.as_ref();
        let Some(drill) = drill.and_then(|rules| rules.evacuation_drill.as_ref()) else {
            return;
        };
        let spare = drill.spare_seconds * STEPS_PER_SECOND;
        let huge = self.fall_news().and_then(|news| news.hidden_size);
        for crew in 0..self.crews.len() {
            let id = self.crews[crew].id;
            if self
                .trainings
                .as_ref()
                .is_none_or(|all| all.drilled.iter().any(|one| one.crew == id))
            {
                continue;
            }
            // The first to land. Of two that land together, the one that was announced first.
            let Some((left, zone)) = self.zone_to_leave(crew, huge) else {
                continue;
            };
            let Some((length, to)) = self.way_out(crew, huge) else {
                continue;
            };
            let next = self.clock.step + 1;
            if 1 + self.steps_for(crew, length, next) + spare > left {
                self.leave_zone(crew, zone, to);
            }
        }
    }

    /// The next exact zone that this crew must leave, after how long its slag lands.
    fn zone_to_leave(&self, crew: usize, huge: Option<u32>) -> Option<(u32, u32)> {
        let shown = self.zones.iter().enumerate();
        let shown = shown.filter(|(_, zone)| self.is_shown(zone));
        let landing = shown.filter_map(|(index, zone)| {
            let left = self.known_landing(zone)?.checked_sub(self.clock.step)?;
            self.must_leave(crew, index, left, huge)
                .then_some((left, zone.id))
        });
        landing.min_by_key(|&(left, _)| left)
    }

    /// Whether this crew is where slag of the zone could hurt it, and still will be as it lands.
    fn must_leave(&self, index: usize, zone: usize, left: u32, huge: Option<u32>) -> bool {
        let crew = &self.crews[index];
        // As with slag that comes to light ahead of a crew, these go on: standing in the open
        // could be worse.
        let goes_on = matches!(crew.task, Task::Shelter | Task::Carry { .. });
        if crew.health == 0 || goes_on || self.site_around(crew).is_some() {
            return false;
        }
        let zone = &self.zones[zone];
        let in_danger =
            |at: Point| self.could_reach(zone, huge, at, 0) && self.shield_over(at).is_none();
        in_danger(crew.at) && in_danger(self.place_after(index, left))
    }

    /// Whether slag of the zone could reach this place, as far as the player can tell. `huge` is the
    /// size of a shower's huge piece while that is still to come.
    fn could_reach(&self, zone: &Zone, huge: Option<u32>, at: Point, margin: i32) -> bool {
        let size = huge.map_or(zone.likely_size, |huge| huge.max(zone.likely_size));
        self.reaches(zone, size, at, margin)
    }

    /// The place outside every zone that the player knows exactly, to which this crew gets
    /// first, and how long the way is.
    fn way_out(&self, index: usize, huge: Option<u32>) -> Option<(i64, Point)> {
        let from = self.crews[index].at;
        let exact = self.zones.iter();
        let exact: Vec<_> = exact
            .filter(|zone| self.is_shown(zone) && !self.is_rough(zone))
            .collect();
        // A little further than needed, because places are rounded.
        let is_safe = |at: Point| (exact.iter()).all(|zone| !self.could_reach(zone, huge, at, 16));
        let mut best: Option<(i64, Point)> = None;
        let mut last_ring = crate::MAP_SIZE / RING;
        let mut ring = 1;
        while ring <= last_ring {
            let places = DIRECTIONS.iter().map(|(x, y)| Point {
                x: from.x + x * ring * RING / 256,
                y: from.y + y * ring * RING / 256,
            });
            let ways = places
                .filter(|&at| is_on_map(at) && is_safe(at))
                .filter_map(|at| Some((self.length_to_walk(index, from, at)?, at)));
            if let Some(found) = ways.min_by_key(|&(length, _)| length) {
                if best.is_none() {
                    last_ring = last_ring.min(ring + MORE_RINGS);
                }
                if best.is_none_or(|(length, _)| found.0 < length) {
                    best = Some(found);
                }
            }
            ring += 1;
        }
        best
    }

    /// Whether the drill, and not the player, sent this crew to this place.
    pub(crate) fn drill_sent(&self, crew: u32, to: Point) -> bool {
        let all = self.trainings.as_ref();
        all.is_some_and(|all| all.drilled.contains(&Drilled { crew, to }))
    }

    /// The crew drops what it is doing, and does not go back.
    fn leave_zone(&mut self, index: usize, zone: u32, to: Point) {
        if !self.send_crew(index, Task::Move, to) {
            return;
        }
        let crew = self.crews[index].id;
        if let Some(all) = &mut self.trainings {
            all.drilled.push(Drilled { crew, to });
        }
        // It must not stop for slag that has just come to light.
        self.walk_on(crew);
        let Point { x, y } = to;
        self.tell_training(TrainingEvent::CrewEvacuated { crew, zone, x, y });
    }
}

/// The snapshot and saves.
impl Sim {
    pub(crate) fn trainings_view(&self) -> Option<TrainingsView> {
        let (rules, all) = (self.rules.trainings.as_ref()?, self.trainings.as_ref()?);
        let has_goods = self.rules.chains.is_some();
        let free = self.is_training_free();
        // There can be fewer trainings than prices.
        let can_come = |one: &&Training| rules.has(**one, &self.rules) && !all.taken.contains(one);
        let left = Training::ALL.iter().filter(can_come).count();
        let left = left.min(rules.most() - all.taken.len());
        let rally = self.has_taken(Training::Rally).then(|| RallyView {
            ready: self.clock.outcome.is_none() && self.can_rally().is_ok(),
            ends_at_step: (all.rally.zip(rules.rally.as_ref()))
                .map(|(rally, rules)| rally.ends_on_step(rules))
                .filter(|&ends| ends > self.clock.step),
            rested_at_step: all.rally.map(|rally| rally.rested_on_step),
        });
        Some(TrainingsView {
            card: all.card.clone(),
            taken: all.taken.clone(),
            most: (all.taken.len() + left) as u32,
            metal_cost: if free { 0 } else { rules.metal },
            rare_metal_cost: (rules.rare_metal.get(all.taken.len()))
                .map(|&cost| if free { 0 } else { cost })
                .filter(|_| left > 0),
            instead_of_metal: (rules.instead_of_metal.clone()).filter(|_| has_goods && !free),
            rally,
            drilled: self
                .has_taken(Training::EvacuationDrill)
                .then(|| all.drilled.iter().map(|one| one.crew).collect()),
            foreman_school: self.school_view(),
            first_aid_course: self.aid_view(),
        })
    }

    pub(crate) fn check_saved_trainings(&self) -> Result<(), String> {
        let (Some(rules), Some(all)) = (&self.rules.trainings, &self.trainings) else {
            return ensure(
                self.rules.trainings.is_none() && self.trainings.is_none(),
                "trainings without rules",
            );
        };
        let listed: Vec<Training> = all.taken.iter().chain(&all.card).copied().collect();
        let fits = |(index, one): (usize, &Training)| {
            rules.has(*one, &self.rules) && !listed[..index].contains(one)
        };
        let calm = self.clock.phase == Phase::Calm;
        ensure(
            all.taken.len() <= rules.most()
                && listed.iter().enumerate().all(fits)
                && (all.card.is_empty()
                    || calm
                        && self.clock.fall >= rules.first_card_fall
                        && all.taken.len() < rules.most()),
            "the trainings",
        )?;
        let once = |(index, one): (usize, &Drilled)| {
            let before = &all.drilled[..index];
            self.crews.iter().any(|crew| crew.id == one.crew)
                && before.iter().all(|other| other.crew != one.crew)
                && is_on_map(one.to)
        };
        let rallied = all.rally_used || all.rally.is_some();
        ensure(
            (!rallied || self.has_taken(Training::Rally))
                && (all.drilled.is_empty() || self.has_taken(Training::EvacuationDrill))
                && !(calm && (all.rally_used || !all.drilled.is_empty()))
                && all.drilled.iter().enumerate().all(once),
            "a training that was used",
        )?;
        self.check_saved_school(all.schooled)?;
        self.check_saved_aid(all.first_down)?;
        let (Some(rally), Some(rules)) = (all.rally, &rules.rally) else {
            return Ok(());
        };
        let step = self.clock.step;
        let whole = (rules.seconds + rules.rest_seconds) * STEPS_PER_SECOND;
        ensure(
            (step + 1..=step + whole).contains(&rally.rested_on_step)
                && rally.rested_on_step >= whole,
            "a rally",
        )
    }
}
