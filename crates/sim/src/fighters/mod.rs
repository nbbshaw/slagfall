//! Machines that fight for the player, so that crews can gather, build and repair. Players know
//! them as guard rigs.
//!
//! A fighter drives where the player sends it, holds that place and shoots at any enemy in reach.
//! Enemies stop for it. It shelters from slag at the outpost, and mends there.

mod messages;
mod rules;

use serde::{Deserialize, Serialize};

pub use messages::{FighterEvent, FighterOrder, FighterView, FightersView, HomeReason};
pub use rules::FighterRules;

use crate::falls::Zone;
use crate::point::Point;
use crate::salvage::Pile;
use crate::save::{ensure, is_on_map};
use crate::shields::Toll;
use crate::sim::{Sim, on_map};
use crate::walls::Rest;
use crate::waves::By;
use crate::{
    Corner, EventKind, Phase, RefusedReason, STEPS_PER_SECOND, SavedReason, StoreEvent,
    UNITS_PER_TILE, UpgradeTarget,
};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 2;

/// Where the members of a group stand, from the place they were sent to. Later ones share
/// the places again.
const PLACES: [(i32, i32); 9] = [
    (0, 0),
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (-1, -1),
    (1, -1),
    (-1, 1),
];

/// `None` in [`Sim`] while the feature is off.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fighters {
    /// By id. One that is lost is gone.
    all: Vec<Fighter>,
    last_id: u32,
    /// When each one on order is ready, the oldest first.
    on_order: Vec<u32>,
}

/// The position is worked out from where it set off, so rounding never adds up.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fighter {
    id: u32,
    at: Point,
    /// Never 0.
    health: u32,
    /// Where the player sent it last.
    post: Point,
    /// Why it is at home or on its way there. `None` while it is at its post or on its way there.
    home: Option<HomeReason>,
    target: Point,
    set_off_from: Point,
    set_off_on_step: u32,
    arrived: bool,
    /// The corners of its way, ending with `target`. Empty once it is there. Worked out again
    /// from the land, so it is not part of the state.
    #[serde(skip)]
    route: Vec<Point>,
}

impl Fighter {
    fn new(id: u32, at: Point, health: u32, step: u32) -> Self {
        Self {
            id,
            at,
            health,
            post: at,
            home: None,
            target: at,
            set_off_from: at,
            set_off_on_step: step,
            arrived: true,
            route: Vec::new(),
        }
    }

    fn is_sheltered(&self) -> bool {
        self.home.is_some() && self.arrived
    }

    /// Where it is after driving this far, and how many corners it has passed.
    fn along_route(&self, mut left: i64) -> (Point, usize) {
        let mut start = self.set_off_from;
        for (index, &end) in self.route.iter().enumerate() {
            let length = start.distance(end);
            if left < length {
                return (start.towards(end, left), index);
            }
            left -= length;
            start = end;
        }
        (self.target, self.route.len())
    }
}

/// The place of this member of a group that was sent here.
fn place(index: usize, middle: Point) -> Point {
    let (x, y) = PLACES[index % PLACES.len()];
    Point {
        x: middle.x + x * UNITS_PER_TILE,
        y: middle.y + y * UNITS_PER_TILE,
    }
}

impl Sim {
    pub(crate) fn start_fighters(&mut self) {
        let Some(rules) = &self.rules.fighters else {
            return;
        };
        let (count, health) = (rules.at_start, rules.health);
        self.fighters = Some(Fighters {
            all: Vec::new(),
            last_id: 0,
            on_order: Vec::new(),
        });
        for _ in 0..count {
            self.add_fighter(health);
        }
    }

    fn all_fighters(&self) -> &[Fighter] {
        self.fighters.as_ref().map_or(&[], |fighters| &fighters.all)
    }

    pub(crate) fn fighter_ids(&self) -> Vec<u32> {
        self.all_fighters().iter().map(|one| one.id).collect()
    }

    fn fighter(&self, id: u32) -> Option<&Fighter> {
        self.all_fighters().iter().find(|one| one.id == id)
    }

