use super::*;
use slagfall_sim::{
    AuditRules, Question, QuestionEvent, QuestionOrder, QuestionRules, StageRules, WallRules,
};

fn loss() -> Option<LossRules> {
    Some(LossRules {
        memorial_metal: 10,
        memorial_seconds: 20,
        memorial_tiles: 2,
    })
}

fn shipped_walls() -> WallRules {
    let text = crate::fall_loop::content("walls").replacen("\"on\": false,", "", 1);
    serde_json::from_str(&text).unwrap()
}

fn people() -> Option<PeopleRules> {
    Some(PeopleRules {
        crew_size: 3,
        most_moments: 4,
        given_names: 40,
        family_names: 40,
        jobs: 20,
        reasons: 12,
        habits: 16,
    })
}

pub(super) fn no_buildings() -> Option<BuildingRules> {
    Some(BuildingRules {
        refund_percent: 50,
        steepest: 192,
        kinds: Vec::new(),
    })
}

/// Every piece of slag reaches everybody and puts a crew down. Crews 2 and 3 shelter, and crew 1
/// stands outside, with nothing to pay for treatment.
pub(super) fn lying(change: impl Fn(&mut Rules)) -> Sim {
    let mut rules = rules_with_small_slag(1);
    rules.falls.count = 6;
    rules.crews.damage_per_size = 100;
    rules.crews.treatment_cost = 0;
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    rules.people = people();
    rules.buildings = no_buildings();
    rules.loss = loss();
    change(&mut rules);
    let mut sim = sim_with(1, rules);
    for crew in [2, 3] {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    sim
}

fn losses(events: Vec<Event>) -> Vec<(u32, LossEvent)> {
    let kept = events.into_iter().filter_map(|event| match event.kind {
        EventKind::Loss(kind) => Some((event.step, kind)),
        _ => None,
    });
    kept.collect()
}

fn deaths(events: Vec<Event>) -> Vec<(u32, u32)> {
    let kept = losses(events)
        .into_iter()
        .filter_map(|(_, event)| match event {
            LossEvent::PersonDied { person, crew, .. } => Some((person, crew)),
            _ => None,
        });
    kept.collect()
}

fn crew_of(sim: &Sim, crew: u32) -> Vec<PersonView> {
    let people = sim.snapshot().people.unwrap();
    people.into_iter().filter(|one| one.crew == crew).collect()
}

pub(super) fn in_danger(sim: &Sim) -> Vec<Option<bool>> {
    sim.snapshot()
        .crews
        .iter()
        .map(|crew| crew.in_danger)
        .collect()
}

/// As the second fall ends, with one of crew 1 dead.
fn after_a_death(change: impl Fn(&mut Rules)) -> Sim {
    let mut sim = lying(change);
    let died = deaths(run(&mut sim, CYCLE + SALVAGE_AT));
    assert_eq!(died.len(), 1);
    sim
}

#[test]
fn a_crew_left_lying_loses_one_person_a_fall_but_never_the_last() {
    let mut sim = lying(|_| {});
    let before = crew_of(&sim, 1);
    // Two pieces come down in the first fall, and neither kills.
    let mut events = run(&mut sim, SALVAGE_AT);
    assert_eq!(deaths(events), []);
    assert_eq!(in_danger(&sim), [Some(true), Some(false), Some(false)]);
    let worst = crew_of(&sim, 1)
        .into_iter()
        .find(|one| one.hurt_worst)
        .unwrap();

    events = run(&mut sim, CYCLE);
    let died = losses(events);
    let [
        (
            _,
            LossEvent::PersonDied {
                person,
                crew: 1,
                given_name,
                family_name,
                cover: Cover::None,
                shield: None,
                ..
            },
        ),
    ] = died[..]
    else {
        panic!("{died:?}");
    };
    assert_eq!(
        (person, given_name, family_name),
        (worst.id, worst.given_name, worst.family_name)
    );
    let left = crew_of(&sim, 1);
    assert_eq!(left.len(), 2);
    assert!(
        before
            .iter()
            .filter(|one| one.id != person)
            .map(|one| one.id)
            .eq(left.iter().map(|one| one.id))
    );
    for one in &left {
        assert!(one.moments.contains(&Moment::LostSomeone {
            fall: 2,
            given_name,
            family_name
        }));
    }
    assert_eq!(left.iter().filter(|one| one.hurt_worst).count(), 1);
    assert_eq!(in_danger(&sim)[0], Some(true));

    assert_eq!(deaths(run(&mut sim, CYCLE)).len(), 1);
    assert_eq!(crew_of(&sim, 1).len(), 1);
    assert_eq!(in_danger(&sim)[0], Some(false));
    // Nobody new joins them in the open either.
    let rest = losses(run(&mut sim, 4 * CYCLE));
    assert_eq!(rest, []);
    assert_eq!(sim.outcome(), Some(Outcome::Survived));
}

#[test]
fn a_shield_over_a_crew_that_is_down_saves_it() {
    // Only just large enough for the crew, so that slag lands beside it.
    let mut sim = lying(|rules| {
        rules.shields.start = shipped_rules().shields.start;
        rules.shields.radius = 300;
    });
    run(&mut sim, SALVAGE_AT);
    let snapshot = sim.snapshot();
    let (crew, shield) = (&snapshot.crews[0], snapshot.shields[0].id);
    assert_eq!(crew.health, 0);
    let (x, y) = (crew.x, crew.y);
    give(&mut sim, Order::MoveShield { shield, x, y });
    let events = run(&mut sim, CYCLE);
    let saved = events.iter().filter(|event| {
        matches!(
            event.kind,
            EventKind::CrewSaved {
                crew: 1,
                reason: SavedReason::Shield,
                ..
            }
        )
    });
    assert!(saved.count() > 0);
    assert_eq!(deaths(events), []);
    assert_eq!(crew_of(&sim, 1).len(), 3);
}

/// A crew lies behind walls of this much health on every side while the second fall comes down.
fn lying_behind_walls(health: u32) -> Vec<EventKind> {
    let mut sim = lying(|rules| {
        rules.crews.speed_per_second = MAP_SIZE;
        rules.crews.gather_per_second = 100;
        rules.falls.near_pad_percent = 0;
        rules.walls = Some(WallRules {
            distance: 800,
            health,
            health_per_metal: health,
            trapped_sizes: 0,
            crumbles: 0,
            ..shipped_walls()
        });
    });
    run(&mut sim, CYCLE);
    assert_eq!(sim.snapshot().crews[0].health, 0);
    let pile = sim.snapshot().piles[0].id;
    give(&mut sim, Order::Gather { crew: 2, pile });
    run(&mut sim, 100);
    for side in 0..8 {
        // The second order goes on if the crew stopped short of a trap.
        for _ in 0..2 {
            give(
                &mut sim,
                Order::Walls(WallOrder::RaiseWall { crew: 2, side }),
            );
            run(&mut sim, 30);
        }
    }
    let walls = sim.snapshot().walls.unwrap().sides;
    assert!(walls.iter().all(|wall| wall.health == health), "{walls:?}");
    give(&mut sim, Order::ShelterCrew { crew: 2 });
    let rest = CYCLE + SALVAGE_AT - sim.step();
    kinds(run(&mut sim, rest))
}

#[test]
fn only_a_wall_that_takes_the_whole_blast_saves_a_crew_that_is_down() {
    let died = |events: &[EventKind]| {
        let died =
            |event: &&EventKind| matches!(event, EventKind::Loss(LossEvent::PersonDied { .. }));
        events.iter().filter(died).count()
    };
    let saved = |events: &[EventKind]| {
        events.iter().any(|event| {
            matches!(
                event,
                EventKind::CrewSaved {
                    crew: 1,
                    reason: SavedReason::Wall,
                    shield: None,
                    ..
                }
            )
        })
    };
    let strong = lying_behind_walls(10_000);
    assert_eq!((died(&strong), saved(&strong)), (0, true), "{strong:?}");
    // Two thirds of the smallest blast.
    let weak = lying_behind_walls(10);
    assert_eq!((died(&weak), saved(&weak)), (1, false), "{weak:?}");
}

#[test]
fn a_crew_at_home_is_safe() {
    let mut sim = lying(|rules| {
        rules.fetching = Some(FetchingRules {
            fetched_treatment_cost: 0,
            carry_speed_percent: 50,
        });
    });
    run(&mut sim, SALVAGE_AT);
    let order = FetchingOrder::FetchCrew { crew: 2, other: 1 };
    give(&mut sim, Order::Fetching(order));
    run(&mut sim, CYCLE - SALVAGE_AT);
    assert_eq!(sim.snapshot().crews[0].home, Some(true));
    assert_eq!(in_danger(&sim)[0], Some(false));
    give(&mut sim, Order::ShelterCrew { crew: 2 });
    assert_eq!(deaths(run(&mut sim, 2 * CYCLE)), []);
}

#[test]
fn a_grieving_crew_shelters_by_itself_and_may_be_sent_out() {
    let mut sim = after_a_death(|_| {});
    run(&mut sim, CYCLE - SALVAGE_AT);
    give(&mut sim, Order::TreatCrew { crew: 1 });
    let pad = sim.snapshot().pad;
    // Calm is not part of the goodbye.
    let out = move_crew(1, pad.x + 3000, pad.y);
    assert_eq!(give(&mut sim, out.clone()).len(), 1);
    let events = losses(run(&mut sim, WARNING_AT));
    let [
        (
            step,
            LossEvent::CrewGrieves {
                crew: 1,
                person,
                reason: GriefReason::Shelters,
                ..
            },
        ),
    ] = events[..]
    else {
        panic!("{events:?}");
    };
    assert_eq!(step, 2 * CYCLE + WARNING_AT);
    assert_eq!(sim.snapshot().crews[0].task, TaskKind::Shelter);

    let events = give(&mut sim, out.clone());
    let grieves = EventKind::Loss(LossEvent::CrewGrieves {
        crew: 1,
        person,
        reason: GriefReason::SentOut,
        x: pad.x + 3000,
        y: pad.y,
    });
    assert!(matches!(
        events[0],
        EventKind::CrewOrdered {
            task: TaskKind::Move,
            ..
        }
    ));
    assert_eq!(events[1], grieves);
    // It says so once, and obeys every time.
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    let again = give(&mut sim, move_crew(1, pad.x + 2000, pad.y));
    assert!(
        again
            .iter()
            .all(|event| !matches!(event, EventKind::Loss(_)))
    );
    assert_eq!(sim.snapshot().crews[0].task, TaskKind::Move);
    // The other crews lost nobody.
    assert_eq!(give(&mut sim, move_crew(2, pad.x, pad.y + 3000)).len(), 1);
}

/// Crews 1 and 2 lie outside, and crew 2 lost somebody. In the calm it is up again and sets off
/// for crew 1 this many seconds before the warning, but takes ages to carry it home.
fn a_grieving_carrier(before_warning: u32) -> (Sim, Vec<EventKind>) {
    let mut sim = lying(|rules| {
        rules.fetching = Some(FetchingRules {
            fetched_treatment_cost: 0,
            carry_speed_percent: 1,
        });
    });
    let pad = sim.snapshot().pad;
    give(&mut sim, move_crew(2, pad.x + 1000, pad.y));
    let died = deaths(run(&mut sim, CYCLE + SALVAGE_AT));
    assert!(died.iter().any(|&(_, crew)| crew == 2), "{died:?}");
    run(&mut sim, CYCLE - SALVAGE_AT);
    give(&mut sim, Order::TreatCrew { crew: 2 });
    run(&mut sim, WARNING_AT - before_warning);
    let order = FetchingOrder::FetchCrew { crew: 2, other: 1 };
    give(&mut sim, Order::Fetching(order));
    let events = kinds(run(&mut sim, before_warning));
    assert_eq!(sim.snapshot().phase, Phase::Warning);
    (sim, events)
}

#[test]
fn a_goodbye_does_not_call_off_a_rescue() {
    for (before_warning, task) in [(1, TaskKind::Fetch), (60, TaskKind::Carry)] {
        let (sim, events) = a_grieving_carrier(before_warning);
        assert_eq!(sim.snapshot().crews[1].task, task);
        let called_off = events.iter().any(|event| {
            matches!(
                event,
                EventKind::Loss(LossEvent::CrewGrieves { .. })
                    | EventKind::Fetching(FetchingEvent::CrewPutDown { .. })
            )
        });
        assert!(!called_off, "{task:?}: {events:?}");
    }
}

#[test]
fn a_goodbye_does_not_lose_the_audit_by_itself() {
    let audit = AuditRules {
        fall: 3,
        falls: 1,
        stake_metal: 1,
    };
    // Whether crew 2 is outside too, and so whether crew 1 may go in.
    for (another, idle_ones_shelter) in [(false, false), (true, false), (true, true)] {
        let mut sim = ready_to_remember(|rules| {
            rules.questions = Some(QuestionRules {
                audit: audit.clone(),
            });
        });
        let on = idle_ones_shelter;
        give(&mut sim, Order::SetShelterAlone { on });
        let pad = sim.snapshot().pad;
        if another {
            give(&mut sim, move_crew(2, pad.x, pad.y + 1000));
        }
        let stake = QuestionOrder::AnswerQuestion {
            question: Question::Audit,
            answer: "stake".into(),
        };
        let events = give(&mut sim, Order::Questions(stake));
        assert!(
            matches!(events[..], [EventKind::Questions(_)]),
            "{events:?}"
        );
        let until_warning = 2 * CYCLE + WARNING_AT - 1 - sim.step();
        run(&mut sim, until_warning);
        // Crew 1 is still on its way, so it has something to do.
        give(&mut sim, move_crew(1, pad.x + 5000, pad.y));
        let events = kinds(run(&mut sim, 1));
        let failed = |event: &EventKind| {
            matches!(
                event,
                EventKind::Questions(QuestionEvent::AuditFailed { .. })
            )
        };
        assert!(!events.iter().any(failed), "{events:?}");
        let went_in = sim.snapshot().crews[0].task == TaskKind::Shelter;
        // The one that grieves goes first, and then the other has to stay out.
        assert_eq!(went_in, another);
        if another {
            assert_eq!(sim.snapshot().crews[1].task, TaskKind::Idle);
        }
    }
}

#[test]
fn a_crew_without_work_still_says_that_it_grieves() {
    let mut sim = ready_to_remember(|_| {});
    give(&mut sim, Order::SetShelterAlone { on: true });
    let pad = sim.snapshot().pad;
    give(&mut sim, move_crew(1, pad.x + 1000, pad.y));
    let until_warning = 2 * CYCLE + WARNING_AT - 1 - sim.step();
    run(&mut sim, until_warning);
    assert_eq!(sim.snapshot().crews[0].task, TaskKind::Idle);
    let events = kinds(run(&mut sim, 1));
    let grieves = |event: &EventKind| {
        matches!(
            event,
            EventKind::Loss(LossEvent::CrewGrieves {
                crew: 1,
                reason: GriefReason::Shelters,
                ..
            })
        )
    };
    let seeks = |event: &EventKind| matches!(event, EventKind::CrewSeeksShelter { crew: 1, .. });
    assert!(events.iter().any(grieves), "{events:?}");
    assert!(!events.iter().any(seeks), "{events:?}");
}

#[test]
fn the_danger_counts_the_falls_that_region_stages_add() {
    let mut sim = lying(|rules| {
        rules.falls.count = 1;
        rules.stages = Some(StageRules {
            falls_to_call: 3,
            last_fall: 6,
            waves_to_call: 0,
            player_calls: true,
        });
    });
    run(&mut sim, SALVAGE_AT);
    assert_eq!(in_danger(&sim)[0], Some(true));
    assert_eq!(deaths(run(&mut sim, CYCLE)).len(), 1);
}

#[test]
fn a_memorial_is_not_sold_where_no_crew_can_walk() {
    let seed = 2;
    let region = || Region::generate(seed, RegionPos { x: 0, y: 0 });
    let run_on_land = |walk_around| {
        let mut rules = rules();
        rules.people = people();
        rules.buildings = no_buildings();
        rules.loss = loss();
        rules.loss.as_mut().unwrap().memorial_metal = 0;
        rules.crews.walk_around = walk_around;
        Sim::new(seed, rules, region()).unwrap()
    };
    let (over, mut round) = (run_on_land(false), run_on_land(true));
    let places = (0..32).flat_map(|y| (0..32).map(move |x| (x * 512 + 256, y * 512 + 256)));
    let mut cut_off = 0;
    for (x, y) in places {
        let spot = round.memorial_spot(x, y).unwrap();
        if over.memorial_spot(x, y).unwrap().refused.is_some() {
            continue;
        }
        let reason = RefusedReason::NoWayThere;
        let answer = give(&mut round, move_crew(1, spot.x, spot.y));
        assert_eq!(
            spot.refused == Some(reason),
            answer == refused(reason),
            "{x}, {y}"
        );
        cut_off += u32::from(spot.refused == Some(reason));
    }
    assert!(cut_off > 0);
}

/// The run after a death, in the calm, with crew 1 up again and the metal to pay with.
fn ready_to_remember(change: impl Fn(&mut Rules)) -> Sim {
    let mut sim = after_a_death(change);
    run(&mut sim, CYCLE - SALVAGE_AT);
    give(&mut sim, Order::TreatCrew { crew: 1 });
    let piles = sim.snapshot().piles;
    let pile = piles.iter().find(|pile| pile.metal > 20).unwrap().id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    while sim.snapshot().metal < 10 {
        run(&mut sim, 1);
    }
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    sim
}

fn place(memorial: u32, x: i32, y: i32) -> Order {
    Order::Loss(LossOrder::PlaceMemorial { memorial, x, y })
}

fn build(crew: u32) -> Order {
    let memorial = 1;
    Order::Loss(LossOrder::BuildMemorial { crew, memorial })
}

fn refused(reason: RefusedReason) -> Vec<EventKind> {
    vec![EventKind::OrderRefused { reason }]
}

fn memorial(sim: &Sim) -> MemorialView {
    sim.snapshot().memorials.unwrap().remove(0)
}

#[test]
fn a_memorial_takes_a_place_that_nothing_else_can_have() {
    let shed = BuildingKind {
        name: "shed".into(),
        width: 1,
        depth: 1,
        price: Price {
            metal: 1,
            rare_metal: 0,
        },
        build_seconds: 1,
        health: 10,
        damage_per_size: 0,
    };
    let mut sim = ready_to_remember(|rules| {
        rules.buildings.as_mut().unwrap().kinds = vec![shed.clone()];
    });
    let pad = sim.snapshot().pad;
    let view = memorial(&sim);
    assert_eq!((view.fall, view.metal_cost, view.tiles), (2, 10, 2));
    assert_eq!((view.place, view.built), (None, false));
    assert_eq!(view.people.len(), 1);

    assert_eq!(give(&mut sim, build(2)), refused(RefusedReason::NotPlaced));
    // The pad is in the middle of a tile, and a square of two by two is centred between them.
    let (x, y) = (pad.x + 1152, pad.y + 128);
    let reasons = [
        (place(2, x, y), RefusedReason::NoSuchMemorial),
        (place(1, pad.x, pad.y), RefusedReason::TileTaken),
        (place(1, -1, y), RefusedReason::OutsideMap),
    ];
    for (order, reason) in reasons {
        assert_eq!(give(&mut sim, order), refused(reason));
    }
    let on_pad = sim.memorial_spot(pad.x, pad.y).unwrap();
    assert_eq!(on_pad.refused, Some(RefusedReason::TileTaken));

    let shed_at = |x, y| {
        let kind = "shed".into();
        Order::Buildings(BuildingOrder::PlaceBuilding { kind, x, y })
    };
    give(&mut sim, shed_at(x, y + 1024));
    assert_eq!(
        give(&mut sim, place(1, x, y + 1024)),
        refused(RefusedReason::TileTaken)
    );

    while sim.snapshot().metal < 10 {
        give(&mut sim, Order::Gather { crew: 1, pile: 1 });
        run(&mut sim, 1);
    }
    let spot = sim.memorial_spot(x + 40, y - 40).unwrap();
    assert_eq!((spot.x, spot.y, spot.refused), (x, y, None));
    let held = sim.snapshot().metal;
    let placed = LossEvent::MemorialPlaced {
        memorial: 1,
        x,
        y,
        metal: 10,
    };
    assert_eq!(
        give(&mut sim, place(1, x + 40, y - 40)),
        [EventKind::Loss(placed)]
    );
    assert_eq!(sim.snapshot().metal, held - 10);
    let at = memorial(&sim).place.unwrap();
    assert_eq!((at.x, at.y), (x, y));
    assert_eq!((at.tile_x, at.tile_y), (spot.tile_x, spot.tile_y));
    assert_eq!(
        give(&mut sim, place(1, x, y - 1024)),
        refused(RefusedReason::AlreadyPlaced)
    );
    assert_eq!(
        give(&mut sim, shed_at(x + 10, y + 10)),
        refused(RefusedReason::TileTaken)
    );
}

#[test]
fn belts_and_memorials_keep_off_each_other() {
    let mut sim = ready_to_remember(|rules| {
        rules.chains = chains::chain_rules().chains;
        rules.crews.gather_per_second = 40;
    });
    let pile = sim.snapshot().piles[0].id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    run(&mut sim, 300);
    let pad = sim.snapshot().pad;
    let workshop = BuildingOrder::PlaceBuilding {
        kind: "powder_workshop".into(),
        x: pad.x + 128 + 10 * 256,
        y: pad.y + 128,
    };
    let events = give(&mut sim, Order::Buildings(workshop));
    assert!(matches!(events[0], EventKind::Buildings(_)), "{events:?}");
    let straight = sim.belt_route(1, None, None).unwrap();
    assert_eq!((straight.route.len(), straight.refused), (2, None));
    let belt = |order| Order::Chains(order);
    let lay = || {
        belt(ChainOrder::LayBelt {
            from: 1,
            to: None,
            bend_x: None,
            bend_y: None,
        })
    };
    give(&mut sim, lay());
    let on_the_belt = || place(1, pad.x + 128 + 5 * 256, pad.y + 128);
    assert_eq!(
        give(&mut sim, on_the_belt()),
        refused(RefusedReason::TileTaken)
    );

    give(&mut sim, belt(ChainOrder::RemoveBelt { belt: 1 }));
    let events = give(&mut sim, on_the_belt());
    assert!(matches!(events[..], [EventKind::Loss(_)]), "{events:?}");
    let around = sim.belt_route(1, None, None).unwrap();
    assert_eq!(around.refused, None);
    assert!(around.tiles > straight.tiles, "{around:?}");
}

#[test]
fn a_memorial_needs_its_metal_at_once() {
    let mut sim = after_a_death(|_| {});
    let pad = sim.snapshot().pad;
    let (x, y) = (pad.x + 1024, pad.y);
    let too_dear = RefusedReason::NotEnoughMetal;
    assert!(sim.snapshot().metal < 10);
    assert_eq!(sim.memorial_spot(x, y).unwrap().refused, Some(too_dear));
    assert_eq!(give(&mut sim, place(1, x, y)), refused(too_dear));
    assert_eq!(memorial(&sim).place, None);
}

#[test]
fn a_memorial_keeps_its_work_and_ends_the_goodbye() {
    let mut sim = ready_to_remember(|rules| rules.crews.speed_per_second = 4_000);
    let pad = sim.snapshot().pad;
    let (x, y) = (pad.x + 1152, pad.y + 128);
    give(&mut sim, place(1, x, y));
    give(&mut sim, build(2));
    run(&mut sim, 100);
    let half = memorial(&sim).built_percent;
    assert!((40..=50).contains(&half), "{half}");
    // It is paid for only once, and what is done stays done.
    let held = sim.snapshot().metal;
    give(&mut sim, Order::ShelterCrew { crew: 2 });
    run(&mut sim, 20);
    assert_eq!(memorial(&sim).built_percent, half);
    give(&mut sim, build(3));
    let events = kinds(run(&mut sim, 130));
    let ends = [
        EventKind::Loss(LossEvent::MemorialBuilt {
            memorial: 1,
            crew: 3,
            x,
            y,
        }),
        EventKind::CrewFinished {
            crew: 3,
            reason: FinishedReason::Built,
            x,
            y,
        },
    ];
    assert!(events.windows(2).any(|two| two == ends), "{events:?}");
    assert_eq!(sim.snapshot().metal, held);
    assert!(memorial(&sim).built);
    assert_eq!(
        give(&mut sim, build(3)),
        refused(RefusedReason::AlreadyBuilt)
    );

    // Nobody has to shelter by itself now.
    let until_warning = 2 * CYCLE + WARNING_AT - sim.step();
    assert!(until_warning < CYCLE);
    assert_eq!(losses(run(&mut sim, until_warning)), []);
}

#[test]
fn somebody_new_joins_a_crew_that_is_up_as_the_calm_after_the_next_fall_begins() {
    let mut sim = after_a_death(|_| {});
    let dead = sim.snapshot().memorials.unwrap()[0].people[0].clone();
    run(&mut sim, CYCLE - SALVAGE_AT);
    give(&mut sim, Order::TreatCrew { crew: 1 });
    run(&mut sim, WARNING_AT);
    assert_eq!(crew_of(&sim, 1).len(), 2);
    let events = losses(run(&mut sim, CYCLE - WARNING_AT));
    let [
        (
            step,
            LossEvent::PersonJoined {
                person: 10,
                crew: 1,
                ..
            },
        ),
    ] = events[..]
    else {
        panic!("{events:?}");
    };
    assert_eq!(step, 3 * CYCLE);
    let crew = crew_of(&sim, 1);
    assert_eq!(crew.len(), 3);
    assert_eq!(crew[2].id, 10);
    assert_eq!(crew[2].moments, [Moment::Joined { fall: 4, crew: 1 }]);
    assert_ne!(crew[2].given_name, dead.given_name);
    assert_ne!(crew[2].family_name, dead.family_name);
}

#[test]
fn somebody_who_is_due_waits_until_the_crew_is_up() {
    let mut sim = after_a_death(|_| {});
    // It lies through the third fall too, so two people are missing, and one of them is due.
    let events = losses(run(&mut sim, 2 * CYCLE - SALVAGE_AT));
    assert!(
        matches!(events[..], [(_, LossEvent::PersonDied { .. })]),
        "{events:?}"
    );
    let events = give(&mut sim, Order::TreatCrew { crew: 1 });
    let joined = events.iter().filter(|event| {
        matches!(
            event,
            EventKind::Loss(LossEvent::PersonJoined { crew: 1, .. })
        )
    });
    assert_eq!(joined.count(), 1, "{events:?}");
    assert_eq!(crew_of(&sim, 1).len(), 2);
    // The other place is filled one fall later.
    run(&mut sim, CYCLE);
    assert_eq!(crew_of(&sim, 1).len(), 3);
}

#[test]
fn two_crews_that_lose_somebody_share_a_memorial() {
    let mut sim = lying(|_| {});
    let pad = sim.snapshot().pad;
    give(&mut sim, move_crew(2, pad.x + 1000, pad.y));
    let events = run(&mut sim, CYCLE + SALVAGE_AT);
    let crews: Vec<u32> = deaths(events).into_iter().map(|(_, crew)| crew).collect();
    assert_eq!(crews, [1, 2]);
    let memorials = sim.snapshot().memorials.unwrap();
    assert_eq!(memorials.len(), 1);
    assert_eq!(memorials[0].people.len(), 2);
}

#[test]
fn loss_needs_people_and_buildings_and_shows_nothing_while_it_is_off() {
    let mut rules = rules();
    rules.loss = loss();
    let refused = |rules: &Rules| Sim::new(1, rules.clone(), Region::flat()).err().unwrap();
    assert!(refused(&rules).contains("people.json must be on too"));
    rules.people = people();
    assert!(refused(&rules).contains("buildings.json must be on too"));

    let mut sim = sim(1);
    let order = LossOrder::BuildMemorial {
        crew: 1,
        memorial: 1,
    };
    let reason = RefusedReason::NotUnderstood;
    assert_eq!(
        give(&mut sim, Order::Loss(order)),
        [EventKind::OrderRefused { reason }]
    );
    let snapshot = serde_json::to_string(&sim.snapshot()).unwrap();
    assert!(!snapshot.contains("in_danger") && !snapshot.contains("memorials"));
    assert!(!sim.save("test", slagfall_sim::Land::Flat).contains("loss"));
}
