//! The whole of a run: its state, the player's orders, and the order in which features act.

use serde::Serialize;
use slagfall_planet::Region;

use crate::beacon::Beacon;
use crate::buildings::Buildings;
use crate::carry::{Load, empty_loads};
use crate::chains::Chains;
use crate::charges::Charges;
use crate::checksum::checksum;
use crate::clock::Clock;
use crate::crews::{Crew, Task, starting_crews};
use crate::falls::Zone;
use crate::fetching::Fetching;
use crate::fighters::Fighters;
use crate::guns::Guns;
use crate::hiring::Hiring;
use crate::lasting::{Carried, Lasting};
use crate::levels::Levels;
use crate::lobbers::Lobbers;
use crate::loss::Loss;
use crate::machines::Machines;
use crate::masts::Masts;
use crate::menders::Menders;
use crate::mines::Mines;
use crate::mortars::Mortars;
use crate::opponents::Hold;
use crate::pad::Pad;
use crate::paths::{HomeWays, Ways};
use crate::people::{Person, starting_people};
use crate::point::Point;
use crate::power::Power;
use crate::questions::Questions;
use crate::rams::Rams;
use crate::roads::Roads;
use crate::salvage::Salvage;
use crate::scouting::{Scouting, ground_to_scout};
use crate::shields::{Shield, starting_shields};
use crate::stages::{StageOrder, Stages};
use crate::supply_orders::SupplyOrders;
use crate::trainings::Trainings;
use crate::trucks::Trucks;
use crate::upgrades::Upgrades;
use crate::walls::Walls;
use crate::waves::Waves;
use crate::weather::Weather;
use crate::{
    BeaconOrder, Command, DamageView, Event, EventKind, MAP_SIZE, Order, Outcome, RefusedReason,
    Rules, Snapshot,
};

/// Every field here is part of the checksum, apart from those marked `skip`. A feature that is
/// off is `None` and leaves no trace in it. `Eq` keeps decimal fields out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Sim {
    pub(crate) rules: Rules,
    /// Never changes, so `region_checksum` stands in for it.
    #[serde(skip)]
    pub(crate) region: Region,
    /// Worked out from the land. `None` while crews walk straight over everything.
    #[serde(skip)]
    pub(crate) ways: Option<Ways>,
    /// The same for rams, while `ways` is `None`. Worked out from the land, so saves leave it out.
    #[serde(skip)]
    pub(crate) ram_ways: Option<Ways>,
    /// Worked out from the land too.
    #[serde(skip)]
    pub(crate) to_scout: Vec<u64>,
    /// Worked out from `ways` and the roads. `None` if crews walk straight over everything.
    #[serde(skip)]
    pub(crate) home_ways: Option<HomeWays>,
    pub(crate) region_checksum: u64,
    pub(crate) seed: u64,
    pub(crate) clock: Clock,
    // One field for each feature, holding all of its state.
    pub(crate) pad: Pad,
    pub(crate) shields: Vec<Shield>,
    pub(crate) crews: Vec<Crew>,
    /// What the player chose instead of `shelter_after_work` in the rules.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) shelter_alone: Option<bool>,
    /// The slag of this fall that has not come down yet.
    pub(crate) zones: Vec<Zone>,
    pub(crate) salvage: Salvage,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) scouting: Option<Scouting>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) stages: Option<Stages>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) buildings: Option<Buildings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) machines: Option<Machines>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) people: Option<Vec<Person>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) upgrades: Option<Upgrades>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fetching: Option<Fetching>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) beacon: Option<Beacon>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) hive: Option<Hold>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) walls: Option<Walls>,
    #[serde(skip_serializing_if = "Weather::is_empty")]
    pub(crate) weather: Weather,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) chains: Option<Chains>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) questions: Option<Questions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) power: Option<Power>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) roads: Option<Roads>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) trucks: Option<Trucks>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) charges: Option<Charges>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) loss: Option<Loss>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) waves: Option<Waves>,
    /// What each crew carries, in the order of `crews`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) loads: Option<Vec<Load>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) hiring: Option<Hiring>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) levels: Option<Levels>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) supply_orders: Option<SupplyOrders>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) guns: Option<Guns>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fighters: Option<Fighters>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) rams: Option<Rams>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mortars: Option<Mortars>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) trainings: Option<Trainings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) lobbers: Option<Lobbers>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) lasting: Option<Lasting>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) masts: Option<Masts>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) menders: Option<Menders>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mines: Option<Mines>,
    /// What has happened since the last call. Always empty between calls.
    #[serde(skip)]
    pub(crate) events: Vec<Event>,
}