    pub(crate) fn fighter_at(&self, id: u32) -> Option<Point> {
        self.fighter(id).map(|fighter| fighter.at)
    }

    /// Whether this is the id of a fighter, lost or not.
    pub(crate) fn was_fighter(&self, id: u32) -> bool {
        let last = self.fighters.as_ref().map_or(0, |all| all.last_id);
        (1..=last).contains(&id)
    }

    /// What it has without a part when nothing has hurt it.
    pub(crate) fn usual_fighter_health(&self, id: u32) -> u32 {
        let ram = self.ram_rules(id).map(|rules| rules.health);
        let fighters = self.rules.fighters.as_ref();
        ram.unwrap_or_else(|| fighters.map_or(0, |rules| rules.health))
    }

    fn fighter_mut(&mut self, id: u32) -> &mut Fighter {
        let mut all = self.fighters.iter_mut().flat_map(|all| &mut all.all);
        let fighter = all.find(|one| one.id == id);
        fighter.expect("the fighter was just there")
    }

    /// Guard rigs and rams, those on order and the free ones included. A lost one is gone.
    fn fighter_count(&self) -> usize {
        let count = |all: &Fighters| all.all.len() + all.on_order.len();
        self.fighters.as_ref().map_or(0, count) + self.rams_on_order().len()
    }

    /// What the next one costs, if the first and the second one cost `metal`.
    pub(crate) fn price_of_next_fighter(&self, metal: u32) -> u32 {
        let rise = (self.rules.fighters.as_ref()).map_or(0, |rules| rules.metal_cost_rise);
        let more = u32::try_from(self.fighter_count().saturating_sub(1)).unwrap_or(u32::MAX);
        rise.saturating_mul(more).saturating_add(metal)
    }

    fn tell_of_fighter(&mut self, event: FighterEvent) {
        self.say(EventKind::Fighters(event));
    }

    /// Puts a new one at the outpost, and in the shelter if slag is near.
    pub(crate) fn add_fighter(&mut self, health: u32) -> Option<(u32, Point)> {
        let (step, pad) = (self.clock.step, self.pad.at);
        let slag_is_near = self.slag_is_near();
        // Side by side, unless the land does not allow that.
        let count = self.all_fighters().len();
        let beside = Some(place(count, pad)).filter(|&to| self.drives_between(pad, to));
        let at = beside.unwrap_or(pad);
        let all = self.fighters.as_mut()?;
        all.last_id += 1;
        let mut fighter = Fighter::new(all.last_id, at, health, step);
        if slag_is_near {
            fighter.home = Some(HomeReason::Slag);
            fighter.at = pad;
            fighter.target = pad;
            fighter.set_off_from = pad;
        }
        let at = fighter.at;
        all.all.push(fighter);
        Some((all.last_id, at))
    }

    fn slag_is_near(&self) -> bool {
        matches!(self.clock.phase, Phase::Warning | Phase::Fall)
    }

    /// The corners of the way. `None` if there is none. Fighters get nothing from roads.
    fn drive(&self, from: Point, to: Point) -> Option<Vec<Point>> {
        let Some(ways) = &self.ways else {
            return Some(vec![to]);
        };
        let home = self.home_ways.as_ref().and_then(|home| home.to(to));
        ways.route_with(home, from, to)
    }

    fn drives_between(&self, from: Point, to: Point) -> bool {
        is_on_map(to) && self.drive(from, to).is_some()
    }

    /// Whether there is a way. If not, nothing changes. Says nothing if it stands there already.
    fn send_fighter(&mut self, id: u32, to: Point) -> bool {
        let Some(fighter) = self.fighter(id) else {
            return false;
        };
        // The same order again must not restart the drive.
        if fighter.target == to {
            return true;
        }
        let Some(route) = self.drive(fighter.at, to) else {
            return false;
        };
        let step = self.clock.step;
        let fighter = self.fighter_mut(id);
        fighter.target = to;
        fighter.route = route;
        fighter.set_off_from = fighter.at;
        fighter.set_off_on_step = step;
        fighter.arrived = false;
        true
    }

