//! Simple automatic players, and what is worth knowing about their runs. They cannot say
//! whether the game is fun.

pub mod defend;
pub mod fighters;
pub mod report;
pub mod supply;

use defend::Defend;
use slagfall_planet::Region;
use slagfall_sim::{
    BeaconOrder, BuildingOrder, ChargeEvent, Command, Cover, CrewView, Event, EventKind, FallKind, FetchingOrder,
    FighterEvent, FighterOrder, GunEvent, HiringOrder, LossEvent, Order, Outcome, Phase, PileView, Rules,
    ShieldView, Sim, Snapshot, TaskKind, UpgradeOrder, UpgradeTarget, WaveEvent, WeatherEffect,
    ZoneView,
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
    /// The most fighters it has, the free one included. With 0 it never gives one an order.
    pub fighters: usize,
    /// Makes charges and takes them along, while the rules have them.
    pub charges: bool,
    /// What it saves for first, once the chain stands. "shield" is another shield.
    pub first: &'static [&'static str],
    /// Puts a beacon where it calls most slag without harm to the pad.
    pub reads_beacon: bool,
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
        fetches: false,
        hires: 0,
        feeds: true,
        minds_weather: false,
        fights: Fight::Never,
        defends: Defend::NOTHING,
        fighters: 0,
        charges: false,
        first: &[],
        reads_beacon: false,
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
        fetches: false,
        hires: 0,
        feeds: true,
        minds_weather: true,
        fights: Fight::All,
        defends: Defend::BOTH,
        fighters: 2,
        charges: false,
        first: &[],
        reads_beacon: false,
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
            ..Defend::NOTHING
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
    /// The same as watchful, and moves shields, fetches crews and hires one too, so it makes every choice there is.
    pub const EVERYTHING: Self = Self {
        moves: Move::OverCrews,
        upgrades: &["tuned_dome", "wide_dome", "padded_suit", "runner_frame"],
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
    /// How many it bought, how many it lost, and how often it sent some of them somewhere.
    pub fighters: u32,
    pub fighters_lost: u32,
    pub fighter_orders: u32,
    pub waves: u32,
    /// Metal gathered, spent or not.
    pub metal: u32,
    /// Seconds that standing crews spent on the way to an enemy or hitting one, and all of theirs.
    pub crew_fights: u32,
    pub crew_time: u32,
    /// Enemies that nothing wrecked before the next wave or the end.
    pub enemies_left: u32,
    pub generators: u32,
    /// Charges that blew open a pile.
    pub charges: u32,
    pub loaded: u32,
    pub not_loaded: u32,
    pub lines: u32,
    pub first_at: u32,
    pub beacons: u32,
    pub called: u32,
    /// What enemies took off the pad outside calm.
    pub pad_lost_in_fall: u32,
    /// Seconds after the first fall with less metal than treating a crew costs.
    pub dry: u32,
    /// Seconds with enemies here, added up over the guns, and those in which the gun could shoot.
    pub gun_time: u32,
    pub gun_ready: u32,
    /// Seconds in which it had an enemy in reach too.
    pub gun_shoots: u32,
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
        fighters: 0,
        fighters_lost: 0,
        fighter_orders: 0,
        waves: 0,
        metal: 0,
        crew_fights: 0,
        crew_time: 0,
        enemies_left: 0,
        generators: 0,
        charges: 0,
        loaded: 0,
        not_loaded: 0,
        lines: 0,
        first_at: 0,
        beacons: 0,
        called: 0,
        pad_lost_in_fall: 0,
        dry: 0,
        gun_time: 0,
        gun_ready: 0,
        gun_shoots: 0,
        longest_wait: 0,
        stuck: false,
    };
    let mut paid = 0;
    let mut wait = 0;
    loop {
        let now = sim.snapshot();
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
        if run.first_at == 0 && !plan.first.is_empty() && first(plan, &now).is_none() {
            run.first_at = now.fall;
        }
        let lost_before = run.pad_lost_to_enemies;
        if let Some(waves) = now.waves.as_ref().filter(|waves| !waves.enemies.is_empty()) {
            for one in now.buildings.iter().flat_map(|all| &all.placed) {
                let Some(gun) = &one.gun else { continue };
                let ready = one.health > 0 && gun.setup_steps_left == 0 && gun.carried_by.is_none();
                let near = waves.enemies.iter().any(|enemy| within(2_048, (one.x, one.y), (enemy.x, enemy.y)));
                run.gun_time += 1;
                run.gun_ready += u32::from(ready);
                run.gun_shoots += u32::from(ready && near);
            }
        }
        run.dry += u32::from(now.fall > 1 && now.metal < 30);
        for order in orders(plan, &sim, &now, rules) {
            let step = now.step;
            let count = match &order {
                Order::TreatCrew { .. } => Some(&mut run.treated),
                Order::BuildShield { .. } => Some(&mut run.built),
                Order::MoveShield { .. } => Some(&mut run.moved),
                Order::Upgrades(_) => Some(&mut run.upgraded),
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
                Order::Beacon(BeaconOrder::PlaceBeacon { x, y }) => {
                    run.called += sim.beacon_spot(*x, *y).map_or(0, |spot| spot.call.size);
                    Some(&mut run.beacons)
                }
                Order::Hiring(HiringOrder::HireCrew) => Some(&mut run.hired),
                Order::Fighters(FighterOrder::BuyFighter) => Some(&mut run.fighters),
                Order::Fighters(_) => Some(&mut run.fighter_orders),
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
        let now = sim.snapshot();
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
        if now.phase != Phase::Calm {
            run.pad_lost_in_fall += run.pad_lost_to_enemies - lost_before;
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
        EventKind::Waves(WaveEvent::WaveStarted { .. }) => run.waves += 1,
        EventKind::Waves(WaveEvent::EnemyHitPad { damage, .. }) => {
            harm.pad_damage += damage;
            harm.any = true;
            run.pad_lost_to_enemies += damage;
        }
        EventKind::Waves(WaveEvent::EnemyHitCrew { health: 0, .. }) => harm.downs += 1,
        EventKind::Waves(WaveEvent::EnemyWrecked {
            crew,
            zone,
            building,
            fighter,
            ..
        }) => {
            run.wrecked_by_fighters += u32::from(fighter.is_some());
            run.wrecked_by_guns += u32::from(building.is_some());
            run.wrecked_by_crews += u32::from(crew.is_some());
            run.wrecked_by_slag += u32::from(zone.is_some());
        }
        EventKind::Guns(GunEvent::GunLoaded { .. }) => run.loaded += 1,
        EventKind::Guns(GunEvent::GunNotLoaded { .. }) => run.not_loaded += 1,
        EventKind::Chains(slagfall_sim::ChainEvent::BeltLaid { .. }) => run.lines += 1,
        EventKind::Charges(ChargeEvent::ChargeUsed { .. }) => run.charges += 1,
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

/// The first part in the plan that a crew or shield still lacks, if it can be paid for now.
fn next_part(plan: Plan, now: &Snapshot, on: UpgradeTarget, id: u32) -> Option<Order> {
    if first(plan, now).is_some() {
        return None;
    }
    let upgrades = now.upgrades.as_ref()?;
    let fitted = upgrades
        .fitted
        .iter()
        .find(|one| (one.on, one.id) == (on, id));
    let fitted = fitted.map(|one| &one.upgrade);
    let part = plan.upgrades.iter().find_map(|name| {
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

/// The next thing of its first purchase, if it is not done.
fn first(plan: Plan, now: &Snapshot) -> Option<&'static str> {
    if !supply::stands(now) || supply::guns(now) < plan.defends.guns + plan.defends.far {
        return None;
    }
    let upgrades = now.upgrades.as_ref()?;
    plan.first.iter().copied().find(|&name| {
        if name == "shield" {
            return now.shields.len() < 2;
        }
        // Done once it, or a part that needs it, is fitted to anything.
        !upgrades.fitted.iter().any(|one| {
            one.upgrade == name
                || upgrades
                    .parts
                    .iter()
                    .any(|part| part.upgrade == one.upgrade && part.needs.as_deref() == Some(name))
        })
    })
}

fn buy_first(plan: Plan, now: &Snapshot) -> Option<Order> {
    let name = first(plan, now)?;
    if now.phase != Phase::Calm {
        return None;
    }
    let (x, y) = (now.pad.x, now.pad.y);
    if name == "shield" {
        let can = now.metal >= now.shield_metal_cost && now.rare_metal >= now.shield_rare_metal_cost;
        return can.then_some(Order::BuildShield { x, y });
    }
    let parts = &now.upgrades.as_ref()?.parts;
    let part = parts.iter().find(|part| part.upgrade == name)?;
    if now.metal < part.metal || now.rare_metal < part.rare_metal {
        return None;
    }
    let id = match part.on {
        UpgradeTarget::Crew => {
            let crew = now.crews.iter().find(|crew| {
                crew.health > 0 && within(now.pad.radius, (crew.x, crew.y), (x, y))
            });
            let Some(crew) = crew else {
                let crew = now.crews.iter().find(|crew| crew.health > 0)?;
                return Some(Order::MoveCrew { crew: crew.id, x, y });
            };
            crew.id
        }
        UpgradeTarget::Shield => now.shields.iter().find(|one| one.health > 0)?.id,
        _ => now.buildings.as_ref()?.placed.iter()
            .find(|one| Some(&one.kind) == part.kind.as_ref() && one.health > 0)?.id,
    };
    Some(Order::Upgrades(UpgradeOrder::FitUpgrade { upgrade: name.into(), id }))
}

fn orders(plan: Plan, sim: &Sim, now: &Snapshot, rules: &Rules) -> Vec<Order> {
    let mut orders = hires(plan, now);
    if plan.powers {
        orders.extend(generator(now, rules));
    }
    let can_build =
        now.metal >= now.shield_metal_cost && now.rare_metal >= now.shield_rare_metal_cost;
    orders.extend(defend::no_powder(plan.defends, now));
    let guns = supply::guns(now);
    let chain = if plan.charges && guns >= (plan.defends.guns + plan.defends.far).min(1) {
        supply::build(sim, now)
    } else {
        Ok(None)
    };
    let chain_first = !matches!(chain, Ok(None));
    orders.extend(chain.unwrap_or(None));
    let gun = if chain_first {
        Err(())
    } else {
        defend::buy(plan.defends, sim, now)
    };
    let waits = !chain_first && first(plan, now).is_some();
    if waits {
        orders.extend(buy_first(plan, now));
    }
    if plan.reads_beacon {
        orders.extend(defend::read_beacon(sim, now));
    }
    let gun = if waits { Err(()) } else { gun };
    let defence = match gun {
        Ok(None) => fighters::buy(plan.fighters, now),
        gun => gun,
    };
    let guns_first = !matches!(defence, Ok(None));
    orders.extend(defence.unwrap_or(None));
    if plan.fighters > 0 {
        orders.extend(fighters::send(now));
    }
    orders.extend(defend::beside_wall(plan.defends, sim, now));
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
        part.filter_map(|shield| next_part(plan, now, UpgradeTarget::Shield, shield.id))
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
        if plan.charges
            && let Some(order) = supply::mend(now, crew).or_else(|| supply::fetch(now, crew, rules))
        {
            orders.extend(order);
            continue;
        }
        let busy = !matches!(crew.task, TaskKind::Idle | TaskKind::Shelter);
        if !busy && let Some(part) = next_part(plan, now, UpgradeTarget::Crew, crew.id) {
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
        let best = (0..wanted.len()).min_by_key(|&index| {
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
