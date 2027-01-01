//! What the hive learns from the player, and how it answers.
//!
//! It learns the tactic that hurts it most and forgets it when the player changes. Each answer
//! opens a new weakness, so teaching it the wrong lesson is a plan the player can make.

use serde::{Deserialize, Serialize};

use super::harm::{Harm, Tactic};
use crate::rules::in_range;

/// Memory is kept in hundredths. In whole numbers it would stop moving short of its goal, and an
/// answer could stay for good or never come.
const HUNDREDTHS: u32 = 100;

/// The limits are in whole points of memory, which runs from 0 to 100.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LearningRules {
    /// How many parts of the old memory go with one part of the newest fall.
    pub old_parts: u32,
    /// Memory from which the hive answers a tactic, partly and fully.
    pub partly_from: u32,
    pub fully_from: u32,
    /// An answer lasts until memory is below these. They are lower than the numbers above, so
    /// that an answer does not come and go.
    pub partly_until: u32,
    pub fully_until: u32,
    /// What is left of the harm that an answered tactic does.
    pub partly_percent: u32,
    pub fully_percent: u32,
    /// What breaking does while the hive answers guns, against what it does otherwise. The
    /// burrowers that hide from guns hollow out the nests.
    pub hollow_partly_percent: u32,
    pub hollow_fully_percent: u32,
    /// What guns do while the hive answers breaking, in the same way. The thick shells that stop
    /// crews are brittle.
    pub brittle_partly_percent: u32,
    pub brittle_fully_percent: u32,
}

/// How well the hive stands up to one tactic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    #[default]
    None,
    Partly,
    Fully,
}

/// An answer that is growing, for the player to see and to break.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pods {
    pub(crate) answer: Answer,
    pub(crate) hatch_after_fall: u32,
}

/// What the hive knows of one tactic.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Lesson {
    memory_hundredths: u32,
    pub(crate) answer: Answer,
    pub(crate) pods: Option<Pods>,
}

/// One mind across the planet, so there is one of these however many regions it holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Hive {
    /// In the order of [`Tactic::ALL`].
    lessons: [Lesson; Tactic::ALL.len()],
}

impl Lesson {
    /// In whole points for the player, rounded down so that it never shows a limit too early.
    pub(crate) fn memory(&self) -> u32 {
        self.memory_hundredths / HUNDREDTHS
    }
}

impl Tactic {
    /// Lures take attention from the others, but the hive never answers them.
    fn can_be_answered(self) -> bool {
        self != Self::Lures
    }
}

impl LearningRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("old_parts", self.old_parts, 0, 100)?;
        in_range("partly_from", self.partly_from, 1, 100)?;
        in_range("fully_from", self.fully_from, self.partly_from, 100)?;
        in_range("fully_until", self.fully_until, 1, self.fully_from)?;
        let most = self.partly_from.min(self.fully_until);
        in_range("partly_until", self.partly_until, 1, most)?;
        in_range("partly_percent", self.partly_percent, 1, 100)?;
        in_range("fully_percent", self.fully_percent, 1, self.partly_percent)?;
        let (partly, fully) = (self.hollow_partly_percent, self.hollow_fully_percent);
        in_range("hollow_partly_percent", partly, 100, 1000)?;
        in_range("hollow_fully_percent", fully, partly, 1000)?;
        let (partly, fully) = (self.brittle_partly_percent, self.brittle_fully_percent);
        in_range("brittle_partly_percent", partly, 100, 1000)?;
        in_range("brittle_fully_percent", fully, partly, 1000)
    }

    /// What is left of the harm that a tactic with this answer does.
    pub(crate) fn percent_left(&self, answer: Answer) -> u32 {
        match answer {
            Answer::None => 100,
            Answer::Partly => self.partly_percent,
            Answer::Fully => self.fully_percent,
        }
    }

    /// What guns do while this is the answer to breaking.
    fn percent_brittle(&self, answer: Answer) -> u32 {
        match answer {
            Answer::None => 100,
            Answer::Partly => self.brittle_partly_percent,
            Answer::Fully => self.brittle_fully_percent,
        }
    }

    /// What breaking does while this is the answer to guns.
    fn percent_hollow(&self, answer: Answer) -> u32 {
        match answer {
            Answer::None => 100,
            Answer::Partly => self.hollow_partly_percent,
            Answer::Fully => self.hollow_fully_percent,
        }
    }

    /// The answer that fits this memory, for a hive that has or is growing `now`.
    fn answer(&self, memory: u32, now: Answer) -> Answer {
        let stays = |answer, until| now >= answer && memory >= until;
        if memory >= self.fully_from || stays(Answer::Fully, self.fully_until) {
            Answer::Fully
        } else if memory >= self.partly_from || stays(Answer::Partly, self.partly_until) {
            Answer::Partly
        } else {
            Answer::None
        }
    }
}

