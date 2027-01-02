//! The kinds of fall, and the numbers in `game/data/shapes.json`. A kind says how the slag of a
//! fall is split into pieces, and never how much slag there is.

use serde::{Deserialize, Serialize};
use slagfall_planet::Region;

use super::{FallRules, Zone, split};
use crate::random::Random;
use crate::rules::in_range;
use crate::sim::Sim;
use crate::{EventKind, Phase, Rules};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FallKind {
    Ordinary,
    /// Many small pieces, with one large one among them.
    Shower,
    /// As few pieces as the slag can make, all large.
    Hammer,
}

/// What the player is told about the next fall as calm begins, before the zones are known.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct FallNews {
    pub fall: u32,
    pub kind: FallKind,
    /// The sizes of all the pieces added up.
    pub total_size: u32,
    pub pieces: u32,
    /// The size of a piece that is still to come and whose zone looks small.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hidden_size: Option<u32>,
    /// The kind of the fall after this one, so that there is time to get ready for it. Left out
    /// when this is the last one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub then: Option<FallKind>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ShapeEvent {
    /// As calm begins.
    FallAnnounced(FallNews),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeRules {
    /// The kinds of the falls after the first, which is always ordinary. The seed decides their
    /// order. If the run has more falls, all of these come again, in a new order.
    pub kinds: Vec<FallKind>,
    /// The size of the one large piece in a shower. The others are of size 1, and the zones all
    /// look like that. The player knows only that one of them is not.
    pub shower_large_size: u32,
    /// The largest size in a hammer.
    pub hammer_size: u32,
}

impl ShapeRules {
    pub(crate) fn check(&self, falls: &FallRules, last_fall: u32) -> Result<(), String> {
        in_range("the number of kinds", self.kinds.len(), 1, 100)?;
        in_range("shower_large_size", self.shower_large_size, 2, 10)?;
        in_range("hammer_size", self.hammer_size, 2, 10)?;
        for fall in 1..=last_fall {
            let name = format!("the total slag in fall {fall}");
            in_range(&name, falls.slag_in(fall), self.shower_large_size, 1000)?;
        }
        Ok(())
    }

    /// The kind of the `nth` of `falls` falls, both counted from 0 in this round of the list.
    fn kind_of(&self, seed: u64, round: u32, nth: usize, falls: usize) -> FallKind {
        let mut kinds = self.kinds.clone();
        // Falls count up from 1, so numbers from the top are free for this.
        Random::for_fall(seed, u32::MAX - round).shuffle(&mut kinds);
        // With fewer falls than kinds, one of each kind that is not ordinary goes first, and
        // ordinary ones are the first to be left out. The rest keep their order.
        let is_first = |at: usize| !kinds[..at].contains(&kinds[at]);
        let mut wanted: Vec<usize> = (0..kinds.len()).collect();
        wanted.sort_by_key(|&at| match kinds[at] {
            FallKind::Ordinary => 2,
            _ => u32::from(!is_first(at)),
        });
        wanted.truncate(falls);
        wanted.sort_unstable();
        kinds[wanted[nth]]
    }
}

impl Rules {
    /// What kind a fall is. The first is always ordinary, and so is a fall with weather or with a
    /// wave that marches through it, because one surprise in a fall is enough. The other falls share
    /// the kinds out between them.
    fn kind_of_fall(&self, seed: u64, region: &Region, fall: u32) -> FallKind {
        let is_plain = |fall: u32| {
            // Weather ends with the run, but a region can go on having falls after it.
            let weather = self.weather.as_ref().filter(|_| fall <= self.last_fall());
            let has_power = self.power.is_some();
            let waves = self.waves.as_ref().filter(|_| fall <= self.last_fall());
            fall > 1
                && !waves.is_some_and(|waves| waves.march_through(fall, self.last_fall()))
                && weather
                    .is_none_or(|weather| weather.in_fall(seed, region, has_power, fall).is_none())
        };
        let Some(shapes) = self.shapes.as_ref().filter(|_| is_plain(fall)) else {
            return FallKind::Ordinary;
        };
        let length = shapes.kinds.len() as u32;
        let round = (fall - 2) / length;
        let first = 2 + round * length;
        let mut last = first.saturating_add(length - 1);
        if fall <= self.last_fall() {
            last = last.min(self.last_fall());
        }
        let nth = (first..fall).filter(|&fall| is_plain(fall)).count();
        let falls = (first..=last).filter(|&fall| is_plain(fall)).count();
        shapes.kind_of(seed, round, nth, falls)
    }

