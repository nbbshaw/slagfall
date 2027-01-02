//! Sites with machines left from before: finding them, breaking them, and turning them to the
//! player's side.
//!
//! What breaks a site knows nothing about its kind, so that other opponents can have sites too.

mod messages;
mod rules;

use serde::{Deserialize, Serialize};
use slagfall_planet::{Region, SiteKind};

pub use messages::{MachineEvent, MachineOrder, MachineSiteKind, SiteState, SiteView};
pub use rules::{MachineRules, SiteRules};

use crate::crews::{Crew, Task};
use crate::falls::Zone;
use crate::paths::{centre, tile_of};
use crate::point::Point;
use crate::save::ensure;
use crate::sim::Sim;
use crate::{EventKind, FinishedReason, Phase, RefusedReason, Rules, STEPS_PER_SECOND};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 1;

/// `None` in [`Sim`] while the feature is off.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Machines {
    /// By id. The land may have none.
    sites: Vec<Site>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Site {
    /// The region's own number for it, so there are gaps.
    id: u32,
    kind: MachineSiteKind,
    at: Point,
    /// It is broken if none is left, whoever holds it.
    health: u32,
    /// The falls in which a crew finished the first and the second visit to turn it.
    visits: Vec<u32>,
    /// Whether the player knows of it.
    found: bool,
}

/// How it stands with the site that holds the region.
#[derive(Clone, Copy)]
pub(crate) struct MainSite {
    pub(crate) at: Point,
    pub(crate) found: bool,
    /// Nobody has broken it or turned it yet.
    pub(crate) works: bool,
}

impl MachineSiteKind {
    fn of(kind: SiteKind) -> Option<Self> {
        match kind {
            SiteKind::Depot => Some(Self::Depot),
            SiteKind::GuardPost => Some(Self::GuardPost),
            SiteKind::RepairBay => Some(Self::RepairBay),
            SiteKind::Factory => Some(Self::Factory),
            _ => None,
        }
    }
}

impl MachineRules {
    fn site(&self, kind: MachineSiteKind) -> &SiteRules {
        match kind {
            MachineSiteKind::Factory => &self.factory,
            _ => &self.small_site,
        }
    }
}

impl Site {
    fn state(&self) -> SiteState {
        match (self.health, self.visits.len()) {
            (0, _) => SiteState::Broken,
            (_, 2) => SiteState::Turned,
            _ => SiteState::Working,
        }
    }
}

impl Machines {
    pub(crate) fn new(seed: u64, rules: &Rules, region: &Region) -> Option<Self> {
        let rules = rules.machines.as_ref()?;
        let site = |(id, site): (u32, slagfall_planet::Site)| {
            let kind = MachineSiteKind::of(site.kind)?;
            Some(Site {
                id,
                kind,
                at: centre(site.at),
                health: rules.site(kind).health,
                visits: Vec::new(),
                found: false,
            })
        };
        Some(Self {
            sites: (1..).zip(region.sites(seed)).filter_map(site).collect(),
        })
    }

    fn found(&self, id: u32) -> Result<&Site, RefusedReason> {
        let mut sites = self.sites.iter();
        let site = sites.find(|site| site.id == id && site.found);
        site.ok_or(RefusedReason::NoSuchSite)
    }

    /// While machines are out, they keep crews from turning a site. They come out of the guard
    /// post.
    fn on_guard(&self, phase: Phase) -> bool {
        let guards = |site: &Site| {
            site.kind == MachineSiteKind::GuardPost && site.state() == SiteState::Working
        };
        phase == Phase::Calm && self.sites.iter().any(guards)
    }
}

impl Sim {
    pub(crate) fn order_machines(&mut self, order: &MachineOrder) -> Result<(), RefusedReason> {
        let (crew, task) = match *order {
            MachineOrder::BreakSite { crew, site } => (crew, Task::BreakSite { site }),
            MachineOrder::TurnSite { crew, site } => (crew, Task::TurnSite { site }),
        };
        let at = self.may_work_on_site(task)?;
        self.order_crew(crew, task, at)
    }

    /// Where the site of this task is, if a crew may do the task now.
    fn may_work_on_site(&self, task: Task) -> Result<Point, RefusedReason> {
        let (Task::BreakSite { site } | Task::TurnSite { site }) = task else {
            return Err(RefusedReason::NoSuchSite);
        };
        let machines = self.machines.as_ref().ok_or(RefusedReason::NoSuchSite)?;
        let site = machines.found(site)?;
        if site.state() != SiteState::Working {
            return Err(RefusedReason::SiteEnded);
        }
        if matches!(task, Task::TurnSite { .. }) {
            if site.visits.contains(&self.clock.fall) {
                return Err(RefusedReason::TurnedThisFall);
            }
            if machines.on_guard(self.clock.phase) {
                return Err(RefusedReason::SiteGuarded);
            }
        }
        Ok(site.at)
    }

