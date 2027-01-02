//! Simple automatic players, and what is worth knowing about their runs. They cannot say
//! whether the game is fun.

pub mod defend;
pub mod fighters;
pub mod report;

use std::collections::BTreeMap;

use defend::Defend;
use slagfall_planet::Region;
use slagfall_sim::{
    BuildingOrder, Command, Cover, CrewView, Event, EventKind, FallKind, FetchingOrder,
    FighterEvent, FighterOrder, HiringOrder, LossEvent, Order, Outcome, Pay, Phase, PileView,
    RamEvent, RamOrder, Rules, ShieldView, Sim, Snapshot, Specialist, StoreEvent, TaskKind,
    TrainingEvent, TrainingOrder, UpgradeOrder, UpgradeTarget, WaveEvent, WeatherEffect, ZoneView,
};

/// When a player sends crews to the shelter. Sizes are the smallest forecast size that counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shelter {
    Never,
    EveryFall,
    /// Only a crew that a piece could hurt.
    InReach(u32),
    /// Every crew while such a piece is still to land, wherever it is.
    WhileAny(u32),
    /// From every piece of a shower, whose zones may not show the large one, and otherwise while
    /// such a piece is still to land.
    ByKind(u32),
    /// Only out of a zone that shows exactly. With `true`, a crew goes on there as long as the
    /// evacuation drill will still make it leave.
    OutOfExact(bool),
}

/// What a player moves shields for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Never,
    /// Spare shields go over crews in danger, and back to the pad after the fall.
    OverCrews,
    /// The first shield goes where it still covers the pad and the least slag is expected on it.
    AwayFromSlag,
    /// The first shield goes where the pad should lose least, and then the shield itself.
    ToSavePad,
    /// Every shield goes to that place.
    AllToSavePad,
}

/// What a player does about enemies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fight {
    Never,
    /// Every crew goes to where enemies reach the pad and stays until they are gone.
    All,
    /// The same, but leaves the last enemy of a wave alone, so that calm waits for it.
    LeaveOne,
}

/// How a player plays: which of the choices in the game it makes use of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub shelter: Shelter,
    pub gathers: bool,
    pub repairs: bool,
    pub treats: bool,
    pub builds: bool,
    /// Builds a generator while shields lack power.
    pub powers: bool,
    pub moves: Move,
    /// The parts it buys when it can, for every crew and shield, while upgrades are on.
    pub upgrades: &'static [&'static str],
    /// Buys the part that lets every beacon reach further.
    pub magnet: bool,
    /// The parts it buys for its guns, while these are on.
    pub gun_parts: &'static [&'static str],
    /// The same for what all its fighters get at once.
    pub fighter_parts: &'static [&'static str],
    /// Fetches crews that are down, while the rules have that.
    pub fetches: bool,
    /// The most crews it hires, while the rules have that.
    pub hires: u32,
    /// Buys food for them.
    pub feeds: bool,
    /// Brings crews in before weather puts them down.
    pub minds_weather: bool,
    pub fights: Fight,
    pub defends: Defend,
    /// Buys each training it can, and uses it: see `training`.
    pub trains: bool,
    /// What it lets a crew learn in foreman school. The first crew does the repairs and comes first
    /// for walls and guns, so that one becomes the builder, and the last one the gatherer.
    pub schools: Specialist,
    /// The most fighters it has, the free one included. With 0 it never gives one an order.
    pub fighters: usize,
    /// How many of those it buys are rams, before any other.
    pub rams: usize,
}

