//! What the hive learns from the player, and how it answers.
//!
//! It looks only at the last fall, and answers what did the most harm in it. Each answer opens a
//! weakness, so teaching it the wrong lesson is a plan the player can make.

use serde::{Deserialize, Serialize};

use super::harm::{Harm, Tactic};
use crate::rules::in_range;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LearningRules {
    /// What is left of the harm that the answered tactic does.
    pub answered_percent: u32,
    /// What the other one does then. Thick shells stop crews but are brittle, and the burrowers
    /// that hide from guns hollow out the nests.
    pub opened_percent: u32,
}

/// An answer that is growing, for the player to see and to break.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pods {
    pub(crate) against: Tactic,
    pub(crate) hatch_after_fall: u32,
}

/// One mind across the planet, so there is one of these however many regions it holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Hive {
    /// What the last fall taught it, until the next calm.
    lesson: Option<Tactic>,
    /// There is one answer at a time.
    answered: Option<Tactic>,
    pods: Option<Pods>,
    /// What did the most harm in the last fall, if no pods grow because of it.
    left_be: Option<Tactic>,
}

impl Tactic {
    /// What an answer to this makes stronger, or `None` if the hive has no answer to it.
    fn opens(self) -> Option<Self> {
        match self {
            Self::Breaking => Some(Self::Guns),
            Self::Guns => Some(Self::Breaking),
            Self::Drones | Self::Strikes | Self::Lures => None,
        }
    }
}

impl LearningRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("answered_percent", self.answered_percent, 1, 100)?;
        in_range("opened_percent", self.opened_percent, 100, 1000)
    }
}

impl Hive {
    /// Whether this can come from play, for a run that was just loaded.
    pub(crate) fn is_possible(&self, fall: u32) -> bool {
        let growing = self.pods.map(|pods| pods.against);
        let known = [self.answered, growing];
        known.iter().flatten().all(|one| one.opens().is_some())
            && self.pods.is_none_or(|pods| {
                pods.hatch_after_fall == fall && Some(pods.against) != self.answered
            })
            && (self.left_be.is_none() || self.pods.is_none())
    }

    pub(crate) fn answered(&self) -> Option<Tactic> {
        self.answered
    }

    pub(crate) fn pods(&self) -> Option<Pods> {
        self.pods
    }

    /// What hurt it most in the last fall, if nothing grows in this one because of it. Either it
    /// has the answer to that already, or there is none.
    pub(crate) fn left_be(&self) -> Option<Tactic> {
        self.left_be
    }

    /// The watcher got home in the warning, with the harm done since the last one. If nothing
    /// hurt a nest, there is no lesson.
    pub(crate) fn learn(&mut self, harm: &Harm) {
        self.lesson = harm.most();
    }

    /// The calm before this fall begins. Returns what new pods grow against, if any do.
    pub(crate) fn grow(&mut self, fall: u32) -> Option<Tactic> {
        let lesson = self.lesson.take();
        let against = lesson.filter(|one| one.opens().is_some() && self.answered != Some(*one));
        self.left_be = lesson.filter(|_| against.is_none());
        self.pods = against.map(|against| Pods {
            against,
            hatch_after_fall: fall,
        });
        against
    }

    /// This fall is over. Returns the answer that hatched, which takes the place of the last one.
    pub(crate) fn hatch(&mut self, fall: u32) -> Option<Tactic> {
        let pods = self.pods.take_if(|pods| pods.hatch_after_fall <= fall)?;
        self.answered = Some(pods.against);
        self.answered
    }

    /// What the hive will be like if nobody breaks its pods, or `None` while none grow.
    pub(crate) fn once_hatched(&self) -> Option<Self> {
        let mut later = self.clone();
        later.hatch(u32::MAX).map(|_| later)
    }

    /// The player broke the pods, so nothing hatches from them. The answer from before stays.
    pub(crate) fn break_pods(&mut self) {
        self.pods = None;
    }

    /// How much of its usual harm a tactic does.
    pub(crate) fn percent_done(&self, tactic: Tactic, rules: &LearningRules) -> u32 {
        if self.answered == Some(tactic) {
            rules.answered_percent
        } else if self.answered.and_then(Tactic::opens) == Some(tactic) {
            rules.opened_percent
        } else {
            100
        }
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
        answered_percent: 40,
        opened_percent: 170,
    };