    /// Whether this crew can go on with its task at a site, or on its way there. If not, says so
    /// and ends the task.
    pub(crate) fn still_works_on_site(&mut self, index: usize) -> bool {
        let reason = match self.may_work_on_site(self.crews[index].task) {
            Ok(_) => return true,
            Err(RefusedReason::SiteGuarded) => FinishedReason::SiteGuarded,
            Err(RefusedReason::TurnedThisFall) => FinishedReason::TurnedThisFall,
            Err(_) => FinishedReason::SiteEnded,
        };
        self.finish(index, reason);
        false
    }

    /// A crew has been at it for another second. What it did is lost if it leaves early, because
    /// only its time there counts.
    pub(crate) fn work_on_site(&mut self, index: usize, id: u32, spent: u32) {
        let Some(rules) = &self.rules.machines else {
            return;
        };
        let crew = &self.crews[index];
        let (crew_id, task, Point { x, y }) = (crew.id, crew.task, crew.at);
        let breaks = matches!(task, Task::BreakSite { .. });
        let needed = if breaks {
            rules.break_seconds
        } else {
            rules.turn_seconds
        };
        let pace = self.steps_of_work(crew_id, task);
        if spent < needed {
            self.tell_of_machines(MachineEvent::SiteWorked {
                site: id,
                crew: crew_id,
                x,
                y,
                task: task.kind(),
                seconds_left: (needed - spent) * pace / STEPS_PER_SECOND,
            });
            return;
        }
        if breaks {
            self.break_site(id, Some(crew_id), None);
        } else {
            self.turn_site(id, crew_id);
        }
        self.finish(index, FinishedReason::WorkDone);
    }

    fn turn_site(&mut self, id: u32, crew: u32) {
        let fall = self.clock.fall;
        let site = self.site_mut(id);
        site.visits.push(fall);
        let (kind, Point { x, y }) = (site.kind, site.at);
        let event = if site.state() == SiteState::Turned {
            MachineEvent::SiteTurned {
                site: id,
                kind,
                crew,
                x,
                y,
            }
        } else {
            MachineEvent::SiteHalfTurned {
                site: id,
                kind,
                crew,
                x,
                y,
            }
        };
        self.tell_of_machines(event);
    }

    /// Ends a site for good. Only a crew brings anything back from it.
    fn break_site(&mut self, id: u32, crew: Option<u32>, zone: Option<u32>) {
        let site = self.site_mut(id);
        site.health = 0;
        let (kind, found, Point { x, y }) = (site.kind, site.found, site.at);
        let rules = self.rules.machines.as_ref().filter(|_| crew.is_some());
        let (metal, rare_metal) = rules.map_or((0, 0), |rules| {
            let site = rules.site(kind);
            (site.metal, site.rare_metal)
        });
        self.salvage.metal += metal;
        self.salvage.rare_metal += rare_metal;
        self.salvage.rare_metal_gathered += rare_metal;
        if found {
            self.tell_of_machines(MachineEvent::SiteBroken {
                site: id,
                kind,
                crew,
                zone,
                x,
                y,
                metal,
                rare_metal,
            });
        }
    }

    fn site_mut(&mut self, id: u32) -> &mut Site {
        let sites = self.machines.iter_mut().flat_map(|all| &mut all.sites);
        let mut sites = sites.filter(|site| site.id == id);
        sites.next().expect("a site stays where it is, even broken")
    }

    /// Sites on ground that has been seen are known from the start.
    pub(crate) fn start_machines(&mut self) {
        self.machines = Machines::new(self.seed, &self.rules, &self.region);
        self.find_sites();
        self.events.clear();
    }

    /// Tells the player about each site that has come into view.
    pub(crate) fn find_sites(&mut self) {
        let sites = self.machines.iter().flat_map(|all| &all.sites);
        let new = sites.filter(|site| !site.found && self.is_seen(site.at));
        let new: Vec<u32> = new.map(|site| site.id).collect();
        for id in new {
            let site = self.site_mut(id);
            site.found = true;
            let (kind, Point { x, y }) = (site.kind, site.at);
            self.tell_of_machines(MachineEvent::SiteFound {
                site: id,
                kind,
                x,
                y,
            });
        }
    }

    /// The factory holds the region, if the land has one.
    pub(crate) fn main_site(&self) -> Option<MainSite> {
        let mut sites = self.machines.iter().flat_map(|all| &all.sites);
        let main = sites.find(|site| site.kind == MachineSiteKind::Factory)?;
        Some(MainSite {
            at: main.at,
            found: main.found,
            works: main.state() == SiteState::Working,
        })
    }

    /// Gives the place of a site that is a shelter from now on.
    #[cfg(test)]
    pub(crate) fn half_turn_a_site(&mut self) -> Point {
        let site = &mut self.machines.as_mut().unwrap().sites[0];
        site.visits.push(1);
        site.at
    }