impl Plan {
    /// Gives no orders at all.
    pub const ABSENT: Self = Self {
        shelter: Shelter::Never,
        gathers: false,
        repairs: false,
        treats: false,
        builds: false,
        powers: false,
        moves: Move::Never,
        upgrades: &[],
        magnet: false,
        gun_parts: &[],
        fighter_parts: &[],
        fetches: false,
        hires: 0,
        feeds: true,
        minds_weather: false,
        fights: Fight::Never,
        defends: Defend::NOTHING,
        trains: false,
        schools: Specialist::Gatherer,
        fighters: 0,
        rams: 0,
    };
    /// Shelters for every fall, then repairs and gathers.
    pub const CAREFUL: Self = Self {
        shelter: Shelter::EveryFall,
        gathers: true,
        repairs: true,
        treats: true,
        builds: true,
        powers: true,
        moves: Move::Never,
        upgrades: &["tuned_dome", "braced_dome", "padded_suit", "plated_suit"],
        magnet: false,
        gun_parts: &["heavy_barrel", "long_barrel"],
        fighter_parts: &["extra_plates"],
        fetches: false,
        hires: 0,
        feeds: true,
        minds_weather: true,
        fights: Fight::All,
        defends: Defend::BOTH,
        trains: true,
        schools: Specialist::Gatherer,
        fighters: 2,
        rams: 1,
    };
    /// The same as careful, but shelters only a crew that a forecast piece could hurt.
    pub const WATCHFUL: Self = Self {
        shelter: Shelter::InReach(1),
        ..Self::CAREFUL
    };
    /// The same as watchful, but takes no notice of small pieces.
    pub const SELECTIVE: Self = Self {
        shelter: Shelter::InReach(2),
        ..Self::CAREFUL
    };
    /// Looks at how large pieces are, but not at where they will land.
    pub const SIZE_ONLY: Self = Self {
        shelter: Shelter::WhileAny(2),
        ..Self::CAREFUL
    };
    /// The same as careful, but never shelters.
    pub const BOLD: Self = Self {
        shelter: Shelter::Never,
        ..Self::CAREFUL
    };
    /// Never shelters or repairs, and always goes for the nearest metal.
    pub const GREEDY: Self = Self {
        repairs: false,
        ..Self::BOLD
    };
    /// The same as careful, but moves the first shield out of the way of slag.
    pub const GUARDING: Self = Self {
        moves: Move::AwayFromSlag,
        ..Self::CAREFUL
    };
    /// The same as size only, but moves the first shield to where the pad should lose least.
    pub const CATCHING: Self = Self {
        moves: Move::ToSavePad,
        ..Self::SIZE_ONLY
    };
    /// The same, but never builds another shield.
    pub const CATCHING_ALONE: Self = Self {
        builds: false,
        ..Self::CATCHING
    };
    /// The same as catching, but moves every shield and not only the first.
    pub const CATCHING_ALL: Self = Self {
        moves: Move::AllToSavePad,
        ..Self::CATCHING
    };
    /// The same as that, but hides from the whole of a shower.
    pub const KIND_READER: Self = Self {
        shelter: Shelter::ByKind(2),
        ..Self::CATCHING_ALL
    };
    /// Raises the wall that the fall leans to, puts the beacon just outside it, and builds no
    /// other shield. If this were always best, nobody would need to look at the map.
    pub const ROUTINE: Self = Self {
        shelter: Shelter::ByKind(2),
        upgrades: &[],
        builds: false,
        defends: Defend {
            guns: 0,
            walls: true,
            routine: true,
        },
        ..Self::CATCHING
    };
    pub const ROUTINE_WITH_GUN: Self = Self {
        defends: Defend {
            guns: 1,
            ..Self::ROUTINE.defends
        },
        ..Self::ROUTINE
    };
    pub const ROUTINE_WITH_SHIELDS: Self = Self {
        builds: true,
        ..Self::ROUTINE_WITH_GUN
    };
    /// Never shelters before a fall, but leaves each zone that shows exactly, and goes on elsewhere.
    pub const LEAVING: Self = Self {
        shelter: Shelter::OutOfExact(false),
        ..Self::BOLD
    };
    /// The same, but works on in such a zone until the evacuation drill makes the crew leave.
    pub const RELYING: Self = Self {
        shelter: Shelter::OutOfExact(true),
        ..Self::BOLD
    };
    /// Also lets its beacons reach further.
    pub const ROUTINE_WITH_MAGNET: Self = Self {
        magnet: true,
        ..Self::ROUTINE_WITH_SHIELDS
    };
    /// The same as watchful, and moves shields, fetches crews and hires one too, so it makes every choice there is.
    pub const EVERYTHING: Self = Self {
        moves: Move::OverCrews,
        upgrades: &["tuned_dome", "wide_dome", "padded_suit", "runner_frame"],
        gun_parts: &["heavy_barrel", "armored_mount"],
        fighter_parts: &["long_gun"],
        fetches: true,
        hires: 1,
        ..Self::WATCHFUL
    };
}

/// What one fall cost.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Harm {
    pub pad_damage: u32,
    pub downs: u32,
    /// Whether a crew was hurt, the pad was hit or a shield broke.
    pub any: bool,
}

/// How many hits got through, by why nothing stopped them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Causes {
    pub no_shield: u32,
    pub broken: u32,
    pub setting_up: u32,
    pub failed: u32,
}

/// Seconds that standing crews spent in calm, added up over the crews.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Calm {
    pub idle: u32,
    pub all: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub survived: bool,
    /// The fall in which the run ended.
    pub last_fall: u32,
    pub pad_health: u32,
    /// Rare metal gathered, less what treating crews cost.
    pub haul: u32,
    /// Rare metal left at the end, which is the score the game shows.
    pub score: u32,
    pub shields: usize,
    /// One for each fall that began, the first fall first.
    pub harm: Vec<Harm>,
    pub pad_hits: Causes,
    pub crew_hits: Causes,
    pub first_calm: Calm,
    pub later_calms: Calm,
    pub treated: u32,
    pub built: u32,
    pub moved: u32,
    pub upgraded: u32,
    pub magnets: u32,
    pub gun_parts: u32,
    pub fighter_parts: u32,
    pub fetched: u32,
    pub hired: u32,
    pub deaths: u32,
    pub guns: u32,
    /// How often it sent a crew to raise a wall.
    pub walls: u32,
    /// What enemies took off the pad.
    pub pad_lost_to_enemies: u32,
    pub wrecked_by_crews: u32,
    pub wrecked_by_slag: u32,
    pub wrecked_by_guns: u32,
    pub wrecked_by_fighters: u32,
    pub wrecked_by_stores: u32,
    /// Storehouses that blew up.
    pub exploded: Vec<u32>,
    /// How many it bought, how many it lost, and how often it sent some of them somewhere.
    pub fighters: u32,
    pub fighters_lost: u32,
    pub rams: u32,
    /// How many enemies slag wrecked after a ram had shoved them.
    pub shoved_into_slag: u32,
    /// How often rams shoved each enemy.
    pub shoves: BTreeMap<u32, u32>,
    pub fighter_orders: u32,
    /// How many trainings it bought, and how often a rally or the drill was used.
    pub trainings: u32,
    pub rallies: u32,
    pub drills: u32,
    pub waves: u32,
    /// Metal gathered, spent or not.
    pub metal: u32,
    /// Seconds that standing crews spent on the way to an enemy or hitting one, and all of theirs.
    pub crew_fights: u32,
    pub crew_time: u32,
    /// Enemies that nothing wrecked before the next wave or the end.
    pub enemies_left: u32,
    pub generators: u32,
    /// The most seconds in a row in which no order could have changed anything: every crew was
    /// down, none could be treated, no shield worked and there was no metal for another.
    pub longest_wait: u32,
    /// Whether calm offered no way out of such a wait. The rules mean to prevent it. A player who
    /// turns down treatment in calm may still have to wait through the next fall.
    pub stuck: bool,
}

