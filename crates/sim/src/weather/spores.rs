//! The spore bloom: it eats metal that was left on the ground.

use super::{WeatherEvent, WeatherKind};
use crate::STEPS_PER_SECOND;
use crate::sim::Sim;

impl Sim {
    /// A crew that is gathering a pile the spores finish stops as if it had taken the last of it.
    pub(super) fn spores_eat(&mut self) {
        if self.weather_now() != Some(WeatherKind::SporeBloom) {
            return;
        }
        let Some(rules) = &self.rules.weather else {
            return;
        };
        let bite = rules.spore_bloom.metal_per_bite;
        let every = rules.spore_bloom.seconds_per_bite * STEPS_PER_SECOND;
        if !self.clock.step.is_multiple_of(every) {
            return;
        }
        let mut gone = Vec::new();
        for index in 0..self.salvage.piles.len() {
            let pile = &self.salvage.piles[index];
            // Rare metal in a cold pile is from a load that a crew dropped. Spores leave it.
            if pile.metal == 0 || !self.is_cold(pile) {
                continue;
            }
            let pile = &mut self.salvage.piles[index];
            let metal = bite.min(pile.metal);
            pile.metal -= metal;
            let (id, at, left) = (pile.id, pile.at, pile.metal);
            if left == 0 && pile.rare_metal == 0 {
                gone.push(id);
            }
            // Metal that nobody has found must not give itself away.
            if self.is_seen(at) {
                self.say_weather(WeatherEvent::SporesAteMetal {
                    pile: id,
                    x: at.x,
                    y: at.y,
                    metal,
                    left,
                });
            }
        }
        self.salvage.piles.retain(|pile| !gone.contains(&pile.id));
        for pile in gone {
            self.weather_forgets(pile);
        }
    }
}