    pub(crate) fn order_fighters(&mut self, order: &FighterOrder) -> Result<(), RefusedReason> {
        match order {
            FighterOrder::BuyFighter => self.buy_fighter(),
            FighterOrder::SendFighters { fighters, x, y } => {
                let to = on_map(*x, *y)?;
                self.send_fighters(fighters, to)
            }
        }
    }

    fn buy_fighter(&mut self) -> Result<(), RefusedReason> {
        let rules = self.rules.fighters.as_ref();
        let first_price = rules.ok_or(RefusedReason::SwitchedOff)?.metal_cost;
        let (metal, ready_at_step) = self.pay_for_fighter(first_price)?;
        if let Some(all) = &mut self.fighters {
            all.on_order.push(ready_at_step);
        }
        let Point { x, y } = self.pad.at;
        self.tell_of_fighter(FighterEvent::FighterBought {
            metal,
            x,
            y,
            ready_at_step,
        });
        Ok(())
    }

    /// For one of any kind, of which the first costs this much. Returns the price, and the step on
    /// which it is ready.
    pub(crate) fn pay_for_fighter(
        &mut self,
        first_price: u32,
    ) -> Result<(u32, u32), RefusedReason> {
        let Some(rules) = &self.rules.fighters else {
            return Err(RefusedReason::SwitchedOff);
        };
        if self.fighter_count() >= rules.most(self.command_level()) as usize {
            return Err(RefusedReason::TooManyFighters);
        }
        let metal = self.price_of_next_fighter(first_price);
        if self.salvage.metal < metal {
            return Err(RefusedReason::NotEnoughMetal);
        }
        self.salvage.metal -= metal;
        Ok((
            metal,
            self.clock.step + rules.ready_seconds * STEPS_PER_SECOND,
        ))
    }

    /// Each one stands a tile from the next, or right there if it cannot get to its own place.
    fn send_fighters(&mut self, ids: &[u32], to: Point) -> Result<(), RefusedReason> {
        if self.fighters.is_none() {
            return Err(RefusedReason::SwitchedOff);
        }
        if ids.is_empty() || (1..ids.len()).any(|index| ids[..index].contains(&ids[index])) {
            return Err(RefusedReason::NotUnderstood);
        }
        let mut places = Vec::new();
        for (index, &id) in ids.iter().enumerate() {
            let from = self.fighter(id).ok_or(RefusedReason::NoSuchFighter)?.at;
            if !self.drives_between(from, to) {
                return Err(RefusedReason::NoWayThere);
            }
            let own = place(index, to);
            places.push(if self.drives_between(from, own) {
                own
            } else {
                to
            });
        }
        // While slag is near, the outpost means its shelter. Anywhere else means to stay out.
        let to_shelter = self.slag_is_near() && to.within(self.rules.pad.radius, self.pad.at);
        for (&id, post) in ids.iter().zip(places) {
            let fighter = self.fighter_mut(id);
            fighter.post = post;
            fighter.home = to_shelter.then_some(HomeReason::Slag);
            let to = if to_shelter { self.pad.at } else { post };
            self.send_fighter(id, to);
            let Point { x, y } = to;
            self.tell_of_fighter(FighterEvent::FighterOrdered { fighter: id, x, y });
        }
        self.fighters_arrive();
        Ok(())
    }

    /// Everything a fighter does in a step but fight.
    pub(crate) fn fighters_act(&mut self) {
        if self.fighters.is_none() {
            return;
        }
        self.move_fighters();
        self.fighters_ready();
        self.rams_ready();
        if self.clock.step.is_multiple_of(STEPS_PER_SECOND) {
            self.mend_fighters();
        }
        self.fighters_return();
    }

    fn move_fighters(&mut self) {
        let step = self.clock.step;
        let speed = (self.rules.fighters.as_ref()).map_or(0, |rules| rules.speed_per_second);
        for fighter in self.fighters.iter_mut().flat_map(|all| &mut all.all) {
            if !fighter.arrived {
                (fighter.at, _) = fighter.along_route(driven(fighter, speed, step));
            }
        }
        self.fighters_arrive();
    }