impl Run {
    pub fn downs(&self) -> u32 {
        self.harm.iter().map(|harm| harm.downs).sum()
    }
}

impl Causes {
    fn add(&mut self, cover: Cover) {
        match cover {
            Cover::None => self.no_shield += 1,
            Cover::Broken => self.broken += 1,
            Cover::SettingUp => self.setting_up += 1,
            Cover::Failed => self.failed += 1,
        }
    }
}

/// Plays one run to its end. The player looks once a second.
pub fn play(plan: Plan, seed: u64, rules: &Rules, region: Region) -> Run {
    let mut sim = Sim::new(seed, rules.clone(), region).unwrap();
    let mut run = Run {
        survived: false,
        last_fall: 1,
        pad_health: 0,
        haul: 0,
        score: 0,
        shields: 0,
        harm: Vec::new(),
        pad_hits: Causes::default(),
        crew_hits: Causes::default(),
        first_calm: Calm::default(),
        later_calms: Calm::default(),
        treated: 0,
        built: 0,
        moved: 0,
        upgraded: 0,
        magnets: 0,
        gun_parts: 0,
        fighter_parts: 0,
        fetched: 0,
        hired: 0,
        deaths: 0,
        guns: 0,
        walls: 0,
        pad_lost_to_enemies: 0,
        wrecked_by_crews: 0,
        wrecked_by_slag: 0,
        wrecked_by_guns: 0,
        wrecked_by_fighters: 0,
        wrecked_by_stores: 0,
        exploded: Vec::new(),
        fighters: 0,
        fighters_lost: 0,
        rams: 0,
        shoved_into_slag: 0,
        shoves: BTreeMap::new(),
        fighter_orders: 0,
        trainings: 0,
        rallies: 0,
        drills: 0,
        waves: 0,
        metal: 0,
        crew_fights: 0,
        crew_time: 0,
        enemies_left: 0,
        generators: 0,
        longest_wait: 0,
        stuck: false,
    };
    let mut paid = 0;
    let mut wait = 0;
    loop {
        let mut now = sim.snapshot();
        run.harm.resize(now.fall as usize, Harm::default());
        if let Some(outcome) = now.outcome {
            run.survived = outcome == Outcome::Survived;
            run.last_fall = now.fall;
            run.pad_health = now.pad.health;
            run.haul = now.rare_metal_gathered - paid;
            run.score = now.rare_metal;
            run.shields = now.shields.len();
            return run;
        }
        let orders = orders(plan, &sim, &now, rules);
        let has_orders = !orders.is_empty();
        for order in orders {
            let step = now.step;
            let count = match &order {
                Order::TreatCrew { .. } => Some(&mut run.treated),
                Order::BuildShield { .. } => Some(&mut run.built),
                Order::MoveShield { .. } => Some(&mut run.moved),
                Order::Upgrades(UpgradeOrder::FitUpgrade { upgrade, id }) => {
                    Some(if plan.gun_parts.contains(&upgrade.as_str()) {
                        &mut run.gun_parts
                    } else if plan.fighter_parts.contains(&upgrade.as_str()) {
                        &mut run.fighter_parts
                    } else if *id == 0 {
                        &mut run.magnets
                    } else {
                        &mut run.upgraded
                    })
                }
                Order::Fetching(_) => Some(&mut run.fetched),
                Order::Buildings(BuildingOrder::PlaceBuilding { kind, .. }) => {
                    let guns = rules.guns.iter().flat_map(|all| &all.guns);
                    let mut guns = guns.map(|gun| &gun.building.name);
                    let is_gun = guns.any(|name| name == kind);
                    Some(if is_gun {
                        &mut run.guns
                    } else {
                        &mut run.generators
                    })
                }
                Order::Walls(_) => Some(&mut run.walls),
                Order::Hiring(HiringOrder::HireCrew) => Some(&mut run.hired),
                Order::Fighters(FighterOrder::BuyFighter) => Some(&mut run.fighters),
                Order::Rams(RamOrder::BuyRam) => Some(&mut run.rams),
                Order::Fighters(_) => Some(&mut run.fighter_orders),
                Order::Trainings(TrainingOrder::Train { .. }) => Some(&mut run.trainings),
                Order::Trainings(TrainingOrder::Rally) => Some(&mut run.rallies),
                _ => None,
            };
            let events = sim.command(&Command { step, order });
            assert!(!events.is_empty());
            let refused = matches!(events[0].kind, EventKind::OrderRefused { .. });
            if let Some(count) = count
                && !refused
            {
                *count += 1;
            }
            paid += events.iter().map(rare_metal_paid).sum::<u32>();
        }
        // Making one is slow, and without orders nothing has changed.
        if has_orders {
            now = sim.snapshot();
        }
        if now.phase == Phase::Calm {
            watch_calm(&now, &mut run);
        }
        watch_crews(plan, &now, &mut run);
        wait = if is_helpless(&now) { wait + 1 } else { 0 };
        run.longest_wait = run.longest_wait.max(wait);
        run.stuck |= wait > 0 && now.phase == Phase::Calm;
        for _ in 0..slagfall_sim::STEPS_PER_SECOND {
            for event in sim.advance() {
                count(&event, &mut run);
            }
        }
    }
}

fn rare_metal_paid(event: &Event) -> u32 {
    match event.kind {
        EventKind::CrewRecovered {
            rare_metal_paid, ..
        } => rare_metal_paid,
        _ => 0,
    }
}

