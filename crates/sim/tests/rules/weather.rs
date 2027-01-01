use super::carry::{carried, with_carrying};
use super::people::with_people;
use super::trucks::{build, take, with_trucks};
use super::*;
use slagfall_planet::{Planet, PlanetSize, RegionKind};
use slagfall_sim::{
    BeaconEvent, BeaconOrder, CarryEvent, ColdRules, Compass, DustRules, FlareRules, FogRules,
    GaleRules, Land, PileView, PowerEvent, RegionWeather, ScoutingEvent, SporeRules, WeatherEffect,
    WeatherEvent, WeatherKind, WeatherRules, WeatherView, ZoneView,
};

const FOG: WeatherKind = WeatherKind::AcidFog;
const COLD: WeatherKind = WeatherKind::ColdSnap;
pub(super) const DUST: WeatherKind = WeatherKind::DustStorm;
const GALE: WeatherKind = WeatherKind::Gale;
const SPORES: WeatherKind = WeatherKind::SporeBloom;
const FLARE: WeatherKind = WeatherKind::SolarFlare;

/// Fog in falls 3 and 6. Slag does no harm, so whatever a crew loses, it loses to the fog.
pub fn rules_with_fog() -> Rules {
    let mut rules = rules();
    rules.crews.damage_per_size = 0;
    rules.pad.damage_per_size = 0;
    rules.weather = Some(WeatherRules {
        first_fall: 3,
        falls_between: 2,
        chance_percent: 100,
        regions: RegionWeather {
            flat: vec![FOG],
            ..RegionWeather::default()
        },
        acid_fog: FogRules {
            crew_damage_per_second: 3,
            crew_warned_at_seconds: 15,
        },
        cold_snap: ColdRules {
            cools_times_faster: 2,
            gathered_times_faster: 3,
        },
        dust_storm: DustRules {
            cooling_percent: 115,
        },
        gale: GaleRules { most_drift: 1_536 },
        spore_bloom: SporeRules {
            seconds_per_bite: 2,
            metal_per_bite: 1,
        },
        solar_flare: FlareRules {
            outpost_power_percent: 50,
            zone_radius_percent: 50,
        },
    });
    rules
}

/// The run as the warning of fall 3 begins, and with it the fog.
fn sim_as_fog_begins(rules: Rules) -> Sim {
    let mut sim = sim_with(1, rules);
    run(&mut sim, 2 * CYCLE + WARNING_AT);
    sim
}

fn weather_events(events: Vec<Event>) -> Vec<(u32, WeatherEvent)> {
    events
        .into_iter()
        .filter_map(|event| match event.kind {
            EventKind::Weather(said) => Some((event.step, said)),
            _ => None,
        })
        .filter(|(_, said)| {
            !matches!(
                said,
                WeatherEvent::FogHurtCrew { .. } | WeatherEvent::FogEndangersCrew { .. }
            )
        })
        .collect()
}

#[test]
fn the_shipped_rules_have_no_weather_yet() {
    assert_eq!(shipped_rules().weather, None);
    let mut sim = sim(1);
    assert_eq!(sim.snapshot().weather, None);
    assert_eq!(weather_events(run(&mut sim, 6 * CYCLE)), []);
}

#[test]
fn weather_is_announced_a_whole_fall_ahead() {
    let mut sim = sim_with(1, rules_with_fog());
    let weather = FOG;
    let events = weather_events(run(&mut sim, 6 * CYCLE));
    let cycle = |fall: u32, weather_of: u32| {
        [
            (
                CYCLE * (fall - 1),
                WeatherEvent::WeatherForecast {
                    weather,
                    fall: weather_of,
                },
            ),
            (
                CYCLE * fall + WARNING_AT,
                WeatherEvent::WeatherStarted {
                    weather,
                    fall: weather_of,
                },
            ),
        ]
    };
    let ended = (3 * CYCLE, WeatherEvent::WeatherEnded { weather, fall: 3 });
    // The run ends with fall 6, so its fog has no end to tell of.
    let [first, second] = cycle(2, 3);
    let [third, fourth] = cycle(5, 6);
    assert_eq!(events, [first, second, ended, third, fourth]);
}

#[test]
fn the_snapshot_tells_of_weather_from_its_forecast_to_its_end() {
    let mut sim = sim_with(1, rules_with_fog());
    let view = |is_here| {
        Some(WeatherView {
            fall: 3,
            is_here,
            effect: WeatherEffect::AcidFog {
                crew_damage_per_second: 3,
            },
        })
    };
    run(&mut sim, CYCLE - 1);
    assert_eq!(sim.snapshot().weather, None);
    run(&mut sim, 1);
    assert_eq!(sim.snapshot().weather, view(false));
    run(&mut sim, CYCLE + WARNING_AT - 1);
    assert_eq!(sim.snapshot().weather, view(false));
    run(&mut sim, 1);
    assert_eq!(sim.snapshot().weather, view(true));
    run(&mut sim, CYCLE - WARNING_AT - 1);
    assert_eq!(sim.snapshot().weather, view(true));
    run(&mut sim, 1);
    assert_eq!(sim.snapshot().weather, None);
}

/// Weather that comes as early as fall 2 is known from the start, which has no events.
#[test]
fn the_first_snapshot_can_tell_of_weather() {
    let mut rules = rules_with_fog();
    rules.weather.as_mut().unwrap().first_fall = 2;
    let weather = sim_with(1, rules).snapshot().weather.unwrap();
    assert_eq!((weather.fall, weather.is_here), (2, false));
}

#[test]
fn weather_keeps_its_distance_and_differs_between_seeds() {
    let mut rules = rules_with_fog();
    rules.weather.as_mut().unwrap().chance_percent = 60;
    let falls_with_weather = |seed: u64| -> Vec<u32> {
        let events = weather_events(run(&mut sim_with(seed, rules.clone()), 6 * CYCLE));
        let started = events.iter().filter_map(|(_, said)| match said {
            WeatherEvent::WeatherStarted { fall, .. } => Some(*fall),
            _ => None,
        });
        started.collect()
    };
    let mut seen = Vec::new();
    for seed in 0..40 {
        let falls = falls_with_weather(seed);
        assert!(falls.iter().all(|&fall| fall >= 3), "{seed}: {falls:?}");
        assert!(
            falls.windows(2).all(|two| two[1] - two[0] >= 3),
            "{seed}: {falls:?}"
        );
        if !seen.contains(&falls) {
            seen.push(falls);
        }
    }
    assert!(seen.len() > 3, "{seen:?}");
}

/// So that everyone who plays a seed can compare runs with weather on and off.
#[test]
fn weather_does_not_change_where_slag_lands() {
    let landings = |rules: Rules| -> Vec<(u32, i32, i32, u32)> {
        let events = run(&mut sim_with(1, rules), 6 * CYCLE);
        let landed = events.iter().filter_map(|event| match event.kind {
            EventKind::SlagLanded { x, y, size, .. } => Some((event.step, x, y, size)),
            _ => None,
        });
        landed.collect()
    };
    let with = rules_with_fog();
    let mut without = with.clone();
    without.weather = None;
    let landed = landings(with);
    assert!(!landed.is_empty());
    assert_eq!(landed, landings(without));
}

#[test]
fn fog_hurts_a_crew_outside_once_a_second_until_it_is_down() {
    let mut rules = rules_with_fog();
    rules.shields.start.clear();
    let mut sim = sim_as_fog_begins(rules);
    let events = run(&mut sim, 400);
    let hurt: Vec<_> = events
        .iter()
        .filter_map(|event| match event.kind {
            EventKind::Weather(WeatherEvent::FogHurtCrew {
                crew: 1,
                damage,
                health,
                ..
            }) => Some((event.step - 2 * CYCLE - WARNING_AT, damage, health)),
            _ => None,
        })
        .collect();
    assert_eq!(hurt.len(), 34);
    assert_eq!(hurt[..2], [(10, 3, 97), (20, 3, 94)]);
    // It cannot lose more than it has.
    assert_eq!(hurt[33], (340, 1, 0));
    let crew = &sim.snapshot().crews[0];
    assert_eq!((crew.health, crew.task), (0, TaskKind::Idle));
    let order = give(&mut sim, Order::ShelterCrew { crew: 1 });
    let reason = RefusedReason::CrewDown;
    assert_eq!(order, [EventKind::OrderRefused { reason }]);
}