    fn fighters_arrive(&mut self) {
        let mut arrived = Vec::new();
        for fighter in self.fighters.iter_mut().flat_map(|all| &mut all.all) {
            if !fighter.arrived && fighter.at == fighter.target {
                fighter.arrived = true;
                fighter.route.clear();
                arrived.push(FighterEvent::FighterArrived {
                    fighter: fighter.id,
                    x: fighter.at.x,
                    y: fighter.at.y,
                    sheltered: fighter.is_sheltered(),
                });
            }
        }
        for event in arrived {
            self.tell_of_fighter(event);
        }
    }

    fn fighters_ready(&mut self) {
        let step = self.clock.step;
        while let Some(all) = &mut self.fighters
            && all.on_order.first().is_some_and(|&ready| ready <= step)
        {
            all.on_order.remove(0);
            let health = self.rules.fighters.as_ref().map_or(1, |rules| rules.health);
            if let Some((id, Point { x, y })) = self.add_fighter(health) {
                self.tell_of_fighter(FighterEvent::FighterReady { fighter: id, x, y });
            }
        }
    }

    /// Those that stand at the outpost, in the shelter or not.
    fn mend_fighters(&mut self) {
        let Some(mends) = self.rules.fighters.as_ref().map(|all| all.mends_per_second) else {
            return;
        };
        let (pad, radius) = (self.pad.at, self.rules.pad.radius);
        let mut mended = Vec::new();
        for id in self.fighter_ids() {
            let full = self.full_fighter_health(id);
            let fighter = self.fighter_mut(id);
            if fighter.arrived && fighter.health < full && fighter.at.within(radius, pad) {
                fighter.health = (fighter.health + mends).min(full);
                if fighter.health == full {
                    mended.push(FighterEvent::FighterMended {
                        fighter: fighter.id,
                        x: fighter.at.x,
                        y: fighter.at.y,
                    });
                }
            }
        }
        for event in mended {
            self.tell_of_fighter(event);
        }
    }

    /// Once the fall is over, those that hid from it go back to their posts, also if they have
    /// not come home yet. Those that went home because of damage wait until they are mended.
    fn fighters_return(&mut self) {
        let Some(rules) = &self.rules.fighters else {
            return;
        };
        if self.slag_is_near() {
            return;
        }
        let low = rules.goes_home_under;
        for id in self.fighter_ids() {
            let full = self.full_fighter_health(id);
            let fighter = self.fighter_mut(id);
            let goes = match fighter.home {
                None => continue,
                Some(HomeReason::Slag) if fighter.health < low => {
                    fighter.home = Some(HomeReason::Damage);
                    false
                }
                Some(HomeReason::Slag) => true,
                Some(HomeReason::Damage) => fighter.arrived && fighter.health == full,
            };
            let post = fighter.post;
            if goes && self.send_fighter(id, post) {
                self.fighter_mut(id).home = None;
                let Point { x, y } = post;
                self.tell_of_fighter(FighterEvent::FighterReturns { fighter: id, x, y });
            }
        }
    }

    fn go_home(&mut self, id: u32, reason: HomeReason) {
        let pad = self.pad.at;
        // One without a way home stays where it is, and goes on fighting.
        if self.send_fighter(id, pad) {
            self.fighter_mut(id).home = Some(reason);
            let Point { x, y } = pad;
            self.tell_of_fighter(FighterEvent::FighterGoesHome {
                fighter: id,
                reason,
                x,
                y,
            });
            self.fighters_arrive();
        }
    }

    /// As a warning begins. The player can still send them out again.
    pub(crate) fn shelter_fighters(&mut self) {
        for id in self.fighter_ids() {
            if self.fighter_mut(id).home.is_none() {
                self.go_home(id, HomeReason::Slag);
            }
        }
    }