fn can_treat(now: &Snapshot, crew: &CrewView) -> bool {
    let price = crew.treatment_cost.unwrap_or(now.treatment_cost);
    crew.can_be_treated && now.rare_metal >= price
}

fn is_helpless(now: &Snapshot) -> bool {
    let mut crews = now.crews.iter();
    let can_build =
        now.metal >= now.shield_metal_cost && now.rare_metal >= now.shield_rare_metal_cost;
    crews.all(|crew| crew.health == 0 && !can_treat(now, crew))
        && now.shields.iter().all(|shield| shield.health == 0)
        && !can_build
}

/// A crew that stands beside an enemy with nothing else to do fights it.
fn watch_crews(plan: Plan, now: &Snapshot, run: &mut Run) {
    let place = fighting_place(plan, now);
    for crew in now.crews.iter().filter(|crew| crew.health > 0) {
        run.crew_time += 1;
        let goes = crew.task == TaskKind::Defend
            || crew.task == TaskKind::Move
                && place
                    .is_some_and(|at| within(FIGHTS_WITHIN, (crew.target_x, crew.target_y), at));
        let waves = now.waves.iter();
        let mut near = waves.flat_map(|waves| {
            let at = move |enemy: &&slagfall_sim::EnemyView| {
                within(waves.reach, (crew.x, crew.y), (enemy.x, enemy.y))
            };
            waves.enemies.iter().filter(at)
        });
        let hits = crew.task == TaskKind::Idle && (near.next().is_some() || place.is_some());
        run.crew_fights += u32::from(goes || hits);
    }
}

fn watch_calm(now: &Snapshot, run: &mut Run) {
    let standing = now.crews.iter().filter(|crew| crew.health > 0);
    // A hurt crew in the shelter is healing, which is something to do.
    let idle = standing.clone().filter(|crew| match crew.task {
        TaskKind::Idle => true,
        TaskKind::Shelter => crew.health == crew.max_health,
        _ => false,
    });
    let calm = if now.fall == 1 {
        &mut run.first_calm
    } else {
        &mut run.later_calms
    };
    calm.idle += idle.count() as u32;
    calm.all += standing.count() as u32;
}

fn count(event: &Event, run: &mut Run) {
    let harm = run.harm.last_mut().expect("a run starts in fall 1");
    match event.kind {
        EventKind::PadDamaged { damage, cover, .. } => {
            harm.pad_damage += damage;
            harm.any = true;
            run.pad_hits.add(cover);
        }
        EventKind::CrewHurt { health, cover, .. } => {
            harm.downs += u32::from(health == 0);
            harm.any = true;
            run.crew_hits.add(cover);
        }
        EventKind::ShieldFailed { .. } => harm.any = true,
        EventKind::Loss(LossEvent::PersonDied { .. }) => run.deaths += 1,
        EventKind::MetalGathered { metal, .. } => run.metal += metal,
        EventKind::Fighters(FighterEvent::FighterLost { .. }) => run.fighters_lost += 1,
        EventKind::Rams(RamEvent::EnemyShoved { enemy, .. }) => {
            *run.shoves.entry(enemy).or_default() += 1;
        }
        EventKind::Rams(RamEvent::ShovedEnemyWrecked { .. }) => run.shoved_into_slag += 1,
        EventKind::Trainings(TrainingEvent::CrewEvacuated { .. }) => run.drills += 1,
        EventKind::Waves(WaveEvent::WaveStarted { .. }) => run.waves += 1,
        EventKind::Waves(WaveEvent::EnemyHitPad { damage, .. }) => {
            harm.pad_damage += damage;
            harm.any = true;
            run.pad_lost_to_enemies += damage;
        }
        EventKind::Stores(StoreEvent::StoreExploded { building, .. }) => {
            run.exploded.push(building);
        }
        EventKind::Waves(WaveEvent::EnemyHitCrew { health: 0, .. })
        | EventKind::Stores(StoreEvent::ExplosionHurtCrew { health: 0, .. }) => harm.downs += 1,
        EventKind::Waves(WaveEvent::EnemyWrecked {
            crew,
            zone,
            building,
            fighter,
            ..
        }) => {
            run.wrecked_by_fighters += u32::from(fighter.is_some());
            if building.is_some_and(|building| run.exploded.contains(&building)) {
                run.wrecked_by_stores += 1;
            } else {
                run.wrecked_by_guns += u32::from(building.is_some());
            }
            run.wrecked_by_crews += u32::from(crew.is_some());
            run.wrecked_by_slag += u32::from(zone.is_some());
        }
        EventKind::Waves(WaveEvent::WaveLeft { left, .. }) => run.enemies_left += left,
        _ => {}
    }
}

/// Whether a crew, or where it is going, could be hurt by a piece one size larger than
/// forecast. Leaves out pieces with a forecast size below `smallest`.
fn in_reach(now: &Snapshot, crew: &CrewView, smallest: u32) -> bool {
    now.zones.iter().any(|zone| {
        let one_size = zone.blast_radius / zone.likely_size as i32;
        let reach = zone.radius + zone.blast_radius + one_size;
        let places = [(crew.x, crew.y), (crew.target_x, crew.target_y)];
        zone.likely_size >= smallest && places.iter().any(|&at| within(reach, at, (zone.x, zone.y)))
    })
}

fn within(reach: i32, (x, y): (i32, i32), (to_x, to_y): (i32, i32)) -> bool {
    let (dx, dy) = (i64::from(to_x - x), i64::from(to_y - y));
    dx * dx + dy * dy <= i64::from(reach) * i64::from(reach)
}