impl Sim {
    pub fn new(seed: u64, rules: Rules, region: Region) -> Result<Self, String> {
        Self::start_with(seed, rules, region, Carried::default())
    }

    /// The same, with what the player keeps from earlier runs. While lasting upgrades are off,
    /// that changes nothing.
    pub fn start_with(
        seed: u64,
        rules: Rules,
        region: Region,
        carried: Carried,
    ) -> Result<Self, String> {
        rules.check()?;
        let lasting = Lasting::new(&rules, carried)?;
        let rules = rules.for_run(seed, &region, lasting.as_ref().map_or(0, Lasting::danger));
        let pad = Pad::new(&rules, &region);
        let ways = Ways::for_rules(&rules, &region);
        let home_ways = ways.as_ref().map(|ways| HomeWays::new(ways, pad.at));
        let home = home_ways.as_ref().map(HomeWays::on_foot);
        let crews = starting_crews(&rules, &pad, home);
        let mut sim = Self {
            region_checksum: region.checksum(),
            seed,
            clock: Clock::new(&rules, &region),
            shields: starting_shields(&rules, &pad),
            people: starting_people(
                seed,
                &rules,
                &crews,
                lasting.as_ref().and_then(Lasting::face),
            ),
            crews,
            fetching: Fetching::new(&rules),
            shelter_alone: None,
            loss: Loss::new(&rules),
            hiring: Hiring::new(&rules),
            levels: Levels::new(&rules),
            supply_orders: SupplyOrders::new(&rules),
            zones: Vec::new(),
            salvage: Salvage::new(seed, &rules, &region, home),
            scouting: None,
            stages: Stages::new(&rules),
            buildings: Buildings::new(&rules),
            upgrades: Upgrades::new(&rules),
            machines: None,
            beacon: Beacon::new(&rules),
            chains: Chains::new(&rules),
            questions: Questions::new(&rules),
            power: Power::new(&rules),
            roads: Roads::new(&rules),
            hive: None,
            trucks: Trucks::new(&rules),
            charges: Charges::new(&rules),
            waves: None,
            loads: empty_loads(&rules),
            guns: Guns::new(&rules),
            fighters: None,
            rams: None,
            mortars: Mortars::new(&rules),
            trainings: Trainings::new(&rules, lasting.as_ref().map_or(&[], Lasting::trainings)),
            lobbers: Lobbers::new(&rules),
            lasting,
            masts: Masts::new(&rules),
            menders: Menders::new(&rules),
            mines: Mines::new(&rules),
            pad,
            ways,
            ram_ways: None,
            to_scout: ground_to_scout(home),
            home_ways,
            weather: Weather::default(),
            events: Vec::new(),
            region,
            walls: Walls::new(&rules),
            rules,
        };
        sim.fit_familiar_part();
        sim.leave_lost_property();
        sim.start_scouting();
        sim.tell_side();
        sim.start_machines();
        sim.start_hive();
        sim.start_waves();
        sim.start_fighters();
        sim.start_rams();
        sim.place_vents();
        Ok(sim)
    }

    /// The rules it started with. A run from a save keeps them, even if the game's have changed.
    pub fn rules(&self) -> &Rules {
        &self.rules
    }

    pub fn step(&self) -> u32 {
        self.clock.step
    }

    /// Carries out one player action at once, without moving time on, so that orders given
    /// while paused are answered. Always returns at least one event.
    pub fn command(&mut self, command: &Command) -> Vec<Event> {
        let result = if self.clock.outcome.is_some() {
            Err(RefusedReason::RunOver)
        } else if command.step != self.clock.step {
            Err(RefusedReason::WrongStep)
        } else {
            self.carry_out(&command.order)
        };
        if let Err(reason) = result {
            self.say(EventKind::OrderRefused { reason });
        }
        self.watch_power();
        self.notice_enemies();
        std::mem::take(&mut self.events)
    }

    /// The same as [`Sim::command`], for a command that arrives as JSON.
    pub fn command_json(&mut self, text: &str) -> Vec<Event> {
        match serde_json::from_str(text) {
            Ok(command) => self.command(&command),
            Err(_) => {
                self.say(EventKind::OrderRefused {
                    reason: RefusedReason::NotUnderstood,
                });
                std::mem::take(&mut self.events)
            }
        }
    }