#[test]
fn the_shelter_and_a_working_shield_keep_fog_out() {
    let mut rules = rules_with_fog();
    rules.shields.damage_per_size = 0;
    let mut sim = sim_with(1, rules);
    run(&mut sim, 2 * CYCLE);
    let pad = sim.snapshot().pad;
    let far = pad.x + 6_000;
    // Crew 1 shelters, crew 2 goes under the shield, and crew 3 stands outside it.
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    give(&mut sim, move_crew(2, far, pad.y));
    give(&mut sim, move_crew(3, far + 1_100, pad.y));
    let shield = Order::MoveShield {
        shield: 1,
        x: far,
        y: pad.y,
    };
    give(&mut sim, shield);
    run(&mut sim, WARNING_AT);
    let health = |sim: &Sim| {
        sim.snapshot()
            .crews
            .iter()
            .map(|c| c.health)
            .collect::<Vec<_>>()
    };
    assert_eq!(health(&sim), [100, 100, 100]);
    run(&mut sim, 100);
    assert_eq!(health(&sim), [100, 100, 70]);

    // A shield that is being set up again keeps nothing out.
    let shield = Order::MoveShield {
        shield: 1,
        x: far + 1,
        y: pad.y,
    };
    give(&mut sim, shield);
    run(&mut sim, 100);
    assert_eq!(health(&sim), [100, 70, 40]);
}

#[test]
fn fog_does_nothing_once_the_run_is_over() {
    let mut rules = rules_with_fog();
    rules.weather.as_mut().unwrap().first_fall = 2;
    rules.shields.start.clear();
    rules.falls.count = 2;
    let mut sim = sim_with(1, rules);
    run(&mut sim, 2 * CYCLE);
    assert_eq!(sim.outcome(), Some(Outcome::Survived));
    let end = sim.checksum();
    assert!(run(&mut sim, 50).is_empty());
    assert_eq!(sim.checksum(), end);
}

/// When the player is warned about a crew, counted from the start of the fog, and what is left.
fn fog_warnings(events: &[Event], id: u32) -> Vec<(u32, u32)> {
    let warnings = events.iter().filter_map(|event| match event.kind {
        EventKind::Weather(WeatherEvent::FogEndangersCrew {
            crew, seconds_left, ..
        }) if crew == id => Some((event.step - 2 * CYCLE - WARNING_AT, seconds_left)),
        _ => None,
    });
    warnings.collect()
}

#[test]
fn the_player_is_warned_once_before_fog_brings_a_crew_down() {
    let mut rules = rules_with_fog();
    rules.shields.start.clear();
    let mut sim = sim_as_fog_begins(rules);
    let events = run(&mut sim, 400);
    // After 19 seconds it has 43 health left, which is 15 seconds.
    assert_eq!(fog_warnings(&events, 1), [(190, 15)]);
}

#[test]
fn a_crew_that_goes_out_again_brings_a_new_warning() {
    let mut rules = rules_with_fog();
    rules.shields.start.clear();
    rules.crews.heal_per_second = 1;
    let mut sim = sim_as_fog_begins(rules);
    let pad = sim.snapshot().pad;
    let mut events = run(&mut sim, 200);
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    events.extend(run(&mut sim, 60));
    give(&mut sim, move_crew(1, pad.x + 1_000, pad.y));
    events.extend(run(&mut sim, 60));
    let warnings = fog_warnings(&events, 1);
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(warnings[1].0 > 260 && warnings[1].1 < 15, "{warnings:?}");
}