/// Whether a crew must turn back now to reach the shelter with some health left. One that did
/// stays in until it is well again.
fn flees_weather(now: &Snapshot, crew: &CrewView, rules: &Rules) -> bool {
    let Some(weather) = now.weather.as_ref().filter(|weather| weather.is_here) else {
        return false;
    };
    let WeatherEffect::AcidFog {
        crew_damage_per_second: damage,
    } = weather.effect
    else {
        return false;
    };
    if crew.task == TaskKind::Shelter {
        return crew.health < crew.max_health * 3 / 4;
    }
    let kept_out = |shield: &ShieldView| {
        shield.health > 0
            && now.step >= shield.ready_at_step
            && within(shield.radius, (crew.x, crew.y), (shield.x, shield.y))
    };
    if now.shields.iter().any(kept_out) {
        return false;
    }
    let (x, y) = (i64::from(crew.x - now.pad.x), i64::from(crew.y - now.pad.y));
    let walk = (x * x + y * y).isqrt() as u32 / rules.crews.speed_per_second as u32;
    crew.health <= (walk + 5) * damage
}

/// Whether the evacuation drill would still make this crew leave in this fall.
fn drill_waits_for(now: &Snapshot, crew: &CrewView) -> bool {
    let trainings = now.trainings.as_ref();
    let drilled = trainings.and_then(|all| all.drilled.as_ref());
    drilled.is_some_and(|drilled| !drilled.contains(&crew.id))
}

/// Whether slag of the likely size could hurt somebody there, from a zone that shows exactly.
fn in_exact_zone(now: &Snapshot, at: (i32, i32)) -> bool {
    let mut exact = now.zones.iter().filter(|zone| !zone.rough);
    exact.any(|zone| within(zone.radius + zone.blast_radius, at, (zone.x, zone.y)))
}

fn shelters(plan: Plan, now: &Snapshot, crew: &CrewView) -> bool {
    let still_to_land = |smallest| now.zones.iter().any(|zone| zone.likely_size >= smallest);
    let danger = matches!(now.phase, Phase::Warning | Phase::Fall);
    danger
        && match plan.shelter {
            Shelter::Never => false,
            Shelter::EveryFall => true,
            Shelter::WhileAny(smallest) => still_to_land(smallest),
            Shelter::ByKind(smallest) => {
                let shower = now
                    .next_fall
                    .is_some_and(|news| news.kind == FallKind::Shower);
                still_to_land(if shower { 1 } else { smallest })
            }
            Shelter::OutOfExact(relies) => {
                let waits = relies && drill_waits_for(now, crew);
                !waits && in_exact_zone(now, (crew.x, crew.y))
            }
            Shelter::InReach(smallest) => {
                // Starts to look 15 seconds before the fall. A crew in the shelter stays there
                // until the last piece that matters is down.
                let soon = now.phase == Phase::Fall || now.step + 150 >= now.phase_ends_at_step;
                let waits = crew.task == TaskKind::Shelter && still_to_land(smallest);
                let covered = plan.moves == Move::OverCrews && is_covered(now, crew);
                waits || soon && !covered && in_reach(now, crew, smallest)
            }
        }
}

/// Whether a shield that works, or will before the fall, covers a crew that is staying where it is.
fn is_covered(now: &Snapshot, crew: &CrewView) -> bool {
    let fall_begins = match now.phase {
        Phase::Fall => now.step,
        _ => now.phase_ends_at_step,
    };
    now.shields.iter().any(|shield| {
        shield.health > 0
            && shield.ready_at_step <= fall_begins
            && within(shield.radius, (crew.x, crew.y), (shield.x, shield.y))
            && (crew.x, crew.y) == (crew.target_x, crew.target_y)
    })
}

/// The first shield stays at the pad. In the warning, each other one that works goes to a
/// crew in danger where it stands, if it can be ready in time. In calm they come back.
fn moves_over_crews(now: &Snapshot, rules: &Rules) -> Vec<Order> {
    let setup = rules.shields.setup_seconds * slagfall_sim::STEPS_PER_SECOND;
    let in_time = now.step + setup <= now.phase_ends_at_step;
    let pad = (now.pad.x, now.pad.y);
    let mut spare = now.shields.iter().skip(1).filter(|shield| {
        shield.health > now.damage_per_size.shield && shield.ready_at_step <= now.step
    });
    let to = |shield, (x, y)| Order::MoveShield { shield, x, y };
    match now.phase {
        Phase::Warning if in_time => now
            .crews
            .iter()
            .filter(|crew| crew.health > 0 && crew.task != TaskKind::Shelter)
            .filter(|crew| (crew.x, crew.y) == (crew.target_x, crew.target_y))
            .filter(|crew| in_reach(now, crew, 1) && !is_covered(now, crew))
            .map_while(|crew| {
                // One that already covers a crew stays where it is.
                let free = spare.find(|shield| (shield.x, shield.y) == pad)?;
                Some(to(free.id, (crew.x, crew.y)))
            })
            .collect(),
        Phase::Calm => spare
            .filter(|shield| (shield.x, shield.y) != pad)
            .map(|shield| to(shield.id, pad))
            .collect(),
        _ => Vec::new(),
    }
}