impl Hive {
    /// Whether these lessons can come from play, for a run that was just loaded.
    pub(crate) fn is_possible(&self, fall: u32) -> bool {
        let sum: u64 = self
            .lessons
            .iter()
            .map(|lesson| u64::from(lesson.memory_hundredths))
            .sum();
        let fits = |(lesson, tactic): (&Lesson, Tactic)| {
            let answers = lesson.answer > Answer::None || lesson.pods.is_some();
            (tactic.can_be_answered() || !answers)
                && lesson
                    .pods
                    .is_none_or(|pods| pods.answer > lesson.answer && pods.hatch_after_fall == fall)
        };
        sum <= u64::from(100 * HUNDREDTHS) && self.lessons.iter().zip(Tactic::ALL).all(fits)
    }

    pub(crate) fn lesson(&self, tactic: Tactic) -> &Lesson {
        &self.lessons[tactic as usize]
    }

    /// The watcher got home in the warning, with the harm done since the last one. If it was
    /// stopped or saw nothing, do not call this: the lesson is lost and nothing changes. The
    /// same goes for a fall that the player spends where the hive is not.
    ///
    /// Weaker answers count at once, and stronger ones have to [`grow`](Self::grow). A fall with
    /// no harm teaches nothing, so the player cannot make the hive forget by doing nothing.
    pub(crate) fn learn(&mut self, harm: &Harm, rules: &LearningRules) {
        let Some(shares) = harm.shares() else {
            return;
        };
        for ((lesson, share), tactic) in self.lessons.iter_mut().zip(shares).zip(Tactic::ALL) {
            let parts = rules.old_parts + 1;
            lesson.memory_hundredths =
                (rules.old_parts * lesson.memory_hundredths + share * HUNDREDTHS) / parts;
            if !tactic.can_be_answered() {
                continue;
            }
            let growing = lesson.pods.map_or(Answer::None, |pods| pods.answer);
            let fits = rules.answer(lesson.memory(), lesson.answer.max(growing));
            lesson.answer = lesson.answer.min(fits);
            // Pods never become more than was announced.
            let still_growing = growing.min(fits);
            lesson.pods = lesson
                .pods
                .filter(|_| still_growing > lesson.answer)
                .map(|pods| Pods {
                    answer: still_growing,
                    ..pods
                });
        }
    }

    /// The calm before this fall begins. Returns the tactics that new pods are growing against.
    /// Pods that the player broke come back here while the hive remembers enough.
    pub(crate) fn grow(&mut self, fall: u32, rules: &LearningRules) -> Vec<Tactic> {
        let mut growing = Vec::new();
        for (lesson, tactic) in self.lessons.iter_mut().zip(Tactic::ALL) {
            let answer = rules.answer(lesson.memory(), lesson.answer);
            if tactic.can_be_answered() && lesson.pods.is_none() && answer > lesson.answer {
                lesson.pods = Some(Pods {
                    answer,
                    hatch_after_fall: fall,
                });
                growing.push(tactic);
            }
        }
        growing
    }