    /// Checks everything before changing anything, so a refused order leaves no trace.
    fn carry_out(&mut self, order: &Order) -> Result<(), RefusedReason> {
        match *order {
            Order::MoveCrew { crew, x, y } => self.order_crew(crew, Task::Move, on_map(x, y)?),
            Order::ShelterCrew { crew } => self.order_crew(crew, Task::Shelter, self.pad.at),
            Order::TreatCrew { crew } => self.treat(crew),
            Order::Gather { crew, pile } => {
                let found = self.salvage.piles.iter().find(|other| other.id == pile);
                let at = found.ok_or(RefusedReason::NoSuchPile)?.at;
                if !self.is_seen(at) {
                    return Err(RefusedReason::NoSuchPile);
                }
                self.order_crew(crew, Task::Gather { pile }, at)
            }
            Order::RepairPad { crew } => {
                if self.pad.health == self.rules.pad.health {
                    return Err(RefusedReason::NothingToRepair);
                }
                self.order_crew(crew, Task::RepairPad, self.pad.at)
            }
            Order::RepairShield { crew, shield } => {
                let found = self.shields.iter().find(|other| other.id == shield);
                let found = found.ok_or(RefusedReason::NoSuchShield)?;
                if found.health == self.rules.shields.health {
                    return Err(RefusedReason::NothingToRepair);
                }
                self.order_crew(crew, Task::RepairShield { shield }, found.at)
            }
            Order::BuildShield { x, y } => self.build_shield(x, y),
            Order::MoveShield { shield, x, y } => self.move_shield(shield, x, y),
            Order::SetShelterAlone { on } => {
                self.shelter_alone = Some(on);
                self.say(EventKind::ShelterAloneSet { on });
                Ok(())
            }
            Order::FinishRun => self.finish_run(),
            Order::Stages(StageOrder::CallProvingFall) => self.call_proving_fall(),
            Order::Buildings(ref order) => self.order_building(order),
            Order::Upgrades(ref order) => self.order_upgrade(order),
            Order::Fetching(ref order) => self.order_fetching(order),
            Order::Machines(ref order) => self.order_machines(order),
            Order::Hive(ref order) => self.order_against_hive(order),
            Order::Beacon(BeaconOrder::PlaceBeacon { x, y }) => self.place_beacon(x, y),
            Order::Chains(ref order) => self.order_chain(order),
            Order::Walls(ref order) => self.wall_order(order),
            Order::Questions(ref order) => self.answer_question(order),
            Order::Roads(order) => self.order_road(order),
            Order::Blueprints(ref order) => self.order_blueprint(order),
            Order::Trucks(order) => self.order_truck(order),
            Order::Guns(order) => self.order_gun(order),
            Order::Charges(ref order) => self.order_charge(order),
            Order::Loss(ref order) => self.order_loss(order),
            Order::Hiring(ref order) => self.order_hiring(order),
            Order::Levels(ref order) => self.order_level(order),
            Order::Supplies(ref order) => self.order_supplies(order),
            Order::Fighters(ref order) => self.order_fighters(order),
            Order::Rams(ref order) => self.order_ram(order),
            Order::Trainings(ref order) => self.order_training(order),
            Order::Menders(ref order) => self.order_mender(order),
            Order::Mines(order) => self.order_mine(order),
        }
    }

    /// How the run ended, or `None` while it goes on.
    pub fn outcome(&self) -> Option<Outcome> {
        self.clock.outcome
    }

    /// Moves time on by one step. Once the run has ended, nothing changes, not even the step.
    pub fn advance(&mut self) -> Vec<Event> {
        if self.clock.outcome.is_some() {
            return Vec::new();
        }
        self.clock.step += 1;
        // The order of these is part of the rules: changing it changes results.
        let before: Vec<Point> = self.crews.iter().map(|crew| crew.at).collect();
        self.move_crews();
        self.follow_rally();
        self.carry_crews();
        self.fighters_act();
        self.move_menders();
        self.shields_ready();
        self.buildings_ready();
        self.move_goods();
        // A gun comes before charges in the one step in which it asks for powder: as a wave sets off,
        // or later if it can only shoot from then on. Before that, crews that shelter
        // leave it alone, but the player may send one for a charge.
        self.load_guns();
        self.pick_up_charges();
        // Before anything lands, because losing the pad ends the step there.
        self.cool_slag();
        self.zones_become_exact();
        // After cooling, so that a pile found now holds what the player is told.
        self.look_around(&before);
        self.evacuate();
        self.stop_watcher();
        self.follow_stages();
        self.enemies_act();
        if self.clock.outcome.is_none() {
            // Not while they act, because an explosion can wreck some of them. Before the mortars,
            // so that none shoots with powder that is lost.
            self.broken_stores_explode();
            self.mortars_act();
            self.guns_hurt_nests();
            self.land_slag();
        }
        if self.clock.outcome.is_none() {
            self.weather_acts();
            // After both, so that it also sees the harm that weather does.
            self.watch_audit();
            self.work();
            // After crews, who get the last of the metal.
            self.menders_work();
            // Before the next phase, which can start a wave.
            self.watch_factory();
            self.hold_phase();
            // After a wave has put off the end, or nests that eat as it comes would eat twice.
            self.nests_eat();
            if self.clock.step == self.clock.phase_ends {
                self.next_phase();
            }
            self.rest_crews();
            self.follow_relief();
        }
        self.watch_pad();
        // Again, because slag can end the factory and the run at once.
        self.watch_factory();
        self.watch_power();
        self.notice_enemies();
        std::mem::take(&mut self.events)
    }