/// A better place for the first shield, if there is one and it can be ready in time. From the
/// playtest lead's check of what a careful reader of the forecast could do.
fn move_away_from_slag(now: &Snapshot, rules: &Rules) -> Option<Order> {
    let setup = rules.shields.setup_seconds * slagfall_sim::STEPS_PER_SECOND;
    let shield = now.shields.first()?;
    let useful = now.phase == Phase::Warning
        && now.step + setup <= now.phase_ends_at_step
        && shield.health > 0
        && shield.ready_at_step <= now.step;
    if !useful {
        return None;
    }
    let grid = |half: i32, apart: i32| {
        (-half..=half).flat_map(move |x| (-half..=half).map(move |y| (x * apart, y * apart)))
    };
    // Looks at points spread over each zone, and counts those under the shield by size.
    let expected = |at: (i32, i32)| -> u32 {
        let on_shield = |zone: &ZoneView| {
            let points = grid(4, zone.radius / 4).filter(|&point| {
                within(zone.radius, (0, 0), point)
                    && within(shield.radius, at, (zone.x + point.0, zone.y + point.1))
            });
            points.count() as u32 * zone.likely_size
        };
        now.zones.iter().map(on_shield).sum()
    };
    let pad = (now.pad.x, now.pad.y);
    let (x, y) = grid(3, 300)
        .map(|(x, y)| (pad.0 + x, pad.1 + y))
        .filter(|&spot| within(shield.radius, spot, pad))
        .min_by_key(|&spot| expected(spot))?;
    let better = expected((x, y)) < expected((shield.x, shield.y));
    better.then_some(Order::MoveShield {
        shield: shield.id,
        x,
        y,
    })
}

/// Where the first `count` shields would leave the pad with the least damage to expect, under
/// whichever rule for blasts is on.
fn move_to_save_pad(now: &Snapshot, rules: &Rules, count: usize) -> Vec<Order> {
    let setup = rules.shields.setup_seconds * slagfall_sim::STEPS_PER_SECOND;
    // Looking over the map is slow, and the forecast stays the same, so every 5 seconds will do.
    if now.phase != Phase::Warning
        || now.step + setup > now.phase_ends_at_step
        || !now.step.is_multiple_of(50)
    {
        return Vec::new();
    }
    let radius = rules.shields.radius;
    let pad = (now.pad.x, now.pad.y);
    let expected = |at: (i32, i32)| -> u32 {
        let covers = within(radius, at, pad);
        let mut total = 0;
        for zone in &now.zones {
            for x in -4..=4 {
                for y in -4..=4 {
                    if x * x + y * y > 16 {
                        continue;
                    }
                    let point = (zone.x + x * zone.radius / 4, zone.y + y * zone.radius / 4);
                    let size = zone.likely_size;
                    let reaches = within(zone.blast_radius + now.pad.radius, point, pad);
                    total += size
                        * if within(radius, at, point) {
                            now.damage_per_size.shield
                        } else if !reaches {
                            0
                        } else if covers {
                            now.damage_per_size.shield_by_blast
                        } else {
                            100
                        };
                }
            }
        }
        total
    };
    let best = (-7..=7)
        .flat_map(|x| (-7..=7).map(move |y| (pad.0 + x * 280, pad.1 + y * 280)))
        .filter(|&(x, y)| {
            x >= 0 && y >= 0 && x < slagfall_sim::MAP_SIZE && y < slagfall_sim::MAP_SIZE
        })
        .min_by_key(|&spot| expected(spot));
    let Some((x, y)) = best else {
        return Vec::new();
    };
    let least = expected((x, y));
    now.shields
        .iter()
        .take(count)
        .filter(|shield| shield.health > 0 && shield.ready_at_step <= now.step)
        .filter(|shield| least < expected((shield.x, shield.y)))
        .map(|shield| Order::MoveShield {
            shield: shield.id,
            x,
            y,
        })
        .collect()
}

/// The part for every beacon that the outpost sells, once it can still pay for a beacon after it.
/// For the last two falls it is not worth its price.
fn magnet(now: &Snapshot) -> Option<Order> {
    let upgrades = now.upgrades.as_ref()?;
    let beacon = now.beacon.as_ref()?;
    let part = upgrades
        .parts
        .iter()
        .find(|part| part.on == UpgradeTarget::Beacon && part.kind.is_none())?;
    let has_it = upgrades.fitted.iter().any(|one| one.on == part.on);
    let can_pay = now.metal >= part.metal + beacon.metal_cost && now.rare_metal >= part.rare_metal;
    let buys = now.phase == Phase::Calm && !has_it && can_pay && now.fall + 2 <= now.last_fall;
    buys.then(|| {
        Order::Upgrades(UpgradeOrder::FitUpgrade {
            upgrade: part.upgrade.clone(),
            id: 0,
        })
    })
}

/// The first of these parts that a crew, shield, gun or fighter still lacks, if it can be paid for now.
fn next_part(names: &[&str], now: &Snapshot, on: UpgradeTarget, id: u32) -> Option<Order> {
    let upgrades = now.upgrades.as_ref()?;
    let fitted = upgrades
        .fitted
        .iter()
        .find(|one| (one.on, one.id) == (on, id));
    let fitted = fitted.map(|one| &one.upgrade);
    let part = names.iter().find_map(|name| {
        let part = upgrades.parts.iter().find(|part| part.upgrade == *name)?;
        (part.on == on && part.needs.as_ref() == fitted).then_some(part)
    })?;
    let can_pay = now.metal >= part.metal && now.rare_metal >= part.rare_metal;
    (now.phase == Phase::Calm && can_pay).then(|| {
        Order::Upgrades(UpgradeOrder::FitUpgrade {
            upgrade: part.upgrade.clone(),
            id,
        })
    })
}