    /// This fall is over. Returns the tactics whose answers hatched, which count from now on.
    pub(crate) fn hatch(&mut self, fall: u32) -> Vec<Tactic> {
        let mut hatched = Vec::new();
        for (lesson, tactic) in self.lessons.iter_mut().zip(Tactic::ALL) {
            if let Some(pods) = lesson.pods.take_if(|pods| pods.hatch_after_fall <= fall) {
                lesson.answer = pods.answer;
                hatched.push(tactic);
            }
        }
        hatched
    }

    /// What the hive will be like if nobody breaks its pods, or `None` while none grow.
    pub(crate) fn once_hatched(&self) -> Option<Self> {
        let mut later = self.clone();
        (!later.hatch(u32::MAX).is_empty()).then_some(later)
    }

    /// The player broke the pods, so nothing hatches from them. The hive still remembers.
    pub(crate) fn break_pods(&mut self, tactic: Tactic) {
        self.lessons[tactic as usize].pods = None;
    }

    /// How much of its usual harm a tactic does, rounded down. Shells and burrowers both count
    /// for breaking and for guns: each weakens one of them and strengthens the other.
    pub(crate) fn percent_done(&self, tactic: Tactic, rules: &LearningRules) -> u32 {
        let left = rules.percent_left(self.lesson(tactic).answer);
        let gained = match tactic {
            Tactic::Breaking => rules.percent_hollow(self.lesson(Tactic::Guns).answer),
            Tactic::Guns => rules.percent_brittle(self.lesson(Tactic::Breaking).answer),
            _ => 100,
        };
        left * gained / 100
    }