#[test]
fn a_loaded_run_does_not_repeat_a_warning() {
    let mut rules = rules_with_fog();
    rules.shields.start.clear();
    let mut sim = sim_as_fog_begins(rules);
    run(&mut sim, 200);
    let (mut loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    assert_eq!(loaded.checksum(), sim.checksum());
    let events = run(&mut loaded, 50);
    assert_eq!(fog_warnings(&events, 1), []);
    assert_eq!(events, run(&mut sim, 50));
}

/// The game saves by itself as each phase begins, so also as the fog ends.
#[test]
fn a_run_can_be_saved_while_and_after_a_crew_is_in_danger() {
    let mut rules = rules_with_fog();
    rules.shields.start.clear();
    let mut sim = sim_with(1, rules);
    run(&mut sim, 2 * CYCLE);
    let pad = sim.snapshot().pad;
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    run(&mut sim, CYCLE - 250);
    give(&mut sim, move_crew(1, pad.x + 1_000, pad.y));
    let mut warned = false;
    for _ in 0..270 {
        warned |= !fog_warnings(&sim.advance(), 1).is_empty();
        let (loaded, _) = Sim::load(&sim.save("test", Land::Flat))
            .unwrap_or_else(|why| panic!("step {}: {why}", sim.step()));
        assert_eq!(loaded.checksum(), sim.checksum());
    }
    assert!(warned && sim.snapshot().phase == Phase::Calm);
    assert!(sim.snapshot().crews[0].health > 0);
}

#[test]
fn weather_is_not_announced_for_a_fall_that_never_comes() {
    let mut rules = rules_with_fog();
    rules.falls.count = 2;
    let mut sim = sim_with(1, rules);
    assert_eq!(weather_events(run(&mut sim, CYCLE + 1)), []);
    assert_eq!(sim.snapshot().weather, None);
}

#[test]
fn a_walking_crew_stops_where_fog_brings_it_down() {
    let mut rules = rules_with_fog();
    rules.shields.start.clear();
    rules.crews.speed_per_second = 10;
    let mut sim = sim_as_fog_begins(rules);
    let pad = sim.snapshot().pad;
    give(&mut sim, move_crew(1, pad.x + 5_000, pad.y));
    run(&mut sim, 340);
    let down = sim.snapshot().crews[0].clone();
    assert_eq!((down.health, down.task), (0, TaskKind::Idle));
    assert_eq!((down.target_x, down.target_y), (down.x, down.y));
    run(&mut sim, 50);
    let later = &sim.snapshot().crews[0];
    assert_eq!((later.x, later.y), (down.x, down.y));
}

#[test]
fn fog_hurts_a_crew_until_it_reaches_the_shelter() {
    let mut rules = rules_with_fog();
    rules.shields.start.clear();
    let mut sim = sim_with(1, rules);
    run(&mut sim, 2 * CYCLE);
    let pad = sim.snapshot().pad;
    give(&mut sim, move_crew(1, pad.x + 4_000, pad.y));
    run(&mut sim, WARNING_AT);
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    let mut hurt = 0;
    while !run(&mut sim, 1)
        .iter()
        .any(|event| matches!(event.kind, EventKind::CrewArrived { crew: 1, .. }))
    {
        assert!(sim.step() < 2 * CYCLE + FALL_AT, "it never arrived");
        hurt = 100 - sim.snapshot().crews[0].health;
    }
    assert!(hurt >= 27, "{hurt}");
}

#[test]
fn fog_that_brings_a_crew_down_brings_one_of_its_people_down() {
    let mut rules = with_people(rules_with_fog());
    rules.shields.start.clear();
    let mut sim = sim_as_fog_begins(rules);
    let mut named = Vec::new();
    for _ in 0..400 {
        let events = sim.advance();
        for (index, event) in events.iter().enumerate() {
            if let EventKind::People(PeopleEvent::PersonHurt {
                person,
                crew,
                zone,
                down,
                ..
            }) = event.kind
            {
                assert_eq!((zone, down), (None, true));
                let cause = &events[index - 1].kind;
                assert!(matches!(*cause,
                    EventKind::Weather(WeatherEvent::FogHurtCrew { crew: hurt, health: 0, .. })
                        if hurt == crew));
                named.push(person);
            }
        }
        // The save check wants one person down in each crew that is down.
        Sim::load(&sim.save("test", Land::Flat))
            .unwrap_or_else(|why| panic!("step {}: {why}", sim.step()));
    }
    let people = sim.snapshot().people.unwrap();
    let down = people.iter().filter(|person| person.hurt_worst);
    assert_eq!(down.map(|person| person.id).collect::<Vec<_>>(), named);
    assert_eq!(named.len(), 3);
}

/// Going home avoids fog, so it does not earn a longer calm as slag does.
#[test]
fn a_crew_lost_to_fog_does_not_make_the_next_calm_longer() {
    let mut rules = rules_with_fog();
    rules.shields.start.clear();
    rules.phases.hard_fall_seconds = 10;
    // Slow enough that they go down while slag falls, because the harm of a fall counts from there.
    rules
        .weather
        .as_mut()
        .unwrap()
        .acid_fog
        .crew_damage_per_second = 2;
    let mut sim = sim_as_fog_begins(rules);
    let events = run(&mut sim, CYCLE - WARNING_AT);
    let downed = |event: &&Event| {
        matches!(
            event.kind,
            EventKind::Weather(WeatherEvent::FogHurtCrew { health: 0, .. })
        )
    };
    assert_eq!(events.iter().filter(downed).count(), 3);
    let calm_ends = events.iter().find_map(|event| match event.kind {
        EventKind::PhaseStarted {
            phase: Phase::Calm,
            ends_at_step,
            ..
        } => Some(ends_at_step),
        _ => None,
    });
    assert_eq!(calm_ends, Some(3 * CYCLE + WARNING_AT));
}

/// A cold snap in falls 3 and 6. No shields, so that all slag lands.
pub fn rules_with_cold() -> Rules {
    let mut rules = rules_with_fog();
    rules.weather.as_mut().unwrap().regions.flat = vec![COLD];
    rules.shields.start.clear();
    rules
}

/// The slag that lands in one fall, as it lies there on the step after each piece comes down.
fn slag_of(sim: &mut Sim, fall: u32) -> Vec<(u32, PileView)> {
    run(sim, (fall - 1) * CYCLE + FALL_AT - sim.step());
    let mut found = Vec::new();
    while sim.snapshot().phase == Phase::Fall {
        for event in sim.advance() {
            if let EventKind::SlagLanded { pile, .. } = event.kind {
                let piles = sim.snapshot().piles;
                let pile = piles.into_iter().find(|other| other.id == pile).unwrap();
                found.push((event.step, pile));
            }
        }
    }
    found
}

#[test]
fn slag_that_lands_in_a_cold_snap_cools_twice_as_fast() {
    let mut sim = sim_with(1, rules_with_cold());
    for (fall, cracked, length) in [(2, false, 200), (3, true, 100), (4, false, 200)] {
        let slag = slag_of(&mut sim, fall);
        assert!(!slag.is_empty());
        for (landed, pile) in slag {
            assert_eq!(pile.cracked, cracked);
            assert_eq!(pile.cools_at_step, Some(landed + length));
            assert_eq!((pile.heat, pile.heat_percent), (3, 100));
        }
    }
}

#[test]
fn cracked_slag_loses_its_rare_metal_when_the_snapshot_said() {
    let mut sim = sim_with(1, rules_with_cold());
    let (landed, pile) = slag_of(&mut sim, 3)[0].clone();
    // Too few steps are left for the first drops, so play them again.
    let mut sim = sim_with(1, rules_with_cold());
    run(&mut sim, landed);
    let events = run(&mut sim, 400);
    let drops: Vec<_> = events
        .iter()
        .filter_map(|event| match event.kind {
            EventKind::SlagCooled {
                pile: which,
                heat,
                rare_metal,
                ..
            } if which == pile.id => Some((event.step - landed, heat, rare_metal)),
            _ => None,
        })
        .collect();
    let size = pile.size;
    assert_eq!(drops, [(100, 2, 6 * size), (200, 1, 3 * size), (300, 0, 0)]);
}

#[test]
fn cracked_slag_is_gathered_faster_for_as_long_as_it_lies_there() {
    let mut rules = rules_with_cold();
    // So long that it is still there in the calm.
    rules.salvage.metal_per_size = 1_000;
    let mut sim = sim_with(1, rules);
    let warm = slag_of(&mut sim, 2)[0].1.clone();
    let cracked = slag_of(&mut sim, 3)[0].1.clone();
    let left = 3 * CYCLE - sim.step();
    run(&mut sim, left);
    assert_eq!(sim.snapshot().weather, None, "the cold has passed");
    let mut gathered = |pile: &PileView| {
        let (id, crew) = (pile.id, 1);
        give(&mut sim, move_crew(crew, pile.x, pile.y));
        run(&mut sim, 600);
        give(&mut sim, Order::Gather { crew, pile: id });
        let left = |sim: &Sim| {
            let piles = sim.snapshot().piles;
            piles.iter().find(|other| other.id == id).unwrap().metal
        };
        let before = left(&sim);
        run(&mut sim, 100);
        before - left(&sim)
    };
    assert_eq!((gathered(&warm), gathered(&cracked)), (10, 30));
}

/// Three times as fast for the cold, and half as fast again for the cutter.
#[test]
fn a_hot_cutter_counts_on_top_of_a_cold_snap() {
    let gathered = |parts: &[&str]| {
        let mut rules = upgrades::free_upgrades(rules_with_cold());
        upgrades::add_hot_cutter(&mut rules);
        rules.crews.speed_per_second = MAP_SIZE;
        rules.salvage.metal_per_size = 1_000;
        let mut sim = sim_with(1, rules);
        for part in parts {
            upgrades::fit(&mut sim, part, 1);
        }
        let pile = slag_of(&mut sim, 3).last().unwrap().1.id;
        give(&mut sim, Order::Gather { crew: 1, pile });
        run(&mut sim, 20);
        let of = |sim: &Sim| {
            let mut piles = sim.snapshot().piles.into_iter();
            let is = piles.find(|one| one.id == pile).unwrap();
            assert!(is.heat > 0);
            is.metal + is.rare_metal
        };
        let before = of(&sim);
        run(&mut sim, 40);
        before - of(&sim)
    };
    assert_eq!(gathered(&[]), 12);
    assert_eq!(gathered(&["padded_suit", "hot_cutter"]), 18);
}

#[test]
fn cracked_slag_never_fills_a_crew_past_what_it_can_carry() {
    let mut rules = with_carrying(rules_with_cold());
    // Not a multiple of the three a second that a crew cuts from cracked slag.
    rules.carry.as_mut().unwrap().load = 10;
    rules.salvage.metal_per_size = 1_000;
    let mut sim = sim_with(1, rules);
    let pile = slag_of(&mut sim, 3)[0].1.id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    let set_off = loop {
        let events = sim.advance();
        let loads = carried(&events);
        if let Some((
            _,
            CarryEvent::LoadSetOff {
                metal, rare_metal, ..
            },
        )) = loads.first()
        {
            break metal + rare_metal;
        }
        assert!(sim.step() < 5 * CYCLE, "no crew ever set off");
    };
    assert_eq!(set_off, 10);
}

#[test]
fn a_run_can_be_saved_with_cracked_slag() {
    let mut rules = rules_with_cold();
    rules.salvage.metal_per_size = 1;
    let mut sim = sim_with(1, rules);
    let pile = slag_of(&mut sim, 3)[0].1.clone();
    give(
        &mut sim,
        Order::Gather {
            crew: 1,
            pile: pile.id,
        },
    );
    let mut emptied = false;
    for _ in 0..600 {
        let events = sim.advance();
        emptied |= events.iter().any(|event| {
            matches!(
                event.kind,
                EventKind::CrewFinished {
                    reason: FinishedReason::PileEmpty,
                    ..
                }
            )
        });
        let (loaded, _) = Sim::load(&sim.save("test", Land::Flat))
            .unwrap_or_else(|why| panic!("step {}: {why}", sim.step()));
        assert_eq!(loaded.checksum(), sim.checksum());
        assert_eq!(loaded.snapshot(), sim.snapshot());
    }
    assert!(emptied);
}

#[test]
fn a_cold_snap_harms_no_crew() {
    let mut sim = sim_with(1, rules_with_cold());
    run(&mut sim, 3 * CYCLE);
    let snapshot = sim.snapshot();
    assert!(
        snapshot
            .crews
            .iter()
            .all(|crew| crew.health == crew.max_health)
    );
}

/// The kinds of weather that fall 2 has on this land, over many seeds.
fn kinds_on(region: &Region, regions: &RegionWeather) -> Vec<WeatherKind> {
    let mut rules = rules_with_fog();
    let weather = rules.weather.as_mut().unwrap();
    weather.first_fall = 2;
    weather.regions = regions.clone();
    let mut found = Vec::new();
    for seed in 0..20 {
        let sim = Sim::new(seed, rules.clone(), region.clone()).unwrap();
        let kind = sim.snapshot().weather.map(|weather| match weather.effect {
            WeatherEffect::AcidFog { .. } => FOG,
            WeatherEffect::ColdSnap { .. } => COLD,
            WeatherEffect::DustStorm { .. } => DUST,
            WeatherEffect::Gale { .. } => GALE,
            WeatherEffect::SporeBloom { .. } => SPORES,
            WeatherEffect::SolarFlare { .. } => FLARE,
        });
        if kind.is_some_and(|kind| !found.contains(&kind)) {
            found.extend(kind);
        }
    }
    found.sort_by_key(|&kind| kind as u8);
    found
}

/// The list for one type of region.
fn list_for(regions: &mut RegionWeather, kind: RegionKind) -> Option<&mut Vec<WeatherKind>> {
    Some(match kind {
        RegionKind::GlassDesert => &mut regions.glass_desert,
        RegionKind::SlagSea => &mut regions.slag_sea,
        RegionKind::FungusForest => &mut regions.fungus_forest,
        RegionKind::PolarIce => &mut regions.polar_ice,
        RegionKind::Canyon => &mut regions.canyon,
        RegionKind::Megastructure => &mut regions.megastructure,
        RegionKind::Caves => return None,
    })
}

#[test]
fn each_type_of_region_has_its_own_weather() {
    let foggy = RegionWeather {
        flat: vec![FOG],
        glass_desert: vec![FOG],
        slag_sea: vec![FOG],
        fungus_forest: vec![FOG],
        polar_ice: vec![FOG],
        canyon: vec![FOG],
        megastructure: vec![FOG],
    };
    let flat = RegionWeather {
        flat: vec![FOG, COLD],
        ..foggy.clone()
    };
    assert_eq!(kinds_on(&Region::flat(), &flat), [FOG, COLD]);
    let mut met = Vec::new();
    // No planet has to have every type.
    'planets: for seed in 1..50 {
        let planet = Planet::new(seed, PlanetSize::ALL[0]);
        for at in planet.size().regions() {
            let region = planet.region(at).unwrap();
            let kind = region.kind();
            let mut regions = foggy.clone();
            let Some(list) = list_for(&mut regions, kind) else {
                continue;
            };
            if met.contains(&kind) {
                continue;
            }
            // Only this type is cold, so the list of any other would show.
            *list = vec![COLD];
            assert_eq!(kinds_on(&region, &regions), [COLD], "{kind:?}");
            met.push(kind);
            if met.len() == 6 {
                break 'planets;
            }
        }
    }
    assert_eq!(met.len(), 6, "{met:?}");
}