    /// The fighter that holds up an enemy at this place: the nearest one that the enemy can hit.
    /// It can't hit one over a wall, unless it ignores walls.
    pub(crate) fn fighter_holding(&self, at: Point, reach: i32, over_walls: bool) -> Option<u32> {
        let near = (self.fighters_near(at, reach))
            .filter(|fighter| over_walls || self.wall_ahead(at, fighter.at).is_none());
        near.min_by_key(|fighter| (fighter.at.distance(at), fighter.id))
            .map(|fighter| fighter.id)
    }

    fn fighters_near(&self, at: Point, reach: i32) -> impl Iterator<Item = &Fighter> {
        (self.all_fighters().iter()).filter(move |fighter| self.is_near(fighter, at, reach))
    }

    fn is_near(&self, fighter: &Fighter, at: Point, reach: i32) -> bool {
        !fighter.is_sheltered()
            && (fighter.at.within(reach, at) || self.both_at_pad(fighter.at, at))
    }

    /// Those that this fighter can reach, the nearest first. Of two equally near, the one that
    /// appeared first.
    pub(crate) fn enemies_in_reach_of(&self, id: u32) -> Vec<u32> {
        let Some(fighter) = self.fighter(id) else {
            return Vec::new();
        };
        let mut near = self.enemies_at();
        near.retain(|&(_, at)| self.is_near(fighter, at, self.reach_of_fighter(id)));
        near.sort_by_key(|&(enemy, at)| (fighter.at.distance(at), enemy));
        near.into_iter().map(|(enemy, _)| enemy).collect()
    }

    /// The outpost is wider than a fighter can shoot, but one that stands there guards all of it.
    fn both_at_pad(&self, one: Point, other: Point) -> bool {
        let radius = self.rules.pad.radius;
        one.within(radius, self.pad.at) && other.within(radius, self.pad.at)
    }

    /// Whether a fighter can shoot or shove at this place, which it can over a wall, like a gun.
    pub(crate) fn is_in_reach_of_a_fighter(&self, at: Point) -> bool {
        self.fighters_reaching(at).next().is_some()
    }

    fn reach_of_fighter(&self, id: u32) -> i32 {
        let ram = self.ram_rules(id).map(|rules| rules.reach);
        let fighters = self.rules.fighters.as_ref();
        let usual = ram.unwrap_or_else(|| fighters.map_or(0, |rules| rules.reach));
        self.upgraded_fighter_reach(id, usual)
    }

    /// Those that can shoot or shove at this place.
    fn fighters_reaching(&self, at: Point) -> impl Iterator<Item = &Fighter> {
        let reaches =
            move |fighter: &&Fighter| self.is_near(fighter, at, self.reach_of_fighter(fighter.id));
        self.all_fighters().iter().filter(reaches)
    }

    /// `None` if there is no such fighter.
    pub(crate) fn is_fighter_at_pad(&self, id: u32) -> Option<bool> {
        let at = self.fighter(id)?.at;
        Some(at.within(self.rules.pad.radius, self.pad.at))
    }

    /// What a new part adds to its full health is whole, and nothing has more than its full
    /// health. Returns where it is.
    pub(crate) fn change_fighter_health(&mut self, id: u32, before: u32, full: u32) -> Point {
        let fighter = self.fighter_mut(id);
        fighter.health = (fighter.health + full.saturating_sub(before)).min(full);
        fighter.at
    }

    /// The nearest fighter that can shoot or shove at this place.
    pub(crate) fn nearest_fighter_reaching(&self, at: Point) -> Option<u32> {
        let near = self.fighters_reaching(at);
        near.min_by_key(|fighter| (fighter.at.distance(at), fighter.id))
            .map(|fighter| fighter.id)
    }

    /// Where a fighter is. `None` if it is in the shelter or lost.
    pub(crate) fn fighter_outside(&self, id: u32) -> Option<Point> {
        let fighter = self.fighter(id).filter(|one| !one.is_sheltered());
        fighter.map(|fighter| fighter.at)
    }

