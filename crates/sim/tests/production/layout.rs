//! Random regions full of buildings, and what happens to them.

use slagfall_sim::production::{BeltId, Deposit, Good, Plan, Production, SiteId};

/// Seeded randomness (SplitMix64), as in the simulation.
pub struct Random(pub u64);

impl Random {
    pub fn below(&mut self, limit: u32) -> u32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        (((z >> 32) * u64::from(limit)) >> 32) as u32
    }

    pub fn between(&mut self, low: u32, high: u32) -> u32 {
        low + self.below(high - low + 1)
    }
}

#[derive(Clone, Copy)]
pub struct Line {
    pub from: usize,
    pub to: usize,
    pub good: Good,
    pub goods_a_minute: u32,
    /// Steps an item needs from end to end. Only the item model looks at it.
    pub steps: u32,
}

/// Buildings and belts by number. The last building is the pad, which keeps everything.
pub struct Layout {
    pub plans: Vec<Plan>,
    pub lines: Vec<Line>,
}

pub const PAD_HOLDS: u32 = 100_000;

impl Layout {
    /// Drills, then workshops that use what earlier buildings make. Building number `n` makes
    /// goods number `n`, up to `most_made` at a time.
    pub fn random(random: &mut Random, drills: u32, workshops: u32, most_made: u32) -> Self {
        let makers = (drills + workshops) as usize;
        let mut layout = Self {
            plans: Vec::new(),
            lines: Vec::new(),
        };
        let mut used = vec![false; makers];
        for site in 0..makers {
            let mut takes: Vec<(Good, u32)> = Vec::new();
            if site >= drills as usize {
                for _ in 0..random.between(1, 2) {
                    let from = random.below(site as u32) as usize;
                    let good = Good(from as u16);
                    if takes.iter().all(|&(other, _)| other != good) {
                        used[from] = true;
                        takes.push((good, random.between(1, 3)));
                        layout.line(random, from, site);
                        // Sometimes a spare belt.
                        if random.below(4) == 0 {
                            layout.line(random, from, site);
                        }
                    }
                }
            }
            let dug = takes.is_empty() && random.below(3) > 0;
            layout.plans.push(Plan::Maker {
                takes,
                makes: (Good(site as u16), random.between(1, most_made)),
                batch_seconds: random.between(2, 13),
                holds: random.between(10, 40),
                deposit: dug.then(|| Deposit::new(random.between(60, 600))),
            });
        }
        for (site, used) in used.into_iter().enumerate() {
            if !used || random.below(3) == 0 {
                layout.line(random, site, makers);
            }
        }
        layout.plans.push(Plan::Store {
            goods: (0..makers as u16).map(Good).collect(),
            holds: PAD_HOLDS,
        });
        layout
    }

    fn line(&mut self, random: &mut Random, from: usize, to: usize) {
        self.lines.push(Line {
            from,
            to,
            good: Good(from as u16),
            goods_a_minute: [10, 20, 30, 60][random.below(4) as usize],
            steps: random.between(20, 120),
        });
    }

    pub fn pad(&self) -> usize {
        self.plans.len() - 1
    }

    pub fn build(&self) -> Region {
        let mut production = Production::new(0);
        let add = |plan: &Plan| production.add_site(plan.clone()).unwrap();
        let sites: Vec<SiteId> = self.plans.iter().map(add).collect();
        let add = |line: &Line| {
            let (from, to) = (sites[line.from], sites[line.to]);
            let added = production.add_belt(from, to, line.good, line.goods_a_minute);
            added.unwrap()
        };
        let belts = self.lines.iter().map(add).collect();
        Region {
            production,
            sites,
            belts,
        }
    }
}

#[derive(Clone)]
pub struct Region {
    pub production: Production,
    pub sites: Vec<SiteId>,
    pub belts: Vec<BeltId>,
}

/// Belts cut in each fall and mended some time after it, in order of time.
pub fn cuts(random: &mut Random, belts: usize, falls: u32) -> Vec<(u32, usize, bool)> {
    const CYCLE: u32 = 1950;
    let mut changes = Vec::new();
    for fall in 0..falls {
        for belt in 0..belts {
            if random.below(5) == 0 {
                let start = fall * CYCLE + 1050;
                let cut = start + random.below(300);
                changes.push((cut, belt, true));
                changes.push((start + 300 + random.below(600), belt, false));
            }
        }
    }
    changes.sort_unstable();
    changes
}