    /// What this harm comes to, which should be the sum of a whole visit or volley. No tactic is
    /// ever switched off, so this is never nothing, and harm of 1 is not weakened.
    pub(crate) fn harm_done(&self, tactic: Tactic, harm: u32, rules: &LearningRules) -> u32 {
        let percent = self.percent_done(tactic, rules);
        let left = u64::from(harm) * u64::from(percent) / 100;
        (left as u32).max(harm.min(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Tactic::{Breaking, Drones, Guns, Lures};

    const RULES: LearningRules = LearningRules {
        old_parts: 3,
        partly_from: 45,
        fully_from: 70,
        partly_until: 30,
        fully_until: 55,
        partly_percent: 67,
        fully_percent: 50,
        hollow_partly_percent: 133,
        hollow_fully_percent: 150,
        brittle_partly_percent: 140,
        brittle_fully_percent: 160,
    };

    fn harm(parts: &[(Tactic, u32)]) -> Harm {
        let mut harm = Harm::default();
        for &(tactic, health) in parts {
            harm.add(tactic, health);
        }
        harm
    }

    /// Plays whole falls from 1 on, each with the harm that `plan` gives for it.
    fn play(falls: u32, plan: impl Fn(u32) -> Harm) -> Hive {
        let mut hive = Hive::default();
        for fall in 1..=falls {
            hive.grow(fall, &RULES);
            hive.learn(&plan(fall), &RULES);
            hive.hatch(fall);
        }
        hive
    }

    /// The first fall whose lesson makes the hive want this answer.
    fn learned_in(tactic: Tactic, answer: Answer, plan: impl Fn(u32) -> Harm) -> Option<u32> {
        let from = match answer {
            Answer::None => 0,
            Answer::Partly => RULES.partly_from,
            Answer::Fully => RULES.fully_from,
        };
        (1..=60).find(|&falls| play(falls, &plan).lesson(tactic).memory() >= from)
    }

    #[test]
    fn learns_as_fast_as_the_design_says() {
        let one = |_| harm(&[(Guns, 100)]);
        assert_eq!(learned_in(Guns, Answer::Partly, one), Some(3));
        assert_eq!(learned_in(Guns, Answer::Fully, one), Some(5));

        let mostly = |_| harm(&[(Guns, 60), (Breaking, 20), (Lures, 20)]);
        assert_eq!(learned_in(Guns, Answer::Partly, mostly), Some(5));
        assert_eq!(learned_in(Guns, Answer::Fully, mostly), None);

        let two = |_| harm(&[(Guns, 50), (Breaking, 50)]);
        for tactic in [Guns, Breaking] {
            assert_eq!(learned_in(tactic, Answer::Partly, two), Some(9));
            assert_eq!(learned_in(tactic, Answer::Fully, two), None);
        }

        let in_turn = |fall| harm(&[([Breaking, Guns, Drones][fall as usize % 3], 100)]);
        for tactic in Tactic::ALL {
            assert_eq!(learned_in(tactic, Answer::Partly, in_turn), None);
        }
    }

    #[test]
    fn a_steady_share_reaches_the_answer_that_fits_it() {
        let guns = |share| harm(&[(Guns, share), (Lures, 100 - share)]);
        let steady = |mut hive: Hive, share| {
            for fall in 100..160 {
                hive.grow(fall, &RULES);
                hive.learn(&guns(share), &RULES);
                hive.hatch(fall);
            }
            hive.lesson(Guns).answer
        };
        assert_eq!(steady(Hive::default(), 46), Answer::Partly);
        assert_eq!(steady(Hive::default(), 44), Answer::None);

        // From a full answer. An answer holds a little above its lower limit, and not below it.
        let learned = play(20, |_| guns(100));
        for (share, left) in [
            (56, Answer::Fully),
            (54, Answer::Partly),
            (31, Answer::Partly),
            (29, Answer::None),
        ] {
            assert_eq!(steady(learned.clone(), share), left, "a share of {share}");
        }
    }

    #[test]
    fn forgets_as_fast_as_the_design_says() {
        // The fifth lesson teaches it fully, and that answer hatches after fall 6.
        let mut hive = play(5, |_| harm(&[(Guns, 100)]));
        hive.grow(6, &RULES);
        hive.hatch(6);
        let mut answers = vec![hive.lesson(Guns).answer];
        for _ in 0..4 {
            hive.learn(&harm(&[(Lures, 1)]), &RULES);
            answers.push(hive.lesson(Guns).answer);
        }
        use Answer::{Fully, None, Partly};
        assert_eq!(answers, [Fully, Fully, Partly, Partly, None]);
    }

    #[test]
    fn an_answer_counts_only_once_its_pods_hatch() {
        let mut hive = play(3, |_| harm(&[(Breaking, 9)]));
        assert_eq!(hive.lesson(Breaking).pods, None);
        assert_eq!(hive.grow(4, &RULES), [Breaking]);
        let pods = Pods {
            answer: Answer::Partly,
            hatch_after_fall: 4,
        };
        assert_eq!(hive.lesson(Breaking).pods, Some(pods));
        assert_eq!(hive.harm_done(Breaking, 100, &RULES), 100);

        assert_eq!(hive.hatch(3), []);
        assert_eq!(hive.hatch(4), [Breaking]);
        assert_eq!(hive.lesson(Breaking).pods, None);
        assert_eq!(hive.harm_done(Breaking, 100, &RULES), 67);
        assert_eq!(hive.hatch(5), []);
    }

    #[test]
    fn pods_never_become_more_than_was_announced() {
        let mut hive = play(3, |_| harm(&[(Breaking, 9)]));
        hive.grow(4, &RULES);
        let announced = hive.lesson(Breaking).pods;
        // Two more lessons would be enough for a full answer.
        for _ in 0..2 {
            hive.learn(&harm(&[(Breaking, 9)]), &RULES);
            assert_eq!(hive.grow(4, &RULES), []);
        }
        assert!(hive.lesson(Breaking).memory() >= RULES.fully_from);
        assert_eq!(hive.lesson(Breaking).pods, announced);
    }

    #[test]
    fn pods_shrink_and_die_as_the_hive_forgets() {
        // Without hatching, so that memory calls for a full answer at once.
        let mut hive = Hive::default();
        for _ in 0..5 {
            hive.learn(&harm(&[(Breaking, 9)]), &RULES);
        }
        hive.grow(1, &RULES);
        // Memory goes from 76 to 57, 42, 32 and 24.
        use Answer::{Fully, Partly};
        for left in [Some(Fully), Some(Partly), Some(Partly), None] {
            hive.learn(&harm(&[(Guns, 9)]), &RULES);
            let pods = hive.lesson(Breaking).pods;
            assert_eq!(pods.map(|pods| pods.answer), left);
        }
        assert_eq!(hive.lesson(Breaking).answer, Answer::None);
    }

    #[test]
    fn broken_pods_come_back_while_the_hive_remembers() {
        let mut hive = play(3, |_| harm(&[(Breaking, 9)]));
        hive.grow(4, &RULES);
        hive.break_pods(Breaking);
        assert_eq!(hive.hatch(4), []);
        assert_eq!(hive.lesson(Breaking).answer, Answer::None);

        assert_eq!(hive.grow(5, &RULES), [Breaking]);
        hive.break_pods(Breaking);
        // From 57 to 43, which is too little to grow new ones.
        hive.learn(&harm(&[(Guns, 9)]), &RULES);
        assert_eq!(hive.grow(6, &RULES), []);
    }

    #[test]
    fn can_be_taught_the_wrong_lesson() {
        // Three falls of guns, and then breaking, which nothing has prepared it for.
        let hive = play(4, |fall| {
            harm(&[(if fall <= 3 { Guns } else { Breaking }, 100)])
        });
        assert_eq!(hive.lesson(Guns).answer, Answer::Partly);
        assert_eq!(hive.harm_done(Breaking, 100, &RULES), 133);
    }

    #[test]
    fn each_answer_helps_the_other_tactic_and_both_count_together() {
        use Answer::{Fully, None, Partly};
        let percent = |breaking, guns| {
            let mut hive = Hive::default();
            hive.lessons[Breaking as usize].answer = breaking;
            hive.lessons[Guns as usize].answer = guns;
            assert_eq!(hive.percent_done(Drones, &RULES), 100);
            (
                hive.percent_done(Breaking, &RULES),
                hive.percent_done(Guns, &RULES),
            )
        };
        assert_eq!(percent(None, None), (100, 100));
        assert_eq!(percent(None, Partly), (133, 67));
        assert_eq!(percent(None, Fully), (150, 50));
        assert_eq!(percent(Partly, None), (67, 140));
        assert_eq!(percent(Fully, None), (50, 160));
        assert_eq!(percent(Partly, Partly), (89, 93));
        assert_eq!(percent(Fully, Fully), (75, 80));
    }

    #[test]
    fn lures_are_remembered_but_never_answered() {
        let hive = play(20, |_| harm(&[(Lures, 100)]));
        assert!(hive.lesson(Lures).memory() > 90);
        assert_eq!(hive.lesson(Lures).answer, Answer::None);
        assert_eq!(hive.lesson(Lures).pods, None);
    }

    #[test]
    fn a_fall_without_harm_changes_nothing() {
        let before = play(4, |_| harm(&[(Drones, 5)]));
        let mut after = before.clone();
        after.learn(&Harm::default(), &RULES);
        assert_eq!(after, before);
    }

    #[test]
    fn no_tactic_is_ever_switched_off() {
        let hive = play(20, |_| harm(&[(Guns, 1)]));
        assert_eq!(hive.lesson(Guns).answer, Answer::Fully);
        assert_eq!(hive.harm_done(Guns, 100, &RULES), 50);
        assert_eq!(hive.harm_done(Guns, 1, &RULES), 1);
        assert_eq!(hive.harm_done(Guns, 0, &RULES), 0);
    }
}
