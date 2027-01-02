//! Walls of cold slag. Each of the eight sides of the pad can have one. It takes as much
//! off the blast of slag that lands beyond it as it has health, and the rest goes on. Two
//! that face each other trap a blast between them.

mod rules;

use serde::{Deserialize, Serialize};

pub use rules::WallRules;

use crate::crews::Task;
use crate::falls::{Zone, forecast};
use crate::pad::Pad;
use crate::point::Point;
use crate::save::ensure;
use crate::shields::Toll;
use crate::sim::Sim;
use crate::{EventKind, FinishedReason, Phase, RefusedReason, Rules};

/// Raise this when what a save holds of this feature changes shape.
pub(crate) const VERSION: u32 = 2;

pub(crate) const SIDES: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Walls {
    /// By side: 0 is towards larger x, and then each eighth of a turn towards larger y.
    pub(crate) health: [u32; SIDES],
    /// The side the coming fall leans to, if the player has been told.
    pub(crate) leans_to: Option<u32>,
    /// Where a crew has stopped short of a trap in this calm or salvage, so the player knows.
    pub(crate) stopped: [bool; SIDES],
    /// What each wall still loses in this calm, once its wave is beaten or the calm is over.
    pub(crate) to_crumble: [u32; SIDES],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WallOrder {
    RaiseWall { crew: u32, side: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WallEvent {
    FallLeans {
        side: u32,
    },
    WallRaised {
        side: u32,
        crew: u32,
        x: i32,
        y: i32,
        health: u32,
        /// What it took, out of the slag or the store.
        metal: u32,
        /// The slag it was built from, or `None` for metal from the store.
        pile: Option<u32>,
    },
    /// The wall kept this blast from everything inside the ring.
    WallHeld {
        side: u32,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
        damage: u32,
        health: u32,
    },
    /// The wall fell. This much of the blast went on to what is behind it.
    WallFell {
        side: u32,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
        damage: u32,
        passed_percent: u32,
    },
    /// An enemy that a wall holds up hit it. The wall is gone if `health` is 0.
    WallStruck {
        side: u32,
        enemy: u32,
        x: i32,
        y: i32,
        damage: u32,
        health: u32,
    },
    /// Cold slag settles as calm begins, or once the wave of that calm is beaten. Nothing is left
    /// of the wall if `health` is 0.
    WallCrumbled {
        side: u32,
        x: i32,
        y: i32,
        damage: u32,
        health: u32,
    },
    /// Walls that face each other made this blast hit harder. `sides` has both of each pair.
    BlastTrapped {
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
        hits_as_size: u32,
        sides: Vec<u32>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WallsView {
    pub max_health: u32,
    /// Two walls that face each other trap a blast when both have more than this.
    pub most_without_trap: u32,
    /// How many sizes larger each such pair makes slag that lands between them.
    pub trapped_sizes: u32,
    /// What slag of size 1 takes off a wall.
    pub damage_per_size: u32,
    /// What every wall loses in each calm.
    pub crumbles: u32,
    pub metal_per_second: u32,
    /// What a crew adds for each metal from the store.
    pub health_per_metal: u32,
    /// The same for metal from slag on the wall's side.
    pub health_per_slag_metal: u32,
    /// The side the coming fall leans to, or `None` if the player is not told.
    pub leans_to: Option<u32>,
    /// All eight, built or not.
    pub sides: Vec<WallView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WallView {
    pub side: u32,
    pub x: i32,
    pub y: i32,
    pub health: u32,
    /// How much of that it loses once the wave of this calm is beaten, or the calm is over.
    pub to_crumble: u32,
    /// The wall across the pad, if the two trap blasts between them as they stand now.
    pub traps_with: Option<u32>,
    /// The wall across the pad, if this one would trap blasts with it once it is strong enough.
    pub would_trap_with: Option<u32>,
    /// Cold slag on this side that a crew would build from.
    pub slag: Option<u32>,
}

/// The part of a blast that is left once a wall has taken what it can.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rest {
    left: u32,
    of: u32,
}

impl Rest {
    pub(crate) const WHOLE: Self = Self { left: 1, of: 1 };

    pub(crate) fn is_nothing(self) -> bool {
        self.left == 0
    }

    /// What is left of this harm, rounded up so that a blast that goes on always does some.
    pub(crate) fn of(self, harm: u32) -> u32 {
        (u64::from(harm) * u64::from(self.left)).div_ceil(u64::from(self.of)) as u32
    }
}

/// What a second of work did for a wall.
pub(crate) struct Added {
    pub(crate) metal: u32,
    /// The slag that the metal came from, or `None` for the store.
    pub(crate) pile: Option<u32>,
    /// What the wall has now.
    pub(crate) health: u32,
    is_done: bool,
}

impl Walls {
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        rules.walls.as_ref().map(|_| Self {
            health: [0; SIDES],
            leans_to: None,
            stopped: [false; SIDES],
            to_crumble: [0; SIDES],
        })
    }

    /// The health that a wall still has for the next fall.
    fn lasting(&self, side: usize) -> u32 {
        self.health[side] - self.to_crumble[side]
    }

    /// How much lasting health a crew gives this wall. Unless told to go on, it stops short of a
    /// trap that is not there yet.
    fn limit(&self, rules: &WallRules, side: usize, may_trap: bool) -> u32 {
        let would_trap = self.can_trap(rules, facing(side)) && !self.can_trap(rules, side);
        if would_trap && !may_trap {
            rules.traps_from_health - 1
        } else {
            rules.health
        }
    }

    /// Whether this wall and the one across the pad are both strong enough to trap a blast.
    fn trap(&self, rules: &WallRules, side: usize) -> bool {
        self.can_trap(rules, side) && self.can_trap(rules, facing(side))
    }

    /// Whether this wall is strong enough to trap a blast, if there is one across the pad. What
    /// is about to crumble does not count, because no slag falls before it does.
    fn can_trap(&self, rules: &WallRules, side: usize) -> bool {
        rules.trapped_sizes > 0 && self.lasting(side) >= rules.traps_from_health
    }
}

/// Which eighth of the circle around the pad this place is in.
pub(crate) fn side_of(pad: Point, at: Point) -> usize {
    let (dx, dy) = (i64::from(at.x - pad.x), i64::from(at.y - pad.y));
    let (wide, high) = (dx.abs(), dy.abs());
    // 5/12 is close to the tangent of a sixteenth of a turn.
    if 12 * high <= 5 * wide {
        if dx >= 0 { 0 } else { 4 }
    } else if 12 * wide <= 5 * high {
        if dy >= 0 { 2 } else { 6 }
    } else {
        match (dx > 0, dy > 0) {
            (true, true) => 1,
            (false, true) => 3,
            (false, false) => 5,
            (true, false) => 7,
        }
    }
}

fn facing(side: usize) -> usize {
    (side + SIDES / 2) % SIDES
}

fn place(rules: &WallRules, pad: &Pad, side: usize) -> Point {
    // 181/256 is close to the sine of an eighth of a turn.
    let (straight, slanted) = (rules.distance, rules.distance * 181 / 256);
    let (x, y) = [
        (straight, 0),
        (slanted, slanted),
        (0, straight),
        (-slanted, slanted),
        (-straight, 0),
        (-slanted, -slanted),
        (0, -straight),
        (slanted, -slanted),
    ][side];
    pad.offset(x, y)
}

impl Sim {
    pub(crate) fn wall_order(&mut self, order: &WallOrder) -> Result<(), RefusedReason> {
        let WallOrder::RaiseWall { crew, side } = *order;
        let (Some(rules), Some(walls)) = (&self.rules.walls, &self.walls) else {
            return Err(RefusedReason::SwitchedOff);
        };
        if side as usize >= SIDES {
            return Err(RefusedReason::NoSuchSide);
        }
        if !matches!(self.clock.phase, Phase::Calm | Phase::Salvage) {
            return Err(RefusedReason::TooLate);
        }
        if walls.lasting(side as usize) == rules.health {
            return Err(RefusedReason::NothingToRepair);
        }
        let at = place(rules, &self.pad, side as usize);
        // A second order, once a crew has stopped short of a trap, means the player wants it.
        let may_trap = walls.stopped[side as usize];
        self.order_crew(crew, Task::RaiseWall { side, may_trap }, at)
    }

    /// The cold slag nearest to the wall on this side, if any is near enough to the pad.
    fn slag_for_wall(&self, rules: &WallRules, side: usize) -> Option<usize> {
        let pad = self.pad.at;
        let wall = place(rules, &self.pad, side);
        let distance = |at: Point| {
            let (dx, dy) = (i64::from(at.x - wall.x), i64::from(at.y - wall.y));
            dx * dx + dy * dy
        };
        let piles = self.salvage.piles.iter().enumerate();
        let usable = piles.filter(|(_, pile)| {
            pile.size > 0
                && pile.rare_metal == 0
                && pile.metal > 0
                && pad.within(rules.slag_reach, pile.at)
                && side_of(pad, pile.at) == side
                && self.is_seen(pile.at)
        });
        let nearest = usable.min_by_key(|(_, pile)| (distance(pile.at), pile.id));
        nearest.map(|(index, _)| index)
    }

    /// One second of work by a crew.
    pub(crate) fn raise_wall(&mut self, index: usize, side: u32, may_trap: bool) {
        let (Some(rules), Some(walls)) = (&self.rules.walls, &self.walls) else {
            return;
        };
        let place = side as usize;
        let limit = walls.limit(rules, place, may_trap);
        let reason = if limit == rules.health {
            FinishedReason::Raised
        } else {
            FinishedReason::WouldTrap
        };
        if walls.lasting(place) >= limit {
            self.finish_wall(index, place, reason);
            return;
        }
        let Some(added) = self.add_to_wall(place, may_trap, 0) else {
            self.finish(index, FinishedReason::NoMetal);
            return;
        };
        let crew = &self.crews[index];
        self.say(EventKind::Walls(WallEvent::WallRaised {
            side,
            crew: crew.id,
            x: crew.at.x,
            y: crew.at.y,
            health: added.health,
            metal: added.metal,
            pile: added.pile,
        }));
        if added.is_done {
            self.finish_wall(index, place, reason);
        }
    }

    /// The walls that still stand and could have more health, and where each one is. Empty while
    /// nobody may be sent to raise one. One that fell waits for a crew, and so does one that would
    /// trap a blast if it had more.
    pub(crate) fn walls_to_mend(&self) -> impl Iterator<Item = (u32, Point)> {
        let both = self.rules.walls.as_ref().zip(self.walls.as_ref());
        let both = both.filter(|_| matches!(self.clock.phase, Phase::Calm | Phase::Salvage));
        both.into_iter().flat_map(|(rules, walls)| {
            let sides = (0..SIDES).filter(|&side| {
                walls.health[side] > 0 && walls.lasting(side) < walls.limit(rules, side, false)
            });
            sides.map(|side| (side as u32, place(rules, &self.pad, side)))
        })
    }

    /// What a crew adds to a wall in a second, which must be less than it may have. Metal
    /// from the store is used only above `floor`. `None` if there is none.
    pub(crate) fn add_to_wall(
        &mut self,
        place: usize,
        may_trap: bool,
        floor: u32,
    ) -> Option<Added> {
        let (rules, walls) = (self.rules.walls.clone()?, self.walls.as_ref()?);
        let missing = (walls.limit(&rules, place, may_trap)).saturating_sub(walls.lasting(place));
        let slag = self.slag_for_wall(&rules, place);
        let gives = match slag {
            Some(_) => rules.health_per_slag_metal,
            None => rules.health_per_metal,
        };
        let needed = missing.div_ceil(gives).min(rules.metal_per_second);
        let (used, pile) = if let Some(slag) = slag {
            let pile = &mut self.salvage.piles[slag];
            let used = needed.min(pile.metal);
            pile.metal -= used;
            let (id, empty) = (pile.id, pile.metal == 0);
            if empty {
                self.salvage.piles.remove(slag);
                self.weather_forgets(id);
            }
            (used, Some(id))
        } else {
            let used = needed.min(self.salvage.metal.saturating_sub(floor));
            self.salvage.metal -= used;
            (used, None)
        };
        if used == 0 {
            return None;
        }
        let added = (used * gives).min(missing);
        let mut health = 0;
        if let Some(walls) = &mut self.walls {
            // A wall can hold no more than this, so on a full one the old part gives way.
            health = (walls.health[place] + added).min(rules.health);
            walls.to_crumble[place] -= walls.health[place] + added - health;
            walls.health[place] = health;
        }
        Some(Added {
            metal: used,
            pile,
            health,
            is_done: added == missing,
        })
    }

    fn finish_wall(&mut self, index: usize, side: usize, reason: FinishedReason) {
        if reason == FinishedReason::WouldTrap
            && let Some(walls) = &mut self.walls
        {
            walls.stopped[side] = true;
        }
        self.finish(index, reason);
    }

    /// The wall between a blast and this place, what it would lose, and what it would leave of
    /// the blast. `None` if there is none.
    fn wall_between(&self, lands_at: Point, size: u32, at: Point) -> Option<(usize, u32, Rest)> {
        let (rules, walls) = (self.rules.walls.as_ref()?, self.walls.as_ref()?);
        let pad = self.pad.at;
        let inside = |at| pad.within(rules.distance, at);
        let side = side_of(pad, lands_at);
        if !inside(at) || inside(lands_at) || walls.health[side] == 0 {
            return None;
        }
        let blast = size * rules.damage_per_size;
        let damage = blast.min(walls.health[side]);
        let rest = Rest {
            left: blast - damage,
            of: blast.max(1),
        };
        Some((side, damage, rest))
    }

    /// What is left of this blast at a place it would reach. The wall pays once for each piece,
    /// and only if there is something behind it to save.
    pub(crate) fn past_wall(&mut self, zone: &Zone, at: Point, toll: &mut Toll) -> Rest {
        let paid = toll.past_wall;
        // The place decides whether the wall is in the way, also once it has paid or fallen.
        let Some(rules) = &self.rules.walls else {
            return Rest::WHOLE;
        };
        let pad = self.pad.at;
        if let Some(rest) = paid {
            let behind = pad.within(rules.distance, at);
            return if behind { rest } else { Rest::WHOLE };
        }
        let Some((side, damage, rest)) = self.wall_between(zone.lands_at, zone.size, at) else {
            return Rest::WHOLE;
        };
        toll.past_wall = Some(rest);
        let Point { x, y } = place(rules, &self.pad, side);
        let mut health = 0;
        if let Some(walls) = &mut self.walls {
            walls.health[side] -= damage;
            health = walls.health[side];
        }
        let (side, zone, size) = (side as u32, zone.id, zone.size);
        self.say(EventKind::Walls(if health > 0 {
            WallEvent::WallHeld {
                side,
                zone,
                x,
                y,
                size,
                damage,
                health,
            }
        } else {
            WallEvent::WallFell {
                side,
                zone,
                x,
                y,
                size,
                damage,
                passed_percent: rest.of(100),
            }
        }));
        rest
    }

    /// The walls that trap a blast from here, both of each pair.
    fn trapping_sides(&self, lands_at: Point) -> Vec<u32> {
        let (Some(rules), Some(walls)) = (&self.rules.walls, &self.walls) else {
            return Vec::new();
        };
        if !self.pad.at.within(rules.distance, lands_at) {
            return Vec::new();
        }
        let sides = (0..SIDES).filter(|&side| walls.trap(rules, side));
        sides.map(|side| side as u32).collect()
    }

    /// The size that slag of this size would hit as here, with the walls as they are now.
    pub(crate) fn hits_as_size(&self, lands_at: Point, size: u32) -> u32 {
        self.trapped_size(size, &self.trapping_sides(lands_at))
    }

    /// Whether a wall takes the whole blast of slag that hits as this size here, before any of it
    /// comes to the pad.
    pub(crate) fn wall_saves_pad(&self, lands_at: Point, hits_as_size: u32) -> bool {
        let between = self.wall_between(lands_at, hits_as_size, self.pad.at);
        between.is_some_and(|(.., rest)| rest.is_nothing())
    }

    fn trapped_size(&self, size: u32, sides: &[u32]) -> u32 {
        let each = self.rules.walls.as_ref();
        size + sides.len() as u32 / 2 * each.map_or(0, |rules| rules.trapped_sizes)
    }

    /// The size this slag hits as, which is larger if walls trap its blast.
    pub(crate) fn size_with_echo(&mut self, zone: &Zone) -> u32 {
        let sides = self.trapping_sides(zone.lands_at);
        if sides.is_empty() {
            return zone.size;
        }
        let hits_as_size = self.trapped_size(zone.size, &sides);
        self.say(EventKind::Walls(WallEvent::BlastTrapped {
            zone: zone.id,
            x: zone.lands_at.x,
            y: zone.lands_at.y,
            size: zone.size,
            hits_as_size,
            sides,
        }));
        hits_as_size
    }

    /// A calm or a salvage begins. The walls may have changed since a crew stopped at one, so
    /// each has to stop and be told again, also one that is at work.
    pub(crate) fn ask_again_before_a_trap(&mut self) {
        if let Some(walls) = &mut self.walls {
            walls.stopped = [false; SIDES];
        }
        for crew in &mut self.crews {
            if let Task::RaiseWall { may_trap, .. } = &mut crew.task {
                *may_trap = false;
            }
        }
    }

    /// Calm begins. What is left from the fall crumbles now, but if a wave is here, the walls
    /// stand until it is beaten.
    pub(crate) fn walls_begin_calm(&mut self) {
        if let (Some(rules), Some(walls)) = (&self.rules.walls, &mut self.walls) {
            walls.to_crumble = walls.health.map(|health| health.min(rules.crumbles));
        }
        if !self.has_wave_here() {
            self.crumble_walls();
        }
    }

    /// The wall that stops an enemy on its next step from the first place to the second. Those
    /// that are inside the ring already go on.
    pub(crate) fn wall_ahead(&self, from: Point, to: Point) -> Option<u32> {
        let (rules, walls) = (self.rules.walls.as_ref()?, self.walls.as_ref()?);
        let pad = self.pad.at;
        let inside = |at| pad.within(rules.distance, at);
        let side = side_of(pad, from);
        (inside(to) && !inside(from) && walls.health[side] > 0).then_some(side as u32)
    }

    /// The sides with a wall, and where it stands.
    pub(crate) fn standing_walls(&self) -> impl Iterator<Item = (u32, Point)> {
        let both = self.rules.walls.as_ref().zip(self.walls.as_ref());
        both.into_iter().flat_map(|(rules, walls)| {
            let standing = (0..SIDES).filter(|&side| walls.health[side] > 0);
            standing.map(|side| (side as u32, place(rules, &self.pad, side)))
        })
    }

    /// What is left from the fall takes the harm first, so what was raised in this calm lasts.
    pub(crate) fn strike_wall(&mut self, side: u32, enemy: u32, most: u32) {
        let (Some(rules), Some(walls)) = (&self.rules.walls, &mut self.walls) else {
            return;
        };
        let place_of = side as usize;
        let damage = most.min(walls.health[place_of]);
        walls.health[place_of] -= damage;
        walls.to_crumble[place_of] = walls.to_crumble[place_of].saturating_sub(damage);
        let health = walls.health[place_of];
        let Point { x, y } = place(rules, &self.pad, place_of);
        self.say(EventKind::Walls(WallEvent::WallStruck {
            side,
            enemy,
            x,
            y,
            damage,
            health,
        }));
    }

    /// The wave of this calm is beaten, or the calm is over. What was raised in it stays.
    pub(crate) fn crumble_walls(&mut self) {
        let (Some(rules), Some(walls)) = (&self.rules.walls, &mut self.walls) else {
            return;
        };
        let mut crumbled = Vec::new();
        for (side, health) in walls.health.iter_mut().enumerate() {
            let damage = std::mem::take(&mut walls.to_crumble[side]);
            if damage == 0 {
                continue;
            }
            *health -= damage;
            let Point { x, y } = place(rules, &self.pad, side);
            crumbled.push(WallEvent::WallCrumbled {
                side: side as u32,
                x,
                y,
                damage,
                health: *health,
            });
        }
        for event in crumbled {
            self.say(EventKind::Walls(event));
        }
    }

    /// As calm begins, tells which side the most slag is forecast for, counting the sides next
    /// to it for half. Only zones beyond the walls whose blast could reach the pad count. In a dust
    /// storm nobody knows a size, so each zone counts as the largest.
    pub(crate) fn tell_side(&mut self) {
        let inside = match &self.rules.walls {
            Some(rules) if rules.tells_side => rules.distance,
            _ => return,
        };
        let zones = forecast(
            self.seed,
            self.clock.fall,
            // When slag lands has no part in where.
            0,
            &self.rules,
            &self.region,
            self.pad.at,
        );
        let mut slag = [0; SIDES];
        for zone in &zones {
            let size = if self.hides_sizes(self.clock.fall) {
                self.rules.falls.largest_size
            } else {
                zone.likely_size
            };
            let blast = size as i32 * self.rules.falls.blast_radius_per_size;
            let reaches = blast + self.rules.pad.radius;
            // Walls do nothing for what lands inside them.
            if self.pad.at.within(reaches, zone.centre) && !self.pad.at.within(inside, zone.centre)
            {
                slag[side_of(self.pad.at, zone.centre)] += size;
            }
        }
        let leaning = |side: usize| {
            2 * slag[side] + slag[(side + 1) % SIDES] + slag[(side + SIDES - 1) % SIDES]
        };
        // The first of those that are equal.
        let side = (0..SIDES).rev().max_by_key(|&side| leaning(side));
        let side = side
            .filter(|&side| leaning(side) > 0)
            .map(|side| side as u32);
        if let Some(walls) = &mut self.walls {
            walls.leans_to = side;
        }
        if let Some(side) = side {
            self.say(EventKind::Walls(WallEvent::FallLeans { side }));
        }
    }

    /// The fall it was about is over.
    pub(crate) fn forget_side(&mut self) {
        if let Some(walls) = &mut self.walls {
            walls.leans_to = None;
        }
    }

    pub(crate) fn walls_view(&self) -> Option<WallsView> {
        let (rules, walls) = (self.rules.walls.as_ref()?, self.walls.as_ref()?);
        let view = |side: usize| {
            let Point { x, y } = place(rules, &self.pad, side);
            let slag = self.slag_for_wall(rules, side);
            let across = facing(side);
            WallView {
                side: side as u32,
                x,
                y,
                health: walls.health[side],
                to_crumble: walls.to_crumble[side],
                traps_with: walls.trap(rules, side).then_some(across as u32),
                would_trap_with: walls.can_trap(rules, across).then_some(across as u32),
                slag: slag.map(|index| self.salvage.piles[index].id),
            }
        };
        Some(WallsView {
            max_health: rules.health,
            most_without_trap: rules.traps_from_health - 1,
            trapped_sizes: rules.trapped_sizes,
            damage_per_size: rules.damage_per_size,
            crumbles: rules.crumbles,
            metal_per_second: rules.metal_per_second,
            health_per_metal: rules.health_per_metal,
            health_per_slag_metal: rules.health_per_slag_metal,
            leans_to: walls.leans_to,
            sides: (0..SIDES).map(view).collect(),
        })
    }

    pub(crate) fn is_at_wall(&self, side: u32, target: Point) -> bool {
        let rules = self.rules.walls.as_ref();
        rules.is_some_and(|rules| {
            (side as usize) < SIDES && target == place(rules, &self.pad, side as usize)
        })
    }

    pub(crate) fn check_saved_walls(&self) -> Result<(), String> {
        let fits = match (&self.rules.walls, &self.walls) {
            (None, None) => true,
            (Some(rules), Some(walls)) => {
                let waits = self.clock.phase == Phase::Calm && self.has_wave_here();
                walls.health.iter().all(|&health| health <= rules.health)
                    && (walls.to_crumble.iter().zip(&walls.health)).all(|(&less, &health)| {
                        less <= health.min(rules.crumbles) && (less == 0 || waits)
                    })
                    && walls.leans_to.is_none_or(|side| (side as usize) < SIDES)
            }
            _ => false,
        };
        ensure(fits, "the walls")
    }
}

#[cfg(test)]
mod tests {
    use slagfall_planet::Region;

    use super::*;
    use crate::{RECORDINGS, Replay};

    /// A step can end behind another wall than the one that it comes to.
    #[test]
    fn an_enemy_is_stopped_by_the_wall_it_stands_before() {
        let with_walls = |rules: &Rules| rules.walls.is_some();
        let replays = RECORDINGS
            .iter()
            .map(|(_, text)| Replay::from_json(text).unwrap());
        let rules = replays.map(|replay| replay.rules).find(with_walls).unwrap();
        let ring = rules.walls.as_ref().unwrap().distance;
        let mut sim = Sim::new(1, rules, Region::flat()).unwrap();
        let pad = sim.pad.at;
        let at = |x: i32, y: i32| Point {
            x: pad.x + x,
            y: pad.y + y,
        };
        // Either side of the border between the first two sides.
        let (from, to) = (at(ring, ring * 2 / 5), at(ring / 2, ring / 3));
        assert_eq!((side_of(pad, from), side_of(pad, to)), (0, 1));
        for (raised, stopped_by) in [(0, Some(0)), (1, None)] {
            let health = &mut sim.walls.as_mut().unwrap().health;
            health.fill(0);
            health[raised] = 1;
            assert_eq!(sim.wall_ahead(from, to), stopped_by);
        }
        sim.walls.as_mut().unwrap().health.fill(1);
        assert_eq!(sim.wall_ahead(to, pad), None, "it is inside already");
    }
}