#[test]
fn the_shipped_weather_is_what_the_design_says() {
    let text = fall_loop::content("weather").replace("\"on\": false,", "");
    let weather: WeatherRules = serde_json::from_str(&text).unwrap();
    let designed = RegionWeather {
        flat: vec![FOG],
        glass_desert: vec![DUST, GALE],
        slag_sea: vec![FOG, GALE],
        fungus_forest: vec![FOG, SPORES],
        polar_ice: vec![COLD, FLARE],
        canyon: vec![FOG, DUST],
        megastructure: vec![FOG, FLARE],
    };
    assert_eq!(weather.regions, designed);
    let mut rules = rules();
    rules.weather = Some(weather);
    assert!(Sim::new(1, rules, Region::flat()).is_ok());
}

#[test]
fn a_cold_snap_tells_both_of_its_numbers() {
    let mut sim = sim_with(1, rules_with_cold());
    run(&mut sim, CYCLE);
    let effect = WeatherEffect::ColdSnap {
        cools_times_faster: 2,
        gathered_times_faster: 3,
    };
    assert_eq!(sim.snapshot().weather.unwrap().effect, effect);
}

#[test]
fn a_cold_snap_outside_its_limits_is_refused() {
    for (cools, gathered, fine) in [
        (1, 1, true),
        (10, 10, true),
        (0, 2, false),
        (11, 2, false),
        (2, 0, false),
        (2, 11, false),
    ] {
        let mut rules = rules_with_cold();
        rules.weather.as_mut().unwrap().cold_snap = ColdRules {
            cools_times_faster: cools,
            gathered_times_faster: gathered,
        };
        let sim = Sim::new(1, rules, Region::flat());
        assert_eq!(sim.is_ok(), fine, "{cools} {gathered}");
    }
}

#[test]
fn rules_that_give_a_region_too_much_weather_are_refused() {
    for flat in [vec![FOG, FOG], vec![FOG, COLD, FOG]] {
        let mut rules = rules_with_fog();
        rules.weather.as_mut().unwrap().regions.flat = flat;
        assert!(Sim::new(1, rules, Region::flat()).is_err());
    }
}

/// `FORMATS.md` promises these.
#[test]
fn the_guide_shows_the_weather_of_each_kind() {
    let guide = include_str!("../../FORMATS.md");
    let mut cold = rules_with_cold();
    cold.weather
        .as_mut()
        .unwrap()
        .cold_snap
        .gathered_times_faster = 2;
    for rules in [
        rules_with_fog(),
        cold,
        rules_with_dust(),
        rules_with_gale(),
        rules_with_spores(),
        rules_with_flare(1),
    ] {
        let mut sim = sim_with(1, rules);
        run(&mut sim, CYCLE);
        let text = serde_json::to_string(&sim.snapshot().weather).unwrap();
        assert!(guide.contains(&text), "{text}");
    }
}

#[test]
fn a_driver_that_fog_brings_down_leaves_the_truck() {
    let mut rules = with_trucks(rules_with_fog());
    rules.trucks.as_mut().unwrap().metal_cost = 0;
    let mut sim = sim_as_fog_begins(rules);
    give(&mut sim, build());
    give(&mut sim, take(1, 1));
    run(&mut sim, 50);
    assert_eq!(sim.snapshot().trucks.unwrap().placed[0].driver, Some(1));
    give(&mut sim, move_crew(1, 10_000, 8_320));
    run(&mut sim, 350);
    let now = sim.snapshot();
    let truck = &now.trucks.unwrap().placed[0];
    assert_eq!((now.crews[0].health, truck.driver), (0, None));
    assert_eq!((truck.x, truck.y), (now.crews[0].x, now.crews[0].y));
    assert_eq!(truck.health, truck.max_health);
}

#[test]
fn a_crew_that_fog_brings_down_drops_its_load() {
    let mut rules = with_carrying(rules_with_fog());
    let carry = rules.carry.as_mut().unwrap();
    (carry.load, carry.truck_load) = (1_000, 1_000);
    rules.salvage.old_pile_metal = 1_000;
    let mut sim = sim_as_fog_begins(rules);
    let pile = sim.snapshot().piles[0].id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    let mut held = 0;
    let (step, dropped) = loop {
        let events = sim.advance();
        let loads = carried(&events);
        if let Some((step, CarryEvent::LoadDropped { crew: 1, metal, .. })) = loads.last() {
            break (*step, *metal);
        }
        held = sim.snapshot().crews[0].load.as_ref().unwrap().metal;
        assert!(sim.step() < 3 * CYCLE, "the fog never brought it down");
    };
    assert!(held > 0);
    assert!(dropped.abs_diff(held) <= 1, "{dropped} of {held}");
    let now = sim.snapshot();
    assert_eq!((now.step, now.crews[0].health), (step, 0));
    assert_eq!(now.crews[0].load.as_ref().unwrap().metal, 0);
}

/// A dust storm in falls 3 and 6. No shields, so that all slag lands.
pub fn rules_with_dust() -> Rules {
    let mut rules = rules_with_cold();
    rules.weather.as_mut().unwrap().regions.flat = vec![DUST];
    rules
}

#[test]
fn slag_that_lands_in_a_dust_storm_stays_hot_for_longer() {
    let mut sim = sim_with(1, rules_with_dust());
    for (fall, dusted, length) in [(2, false, 200), (3, true, 230), (4, false, 200)] {
        let slag = slag_of(&mut sim, fall);
        assert!(!slag.is_empty());
        for (landed, pile) in slag {
            assert_eq!((pile.dusted, pile.cracked), (dusted, false));
            assert_eq!(pile.cools_at_step, Some(landed + length));
        }
    }
}

/// Everything that the player is told about the slag before it lands.
fn told_of_fall(rules: Rules, seed: u64, fall: u32) -> (Vec<ZoneView>, Vec<ZoneView>) {
    let mut sim = sim_with(seed, rules);
    run(&mut sim, (fall - 1) * CYCLE + WARNING_AT - 1);
    let said = sim
        .advance()
        .into_iter()
        .filter_map(|event| match event.kind {
            EventKind::ZoneForecast(zone) => Some(zone),
            _ => None,
        });
    (said.collect(), sim.snapshot().zones)
}

/// Counted from the east through the south. 5/12 is where one eighth ends and the next begins.
fn eighth(x: i32, y: i32) -> usize {
    let sign = |own: i32, other: i32| match 12 * own.abs() <= 5 * other.abs() {
        true => 0,
        false => own.signum(),
    };
    let ways = [
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ];
    let way = (sign(x, y), sign(y, x));
    ways.iter().position(|&other| other == way).unwrap()
}