/// After a fall, the nearest standing crew goes for each one that lies no more than eight
/// seconds from the pad, if both can be home before calm. From the people designer's trial.
fn fetches(now: &Snapshot, rules: &Rules) -> Vec<(u32, u32)> {
    let mut chosen: Vec<(u32, u32)> = Vec::new();
    let Some(fetching) = &rules.fetching else {
        return chosen;
    };
    if now.phase != Phase::Salvage {
        return chosen;
    }
    let speed = i64::from(rules.crews.speed_per_second);
    let left = i64::from(now.phase_ends_at_step - now.step) / 10 - 1;
    let seconds = |from: (i32, i32), to: (i32, i32)| {
        let (dx, dy) = (i64::from(from.0 - to.0), i64::from(from.1 - to.1));
        (dx * dx + dy * dy).isqrt() / speed
    };
    let pad = (now.pad.x, now.pad.y);
    let busy = |crew: &CrewView| matches!(crew.task, TaskKind::Fetch | TaskKind::Carry);
    for down in now.crews.iter().filter(|crew| crew.home == Some(false)) {
        let at = (down.x, down.y);
        let mut others = now.crews.iter().filter(|crew| busy(crew));
        let taken =
            others.any(|crew| at == (crew.x, crew.y) || at == (crew.target_x, crew.target_y));
        if down.health > 0 || taken || seconds(at, pad) > 8 {
            continue;
        }
        let back = seconds(at, pad) * 100 / i64::from(fetching.carry_speed_percent);
        let nearest = now
            .crews
            .iter()
            .filter(|crew| crew.health > 0 && !busy(crew))
            .filter(|crew| chosen.iter().all(|(one, _)| *one != crew.id))
            .map(|crew| (seconds((crew.x, crew.y), at), crew.id))
            .min();
        if let Some((there, crew)) = nearest
            && there + back <= left
        {
            chosen.push((crew, down.id));
        }
    }
    chosen
}

/// How far from the place where it was sent a crew still counts as there.
const FIGHTS_WITHIN: i32 = 10;

/// Where enemies stop at the pad, while this player wants to fight those that are here.
fn fighting_place(plan: Plan, now: &Snapshot) -> Option<(i32, i32)> {
    let waves = now.waves.as_ref()?;
    let wave = waves.here.as_ref()?;
    let left = waves.enemies.len();
    let wants = match plan.fights {
        Fight::Never => false,
        Fight::All => left > 0,
        Fight::LeaveOne => left as u32 + wave.to_come > 1 && left > 0,
    };
    let [.., from, pad] = &wave.route[..] else {
        return None;
    };
    let (dx, dy) = (i64::from(from.x - pad.x), i64::from(from.y - pad.y));
    let length = (dx * dx + dy * dy).isqrt().max(1);
    let radius = i64::from(now.pad.radius).min(length);
    let place = |pad: i32, way: i64| pad + (way * radius / length) as i32;
    if plan.defends.walls
        && let Some(wall) = defend::wall(now, wave)
        && wall.health > 0
    {
        return wants.then_some((wall.x, wall.y));
    }
    wants.then_some((place(pad.x, dx), place(pad.y, dy)))
}

/// Hires a crew as soon as there is metal for it, but none for the last fall.
fn hires(plan: Plan, now: &Snapshot) -> Vec<Order> {
    let mut orders = Vec::new();
    let Some(hiring) = &now.hiring else {
        return orders;
    };
    if hiring.keeps_fed != plan.feeds {
        orders.push(Order::Hiring(HiringOrder::KeepCrewsFed { on: plan.feeds }));
    }
    let hired = now.crews.iter().filter(|crew| crew.food.is_some()).count();
    let useful = now.phase == Phase::Calm && now.fall < now.last_fall;
    let can_hire = now.metal >= hiring.metal_cost && now.rare_metal >= hiring.rare_metal_cost;
    if useful && (hired as u32) < plan.hires && can_hire {
        orders.push(Order::Hiring(HiringOrder::HireCrew));
    }
    orders
}

/// The first training on the card, as soon as it can be paid for. It rallies for the race to the
/// slag.
fn training(plan: Plan, now: &Snapshot) -> Option<Order> {
    let all = now.trainings.as_ref()?;
    let order = if now.phase == Phase::Salvage && all.rally.as_ref().is_some_and(|one| one.ready) {
        TrainingOrder::Rally
    } else if (all.foreman_school.as_ref()).is_some_and(|school| school.crew.is_none()) {
        TrainingOrder::SchoolCrew {
            crew: match plan.schools {
                Specialist::Builder => 1,
                Specialist::Gatherer => 3,
            },
            specialist: plan.schools,
        }
    } else {
        let can_pay = now.metal >= all.metal_cost && now.rare_metal >= all.rare_metal_cost?;
        TrainingOrder::Train {
            training: *all.card.first().filter(|_| can_pay)?,
            pay: Pay::Metal,
        }
    };
    Some(Order::Trainings(order))
}

/// One more generator beside the pad, if shields lack power and it can be paid for.
fn generator(now: &Snapshot, rules: &Rules) -> Option<Order> {
    let kind = &rules.power.as_ref()?.generators.first()?.building;
    let is_coming =
        |one: &slagfall_sim::BuildingView| one.health > 0 && one.ready_at_step > now.step;
    let placed = &now.buildings.as_ref()?.placed;
    if !now.power?.is_short || now.metal < kind.price.metal || placed.iter().any(is_coming) {
        return None;
    }
    // Round the pad, each a few tiles from the last, so that one piece of slag spares some.
    let sides = [
        (1, 0),
        (0, 1),
        (-1, 0),
        (0, -1),
        (1, 1),
        (-1, 1),
        (-1, -1),
        (1, -1),
    ];
    let (x, y) = sides[placed.len() % sides.len()];
    let far = now.pad.radius + 128 + 256 * (placed.len() / sides.len()) as i32;
    Some(Order::Buildings(BuildingOrder::PlaceBuilding {
        kind: kind.name.clone(),
        x: now.pad.x + x * far,
        y: now.pad.y + y * far,
    }))
}