    /// Where the site is that a crew stands in, if the site is at least half turned and so a
    /// shelter.
    pub(crate) fn site_around(&self, crew: &Crew) -> Option<Point> {
        let mut sites = self.machines.iter().flat_map(|all| &all.sites);
        let around = |site: &&Site| {
            site.health > 0 && !site.visits.is_empty() && tile_of(site.at) == tile_of(crew.at)
        };
        crew.arrived_on_step?;
        sites.find(around).map(|site| site.at)
    }

    /// Whether a crew is safe from this slag inside a site. It is no shelter from slag that hits
    /// the site itself.
    pub(crate) fn sheltered_in_site(&self, crew: &Crew, zone: &Zone) -> bool {
        let site = self.site_around(crew);
        site.is_some_and(|site| !self.hits_site(zone, site))
    }

    /// The blast of slag that comes down further off does nothing to a site.
    fn hits_site(&self, zone: &Zone, at: Point) -> bool {
        let rules = self.rules.machines.as_ref();
        rules.is_some_and(|rules| at.within(rules.hit_radius, zone.lands_at))
    }

    /// Whether slag from a landing zone here could hit a site that the player knows of. One that
    /// nobody has found must not make a zone visible, because that would give it away.
    pub(crate) fn could_hit_found_site(&self, centre: Point, radius: i32) -> bool {
        let hit = self.rules.machines.as_ref().map_or(0, |all| all.hit_radius);
        let mut sites = self.machines.iter().flat_map(|all| &all.sites);
        sites.any(|site| site.health > 0 && site.found && centre.within(radius + hit, site.at))
    }

    pub(crate) fn damage_sites(&mut self, zone: &Zone) {
        let sites = self.machines.iter().flat_map(|all| &all.sites);
        let hit = sites.filter(|site| site.health > 0 && self.hits_site(zone, site.at));
        let hit: Vec<(u32, MachineSiteKind)> = hit.map(|site| (site.id, site.kind)).collect();
        for (id, kind) in hit {
            let rules = self.rules.machines.as_ref();
            let harm = rules.map_or(0, |rules| rules.site(kind).damage_per_size);
            let site = self.site_mut(id);
            let damage = (zone.size * harm).min(site.health);
            site.health -= damage;
            let (health, found, Point { x, y }) = (site.health, site.found, site.at);
            if found {
                self.tell_of_machines(MachineEvent::SiteDamaged {
                    site: id,
                    zone: zone.id,
                    x,
                    y,
                    size: zone.size,
                    damage,
                    health,
                });
            }
            if health == 0 {
                self.break_site(id, None, Some(zone.id));
            }
        }
    }

    fn tell_of_machines(&mut self, event: MachineEvent) {
        self.say(EventKind::Machines(event));
    }

    /// Where all of them are, known to the player or not.
    pub(crate) fn site_places(&self) -> Vec<Point> {
        let machines = self.machines.iter();
        machines
            .flat_map(|all| &all.sites)
            .map(|site| site.at)
            .collect()
    }

    pub(crate) fn site_views(&self) -> Option<Vec<SiteView>> {
        let (machines, rules) = (self.machines.as_ref()?, self.rules.machines.as_ref()?);
        let view = |site: &Site| SiteView {
            id: site.id,
            x: site.at.x,
            y: site.at.y,
            kind: site.kind,
            state: site.state(),
            health: site.health,
            max_health: rules.site(site.kind).health,
            half_turned: site.visits.len() == 1,
            can_turn_now: self.clock.outcome.is_none()
                && self
                    .may_work_on_site(Task::TurnSite { site: site.id })
                    .is_ok(),
            break_seconds: rules.break_seconds,
            turn_seconds: rules.turn_seconds,
        };
        let sites = machines.sites.iter().filter(|site| site.found);
        Some(sites.map(view).collect())
    }

    /// Whether a crew with a task at this site goes to this place.
    pub(crate) fn site_stands_at(&self, id: u32, at: Point) -> bool {
        let site = self.machines.as_ref().map(|all| all.found(id));
        site.is_some_and(|site| site.is_ok_and(|site| site.at == at))
    }

    pub(crate) fn check_saved_machines(&self) -> Result<(), String> {
        let fresh = Machines::new(self.seed, &self.rules, &self.region);
        ensure(
            fresh.is_some() == self.machines.is_some(),
            "machines are both on and off",
        )?;
        let (Some(fresh), Some(machines)) = (fresh, &self.machines) else {
            return Ok(());
        };
        ensure(
            fresh.sites.len() == machines.sites.len(),
            "the number of sites",
        )?;
        for (site, fresh) in machines.sites.iter().zip(&fresh.sites) {
            let falls = &site.visits;
            ensure(
                (site.id, site.kind, site.at) == (fresh.id, fresh.kind, fresh.at)
                    && site.health <= fresh.health
                    && falls.len() <= 2
                    && falls.is_sorted_by(|first, second| first < second)
                    && falls
                        .iter()
                        .all(|fall| (1..=self.clock.fall).contains(fall))
                    && (!site.found || self.is_seen(site.at))
                    && (site.found || falls.is_empty()),
                "a site",
            )?;
        }
        Ok(())
    }
}