    pub(crate) fn say(&mut self, kind: EventKind) {
        self.note_harm(&kind);
        self.note_first_down(&kind);
        let step = self.clock.step;
        let person = self.tell_people(&kind);
        self.events.push(Event { step, kind });
        self.events.extend(person.map(|kind| Event { step, kind }));
    }

    pub fn snapshot(&self) -> Snapshot {
        let rules = &self.rules;
        let (shield_metal_cost, shield_rare_metal_cost) = self.shield_cost();
        Snapshot {
            seed: self.seed.cast_signed().to_string(),
            step: self.clock.step,
            map_size: MAP_SIZE,
            phase: self.clock.phase,
            fall: self.clock.fall,
            last_fall: self.last_fall(),
            length: self.rules.run_length(self.seed),
            phase_ends_at_step: self.clock.phase_ends,
            calm: self.calm_view(),
            outcome: self.clock.outcome,
            can_finish: self.can_finish(),
            metal: self.salvage.metal,
            rare_metal: self.salvage.rare_metal,
            shield_metal_cost,
            rare_metal_gathered: self.salvage.rare_metal_gathered,
            shield_rare_metal_cost,
            treatment_cost: self.rules.crews.treatment_cost,
            repair_metal_per_second: rules.crews.repair_metal_per_second,
            repair_health_per_second: rules.crews.repair_per_second,
            damage_per_size: DamageView {
                pad: rules.pad.damage_per_size,
                shield: self.strained(rules.shields.damage_per_size),
                crew: rules.crews.damage_per_size,
                shield_by_blast: self.strained(rules.shields.blast_damage_per_size.unwrap_or(0)),
            },
            pad: self.pad_view(),
            shields: self.shield_views(),
            crews: self.crew_views(),
            next_fall: self.fall_news(),
            zones: self
                .zones
                .iter()
                .filter(|zone| self.is_shown(zone))
                .map(|zone| self.zone_view(zone))
                .collect(),
            piles: self
                .salvage
                .piles
                .iter()
                .filter(|pile| self.is_seen(pile.at))
                .map(|pile| self.pile_view(pile))
                .collect(),
            scouting: self.scouting_view(),
            stages: self.stages_view(),
            buildings: self.buildings_view(),
            sites: self.site_views(),
            people: self.people_view(),
            upgrades: self.upgrades_view(),
            beacon: self.beacon_view(),
            hive: self.hive_view(),
            walls: self.walls_view(),
            weather: self.weather_view(),
            chains: self.chains_view(),
            questions: self.questions_view(),
            power: self.power_view(),
            roads: self.roads_view(),
            trucks: self.trucks_view(),
            charges: self.charges_view(),
            memorials: self.memorial_views(),
            waves: self.waves_view(),
            hiring: self.hiring_view(),
            levels: self.levels_view(),
            supply_orders: self.supply_orders_view(),
            fighters: self.fighters_view(),
            rams: self.rams_view(),
            mortars: self.mortars_view(),
            trainings: self.trainings_view(),
            lobbers: self.lobbers_view(),
            lasting: self.lasting_view(),
            vents: self.vents_view(),
            menders: self.menders_view(),
            mines: self.mines_view(),
        }
    }

    /// The land this run is played on.
    pub fn region(&self) -> &Region {
        &self.region
    }

    /// Two simulations with the same checksum are in the same state.
    pub fn checksum(&self) -> u64 {
        checksum(self)
    }
}

pub(crate) fn on_map(x: i32, y: i32) -> Result<Point, RefusedReason> {
    let map = 0..MAP_SIZE;
    if map.contains(&x) && map.contains(&y) {
        Ok(Point { x, y })
    } else {
        Err(RefusedReason::OutsideMap)
    }
}