    fn target_of_fighter(&self, fighter: &Fighter) -> Option<u32> {
        let rules = self.rules.fighters.as_ref()?;
        let shoots = rules.damage_per_second > 0 && self.ram_rules(fighter.id).is_none();
        let fights = !fighter.is_sheltered() && shoots;
        fights
            .then(|| {
                let near = self.nearest_enemy(fighter.at, self.reach_of_fighter(fighter.id));
                near.or_else(|| {
                    let at_pad = self.nearest_enemy(fighter.at, 2 * self.rules.pad.radius)?;
                    self.both_at_pad(fighter.at, self.enemy_there(at_pad).0)
                        .then_some(at_pad)
                })
            })
            .flatten()
    }

    /// Every fighter with a gun shoots once, also on its way.
    pub(crate) fn fighters_fire(&mut self) {
        let most = (self.rules.fighters.as_ref()).map_or(0, |rules| rules.damage_per_second);
        for id in self.fighter_ids() {
            let Some(fighter) = self.fighter(id) else {
                continue;
            };
            let Some(enemy) = self.target_of_fighter(fighter) else {
                continue;
            };
            let Point { x, y } = fighter.at;
            let (at, health) = self.enemy_there(enemy);
            self.tell_of_fighter(FighterEvent::FighterFired {
                fighter: id,
                x,
                y,
                enemy,
                enemy_x: at.x,
                enemy_y: at.y,
                damage: most.min(health),
            });
            self.hurt_enemy(enemy, most, By::Fighter(id));
        }
    }

    pub(crate) fn enemy_hits_fighter(&mut self, enemy: u32, id: u32, most: u32) {
        let fighter = self.fighter_mut(id);
        let damage = most.min(fighter.health);
        fighter.health -= damage;
        let (health, Point { x, y }) = (fighter.health, fighter.at);
        self.tell_of_fighter(FighterEvent::EnemyHitFighter {
            enemy,
            fighter: id,
            x,
            y,
            damage,
            health,
        });
        self.fighter_weakened(id, damage);
    }

    /// Call this after it lost some health.
    fn fighter_weakened(&mut self, id: u32, damage: u32) {
        let Some(rules) = &self.rules.fighters else {
            return;
        };
        let (low, metal) = (rules.goes_home_under, rules.wreck_metal);
        let Some(&Fighter {
            at, health, home, ..
        }) = self.fighter(id)
        else {
            return;
        };
        if health == 0 {
            if let Some(all) = &mut self.fighters {
                all.all.retain(|one| one.id != id);
            }
            self.ram_lost(id);
            self.upgrade_removed(UpgradeTarget::Fighter, id);
            let Point { x, y } = at;
            self.tell_of_fighter(FighterEvent::FighterLost { fighter: id, x, y });
            self.leave_wreck(at, metal);
        } else if health < low && health + damage >= low && home.is_none() {
            // Only as it gets there, so that one the player sends out again stays out.
            self.go_home(id, HomeReason::Damage);
        }
    }

    /// The wreck of an enemy, if the rules give it any metal.
    pub(crate) fn leave_enemy_wreck(&mut self, at: Point) {
        let rules = self.rules.fighters.as_ref();
        self.leave_wreck(at, rules.map_or(0, |rules| rules.enemy_wreck_metal));
    }

    fn leave_wreck(&mut self, at: Point, metal: u32) {
        if metal == 0 {
            return;
        }
        let pile = self.salvage.add_pile(Pile {
            id: 0,
            at,
            size: 0,
            metal,
            rare_metal: 0,
            landed_on_step: self.clock.step,
            is_scrap: false,
            is_uncovered: false,
        });
        if self.is_seen(at) {
            let Point { x, y } = at;
            self.tell_of_fighter(FighterEvent::WreckLeft { pile, x, y, metal });
        }
    }

    fn fighters_under(&self, zone: &Zone) -> Vec<u32> {
        let blast = self.blast_radius(zone.size);
        let under =
            (self.all_fighters().iter()).filter(|fighter| fighter.at.within(blast, zone.lands_at));
        under.map(|fighter| fighter.id).collect()
    }

    /// Whether a fighter is within this distance, where slag could hurt it.
    pub(crate) fn could_hurt_fighter(&self, at: Point, blast: i32) -> bool {
        let mut fighters = self.all_fighters().iter();
        fighters.any(|fighter| fighter.at.within(blast, at))
    }

