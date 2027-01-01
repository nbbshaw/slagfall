//! How a rival company picks the one move it announces each fall.
//!
//! It scores every move it could make and takes the best, so what it does follows from what it
//! wants and from what the player did lately.

/// What a company is on this planet for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Want {
    Metal,
    Land,
    People,
}

/// A side in the politics of the player's own company.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Faction {
    /// Settle every region.
    Homesteaders,
    /// Stop the slagfall.
    Skymenders,
    /// Launch the next ship.
    Voyagers,
}

/// If two moves score the same, the earlier here is made, so changing the order changes results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Move {
    ClaimRegion,
    BidForRareMetal,
    OfferDeal,
    AskForHelp,
    GuardBorder,
    CourtColony,
}

impl Move {
    const ALL: [Self; 6] = [
        Self::ClaimRegion,
        Self::BidForRareMetal,
        Self::OfferDeal,
        Self::AskForHelp,
        Self::GuardBorder,
        Self::CourtColony,
    ];
}

/// Why a company made its move, for it to say so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reason {
    /// It is what this company came for.
    Want,
    YouTookRegions,
    YouSoldRareMetal,
    YouKeptDeals,
    Trust,
    Distrust,
    FallHitIt,
    ColonyUnhappy,
    YourLargestFaction,
    /// Nothing spoke for it more than for any other time.
    Routine,
}

/// What the player did in the last eight falls.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Deeds {
    pub(crate) regions_taken: u32,
    pub(crate) rare_metal_sold: u32,
    pub(crate) deals_kept: u32,
}

/// What a company knows when it decides.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Situation {
    pub(crate) want: Want,
    /// From 0 to 10. A new company starts at 5.
    pub(crate) trust: i32,
    pub(crate) last_move: Option<Move>,
    /// `None` if it never made a claim.
    pub(crate) falls_since_claim: Option<u32>,
    /// It can pay for a bid and keep its reserve.
    pub(crate) can_bid: bool,
    pub(crate) hit_by_fall: bool,
    /// A colony of the player's is unhappy enough to listen.
    pub(crate) colony_would_listen: bool,
    pub(crate) deeds: Deeds,
    /// Of the player's company. `None` before its first meeting.
    pub(crate) largest_faction: Option<Faction>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    pub(crate) kind: Move,
    pub(crate) score: i32,
    pub(crate) because: Reason,
}

/// The points for each move, before anything speaks for or against it, and what changes them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CompanyRules {
    pub(crate) claim: i32,
    pub(crate) bid: i32,
    pub(crate) deal: i32,
    pub(crate) help: i32,
    pub(crate) guard: i32,
    pub(crate) court: i32,
    /// Added to the move that gets a company what it wants.
    pub(crate) want: i32,
    /// Added to the move that fits the largest faction of the player's company.
    pub(crate) faction: i32,
    /// Taken off the move it made last fall, so that it varies.
    pub(crate) repeat: i32,
    /// The most that trust, or any one kind of deed, can add or take off.
    pub(crate) most: i32,
    pub(crate) rare_metal_for_a_point: u32,
    pub(crate) falls_between_claims: u32,
    /// The lowest trust at which it bids or offers a deal. Below this it guards its border.
    pub(crate) trades_from_trust: i32,
}

/// The trust of a company that neither likes nor dislikes the player.
const NEUTRAL: i32 = 5;

impl Situation {
    /// The best move, or `None` if there is nothing it could do.
    pub(crate) fn choose(&self, rules: &CompanyRules) -> Option<Choice> {
        let mut best: Option<Choice> = None;
        for kind in Move::ALL {
            if !self.allows(kind, rules) {
                continue;
            }
            let choice = self.weigh(kind, rules);
            if best.is_none_or(|best| choice.score > best.score) {
                best = Some(choice);
            }
        }
        best
    }

    fn allows(&self, kind: Move, rules: &CompanyRules) -> bool {
        match kind {
            Move::ClaimRegion => self
                .falls_since_claim
                .is_none_or(|falls| falls >= rules.falls_between_claims),
            Move::BidForRareMetal => self.can_bid && self.trust >= rules.trades_from_trust,
            Move::OfferDeal => self.trust >= rules.trades_from_trust,
            Move::AskForHelp => self.hit_by_fall,
            Move::GuardBorder => self.trust < rules.trades_from_trust,
            Move::CourtColony => self.want == Want::People && self.colony_would_listen,
        }
    }