/// The side that walls are told of follows from the places alone in a dust storm. Otherwise it
/// would give away where the large slag is.
#[test]
fn the_side_a_fall_leans_to_says_nothing_about_sizes_in_dust() {
    let mut differs = 0;
    for seed in 0..40 {
        let sides = [true, false].map(|has_dust| {
            let mut rules = rules_with_dust();
            if !has_dust {
                rules.weather = None;
            }
            let on = fall_loop::content("walls").replace("\"on\": false,", "");
            rules.walls = Some(serde_json::from_str(&on).unwrap());
            // Every blast reaches the pad, so that only the weight of a side can differ.
            rules.falls.blast_radius_per_size = MAP_SIZE;
            let inside = rules.walls.as_ref().unwrap().distance;
            let mut sim = sim_with(seed, rules);
            run(&mut sim, 2 * CYCLE + WARNING_AT);
            let now = sim.snapshot();
            // Counted from what the player is told, by the rule in FORMATS.md.
            let mut slag = [0; 8];
            for zone in &now.zones {
                let (x, y) = (zone.x - now.pad.x, zone.y - now.pad.y);
                if x * x + y * y > inside * inside {
                    slag[eighth(x, y)] += zone.likely_size;
                }
            }
            let leaning =
                |side: usize| 2 * slag[side] + slag[(side + 1) % 8] + slag[(side + 7) % 8];
            let most = (0..8).rev().max_by_key(|&side| leaning(side)).unwrap();
            let told = now.walls.unwrap().leans_to;
            assert_eq!(told, Some(most as u32), "{seed}, dust: {has_dust}");
            told
        });
        differs += u32::from(sides[0] != sides[1]);
    }
    assert!(differs > 0, "the sizes never mattered");
}

/// The same places come up with and without dust, and only the sizes are not told.
#[test]
fn nobody_can_tell_how_large_slag_is_in_a_dust_storm() {
    let dust = rules_with_dust();
    let mut clear = dust.clone();
    clear.weather = None;
    let largest = dust.falls.largest_size;
    let mut smaller = 0;
    for seed in 0..10 {
        let (_, known) = told_of_fall(clear.clone(), seed, 3);
        let (said, shown) = told_of_fall(dust.clone(), seed, 3);
        smaller += known
            .iter()
            .filter(|zone| zone.likely_size < largest)
            .count();
        let hidden: Vec<ZoneView> = known
            .into_iter()
            .map(|zone| ZoneView {
                likely_size: largest,
                blast_radius: largest as i32 * dust.falls.blast_radius_per_size,
                size_unknown: true,
                ..zone
            })
            .collect();
        assert_eq!(said, hidden, "{seed}");
        assert_eq!(shown, hidden, "{seed}");
    }
    assert!(smaller > 0, "there was nothing to hide");
    let (said, _) = told_of_fall(dust, 1, 4);
    assert!(said.iter().all(|zone| !zone.size_unknown), "only in dust");
}

/// Where each piece of a fall comes down and its size, by its zone.
fn landings(rules: Rules, seed: u64, fall: u32) -> Vec<(u32, i32, i32, u32)> {
    let mut sim = sim_with(seed, rules);
    let events = run(&mut sim, fall * CYCLE);
    let begins = (fall - 1) * CYCLE;
    let landed = events.into_iter().filter(|event| event.step > begins);
    let mut landed: Vec<_> = landed
        .filter_map(|event| match event.kind {
            EventKind::SlagLanded {
                zone, x, y, size, ..
            } => Some((zone, x, y, size)),
            _ => None,
        })
        .collect();
    landed.sort_unstable();
    landed
}

#[test]
fn the_same_slag_lands_with_and_without_dust() {
    let dust = rules_with_dust();
    let mut clear = dust.clone();
    clear.weather = None;
    let mut sizes = Vec::new();
    for seed in 0..10 {
        let landed = landings(dust.clone(), seed, 3);
        assert!(!landed.is_empty());
        assert_eq!(landed, landings(clear.clone(), seed, 3), "seed {seed}");
        sizes.extend(landed.into_iter().map(|(_, _, _, size)| size));
    }
    sizes.sort_unstable();
    sizes.dedup();
    assert_eq!(sizes, [1, 2, 3], "every size comes up");
}

/// With few zones, all of it added up would tell how large each one is.
#[test]
fn dust_also_hides_how_much_slag_comes_down() {
    let mut rules = rules_with_dust();
    rules.scouting = super::scouting::hiding_rules().scouting;
    let falls = rules.falls.clone();
    let mut sim = sim_with(1, rules);
    let mut told = |steps| {
        run(&mut sim, steps);
        let now = sim.snapshot();
        (now.fall, now.scouting.unwrap().fall_slag)
    };
    assert_eq!(told(CYCLE), (2, falls.first_slag + falls.extra_slag));
    let zones = falls.first_zones + 2 * falls.extra_zones;
    assert_eq!(told(CYCLE), (3, zones * falls.largest_size));
}

#[test]
fn a_beacon_in_dust_tells_only_the_least_and_the_most() {
    let mut rules = rules_with_dust();
    rules.beacon = super::beacon::rules_with_beacon().beacon;
    let largest = rules.falls.largest_size;
    let mut sim = sim_with(1, rules);
    run(&mut sim, 2 * CYCLE + WARNING_AT);
    let zone = sim.snapshot().zones[0].clone();
    let spot = sim.beacon_spot(zone.x, zone.y).unwrap();
    let takes = spot.call.takes.len() as u32;
    assert!(takes > 0);
    assert_eq!(spot.call.size, takes);
    assert_eq!(spot.call.largest_size, takes * largest);
}

#[test]
fn a_beacon_that_called_slag_in_dust_tells_what_it_weighs() {
    let mut rules = rules_with_dust();
    rules.beacon = super::beacon::rules_with_beacon().beacon;
    rules.salvage.old_piles = 100;
    let mut sim = super::beacon::warned(1, rules);
    run(&mut sim, 2 * CYCLE);
    let zone = sim.snapshot().zones[0].clone();
    let place = BeaconOrder::PlaceBeacon {
        x: zone.x,
        y: zone.y,
    };
    give(&mut sim, Order::Beacon(place));
    let mut called = None;
    while called.is_none() {
        called = sim
            .advance()
            .into_iter()
            .find_map(|event| match event.kind {
                EventKind::Beacon(BeaconEvent::BeaconAnswered { zone, size, .. }) => {
                    Some((zone, size))
                }
                _ => None,
            });
    }
    let (id, size) = called.unwrap();
    let zones = sim.snapshot().zones;
    let (known, hidden): (Vec<_>, Vec<_>) = zones.into_iter().partition(|zone| zone.zone == id);
    assert!(!known[0].size_unknown && known[0].likely_size == size);
    assert!(!hidden.is_empty() && hidden.iter().all(|zone| zone.size_unknown));
}

#[test]
fn a_run_can_be_saved_in_and_after_a_dust_storm() {
    let mut sim = sim_with(1, rules_with_dust());
    run(&mut sim, 2 * CYCLE + WARNING_AT);
    for _ in 0..(CYCLE + 100) {
        sim.advance();
        let (loaded, _) = Sim::load(&sim.save("test", Land::Flat))
            .unwrap_or_else(|why| panic!("step {}: {why}", sim.step()));
        assert_eq!(loaded.checksum(), sim.checksum());
        assert_eq!(loaded.snapshot(), sim.snapshot());
    }
    assert!(sim.snapshot().piles.iter().any(|pile| pile.dusted));
}

#[test]
fn a_dust_storm_outside_its_limits_is_refused() {
    for (cooling_percent, fine) in [(100, true), (1_000, true), (99, false), (1_001, false)] {
        let mut rules = rules_with_dust();
        rules.weather.as_mut().unwrap().dust_storm = DustRules { cooling_percent };
        let sim = Sim::new(1, rules, Region::flat());
        assert_eq!(sim.is_ok(), fine, "{cooling_percent}");
    }
}

/// A gale in falls 3 and 6. No shields, so that all slag lands.
fn rules_with_gale() -> Rules {
    let mut rules = rules_with_dust();
    rules.weather.as_mut().unwrap().regions.flat = vec![GALE];
    rules
}

/// Which way each word goes, east and south.
fn way(blows_to: Compass) -> (i32, i32) {
    match blows_to {
        Compass::North => (0, -1),
        Compass::NorthEast => (1, -1),
        Compass::East => (1, 0),
        Compass::SouthEast => (1, 1),
        Compass::South => (0, 1),
        Compass::SouthWest => (-1, 1),
        Compass::West => (-1, 0),
        Compass::NorthWest => (-1, -1),
    }
}