    /// The largest piece of any kind of fall.
    pub(crate) fn largest_piece(&self) -> u32 {
        let shapes = self.shapes.as_ref();
        let of_kinds = shapes.map_or(0, |shapes| shapes.shower_large_size.max(shapes.hammer_size));
        self.falls.largest_size.max(of_kinds)
    }

    /// The most pieces that a fall can have, whatever its kind.
    pub(crate) fn most_pieces(&self, fall: u32) -> u32 {
        let slag = self.falls.slag_in(fall);
        let shower = |shapes: &ShapeRules| slag.saturating_sub(shapes.shower_large_size) + 1;
        let hammer = |shapes: &ShapeRules| slag.div_ceil(shapes.hammer_size);
        let of_kinds = |shapes| shower(shapes).max(hammer(shapes));
        let of_kinds = self.shapes.as_ref().map_or(0, of_kinds);
        self.falls.zones_in(fall).max(of_kinds)
    }

    /// The largest size a piece may grow to, and how many pieces there are.
    pub(crate) fn pieces(&self, seed: u64, region: &Region, fall: u32) -> Pieces {
        let falls = &self.falls;
        let kind = self.kind_of_fall(seed, region, fall);
        let (count, largest) = match (kind, &self.shapes) {
            (FallKind::Shower, Some(shapes)) => {
                let large = shapes.shower_large_size;
                (falls.slag_in(fall) - large + 1, large)
            }
            (FallKind::Hammer, Some(shapes)) => {
                let size = shapes.hammer_size;
                (falls.slag_in(fall).div_ceil(size), size)
            }
            _ => (falls.zones_in(fall), falls.largest_size),
        };
        Pieces {
            kind,
            count,
            largest,
        }
    }
}

pub(crate) struct Pieces {
    pub(super) kind: FallKind,
    pub(crate) count: u32,
    pub(crate) largest: u32,
}

impl Pieces {
    /// The largest that a piece may turn out to be, as far as the player can tell.
    pub(crate) fn at_worst(&self, likely_size: u32) -> u32 {
        match self.kind {
            FallKind::Shower => self.largest,
            _ => self.largest.min(likely_size + 1),
        }
    }

    /// The size of the one piece that looks small and is not, in a fall that has one.
    pub(crate) fn hidden_size(&self) -> Option<u32> {
        (self.kind == FallKind::Shower).then_some(self.largest)
    }

    pub(super) fn sizes(&self, slag: u32, random: &mut Random) -> Vec<u32> {
        if self.kind == FallKind::Shower {
            let mut sizes = vec![1; self.count as usize];
            sizes[random.below(self.count) as usize] = self.largest;
            return sizes;
        }
        split(slag, self.count, self.largest, random)
    }
}

impl Sim {
    /// Tells the player the kind of the coming fall. The first calm has no event, because the
    /// game starts in it, but the snapshot says the same.
    pub(crate) fn announce_fall(&mut self) {
        if let Some(news) = self.fall_news() {
            self.say(EventKind::Shape(ShapeEvent::FallAnnounced(news)));
        }
    }

    pub(crate) fn fall_news(&self) -> Option<FallNews> {
        self.rules.shapes.as_ref()?;
        let calm = self.clock.phase == Phase::Calm;
        if !calm && self.zones.is_empty() {
            return None;
        }
        let fall = self.clock.fall;
        let pieces = self.rules.pieces(self.seed, &self.region, fall);
        // Slag that a beacon called no longer hides anything.
        let hides = |zone: &Zone| zone.size == pieces.largest && zone.likely_size < zone.size;
        let hidden = calm || self.zones.iter().any(hides);
        Some(FallNews {
            fall,
            kind: pieces.kind,
            total_size: self.rules.falls.slag_in(fall),
            pieces: pieces.count,
            hidden_size: pieces.hidden_size().filter(|_| hidden),
            then: (fall < self.last_fall())
                .then(|| self.rules.kind_of_fall(self.seed, &self.region, fall + 1)),
        })
    }
}

#[cfg(test)]
mod tests {
    use slagfall_planet::Region;

    use crate::Replay;

    #[test]
    fn falls_after_the_last_of_the_run_have_a_kind_too() {
        let (_, text) = crate::RECORDINGS
            .into_iter()
            .find(|(name, _)| *name == "shapes.json")
            .unwrap();
        let replay: Replay = serde_json::from_str(text).unwrap();
        for seed in 0..20 {
            for fall in 1..=200 {
                assert!(replay.rules.pieces(seed, &Region::flat(), fall).count > 0);
            }
        }
    }
}