fn orders(plan: Plan, sim: &Sim, now: &Snapshot, rules: &Rules) -> Vec<Order> {
    let mut orders = hires(plan, now);
    if plan.powers {
        orders.extend(generator(now, rules));
    }
    if plan.trains {
        orders.extend(training(plan, now));
    }
    let can_build =
        now.metal >= now.shield_metal_cost && now.rare_metal >= now.shield_rare_metal_cost;
    let gun = defend::buy(plan.defends, sim, now);
    // The gun comes first, because fighters alone are weaker. One purchase each second, because it
    // changes what is left for the next.
    let defence = match gun {
        Ok(None) => fighters::buy(plan.fighters, plan.rams, now),
        gun => gun,
    };
    let guns_first = !matches!(defence, Ok(None));
    orders.extend(defence.unwrap_or(None));
    // All the guns and fighters come before parts for them, so it waits until it knows of a wave,
    // as it does to buy those. After the last fall no part is worth its price.
    let wants_part = !guns_first && defend::wave(now).is_some() && now.fall < now.last_fall;
    let part = wants_part.then(|| {
        let for_rigs = || next_part(plan.fighter_parts, now, UpgradeTarget::Fighter, 0);
        let for_rigs = || (plan.fighters > 0).then(for_rigs).flatten();
        defend::part(plan.gun_parts, now).or_else(for_rigs)
    });
    if plan.fighters > 0 {
        orders.extend(fighters::send(now));
    }
    orders.extend(part.flatten());
    orders.extend(defend::beside_wall(plan.defends, sim, now));
    if plan.magnet && !guns_first {
        orders.extend(magnet(now));
    }
    if plan.builds && can_build && !guns_first {
        let (x, y) = (now.pad.x, now.pad.y);
        orders.push(Order::BuildShield { x, y });
    }
    if plan.treats {
        let down = now.crews.iter().filter(|crew| can_treat(now, crew));
        orders.extend(down.map(|crew| Order::TreatCrew { crew: crew.id }));
    }
    match plan.moves {
        Move::Never => {}
        Move::OverCrews => orders.extend(moves_over_crews(now, rules)),
        Move::AwayFromSlag => orders.extend(move_away_from_slag(now, rules)),
        Move::ToSavePad => orders.extend(move_to_save_pad(now, rules, 1)),
        Move::AllToSavePad => orders.extend(move_to_save_pad(now, rules, usize::MAX)),
    }
    // One each second, because the first one changes what is left for the next.
    let part = now.shields.iter().filter(|shield| shield.health > 0);
    orders.extend(
        part.filter_map(|shield| next_part(plan.upgrades, now, UpgradeTarget::Shield, shield.id))
            .next(),
    );
    if !plan.gathers {
        return orders;
    }
    let fetches = if plan.fetches {
        fetches(now, rules)
    } else {
        Vec::new()
    };
    let mut taken = Vec::new();
    let mut wanted: Vec<&PileView> = now.piles.iter().collect();
    for crew in now.crews.iter().filter(|crew| crew.health > 0) {
        let fetch = fetches.iter().find(|(one, _)| *one == crew.id);
        if let Some(&(crew, other)) = fetch {
            orders.push(Order::Fetching(FetchingOrder::FetchCrew { crew, other }));
            continue;
        }
        if shelters(plan, now, crew) || plan.minds_weather && flees_weather(now, crew, rules) {
            orders.push(Order::ShelterCrew { crew: crew.id });
            continue;
        }
        if let Some(order) = defend::work(plan.defends, sim, now, crew, &mut taken) {
            orders.extend(order);
            continue;
        }
        if let Some((x, y)) = fighting_place(plan, now) {
            if crew.task != TaskKind::Idle || !within(FIGHTS_WITHIN, (crew.x, crew.y), (x, y)) {
                orders.push(Order::MoveCrew {
                    crew: crew.id,
                    x,
                    y,
                });
            }
            continue;
        }
        let busy = !matches!(crew.task, TaskKind::Idle | TaskKind::Shelter);
        if !busy && let Some(part) = next_part(plan.upgrades, now, UpgradeTarget::Crew, crew.id) {
            let pad = (now.pad.x, now.pad.y);
            orders.push(if within(now.pad.radius, (crew.x, crew.y), pad) {
                part
            } else {
                Order::MoveCrew {
                    crew: crew.id,
                    x: pad.0,
                    y: pad.1,
                }
            });
            continue;
        }
        if plan.repairs && !busy && now.metal > 0 && crew.id == 1 {
            if now.pad.health < now.pad.max_health {
                orders.push(Order::RepairPad { crew: 1 });
                continue;
            }
            if let Some(shield) = now.shields.iter().find(|one| one.health < one.max_health) {
                let shield = shield.id;
                orders.push(Order::RepairShield { crew: 1, shield });
                continue;
            }
        }
        let hot = now.piles.iter().any(|pile| pile.rare_metal > 5);
        if busy && !(hot && crew.task == TaskKind::Gather && now.step.is_multiple_of(100)) {
            continue;
        }
        let distance = |pile: &PileView| {
            let (dx, dy) = (i64::from(pile.x - crew.x), i64::from(pile.y - crew.y));
            (dx * dx + dy * dy).isqrt()
        };
        let avoids = match plan.shelter {
            Shelter::OutOfExact(relies) => !(relies && drill_waits_for(now, crew)),
            _ => false,
        };
        let best = (0..wanted.len())
            .filter(|&index| !avoids || !in_exact_zone(now, (wanted[index].x, wanted[index].y)));
        let best = best.min_by_key(|&index| {
            distance(wanted[index]) - 200 * i64::from(wanted[index].rare_metal)
        });
        if let Some(best) = best {
            let pile = wanted.remove(best).id;
            orders.push(Order::Gather {
                crew: crew.id,
                pile,
            });
        }
    }
    orders
}