    /// A zone that was a rough area has just shown exactly where it is.
    pub(crate) fn warn_fighters_in_zone(
        &mut self,
        zone: u32,
        middles: &[Point],
        reach: i32,
        lands_at_step: u32,
    ) {
        let fighters = self.all_fighters().iter().filter(|fighter| {
            !fighter.is_sheltered()
                && self.shield_over(fighter.at).is_none()
                && middles
                    .iter()
                    .any(|middle| middle.within(reach, fighter.at))
        });
        let warnings: Vec<FighterEvent> = fighters
            .map(|fighter| FighterEvent::FighterInZone {
                fighter: fighter.id,
                zone,
                x: fighter.at.x,
                y: fighter.at.y,
                lands_at_step,
            })
            .collect();
        for warning in warnings {
            self.tell_of_fighter(warning);
        }
    }

    /// The same shelter, walls and shields keep slag from fighters as from crews.
    pub(crate) fn hurt_fighters(&mut self, zone: &Zone, toll: &mut Toll) {
        for id in self.fighters_under(zone) {
            let Some(fighter) = self.fighter(id) else {
                continue;
            };
            let (at, is_sheltered) = (fighter.at, fighter.is_sheltered());
            let rest = if is_sheltered {
                Rest::WHOLE
            } else {
                self.past_wall(zone, at, toll)
            };
            let safe = if is_sheltered {
                Ok((SavedReason::Shelter, None))
            } else if rest.is_nothing() {
                Ok((SavedReason::Wall, None))
            } else {
                self.stop_blast(zone, at, toll)
                    .map(|shield| (SavedReason::Shield, Some(shield)))
            };
            let Point { x, y } = at;
            let (cover, shield) = match safe {
                Ok((reason, shield)) => {
                    self.tell_of_fighter(FighterEvent::FighterSaved {
                        fighter: id,
                        reason,
                        shield,
                        zone: zone.id,
                        x,
                        y,
                        size: toll.size,
                    });
                    continue;
                }
                Err(why) => why,
            };
            let most = self.rules.fighters.as_ref();
            let most = zone.size * most.map_or(0, |rules| rules.damage_per_size);
            let fighter = self.fighter_mut(id);
            let damage = rest.of(most).min(fighter.health);
            fighter.health -= damage;
            let health = fighter.health;
            self.tell_of_fighter(FighterEvent::FighterHurt {
                fighter: id,
                zone: zone.id,
                x,
                y,
                size: toll.size,
                damage,
                health,
                cover,
                shield,
            });
            self.fighter_weakened(id, damage);
        }
    }

    /// Nothing but the shelter keeps the explosion of a storehouse from them.
    pub(crate) fn explosion_hurts_fighters(
        &mut self,
        building: u32,
        from: Point,
        radius: i32,
        most: u32,
    ) {
        for id in self.fighter_ids() {
            let fighter = self.fighter_mut(id);
            if fighter.is_sheltered() || !fighter.at.within(radius, from) {
                continue;
            }
            let damage = most.min(fighter.health);
            fighter.health -= damage;
            let (health, Point { x, y }) = (fighter.health, fighter.at);
            self.say(EventKind::Stores(StoreEvent::ExplosionHurtFighter {
                building,
                fighter: id,
                x,
                y,
                damage,
                health,
            }));
            self.fighter_weakened(id, damage);
        }
    }

