//! What the player used to hurt an opponent.

use serde::{Deserialize, Serialize};

/// A way to hurt an opponent. Shared points go to the earliest here, so changing the order
/// changes results.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tactic {
    Breaking,
    /// Only when aimed at the ground.
    Guns,
    Drones,
    Strikes,
    Lures,
}

impl Tactic {
    pub(crate) const ALL: [Self; 5] = [
        Self::Breaking,
        Self::Guns,
        Self::Drones,
        Self::Strikes,
        Self::Lures,
    ];
}

/// The health one opponent has lost to each tactic since it last took stock.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Harm([u32; Tactic::ALL.len()]);

impl Harm {
    pub(crate) fn add(&mut self, tactic: Tactic, health: u32) {
        let sum = &mut self.0[tactic as usize];
        *sum = sum.saturating_add(health);
    }

    /// What did the most harm, or the earliest of several that did. `None` if there was no harm.
    pub(crate) fn most(&self) -> Option<Tactic> {
        let most = *self.0.iter().max()?;
        let mut all = Tactic::ALL.into_iter().zip(self.0);
        all.find(|&(_, health)| health == most && most > 0)
            .map(|(tactic, _)| tactic)
    }

    /// The share of each tactic, in the order of [`Tactic::ALL`]. They are whole percents that
    /// add up to 100. `None` if there was no harm.
    pub(crate) fn shares(&self) -> Option<[u32; Tactic::ALL.len()]> {
        let total: u64 = self.0.iter().copied().map(u64::from).sum();
        if total == 0 {
            return None;
        }
        let hundredfold = self.0.map(|health| u64::from(health) * 100);
        let mut shares = hundredfold.map(|part| (part / total) as u32);
        // Rounding down leaves a few points over. They go to the parts that lost most by it.
        let mut order: Vec<usize> = (0..shares.len()).collect();
        order.sort_by_key(|&index| std::cmp::Reverse(hundredfold[index] % total));
        let left_over = 100 - shares.iter().sum::<u32>();
        for &index in &order[..left_over as usize] {
            shares[index] += 1;
        }
        Some(shares)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shares(harm: [u32; 5]) -> Option<[u32; 5]> {
        Harm(harm).shares()
    }

    #[test]
    fn shares_are_of_the_harm_done() {
        let mut harm = Harm::default();
        harm.add(Tactic::Guns, 30);
        harm.add(Tactic::Drones, 10);
        harm.add(Tactic::Guns, 30);
        harm.add(Tactic::Lures, 30);
        assert_eq!(harm.shares(), Some([0, 60, 10, 0, 30]));
    }

    #[test]
    fn the_earliest_of_equals_did_the_most() {
        let most = |harm| Harm(harm).most();
        assert_eq!(most([0; 5]), None);
        assert_eq!(most([3, 3, 0, 0, 3]), Some(Tactic::Breaking));
        assert_eq!(most([3, 4, 0, 0, 4]), Some(Tactic::Guns));
    }

    #[test]
    fn harm_never_runs_over() {
        let mut harm = Harm::default();
        harm.add(Tactic::Guns, u32::MAX);
        harm.add(Tactic::Guns, 1);
        assert_eq!(harm.shares(), Some([0, 100, 0, 0, 0]));
    }

    #[test]
    fn no_harm_has_no_shares() {
        assert_eq!(shares([0; 5]), None);
    }

    #[test]
    fn points_left_over_go_to_the_largest_remainder_and_then_the_earliest() {
        assert_eq!(shares([1, 1, 1, 0, 0]), Some([34, 33, 33, 0, 0]));
        // 14.3, 28.6 and 57.1 percent.
        assert_eq!(shares([1, 2, 4, 0, 0]), Some([14, 29, 57, 0, 0]));
    }

    #[test]
    fn shares_always_add_up_to_100() {
        for harm in [[7, 11, 13, 17, 19], [1; 5], [u32::MAX; 5]] {
            assert_eq!(shares(harm).unwrap().iter().sum::<u32>(), 100);
        }
        assert_eq!(shares([u32::MAX, 0, 0, 0, 1]), Some([100, 0, 0, 0, 0]));
    }
}