    fn weigh(&self, kind: Move, rules: &CompanyRules) -> Choice {
        let trust = (self.trust - NEUTRAL).clamp(-rules.most, rules.most);
        let points = |deeds: u32| deeds.min(rules.most as u32) as i32;
        let wants = |want| (Reason::Want, if self.want == want { rules.want } else { 0 });
        let faction = |faction| {
            let fits = self.largest_faction == Some(faction);
            (
                Reason::YourLargestFaction,
                if fits { rules.faction } else { 0 },
            )
        };
        let deeds = &self.deeds;
        // What the move is worth by itself, the usual reason for it, and what else counts.
        let (base, usual, extras) = match kind {
            Move::ClaimRegion => (
                rules.claim,
                Reason::Routine,
                vec![
                    wants(Want::Land),
                    (Reason::YouTookRegions, points(deeds.regions_taken)),
                    (Reason::Distrust, -trust),
                    faction(Faction::Homesteaders),
                ],
            ),
            Move::BidForRareMetal => {
                let sold = points(deeds.rare_metal_sold / rules.rare_metal_for_a_point);
                (
                    rules.bid,
                    Reason::Routine,
                    vec![
                        wants(Want::Metal),
                        (Reason::YouSoldRareMetal, sold),
                        faction(Faction::Voyagers),
                    ],
                )
            }
            Move::OfferDeal => (
                rules.deal,
                Reason::Routine,
                vec![
                    (Reason::YouKeptDeals, points(deeds.deals_kept)),
                    (Reason::Trust, trust),
                    faction(Faction::Skymenders),
                ],
            ),
            Move::AskForHelp => (rules.help + trust, Reason::FallHitIt, vec![]),
            Move::GuardBorder => (rules.guard - trust, Reason::Distrust, vec![]),
            Move::CourtColony => (rules.court, Reason::ColonyUnhappy, vec![]),
        };
        // The strongest reason, or the first of those.
        let mut because = (usual, 0);
        for &extra in &extras {
            if extra.1 > because.1 {
                because = extra;
            }
        }
        let mut score = base + extras.iter().map(|(_, points)| points).sum::<i32>();
        if self.last_move == Some(kind) {
            score -= rules.repeat;
        }
        Choice {
            kind,
            score,
            because: because.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: CompanyRules = CompanyRules {
        claim: 2,
        bid: 2,
        deal: 3,
        help: 6,
        guard: 4,
        court: 8,
        want: 2,
        faction: 1,
        repeat: 3,
        most: 3,
        rare_metal_for_a_point: 10,
        falls_between_claims: 4,
        trades_from_trust: 4,
    };

    fn stranger(want: Want) -> Situation {
        Situation {
            want,
            trust: NEUTRAL,
            last_move: None,
            falls_since_claim: None,
            can_bid: true,
            hit_by_fall: false,
            colony_would_listen: false,
            deeds: Deeds::default(),
            largest_faction: None,
        }
    }

    fn choice(kind: Move, score: i32, because: Reason) -> Option<Choice> {
        Some(Choice {
            kind,
            score,
            because,
        })
    }

    /// The moves over 24 falls against a player who always plays the same way.
    fn play(mut company: Situation) -> Vec<Move> {
        let mut moves = Vec::new();
        for _ in 0..24 {
            let kind = company
                .choose(&RULES)
                .expect("there is always a move here")
                .kind;
            company.falls_since_claim = match kind {
                Move::ClaimRegion => Some(1),
                _ => company.falls_since_claim.map(|falls| falls + 1),
            };
            company.last_move = Some(kind);
            moves.push(kind);
        }
        moves
    }

    fn count(moves: &[Move], kind: Move) -> usize {
        moves.iter().filter(|&&other| other == kind).count()
    }

    #[test]
    fn a_stranger_gets_what_the_company_came_for() {
        let first = |want| stranger(want).choose(&RULES);
        assert_eq!(
            first(Want::Land),
            choice(Move::ClaimRegion, 4, Reason::Want)
        );
        assert_eq!(
            first(Want::Metal),
            choice(Move::BidForRareMetal, 4, Reason::Want)
        );
        assert_eq!(
            first(Want::People),
            choice(Move::OfferDeal, 3, Reason::Routine)
        );
    }

    #[test]
    fn a_trader_is_only_bid_for_and_dealt_with() {
        let moves = play(Situation {
            trust: 8,
            deeds: Deeds {
                rare_metal_sold: 30,
                deals_kept: 3,
                ..Deeds::default()
            },
            ..stranger(Want::Metal)
        });
        assert_eq!(count(&moves, Move::BidForRareMetal), 12);
        assert_eq!(count(&moves, Move::OfferDeal), 12);
    }

    #[test]
    fn a_fighter_is_guarded_against() {
        for want in [Want::Metal, Want::Land, Want::People] {
            let fighter = Situation {
                trust: 1,
                ..stranger(want)
            };
            let moves = play(fighter);
            assert_eq!(count(&moves, Move::GuardBorder), 18);
            assert_eq!(count(&moves, Move::ClaimRegion), 6);
        }
    }

    #[test]
    fn the_largest_faction_tips_the_scales() {
        let company = |largest_faction| Situation {
            largest_faction,
            ..stranger(Want::People)
        };
        let choose = |faction| company(Some(faction)).choose(&RULES);
        assert_eq!(
            choose(Faction::Skymenders),
            choice(Move::OfferDeal, 4, Reason::YourLargestFaction)
        );
        // 3 for a claim, as for a deal, and then the claim comes first.
        assert_eq!(
            choose(Faction::Homesteaders),
            choice(Move::ClaimRegion, 3, Reason::YourLargestFaction)
        );
        assert_eq!(
            choose(Faction::Voyagers),
            choice(Move::BidForRareMetal, 3, Reason::YourLargestFaction)
        );
    }

    #[test]
    fn a_fast_expander_meets_claims_bids_and_deals() {
        let moves = play(Situation {
            deeds: Deeds {
                regions_taken: 3,
                ..Deeds::default()
            },
            ..stranger(Want::Metal)
        });
        for kind in [Move::ClaimRegion, Move::BidForRareMetal, Move::OfferDeal] {
            assert!(count(&moves, kind) >= 4, "{kind:?} in {moves:?}");
        }
    }

    #[test]
    fn says_which_deed_counted_most() {
        let company = Situation {
            deeds: Deeds {
                regions_taken: 9,
                ..Deeds::default()
            },
            ..stranger(Want::Land)
        };
        // 2, and 2 for what it wants, and no more than 3 for the regions.
        assert_eq!(
            company.choose(&RULES),
            choice(Move::ClaimRegion, 7, Reason::YouTookRegions)
        );
    }

    #[test]
    fn trust_counts_for_no_more_than_three() {
        for (trust, score) in [(4, 5), (3, 4), (0, 3)] {
            let company = Situation {
                trust,
                hit_by_fall: true,
                ..stranger(Want::People)
            };
            assert_eq!(company.weigh(Move::AskForHelp, &RULES).score, score);
        }
        let friend = Situation {
            trust: 10,
            ..stranger(Want::Land)
        };
        assert_eq!(friend.weigh(Move::OfferDeal, &RULES).score, 6);
        assert_eq!(friend.weigh(Move::ClaimRegion, &RULES).score, 1);
    }

    #[test]
    fn a_company_hit_by_a_fall_asks_for_help() {
        let company = Situation {
            hit_by_fall: true,
            ..stranger(Want::Land)
        };
        assert_eq!(
            company.choose(&RULES),
            choice(Move::AskForHelp, 6, Reason::FallHitIt)
        );
    }

    #[test]
    fn guards_its_border_more_the_less_it_trusts() {
        for (trust, score) in [(3, 6), (2, 7), (0, 7)] {
            let company = Situation {
                trust,
                ..stranger(Want::People)
            };
            assert_eq!(company.weigh(Move::GuardBorder, &RULES).score, score);
        }
    }

    #[test]
    fn makes_only_moves_it_is_allowed() {
        let company = Situation {
            falls_since_claim: Some(3),
            can_bid: false,
            trust: 4,
            ..stranger(Want::Land)
        };
        assert_eq!(company.choose(&RULES).unwrap().kind, Move::OfferDeal);

        let listening = Situation {
            colony_would_listen: true,
            ..stranger(Want::People)
        };
        assert_eq!(
            listening.choose(&RULES),
            choice(Move::CourtColony, 8, Reason::ColonyUnhappy)
        );
        let after_metal = Situation {
            want: Want::Metal,
            ..listening
        };
        assert_ne!(after_metal.choose(&RULES).unwrap().kind, Move::CourtColony);
    }

    #[test]
    fn always_has_a_move() {
        // A deal needs trust 4 or more and a guard 3 or less, so one of them is always allowed.
        for trust in 0..=10 {
            let company = Situation {
                trust,
                falls_since_claim: Some(1),
                can_bid: false,
                ..stranger(Want::Land)
            };
            assert!(company.choose(&RULES).is_some());
        }
    }
}