    pub(crate) fn fighters_view(&self) -> Option<FightersView> {
        let (rules, fighters) = (self.rules.fighters.as_ref()?, self.fighters.as_ref()?);
        let route = |fighter: &Fighter| -> Vec<Corner> {
            let driven = driven(fighter, rules.speed_per_second, self.clock.step);
            let (_, passed) = fighter.along_route(driven);
            let ahead = fighter.route[passed.min(fighter.route.len())..].iter();
            ahead.map(|&Point { x, y }| Corner { x, y }).collect()
        };
        let view = |fighter: &Fighter| FighterView {
            id: fighter.id,
            x: fighter.at.x,
            y: fighter.at.y,
            target_x: fighter.target.x,
            target_y: fighter.target.y,
            route: route(fighter),
            post_x: fighter.post.x,
            post_y: fighter.post.y,
            health: fighter.health,
            max_health: self.full_fighter_health(fighter.id),
            reach: self.reach_of_fighter(fighter.id),
            home: fighter.home,
            sheltered: fighter.is_sheltered(),
            enemy: self.target_of_fighter(fighter),
        };
        Some(FightersView {
            metal_cost: self.price_of_next_fighter(rules.metal_cost),
            ready_seconds: rules.ready_seconds,
            most: rules.most(self.command_level()),
            ready_at_steps: fighters.on_order.clone(),
            max_health: rules.health,
            reach: rules.reach,
            damage_per_second: rules.damage_per_second,
            damage_per_size: rules.damage_per_size,
            mends_per_second: rules.mends_per_second,
            goes_home_under: rules.goes_home_under,
            wreck_metal: rules.wreck_metal,
            enemy_wreck_metal: rules.enemy_wreck_metal,
            all: fighters.all.iter().map(view).collect(),
        })
    }

    /// For a run that was just loaded.
    pub(crate) fn find_saved_drives(&mut self) -> Result<(), String> {
        for id in self.fighter_ids() {
            let fighter = self.fighter_mut(id);
            if fighter.arrived {
                continue;
            }
            let (from, to) = (fighter.set_off_from, fighter.target);
            let route = self.drive(from, to);
            ensure(route.is_some(), "where a fighter is going")?;
            self.fighter_mut(id).route = route.unwrap_or_default();
        }
        Ok(())
    }

    /// The most piles that wrecks can have left so far, and the most metal in one.
    pub(crate) fn wreck_piles(&self) -> (u32, u32) {
        let (Some(rules), Some(all)) = (&self.rules.fighters, &self.fighters) else {
            return (0, 0);
        };
        (
            all.last_id.saturating_add(self.enemies_sent()),
            rules.wreck_metal.max(rules.enemy_wreck_metal),
        )
    }

    pub(crate) fn check_saved_fighters(&self) -> Result<(), String> {
        ensure(
            self.rules.fighters.is_some() == self.fighters.is_some(),
            "fighters are both on and off",
        )?;
        let (Some(rules), Some(all)) = (&self.rules.fighters, &self.fighters) else {
            return Ok(());
        };
        let (step, pad) = (self.clock.step, self.pad.at);
        let soonest = rules.ready_seconds * STEPS_PER_SECOND;
        let most = rules.most(self.command_level());
        ensure(
            self.fighter_count() <= most as usize
                // Each one took at least that long to come.
                && all.last_id <= rules.at_start + most * (step / soonest + 1)
                && [&all.on_order[..], self.rams_on_order()].into_iter().all(|list| {
                    let mut ready = list.iter();
                    list.is_sorted() && ready.all(|at| (step + 1..=step + soonest).contains(at))
                }),
            "the number of fighters",
        )?;
        ensure(
            all.all.iter().is_sorted_by(|one, next| one.id < next.id)
                && all.all.iter().all(|fighter| {
                    let places = [
                        fighter.at,
                        fighter.post,
                        fighter.target,
                        fighter.set_off_from,
                    ];
                    let goes_to = match fighter.home {
                        Some(_) => pad,
                        None => fighter.post,
                    };
                    (1..=all.last_id).contains(&fighter.id)
                        && (1..=self.full_fighter_health(fighter.id)).contains(&fighter.health)
                        && places.into_iter().all(is_on_map)
                        && fighter.target == goes_to
                        && fighter.set_off_on_step <= step
                        && (!fighter.arrived || fighter.at == fighter.target)
                }),
            "a fighter",
        )
    }
}

fn driven(fighter: &Fighter, speed: u32, step: u32) -> i64 {
    i64::from(speed) * i64::from(step - fighter.set_off_on_step) / i64::from(STEPS_PER_SECOND)
}
