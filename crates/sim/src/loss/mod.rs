//! What happens to a crew that is left lying: a second fall may kill one of its people. The
//! others say goodbye, a memorial can be built, and in time somebody new joins.

mod messages;
mod rules;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

pub use messages::{GriefReason, LossEvent, LossOrder, MemorialView, NameView, PlaceView};
pub use rules::LossRules;

use crate::buildings::Tiles;
use crate::crews::{Crew, Task};
use crate::point::Point;
use crate::save::ensure;
use crate::shields::Toll;
use crate::sim::{Sim, on_map};
use crate::{BuildingSpot, Cover, EventKind, FinishedReason, Phase, RefusedReason, Rules};
use crate::{SavedReason, falls::Zone};

/// Raise this when what a save holds of this feature changes shape.
pub(crate) const VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Loss {
    /// The first to die first.
    deaths: Vec<Death>,
    /// One for each fall in which somebody died, whether anyone has built it or not.
    memorials: Vec<Memorial>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Death {
    pub(crate) person: u32,
    pub(crate) crew: u32,
    pub(crate) fall: u32,
    pub(crate) given_name: u32,
    pub(crate) family_name: u32,
    /// The crew has said that it was sent out during its goodbye. Once is enough.
    sent_out: bool,
    /// Somebody new has taken the place.
    pub(crate) replaced: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Memorial {
    id: u32,
    fall: u32,
    /// Where it stands, which the player chooses and pays for.
    tiles: Option<Tiles>,
    /// Seconds of work done.
    done: u32,
}

impl Loss {
    /// `None` while the feature is off.
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        rules.loss.as_ref()?;
        Some(Self {
            deaths: Vec::new(),
            memorials: Vec::new(),
        })
    }
}

impl Sim {
    pub(crate) fn deaths(&self) -> &[Death] {
        self.loss.as_ref().map_or(&[], |loss| &loss.deaths)
    }

    /// Whether slag could kill somebody in this crew. Nobody dies in the fall that first put the
    /// crew down, or after the crew was fetched home, and the last one in a crew never dies. Each
    /// death makes this the fall in which the next one was hurt worst, so a crew loses at most
    /// one in each.
    fn can_lose_someone(&self, crew: u32) -> bool {
        self.loss.is_some()
            && !self.is_home(crew)
            && self.people_in(crew) > 1
            && (self.hurt_worst(crew)).is_some_and(|(_, fall)| fall < self.clock.fall)
    }

    /// Whether the crew could lose somebody in the next fall if it is left where it is. One that
    /// gets first aid is up by then.
    pub(crate) fn is_in_danger(&self, crew: u32) -> bool {
        let another_fall = self.clock.fall < self.last_fall();
        self.can_lose_someone(crew) && self.clock.phase != Phase::Salvage
            || another_fall
                && self.gets_first_aid() != Some(crew)
                && self.hurt_worst(crew).is_some()
                && !self.is_home(crew)
                && self.people_in(crew) > 1
    }

    /// Slag came down within reach of a crew that was already down.
    pub(crate) fn hit_lying(&mut self, crew: u32, at: Point, zone: &Zone, toll: &mut Toll) {
        if !self.can_lose_someone(crew) {
            return;
        }
        // Any part of the blast that gets past a wall is enough.
        let rest = self.past_wall(zone, at, toll);
        let safe = if rest.is_nothing() {
            Ok((SavedReason::Wall, None))
        } else {
            self.stop_blast(zone, at, toll)
                .map(|shield| (SavedReason::Shield, Some(shield)))
        };
        match safe {
            Ok((reason, shield)) => self.say(EventKind::CrewSaved {
                crew,
                reason,
                shield,
                zone: zone.id,
                x: at.x,
                y: at.y,
                size: toll.size,
            }),
            Err((cover, shield)) => self.lose_someone(crew, at, zone.id, toll.size, cover, shield),
        }
    }

    fn lose_someone(
        &mut self,
        crew: u32,
        at: Point,
        zone: u32,
        size: u32,
        cover: Cover,
        shield: Option<u32>,
    ) {
        let fall = self.clock.fall;
        let Some((person, given_name, family_name)) = self.remove_hurt_worst(crew) else {
            return;
        };
        let Some(loss) = &mut self.loss else { return };
        loss.deaths.push(Death {
            person,
            crew,
            fall,
            given_name,
            family_name,
            sent_out: false,
            replaced: false,
        });
        if loss.memorials.iter().all(|memorial| memorial.fall != fall) {
            loss.memorials.push(Memorial {
                id: loss.memorials.len() as u32 + 1,
                fall,
                tiles: None,
                done: 0,
            });
        }
        self.say(EventKind::Loss(LossEvent::PersonDied {
            person,
            crew,
            given_name,
            family_name,
            zone,
            x: at.x,
            y: at.y,
            size,
            cover,
            shield,
        }));
    }

    /// The death this crew is saying goodbye for. That lasts through the warning and the fall
    /// after it, or until the memorial stands.
    fn goodbye(&self, crew: u32) -> Option<usize> {
        if !matches!(self.clock.phase, Phase::Warning | Phase::Fall) {
            return None;
        }
        let loss = self.loss.as_ref()?;
        let stands = |fall: u32| {
            let mut memorials = loss.memorials.iter();
            memorials.any(|one| one.fall == fall && self.is_built(one))
        };
        loss.deaths.iter().position(|death| {
            death.crew == crew && death.fall + 1 == self.clock.fall && !stands(death.fall)
        })
    }

    pub(crate) fn grieves(&self, crew: u32) -> bool {
        self.goodbye(crew).is_some()
    }

    /// As the warning starts, a crew that says goodbye heads for shelter by itself. One that
    /// fetches another crew or carries it home goes on, and so does the last one outside that the
    /// audit needs, because only the player's own order may lose them that. A site that is
    /// half turned is a shelter already.
    pub(crate) fn grieving_crews_shelter(&mut self) {
        for index in 0..self.crews.len() {
            let crew = &self.crews[index];
            let (id, Point { x, y }) = (crew.id, crew.at);
            let stays = crew.health == 0
                || matches!(
                    crew.task,
                    Task::Shelter | Task::Fetch { .. } | Task::Carry { .. }
                )
                || self.site_around(crew).is_some()
                || self.audit_needs_outside(index);
            let Some(death) = self.goodbye(id).filter(|_| !stays) else {
                continue;
            };
            let person = self.deaths()[death].person;
            self.crews[index].task = Task::Shelter;
            self.send_on(index, self.pad.at);
            self.say(EventKind::Loss(LossEvent::CrewGrieves {
                crew: id,
                person,
                reason: GriefReason::Shelters,
                x,
                y,
            }));
            self.arrivals();
        }
    }

    /// The crew was sent somewhere. No order is refused for a goodbye, but the crew says so.
    pub(crate) fn sent_out(&mut self, crew: u32, at: Point, task: Task) {
        let Some(death) = self.goodbye(crew) else {
            return;
        };
        let Some(loss) = &mut self.loss else { return };
        let death = &mut loss.deaths[death];
        if matches!(task, Task::Shelter | Task::Carry { .. }) || death.sent_out {
            return;
        }
        death.sent_out = true;
        let person = death.person;
        self.say(EventKind::Loss(LossEvent::CrewGrieves {
            crew,
            person,
            reason: GriefReason::SentOut,
            x: at.x,
            y: at.y,
        }));
    }

    /// Somebody new takes each empty place after one more fall, once the crew is up or home.
    /// Nobody joins a crew that lies in the open, where they could die without a first hit.
    pub(crate) fn welcome_new_people(&mut self) {
        for index in 0..self.deaths().len() {
            let Some(crew) = self.due(&self.deaths()[index]) else {
                continue;
            };
            let person = self.add_person(crew);
            if let Some(loss) = &mut self.loss {
                loss.deaths[index].replaced = true;
            }
            let found = self.crews.iter().find(|one| one.id == crew);
            let Point { x, y } = found.map_or(self.pad.at, |crew| crew.at);
            self.say(EventKind::Loss(LossEvent::PersonJoined {
                person,
                crew,
                x,
                y,
            }));
        }
    }

    /// The crew that somebody should join in place of the one who died, if it is time.
    fn due(&self, death: &Death) -> Option<u32> {
        let crew = self.crews.iter().find(|one| one.id == death.crew)?;
        let safe = crew.health > 0 || self.is_home(crew.id);
        (!death.replaced && death.fall + 2 <= self.clock.fall && safe).then_some(crew.id)
    }

    pub(crate) fn order_loss(&mut self, order: &LossOrder) -> Result<(), RefusedReason> {
        match *order {
            LossOrder::PlaceMemorial { memorial, x, y } => self.place_memorial(memorial, x, y),
            LossOrder::BuildMemorial { crew, memorial } => {
                let found = self.find_memorial(memorial)?;
                let tiles = found.tiles.ok_or(RefusedReason::NotPlaced)?;
                if self.is_built(found) {
                    return Err(RefusedReason::AlreadyBuilt);
                }
                self.order_crew(crew, Task::BuildMemorial { memorial }, tiles.middle())
            }
        }
    }

    fn find_memorial(&self, id: u32) -> Result<&Memorial, RefusedReason> {
        let loss = self.loss.as_ref().ok_or(RefusedReason::NotUnderstood)?;
        let found = loss.memorials.iter().find(|one| one.id == id);
        found.ok_or(RefusedReason::NoSuchMemorial)
    }

    fn is_built(&self, memorial: &Memorial) -> bool {
        let rules = self.rules.loss.as_ref();
        rules.is_some_and(|rules| memorial.done == rules.memorial_seconds)
    }

    /// The ground that memorials take up, where nothing else can go.
    pub(crate) fn memorial_tiles(&self) -> impl Iterator<Item = Tiles> {
        let memorials = self.loss.iter().flat_map(|loss| &loss.memorials);
        memorials.filter_map(|memorial| memorial.tiles)
    }

    /// Where a memorial would go, and whether an order for it would be allowed now if there is
    /// one without a place. `None` while loss is off.
    pub fn memorial_spot(&self, x: i32, y: i32) -> Option<BuildingSpot> {
        let side = self.rules.loss.as_ref()?.memorial_tiles;
        Some(self.spot(x, y, |asked| {
            let tiles = Tiles::around(asked, side, side);
            (tiles, self.may_remember(tiles))
        }))
    }

    /// The place comes before the price, as with buildings.
    fn may_remember(&self, tiles: Tiles) -> Result<(), RefusedReason> {
        self.may_stand(tiles)?;
        // Paid for where no crew can walk, it could never be built.
        if !self.is_way(self.pad.at, tiles.middle()) {
            return Err(RefusedReason::NoWayThere);
        }
        let price = self.rules.loss.as_ref().map_or(0, |all| all.memorial_metal);
        if self.salvage.metal < price {
            return Err(RefusedReason::NotEnoughMetal);
        }
        Ok(())
    }

    fn place_memorial(&mut self, id: u32, x: i32, y: i32) -> Result<(), RefusedReason> {
        if self.find_memorial(id)?.tiles.is_some() {
            return Err(RefusedReason::AlreadyPlaced);
        }
        let rules = self.rules.loss.as_ref();
        let rules = rules.ok_or(RefusedReason::NotUnderstood)?;
        let (metal, side) = (rules.memorial_metal, rules.memorial_tiles);
        let tiles = Tiles::around(on_map(x, y)?, side, side);
        self.may_remember(tiles)?;
        self.salvage.metal -= metal;
        let mut memorials = self.loss.iter_mut().flat_map(|loss| &mut loss.memorials);
        if let Some(memorial) = memorials.find(|one| one.id == id) {
            memorial.tiles = Some(tiles);
        }
        let Point { x, y } = tiles.middle();
        self.say(EventKind::Loss(LossEvent::MemorialPlaced {
            memorial: id,
            x,
            y,
            metal,
        }));
        Ok(())
    }

    /// One second of work. What is done stays done.
    pub(crate) fn build_memorial(&mut self, index: usize, id: u32) {
        let Some(rules) = &self.rules.loss else {
            return;
        };
        let mut memorials = self.loss.iter_mut().flat_map(|loss| &mut loss.memorials);
        let Some(memorial) = memorials.find(|one| one.id == id) else {
            return;
        };
        // Another crew may have finished it.
        if memorial.done < rules.memorial_seconds {
            memorial.done += 1;
            if memorial.done < rules.memorial_seconds {
                return;
            }
            let Crew { id: crew, at, .. } = self.crews[index];
            self.say(EventKind::Loss(LossEvent::MemorialBuilt {
                memorial: id,
                crew,
                x: at.x,
                y: at.y,
            }));
        }
        self.finish(index, FinishedReason::Built);
    }

    pub(crate) fn memorial_views(&self) -> Option<Vec<MemorialView>> {
        let (rules, loss) = (self.rules.loss.as_ref()?, self.loss.as_ref()?);
        let view = |memorial: &Memorial| MemorialView {
            id: memorial.id,
            fall: memorial.fall,
            people: loss
                .deaths
                .iter()
                .filter(|death| death.fall == memorial.fall)
                .map(|death| NameView {
                    given_name: death.given_name,
                    family_name: death.family_name,
                })
                .collect(),
            metal_cost: rules.memorial_metal,
            tiles: rules.memorial_tiles,
            place: memorial.tiles.map(|tiles| PlaceView {
                x: tiles.middle().x,
                y: tiles.middle().y,
                tile_x: tiles.x,
                tile_y: tiles.y,
            }),
            built_percent: memorial.done * 100 / rules.memorial_seconds,
            built: self.is_built(memorial),
        };
        Some(loss.memorials.iter().map(view).collect())
    }

    pub(crate) fn check_saved_loss(&self) -> Result<(), String> {
        let place = |crew: &Crew| match crew.task {
            Task::BuildMemorial { memorial } => Some((memorial, crew.target)),
            _ => None,
        };
        let mut going = self.crews.iter().filter_map(place);
        let (rules, loss) = match (&self.rules.loss, &self.loss) {
            (Some(rules), Some(loss)) => (rules, loss),
            (rules, loss) => {
                let off = rules.is_none() && loss.is_none() && going.next().is_none();
                return ensure(off, "loss without rules");
            }
        };
        let mut falls: Vec<u32> = loss.deaths.iter().map(|death| death.fall).collect();
        ensure(falls.is_sorted(), "the order of the deaths")?;
        falls.dedup();
        let remembered = loss.memorials.iter().map(|memorial| memorial.fall);
        ensure(remembered.eq(falls), "which falls have a memorial")?;
        let in_lists = |death: &Death| {
            self.rules.people.as_ref().is_some_and(|rules| {
                (1..=rules.given_names).contains(&death.given_name)
                    && (1..=rules.family_names).contains(&death.family_name)
            })
        };
        for (index, death) in loss.deaths.iter().enumerate() {
            let twice = loss.deaths[..index]
                .iter()
                .any(|other| (other.crew, other.fall) == (death.crew, death.fall));
            ensure(
                !twice
                    && in_lists(death)
                    // Whoever is hurt worst now was hurt in that fall or later, so that nobody
                    // else dies in it.
                    && (self.hurt_worst(death.crew)).is_none_or(|(_, fall)| fall >= death.fall)
                    // Nobody dies in the first fall, because nobody was hurt before it.
                    && (2..=self.clock.fall).contains(&death.fall)
                    && (!death.replaced || death.fall + 2 <= self.clock.fall)
                    && self.crews.iter().any(|crew| crew.id == death.crew)
                    && !self.is_relief(death.crew)
                    && self.due(death).is_none(),
                "a death",
            )?;
        }
        let side = rules.memorial_tiles;
        let mut taken: Vec<Tiles> = self.building_tiles().collect();
        for (id, memorial) in (1..).zip(&loss.memorials) {
            ensure(
                memorial.id == id
                    && memorial.done <= rules.memorial_seconds
                    && (memorial.tiles.is_some() || memorial.done == 0),
                "a memorial",
            )?;
            let Some(tiles) = memorial.tiles else {
                continue;
            };
            // The size comes first, because the other checks count on it.
            ensure(
                (tiles.width, tiles.depth) == (side, side)
                    && self.could_stand(tiles)
                    && !self.belt_lies_on(tiles)
                    && !taken.iter().any(|other| other.overlaps(tiles)),
                "where a memorial stands",
            )?;
            taken.push(tiles);
        }
        // Only now is it known that every place is on the map.
        ensure(
            going.all(|(id, target)| {
                let mut memorials = loss.memorials.iter();
                memorials.any(|one| one.id == id && one.tiles.map(Tiles::middle) == Some(target))
            }),
            "who builds which memorial",
        )
    }
}