    /// Plays whole falls from 1 on, each with this harm, and gives what counts after each.
    fn play(hive: &mut Hive, falls: &[&[(Tactic, u32)]]) -> Vec<Option<Tactic>> {
        let falls = (1..).zip(falls);
        let after = falls.map(|(fall, parts)| {
            hive.grow(fall);
            let mut harm = Harm::default();
            for &(tactic, health) in *parts {
                harm.add(tactic, health);
            }
            hive.learn(&harm);
            hive.hatch(fall);
            hive.answered
        });
        after.collect()
    }

    fn answers(falls: &[&[(Tactic, u32)]]) -> Vec<Option<Tactic>> {
        play(&mut Hive::default(), falls)
    }

    #[test]
    fn answers_what_did_the_most_one_fall_later() {
        let (guns, crews): (&[_], &[_]) = (&[(Breaking, 49), (Guns, 51)], &[(Breaking, 1)]);
        assert_eq!(
            answers(&[guns, guns, crews, crews, crews]),
            [None, Some(Guns), Some(Guns), Some(Breaking), Some(Breaking)]
        );
        // As much from both counts as crews.
        let both: &[_] = &[(Guns, 7), (Breaking, 7)];
        assert_eq!(answers(&[both, &[]]), [None, Some(Breaking)]);
    }

    #[test]
    fn a_fall_without_a_lesson_leaves_the_answer() {
        let guns: &[_] = &[(Guns, 1)];
        let called: &[_] = &[(Guns, 4), (Breaking, 4), (Lures, 5)];
        assert_eq!(
            answers(&[guns, &[], &[], called, called]),
            [None, Some(Guns), Some(Guns), Some(Guns), Some(Guns)]
        );
        assert_eq!(answers(&[called, called, called]), [None; 3]);
    }

    #[test]
    fn says_why_nothing_grows() {
        let mut hive = Hive::default();
        play(&mut hive, &[&[(Guns, 9)], &[(Guns, 9)]]);
        assert_eq!(hive.left_be(), None);
        assert_eq!(hive.grow(3), None);
        assert_eq!(hive.left_be(), Some(Guns));
        assert!(hive.is_possible(3));
        // A fall without harm says nothing about guns.
        assert_eq!(hive.grow(4), None);
        assert_eq!(hive.left_be(), None);
        hive.lesson = Some(Lures);
        assert_eq!(hive.grow(4), None);
        assert_eq!(hive.left_be(), Some(Lures));
        hive.lesson = Some(Breaking);
        assert_eq!(hive.grow(5), Some(Breaking));
        assert_eq!(hive.left_be(), None);
    }

    #[test]
    fn an_answer_counts_only_once_its_pods_hatch() {
        let mut hive = Hive::default();
        play(&mut hive, &[&[(Breaking, 9)]]);
        assert_eq!(hive.once_hatched(), None);
        assert_eq!(hive.grow(2), Some(Breaking));
        assert_eq!(hive.percent_done(Breaking, &RULES), 100);
        let later = hive.once_hatched().unwrap();
        assert_eq!(later.percent_done(Breaking, &RULES), 40);
        assert_eq!(hive.hatch(1), None);
        assert_eq!(hive.hatch(2), Some(Breaking));
        assert_eq!(hive, later);
        assert_eq!(hive.hatch(3), None);
    }

    #[test]
    fn broken_pods_come_back_only_with_a_new_lesson() {
        let mut hive = Hive::default();
        play(&mut hive, &[&[(Breaking, 9)], &[]]);
        hive.lesson = Some(Guns);
        assert_eq!(hive.grow(3), Some(Guns));
        hive.break_pods();
        assert_eq!(hive.hatch(3), None);
        assert_eq!(hive.answered, Some(Breaking));
        assert_eq!(hive.grow(4), None);
        hive.lesson = Some(Guns);
        assert_eq!(hive.grow(5), Some(Guns));
    }

    #[test]
    fn each_answer_opens_the_other_tactic() {
        let percents = |answered| {
            let hive = Hive {
                answered,
                ..Hive::default()
            };
            [Breaking, Guns, Drones, Lures].map(|tactic| hive.percent_done(tactic, &RULES))
        };
        assert_eq!(percents(None), [100; 4]);
        assert_eq!(percents(Some(Breaking)), [40, 170, 100, 100]);
        assert_eq!(percents(Some(Guns)), [170, 40, 100, 100]);
    }

    #[test]
    fn no_tactic_is_ever_switched_off() {
        let hive = Hive {
            answered: Some(Guns),
            ..Hive::default()
        };
        assert_eq!(hive.harm_done(Guns, 100, &RULES), 40);
        assert_eq!(hive.harm_done(Guns, 1, &RULES), 1);
        assert_eq!(hive.harm_done(Guns, 0, &RULES), 0);
    }
}