fn gale_told(sim: &Sim) -> (Compass, i32) {
    match sim.snapshot().weather.unwrap().effect {
        WeatherEffect::Gale {
            blows_to,
            most_drift,
        } => (blows_to, most_drift),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_gale_carries_all_slag_the_same_way_and_as_far() {
    let gale = rules_with_gale();
    let mut still = gale.clone();
    still.weather = None;
    let (mut directions, mut drifts) = (Vec::new(), Vec::new());
    for seed in 0..60 {
        let mut sim = sim_with(seed, gale.clone());
        run(&mut sim, CYCLE);
        // Told a whole fall ahead, so that shields can be put on the right side.
        let (blows_to, most) = gale_told(&sim);
        run(&mut sim, CYCLE + WARNING_AT);
        assert_eq!(gale_told(&sim), (blows_to, most), "seed {seed}");
        let zones = sim.snapshot().zones;
        let (east, south) = way(blows_to);
        let before = landings(still.clone(), seed, 3);
        let after = landings(gale.clone(), seed, 3);
        assert_eq!(before.len(), after.len());
        let mut furthest = 0;
        for ((id, x, y, size), (same, to_x, to_y, to_size)) in before.into_iter().zip(after) {
            assert_eq!((id, size), (same, to_size), "seed {seed}");
            let zone = zones.iter().find(|zone| zone.zone == id).unwrap();
            let along = (to_x - x).abs().max((to_y - y).abs());
            assert_eq!((to_x - x, to_y - y), (east * along, south * along));
            // The strip that was told holds it, and is as long as the wind can ever carry slag.
            let end = zone.drifts_to.unwrap();
            let room = (end.x - zone.x).abs().max((end.y - zone.y).abs());
            assert_eq!(
                (end.x - zone.x, end.y - zone.y),
                (east * room, south * room)
            );
            assert!(along <= room, "seed {seed}");
            let full = if east * south == 0 {
                most
            } else {
                most * 181 / 256
            };
            let edges = [end.x, end.y].map(|at| at.min(MAP_SIZE - 1 - at));
            assert!(
                room == full || edges.contains(&zone.radius),
                "seed {seed}: {room} gives the distance away"
            );
            drifts.push((seed, along, room));
            furthest = furthest.max(along);
        }
        // Less only at the edge of the map, where there is no more room.
        for &(_, along, room) in drifts.iter().filter(|drift| drift.0 == seed) {
            assert!(along == furthest || along == room, "seed {seed}");
        }
        if !directions.contains(&blows_to) {
            directions.push(blows_to);
        }
    }
    assert_eq!(directions.len(), 8, "every direction comes up");
    assert!(drifts.iter().any(|&(_, along, _)| along > 1_200));
    assert!(drifts.iter().any(|&(_, along, _)| along < 300));
}

#[test]
fn only_the_fall_with_the_gale_drifts() {
    let mut sim = sim_with(1, rules_with_gale());
    let mut drifting = |steps| {
        run(&mut sim, steps);
        let zones = sim.snapshot().zones;
        assert!(!zones.is_empty());
        zones.iter().all(|zone| zone.drifts_to.is_some())
    };
    assert!(!drifting(CYCLE + WARNING_AT));
    assert!(drifting(CYCLE));
    assert!(!drifting(CYCLE));
}

/// The design lead's rule: nothing is hit without having been shown in danger first.
#[test]
fn a_gale_also_carries_what_a_beacon_gathered() {
    let mut rules = rules_with_gale();
    rules.beacon = super::beacon::rules_with_beacon().beacon;
    // Close to every crew, so that it can pay.
    rules.salvage.old_piles = 100;
    rules.falls.blast_radius_per_size = super::rules().falls.blast_radius_per_size;
    rules.pad.damage_per_size = 1;
    let (mut moved, mut pad_in_danger_only_downwind) = (0, 0);
    for seed in 0..40 {
        let mut sim = super::beacon::warned(seed, rules.clone());
        run(&mut sim, 2 * CYCLE);
        let (blows_to, most) = gale_told(&sim);
        let (east, south) = way(blows_to);
        let zone = sim.snapshot().zones[0].clone();
        let place = Order::Beacon(BeaconOrder::PlaceBeacon {
            x: zone.x,
            y: zone.y,
        });
        let spot = sim.beacon_spot(zone.x, zone.y).unwrap();
        assert!(spot.call.drifts_to.is_some());
        let placed = give(&mut sim, place);
        assert!(matches!(placed[..], [EventKind::Beacon(_)]), "{placed:?}");
        // The warning is for the whole strip: it can come from a beacon too far away to hurt the
        // pad by itself.
        let pad = sim.snapshot().pad;
        for zone in sim.snapshot().zones {
            let call = sim.beacon_spot(zone.x, zone.y).unwrap().call;
            let near = i64::from(call.largest_blast_radius + pad.radius);
            let away = i64::from(zone.x - pad.x).pow(2) + i64::from(zone.y - pad.y).pow(2);
            pad_in_danger_only_downwind += u32::from(call.would_hurt_pad && away > near.pow(2));
        }
        let mut called = None;
        for event in run(&mut sim, CYCLE - WARNING_AT) {
            match event.kind {
                EventKind::Beacon(BeaconEvent::BeaconAnswered { zone, .. }) => called = Some(zone),
                EventKind::SlagLanded { zone: id, x, y, .. } if Some(id) == called => {
                    let along = (x - zone.x).abs().max((y - zone.y).abs());
                    assert_eq!((x - zone.x, y - zone.y), (east * along, south * along));
                    assert!(along <= most);
                    moved += u32::from(along > 0);
                }
                EventKind::PadDamaged { zone: id, .. } if Some(id) == called => {
                    assert!(
                        spot.call.would_hurt_pad,
                        "seed {seed}: harm without a warning"
                    );
                }
                _ => {}
            }
        }
    }
    assert!(
        moved > 0 && pad_in_danger_only_downwind > 0,
        "{moved}, {pad_in_danger_only_downwind}"
    );
}

/// Everything that a hidden zone could harm anywhere along its strip shows it.
/// Slag that hurts, short sight and a strong wind, with crews on their way to anywhere.
#[test]
fn hidden_slag_in_a_gale_never_harms_or_comes_into_view_without_a_warning() {
    let mut rules = rules_with_gale();
    let shipped = super::rules();
    rules.crews.damage_per_size = shipped.crews.damage_per_size;
    rules.falls.blast_radius_per_size = 512;
    rules.falls.near_pad_percent = 0;
    rules.weather.as_mut().unwrap().gale.most_drift = 2_048;
    rules.scouting = super::scouting::hiding_rules().scouting;
    let scouting = rules.scouting.as_mut().unwrap();
    scouting.pad_sight = 2;
    scouting.crew_sight = CrewSight {
        glass_desert: 1,
        slag_sea: 1,
        fungus_forest: 1,
        polar_ice: 1,
        canyon: 1,
        megastructure: 1,
        caves: 1,
    };
    let (mut unseen, mut hurt) = (0, 0);
    for seed in 0..150 {
        let mut sim = sim_with(seed, rules.clone());
        // Crews roam all the while, so they have also seen ground that they are far from now.
        for walk in 0..8 {
            for crew in 1..=3 {
                let at = |factor| ((seed as u32 * 24 + walk * 3 + crew) * factor % 16_000) as i32;
                give(&mut sim, move_crew(crew, 200 + at(7_919), 200 + at(5_227)));
            }
            run(&mut sim, (2 * CYCLE + WARNING_AT - 1) / 8);
        }
        let ready = 2 * CYCLE + WARNING_AT - 1 - sim.step();
        run(&mut sim, ready);
        let mut shown = Vec::new();
        let mut landed = Vec::new();
        for _ in 0..CYCLE - WARNING_AT {
            for event in sim.advance() {
                match event.kind {
                    EventKind::ZoneForecast(zone) => shown.push(zone.zone),
                    EventKind::PadDamaged { zone, .. } => {
                        assert!(shown.contains(&zone), "seed {seed}: harm without a warning");
                    }
                    EventKind::SlagLanded { zone, pile, .. } => {
                        assert!(shown.contains(&zone), "seed {seed}");
                        landed.push(pile);
                    }
                    EventKind::CrewHurt { zone, .. } => {
                        assert!(shown.contains(&zone), "seed {seed}: harm without a warning");
                        hurt += 1;
                    }
                    EventKind::Scouting(ScoutingEvent::SlagLandedUnseen { .. }) => {
                        unseen += 1;
                    }
                    _ => {}
                }
            }
            // Slag that has only just landed. What lay there unseen for longer may be found.
            let piles = sim.snapshot().piles;
            let mut fresh = piles.iter().filter(|pile| pile.heat_percent == 100);
            assert!(
                fresh.all(|pile| landed.contains(&pile.id)),
                "seed {seed}: slag came into view without a warning"
            );
        }
    }
    assert!(unseen > 100 && hurt > 20, "{unseen}, {hurt}");
}

#[test]
fn a_run_can_be_saved_in_and_after_a_gale() {
    let mut rules = rules_with_gale();
    rules.beacon = super::beacon::rules_with_beacon().beacon;
    // Close to every crew, so that it can pay.
    rules.salvage.old_piles = 100;
    let mut sim = super::beacon::warned(1, rules);
    run(&mut sim, 2 * CYCLE);
    let zone = sim.snapshot().zones[0].clone();
    let place = BeaconOrder::PlaceBeacon {
        x: zone.x,
        y: zone.y,
    };
    let placed = give(&mut sim, Order::Beacon(place));
    assert!(matches!(placed[..], [EventKind::Beacon(_)]), "{placed:?}");
    for _ in 0..CYCLE {
        sim.advance();
        let (loaded, _) = Sim::load(&sim.save("test", Land::Flat))
            .unwrap_or_else(|why| panic!("step {}: {why}", sim.step()));
        assert_eq!(loaded.checksum(), sim.checksum());
        assert_eq!(loaded.snapshot(), sim.snapshot());
    }
}

#[test]
fn a_gale_outside_its_limits_is_refused() {
    for (most_drift, fine) in [(1, true), (2_048, true), (0, false), (2_049, false)] {
        let mut rules = rules_with_gale();
        rules.weather.as_mut().unwrap().gale = GaleRules { most_drift };
        let sim = Sim::new(1, rules, Region::flat());
        assert_eq!(sim.is_ok(), fine, "{most_drift}");
    }
}

/// Spores in falls 3 and 6, which take a bite every other second. No shields, so that all slag
/// lands.
fn rules_with_spores() -> Rules {
    let mut rules = rules_with_dust();
    rules.weather.as_mut().unwrap().regions.flat = vec![SPORES];
    rules
}

/// What spores ate in these events: the step, the pile, how much and what is left.
fn bites(events: &[Event]) -> Vec<(u32, u32, u32, u32)> {
    let bites = events.iter().filter_map(|event| match event.kind {
        EventKind::Weather(WeatherEvent::SporesAteMetal {
            pile, metal, left, ..
        }) => Some((event.step, pile, metal, left)),
        _ => None,
    });
    bites.collect()
}

#[test]
fn spores_eat_cold_metal_and_leave_hot_slag_alone() {
    let mut rules = rules_with_spores();
    // Enough that no old pile runs out.
    rules.salvage.old_pile_metal = 1_000;
    rules.salvage.metal_per_size = 1_000;
    rules.weather.as_mut().unwrap().spore_bloom.metal_per_bite = 3;
    let mut sim = sim_with(1, rules);
    assert_eq!(bites(&run(&mut sim, 2 * CYCLE + WARNING_AT)), []);
    let mut before = sim.snapshot();
    let (mut hot, mut cold) = (0, 0);
    for _ in WARNING_AT..CYCLE - 1 {
        let bitten = bites(&sim.advance());
        let now = sim.snapshot();
        let feeding = now.step.is_multiple_of(20);
        for pile in &before.piles {
            let is = now.piles.iter().find(|other| other.id == pile.id).unwrap();
            let eaten = bitten.iter().filter(|bite| bite.1 == pile.id).count() as u32;
            // Slag that cools down on this very step is cold when the spores come.
            assert_eq!(eaten, u32::from(feeding && is.heat == 0), "{pile:?}");
            assert_eq!(is.metal, pile.metal - 3 * eaten);
            hot += u32::from(feeding && is.heat > 0);
            cold += eaten;
        }
        before = now;
    }
    assert!(hot > 0 && cold > 0, "{hot}, {cold}");
    sim.advance();
    assert_eq!(
        bites(&run(&mut sim, CYCLE)),
        [],
        "they are gone in the calm"
    );
}

/// A crew that is hit with a load drops it as a pile that is cold and still holds rare metal.
#[test]
fn spores_leave_the_rare_metal_in_a_dropped_load() {
    let mut rules = super::carry::with_carrying(rules_with_spores());
    rules.weather.as_mut().unwrap().spore_bloom.metal_per_bite = 5;
    rules.falls.blast_radius_per_size = MAP_SIZE;
    rules.crews.damage_per_size = 100;
    rules.crews.gather_per_second = 10;
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::ShelterCrew { crew: 2 });
    let mut dropped = None;
    while dropped.is_none() {
        let now = sim.snapshot();
        assert!(
            now.fall < 3 && now.outcome.is_none(),
            "nothing was dropped in time"
        );
        let load = now.crews[1].load.as_ref().unwrap();
        let hot = now.piles.iter().find(|pile| pile.rare_metal > 0);
        if load.rare_metal > 0 && load.metal > 0 {
            // Stands about in the open, until the next fall.
            give(&mut sim, move_crew(2, now.pad.x + 700, now.pad.y));
        } else if let Some(pile) = hot.filter(|_| now.phase == Phase::Salvage) {
            give(
                &mut sim,
                Order::Gather {
                    crew: 2,
                    pile: pile.id,
                },
            );
        }
        dropped = sim
            .advance()
            .into_iter()
            .find_map(|event| match event.kind {
                EventKind::Carry(CarryEvent::LoadDropped {
                    pile,
                    metal,
                    rare_metal,
                    ..
                }) => Some((pile, metal, rare_metal)),
                _ => None,
            });
    }
    let (pile, metal, rare_metal) = dropped.unwrap();
    assert!(metal > 0 && rare_metal > 0);
    let left = 3 * CYCLE - sim.step();
    let events = run(&mut sim, left);
    let eaten: Vec<_> = bites(&events)
        .into_iter()
        .filter(|bite| bite.1 == pile)
        .collect();
    assert_eq!(eaten.iter().map(|bite| bite.2).sum::<u32>(), metal);
    assert!(
        eaten.iter().all(|bite| bite.2 > 0),
        "a bite of nothing is not told"
    );
    let now = sim.snapshot();
    let left = now.piles.iter().find(|other| other.id == pile).unwrap();
    assert_eq!((left.metal, left.rare_metal), (0, rare_metal));
}

#[test]
fn a_crew_stops_at_a_pile_that_spores_finished() {
    let mut rules = rules_with_spores();
    rules.salvage.old_pile_metal = 3;
    let mut sim = sim_with(1, rules);
    run(&mut sim, 2 * CYCLE + WARNING_AT);
    let now = sim.snapshot();
    let far = |pile: &&PileView| {
        let (x, y) = (i64::from(pile.x - now.pad.x), i64::from(pile.y - now.pad.y));
        x * x + y * y
    };
    // So far away that the spores finish it first.
    let old = now.piles.iter().filter(|pile| pile.size == 0);
    let pile = old.max_by_key(far).unwrap().id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    let events = run(&mut sim, CYCLE - WARNING_AT);
    let last = bites(&events).into_iter().rfind(|bite| bite.1 == pile);
    let (step, _, _, left) = last.unwrap();
    assert_eq!(left, 0);
    let stopped = |event: &Event| {
        let reason = FinishedReason::PileEmpty;
        event.step == step
            && matches!(&event.kind, EventKind::CrewFinished { crew: 1, reason: is, .. } if *is == reason)
    };
    assert!(events.iter().any(stopped));
    assert!(sim.snapshot().piles.iter().all(|other| other.id != pile));
    let refused = give(&mut sim, Order::Gather { crew: 1, pile });
    let reason = RefusedReason::NoSuchPile;
    assert_eq!(refused, [EventKind::OrderRefused { reason }]);
}

#[test]
fn spores_do_not_give_away_metal_that_nobody_has_found() {
    let mut rules = rules_with_spores();
    rules.scouting = super::scouting::hiding_rules().scouting;
    let mut told = 0;
    for seed in 0..10 {
        let mut sim = sim_with(seed, rules.clone());
        run(&mut sim, 2 * CYCLE);
        let mut found: Vec<u32> = sim.snapshot().piles.iter().map(|pile| pile.id).collect();
        for event in run(&mut sim, CYCLE) {
            match event.kind {
                EventKind::SlagLanded { pile, .. } => found.push(pile),
                EventKind::Scouting(ScoutingEvent::PileFound { pile, .. }) => {
                    found.push(pile);
                }
                EventKind::Weather(WeatherEvent::SporesAteMetal { pile, .. }) => {
                    assert!(found.contains(&pile), "nobody has found {pile}");
                    told += 1;
                }
                _ => {}
            }
        }
    }
    assert!(told > 0, "nothing was eaten");
}

/// They only leave less to find.
#[test]
fn spores_also_eat_metal_that_nobody_has_found() {
    let mut rules = rules_with_spores();
    rules.scouting = super::scouting::hiding_rules().scouting;
    let full = 1_000;
    rules.salvage.old_pile_metal = full;
    let mut less = 0;
    for seed in 0..10 {
        let mut sim = sim_with(seed, rules.clone());
        let mut told = bites(&run(&mut sim, 3 * CYCLE));
        for (crew, x, y) in [(1, 1_000, 1_000), (2, 15_000, 15_000)] {
            give(&mut sim, move_crew(crew, x, y));
        }
        for event in run(&mut sim, CYCLE) {
            told.extend(bites(std::slice::from_ref(&event)));
            if let EventKind::Scouting(ScoutingEvent::PileFound {
                pile,
                size: 0,
                metal,
                ..
            }) = event.kind
            {
                assert!(told.iter().all(|bite| bite.1 != pile));
                assert!(metal < full, "spores were at every old pile");
                less += 1;
            }
        }
    }
    assert!(less > 0, "nothing was found after the bloom");
}

/// The run must forget that the slag was dusted, or its save does not fit together.
#[test]
fn a_run_can_be_saved_after_spores_finished_dusted_slag() {
    let mut rules = rules_with_spores();
    let weather = rules.weather.as_mut().unwrap();
    weather.regions.flat = vec![DUST, SPORES];
    weather.spore_bloom.metal_per_bite = 50;
    let mut finished = 0;
    for seed in 0..12 {
        let mut sim = sim_with(seed, rules.clone());
        run(&mut sim, 5 * CYCLE + WARNING_AT);
        let piles = sim.snapshot().piles;
        let dusted = piles.iter().filter(|pile| pile.dusted);
        let dusted: Vec<u32> = dusted.map(|pile| pile.id).collect();
        let events = run(&mut sim, CYCLE - WARNING_AT - 1);
        let gone = |bite: &&(u32, u32, u32, u32)| bite.3 == 0 && dusted.contains(&bite.1);
        finished += bites(&events).iter().filter(gone).count();
        let loaded = Sim::load(&sim.save("test", Land::Flat));
        let (loaded, _) = loaded.unwrap_or_else(|why| panic!("seed {seed}: {why}"));
        assert_eq!(loaded.checksum(), sim.checksum());
    }
    assert!(finished > 0, "spores finished no dusted slag");
}

#[test]
fn a_run_can_be_saved_in_and_after_a_spore_bloom() {
    let mut rules = rules_with_spores();
    rules.salvage.old_pile_metal = 3;
    let mut sim = sim_with(1, rules);
    run(&mut sim, 2 * CYCLE + WARNING_AT);
    for _ in 0..CYCLE {
        sim.advance();
        let (loaded, _) = Sim::load(&sim.save("test", Land::Flat))
            .unwrap_or_else(|why| panic!("step {}: {why}", sim.step()));
        assert_eq!(loaded.checksum(), sim.checksum());
    }
}

#[test]
fn spores_outside_their_limits_are_refused() {
    for (seconds_per_bite, metal_per_bite, fine) in [
        (1, 1, true),
        (100, 5, true),
        (0, 1, false),
        (101, 1, false),
        (1, 0, false),
    ] {
        let mut rules = rules_with_spores();
        rules.weather.as_mut().unwrap().spore_bloom = SporeRules {
            seconds_per_bite,
            metal_per_bite,
        };
        let sim = Sim::new(1, rules, Region::flat());
        assert_eq!(sim.is_ok(), fine, "{seconds_per_bite}, {metal_per_bite}");
    }
}

/// A flare in falls 3 and 6, on an outpost that powers two shields.
fn rules_with_flare(shields: usize) -> Rules {
    let mut rules = super::power::power_rules(rules_with_fog(), shields);
    rules.weather.as_mut().unwrap().regions.flat = vec![FLARE];
    rules.power.as_mut().unwrap().outpost_powers = 2;
    rules
}

/// From the warning of the flare to the next warning, also once the slag has been gathered.
#[test]
fn a_flare_weakens_the_outpost_until_the_next_warning() {
    let mut sim = sim_with(1, rules_with_flare(2));
    let (begins, ends) = (2 * CYCLE + WARNING_AT, 3 * CYCLE + WARNING_AT);
    let mut events = Vec::new();
    while sim.step() < ends + 10 {
        events.extend(sim.advance());
        let now = super::power::power(&sim);
        let weak = (begins..ends).contains(&sim.step());
        assert_eq!(now.weakened_by_flare, weak, "step {}", sim.step());
        assert_eq!(now.supply, if weak { 1 } else { 2 });
        // Broken shields need none.
        let standing = sim
            .snapshot()
            .shields
            .iter()
            .filter(|one| one.health > 0)
            .count();
        assert_eq!(now.is_short, weak && standing == 2);
        let usual = rules().shields.damage_per_size;
        let damage = if now.is_short { 2 * usual } else { usual };
        assert_eq!(sim.snapshot().damage_per_size.shield, damage);
    }
    let told = super::power::told(&events);
    let short = PowerEvent::PowerShort {
        supply: 1,
        needed: 2,
    };
    assert_eq!(told[0], (begins, short), "{told:?}");
}

#[test]
fn a_flare_does_not_hurt_generators() {
    let mut rules = rules_with_flare(1);
    rules.power.as_mut().unwrap().outpost_powers = 1;
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    run(&mut sim, CYCLE);
    let spot = 32 * 256 + 128 + 2_560;
    let placed = give(
        &mut sim,
        super::buildings::place("power_generator", spot, spot),
    );
    assert!(matches!(placed[0], EventKind::Buildings(_)), "{placed:?}");
    run(&mut sim, CYCLE + WARNING_AT);
    assert_eq!(
        super::power::power(&sim).supply,
        1,
        "all of the outpost's is gone"
    );
}

/// The same falls with and without a flare: only the forecast is sharper.
#[test]
fn slag_lands_closer_to_the_middle_of_its_zone_in_a_flare() {
    let mut flare = rules_with_flare(1);
    flare.shields.start.clear();
    let mut plain = flare.clone();
    plain.weather = None;
    let wide = flare.falls.zone_radius;
    let mut far = 0;
    for seed in 0..20 {
        let (_, zones) = told_of_fall(plain.clone(), seed, 3);
        let (_, sharp) = told_of_fall(flare.clone(), seed, 3);
        let usual = landings(plain.clone(), seed, 3);
        let closer = landings(flare.clone(), seed, 3);
        for (((zone, narrow), before), after) in zones.iter().zip(&sharp).zip(&usual).zip(&closer) {
            let halved = ZoneView {
                radius: wide / 2,
                ..zone.clone()
            };
            assert_eq!(*narrow, halved, "seed {seed}");
            assert_eq!((zone.zone, before.3), (after.0, after.3));
            let off = |x: i32, y: i32| ((x - zone.x), (y - zone.y));
            let (from, to) = (off(before.1, before.2), off(after.1, after.2));
            assert_eq!(to, (from.0 / 2, from.1 / 2), "seed {seed}");
            assert!(to.0.pow(2) + to.1.pow(2) <= (wide / 2).pow(2));
            far += u32::from(from.0.pow(2) + from.1.pow(2) > (wide / 2).pow(2));
        }
    }
    assert!(far > 0, "all of it landed close anyway");
}

/// Without power rules a flare would only help the player.
#[test]
fn there_are_no_flares_while_power_is_off() {
    let mut rules = rules_with_flare(1);
    rules.weather.as_mut().unwrap().regions.flat = vec![FLARE, FOG];
    rules.power = None;
    let mut kinds = Vec::new();
    for seed in 0..20 {
        let mut sim = sim_with(seed, rules.clone());
        run(&mut sim, CYCLE);
        kinds.push(sim.snapshot().weather.unwrap().effect);
    }
    let fog = |kind: &WeatherEffect| matches!(kind, WeatherEffect::AcidFog { .. });
    assert!(kinds.iter().all(fog), "{kinds:?}");
    rules.weather.as_mut().unwrap().regions.flat = vec![FLARE];
    let mut sim = sim_with(1, rules);
    run(&mut sim, CYCLE);
    assert_eq!(sim.snapshot().weather, None);
}

#[test]
fn a_run_can_be_saved_in_and_after_a_flare() {
    let mut sim = sim_with(1, rules_with_flare(2));
    run(&mut sim, 2 * CYCLE + WARNING_AT - 5);
    for _ in 0..(CYCLE + 10) {
        sim.advance();
        let (loaded, _) = Sim::load(&sim.save("test", Land::Flat))
            .unwrap_or_else(|why| panic!("step {}: {why}", sim.step()));
        assert_eq!(loaded.checksum(), sim.checksum());
        assert_eq!(loaded.snapshot(), sim.snapshot());
    }
}

#[test]
fn a_flare_outside_its_limits_is_refused() {
    for (power, radius, fine) in [
        (0, 1, true),
        (100, 100, true),
        (101, 50, false),
        (50, 0, false),
        (50, 101, false),
    ] {
        let mut rules = rules_with_flare(1);
        rules.weather.as_mut().unwrap().solar_flare = FlareRules {
            outpost_power_percent: power,
            zone_radius_percent: radius,
        };
        let sim = Sim::new(1, rules, Region::flat());
        assert_eq!(sim.is_ok(), fine, "{power}, {radius}");
    }
}
