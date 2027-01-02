//! Checks that a run can be both won and lost, with automatic players, and that the balance
//! report on them works.

mod fall_loop;
mod players;
mod shipped;

use fall_loop::{content, fall_loop_rules};
use players::defend::Defend;
use players::report::{Setup, report};
use players::{Fight, Move, Plan, Run, play};
use shipped::{shipped_content, shipped_rules};
use slagfall_planet::Region;
use slagfall_sim::{FetchingRules, Rules};

const SEEDS: u64 = 100;

fn survivors(plan: Plan) -> usize {
    survivors_of(&fall_loop_rules(), plan)
}

fn survivors_of(rules: &Rules, plan: Plan) -> usize {
    let runs: Vec<Run> = (0..SEEDS)
        .map(|seed| play(plan, seed, rules, Region::flat()))
        .collect();
    let survived = runs.iter().filter(|run| run.survived).count();
    let mean = |value: fn(&Run) -> u32| runs.iter().map(value).sum::<u32>() / runs.len() as u32;
    println!(
        "survived {survived}, on average: pad {}, rare metal {}, shields {}, crews down {}",
        mean(|run| run.pad_health),
        mean(|run| run.haul),
        mean(|run| run.shields as u32),
        mean(Run::downs),
    );
    assert!(runs.iter().all(|run| !run.stuck));
    survived
}

#[test]
fn a_player_who_does_nothing_usually_loses() {
    assert!(survivors(Plan::ABSENT) < 30);
}

#[test]
fn a_careful_player_usually_survives() {
    assert!(survivors(Plan::CAREFUL) > 70);
}

#[test]
fn a_watchful_player_usually_survives() {
    assert!(survivors(Plan::WATCHFUL) > 70);
}

#[test]
fn a_bold_player_who_repairs_usually_survives() {
    assert!(survivors(Plan::BOLD) > 70);
}

/// With every feature of the build on. The players do not use guns, walls or the beacon yet. The
/// bold one does well because its crews stay outside and fight.
#[test]
fn the_game_as_it_ships_can_be_won_and_lost() {
    let rules = shipped_rules();
    assert!(survivors_of(&rules, Plan::ABSENT) < 30);
    assert!(survivors_of(&rules, Plan::BOLD) > 70);
}

/// Blasts beside a shield wear it down, so a run needs repairs.
#[test]
fn a_player_who_never_repairs_usually_loses() {
    assert!(survivors(Plan::GREEDY) < 30);
}

/// The report asks what each choice is worth, so something must make that choice.
#[test]
fn a_player_who_does_everything_makes_every_choice() {
    let mut rules = fall_loop_rules();
    rules.fetching = Some(FetchingRules {
        fetched_treatment_cost: 20,
        carry_speed_percent: 50,
    });
    let on = |name: &str| match name {
        "hiring" => content(name).replacen("\"on\": false", "\"on\": true", 1),
        _ => content(name),
    };
    rules.hiring = Rules::from_files(on).unwrap().hiring;
    let total = |plan: Plan| {
        let runs = (0..SEEDS).map(|seed| play(plan, seed, &rules, Region::flat()));
        runs.fold([0; 5], |sum, run| {
            [
                sum[0] + run.treated,
                sum[1] + run.built,
                sum[2] + run.moved,
                sum[3] + run.fetched,
                sum[4] + run.hired,
            ]
        })
    };
    let all = Plan::EVERYTHING;
    assert!(
        total(all).iter().all(|&count| count > 0),
        "{:?}",
        total(all)
    );
    let (treats, builds, moves, fetches) = (false, false, Move::Never, false);
    assert_eq!(total(Plan { treats, ..all })[0], 0);
    assert_eq!(total(Plan { builds, ..all })[1], 0);
    assert_eq!(total(Plan { moves, ..all })[2], 0);
    assert_eq!(total(Plan { fetches, ..all })[3], 0);
    assert_eq!(total(Plan { hires: 0, ..all })[4], 0);
}

#[test]
fn players_upgrade_once_that_is_on() {
    let changed = setup(&["upgrades.on=true"]).unwrap().changed.unwrap();
    let play = |plan| play(plan, 1, &changed, Region::flat()).upgraded;
    assert!(play(Plan::EVERYTHING) > 0);
    assert_eq!(play(Plan::ABSENT), 0);
}

/// Both have the id 0, and a player without rigs has no use for a part for them.
#[test]
fn parts_for_rigs_are_not_counted_as_magnets() {
    let mut rules = shipped_rules();
    for part in &mut rules.upgrades.as_mut().unwrap().parts {
        part.on = true;
    }
    let bought = |plan: Plan| {
        let runs = (0..4).map(|seed| play(plan, seed, &rules, Region::flat()));
        runs.fold((0, 0), |(parts, magnets), run| {
            (parts + run.fighter_parts, magnets + run.magnets)
        })
    };
    let (parts, magnets) = bought(Plan::CAREFUL);
    assert!(parts > 0 && magnets == 0, "{parts}, {magnets}");
    let without = Plan {
        fighters: 0,
        ..Plan::CAREFUL
    };
    assert_eq!(bought(without), (0, 0));
}

/// On more maps than the other tests, because one hundred of them give anything from 32 to 61
/// percent of the damage. Two thousand give 45.
#[test]
fn moving_a_shield_away_from_slag_saves_the_pad() {
    let rules = fall_loop_rules();
    let pad_damage = |plan: Plan| -> u32 {
        (0..5 * SEEDS)
            .flat_map(|seed| play(plan, seed, &rules, Region::flat()).harm)
            .map(|harm| harm.pad_damage)
            .sum()
    };
    let (still, moved) = (pad_damage(Plan::CAREFUL), pad_damage(Plan::GUARDING));
    assert!(moved < still / 2, "{moved} against {still}");
}

/// Calm waits for a wave, so a player might keep an enemy alive to gather in peace.
#[test]
fn leaving_an_enemy_alive_gains_next_to_nothing() {
    let on = |name: &str| match name {
        "waves" => content(name).replacen("\"on\": false", "\"on\": true", 1),
        _ => content(name),
    };
    let mut rules = fall_loop_rules();
    rules.waves = Rules::from_files(on).unwrap().waves;
    // Stands in for the guns that the player will have, so that some runs last to the end.
    rules.waves.as_mut().unwrap().crew_hits_for_per_second = 16;
    let total = |plan: Plan| {
        let runs = (0..8 * SEEDS).map(|seed| play(plan, seed, &rules, Region::flat()));
        // As in the report, a haul counts only in a run that survives.
        let survived = runs.filter(|run| run.survived);
        survived.fold((0, 0), |(survived, haul), run| {
            (survived + 1, haul + run.haul)
        })
    };
    for plan in [Plan::CAREFUL, Plan::SIZE_ONLY, Plan::BOLD] {
        let lingers = Plan {
            fights: Fight::LeaveOne,
            ..plan
        };
        let (all, one_left) = (total(plan), total(lingers));
        // The design allows this much more metal, because it is not worth a player's while, and never
        // more runs that survive. Above it, waiting needs a price: do not raise the number. On
        // 3,200 maps a careful player gains less than 1% here, and nobody gains more than 1% with
        // all the rules of the Falls build.
        assert!(
            one_left.0 <= all.0 && one_left.1 * 100 <= all.1 * 103,
            "{plan:?}: {one_left:?} against {all:?}"
        );
    }
}

/// Two guns, or a gun and a wall, must save at least half the runs that crews who fight alone lose.
#[test]
fn guns_and_walls_save_the_pad_from_enemies() {
    let on = [
        "waves.on=true",
        "buildings.on=true",
        "guns.on=true",
        "walls.on=true",
        // Weak crews and no guard rigs, so that the defences do the work.
        "fighters.on=false",
        "waves.crew_hits_for_per_second=10",
    ];
    let rules = setup(&on).unwrap().changed.unwrap();
    let lost = |guns, walls| -> (usize, u32) {
        let plan = Plan {
            defends: Defend {
                guns,
                walls,
                ..Defend::NOTHING
            },
            ..Plan::SIZE_ONLY
        };
        let runs: Vec<Run> = (0..SEEDS)
            .map(|seed| play(plan, seed, &rules, Region::flat()))
            .collect();
        // On a few maps repairs take the metal before there is enough for a gun.
        let as_planned = |run: &&Run| (run.guns > 0, run.walls > 0) == (guns > 0, walls);
        assert!(runs.iter().filter(as_planned).count() > 95);
        let damage = runs.iter().map(|run| run.pad_lost_to_enemies).sum();
        (runs.iter().filter(|run| !run.survived).count(), damage)
    };
    let alone = lost(0, false);
    for (guns, walls) in [(2, false), (1, true)] {
        let with = lost(guns, walls);
        assert!(with.0 * 2 <= alone.0, "{with:?} against {alone:?}");
        // A looser limit, because a run that is lost early adds no more damage.
        assert!(with.1 * 100 <= alone.1 * 60, "{with:?} against {alone:?}");
    }
}

/// Players who need a feature stay out of the report while it is off.
#[test]
fn a_balance_report_has_the_routine_once_its_defences_are_on() {
    let plain = "| One wall, a beacon beside it, every fall | ";
    let with_gun = "| The same with a gun | ";
    // Each player's first row in the report: does it play, and does it play with changed rules?
    let played = |words: &[&str]| report(&setup(&[&["seeds=2"], words].concat()).unwrap());
    let plays = |text: &str, player: &str| {
        let row = text.lines().find_map(|line| line.strip_prefix(player));
        row.map(|row| {
            let cell = row.split('|').next().unwrap();
            let (before, after) = cell.split_once('→').unwrap_or((cell, cell));
            (before.trim() != "–", after.trim() != "–")
        })
    };
    let text = played(&["guns.on=false"]);
    assert_eq!(plays(&text, plain), Some((true, true)));
    assert_eq!(plays(&text, with_gun), Some((true, false)));
    let text = played(&["walls.on=false"]);
    assert_eq!(plays(&text, plain), Some((true, false)));
    let with_magnet = "| The same with those and the magnet beacon | ";
    let text = played(&["upgrades.on=false"]);
    assert_eq!(plays(&text, with_magnet), Some((true, false)));
    let buying = "| Buying the magnet beacon | The same with those and the magnet beacon | ";
    assert!(plays(&text, buying).is_some());
}

fn setup(words: &[&str]) -> Result<Setup, String> {
    Setup::read(words.iter().map(|&word| word.to_owned()))
}

#[test]
fn a_balance_report_can_be_repeated() {
    let setup = setup(&["seeds=3", "from=40"]).unwrap();
    let text = report(&setup);
    assert_eq!(text, report(&setup));
    assert!(text.contains("seeds 40 to 42"), "{text}");
    // One player may shelter badly, so more than one has to say what sheltering is worth.
    assert!(text.matches("| Sheltering |").count() > 1, "{text}");
    assert!(!text.contains('→'), "nothing was changed:\n{text}");
}

#[test]
fn a_balance_report_compares_changed_numbers() {
    let words = [
        "seeds=3",
        "land=generated",
        "pad.damage_per_size=0",
        // Guard rigs need waves.
        "fighters.on=false",
        "waves.on=false",
        "guns.on=false",
    ];
    let setup = setup(&words).unwrap();
    assert_eq!(setup.changed.as_ref().unwrap().pad.damage_per_size, 0);
    let text = report(&setup);
    // With a pad that nothing harms, even a player who does nothing survives.
    let row = text.lines().find(|line| line.starts_with("| Does nothing"));
    assert!(row.unwrap().contains("→ 100%"), "{text}");
}

/// Such as the powder for guns, which has a switch and numbers of its own.
#[test]
fn a_balance_report_changes_numbers_inside_another() {
    let words = [
        "chains.on=true",
        "guns.powder.on=true",
        "guns.powder.damage_percent=300",
    ];
    let changed = setup(&words).unwrap().changed.unwrap();
    let powder = changed.guns.unwrap().powder.unwrap();
    assert_eq!((powder.goods_each, powder.damage_percent), (5, 300));
}

/// The shipped rules leave out a feature that the changed ones have.
#[test]
fn a_balance_report_judges_a_choice_that_only_the_changed_rules_offer() {
    let fetching = |words: &[&str]| {
        let text = report(&setup(words).unwrap());
        text.matches("| Fetching a crew |").count()
    };
    assert_eq!(fetching(&["seeds=2"]), 0);
    assert!(fetching(&["seeds=2", "fetching.on=true"]) > 0);
}

#[test]
fn a_balance_report_reads_rules_from_a_folder() {
    let folder = format!("{}/changed_rules", env!("CARGO_TARGET_TMPDIR"));
    std::fs::create_dir_all(&folder).unwrap();
    for name in Rules::FILES {
        let text =
            shipped_content(name).replace("\"warning_seconds\": 30", "\"warning_seconds\": 90");
        std::fs::write(format!("{folder}/{name}.json"), text).unwrap();
    }
    // The order does not matter: single numbers are changed on top of the folder.
    let words = ["pad.health=70", &format!("rules={folder}")];
    let changed = setup(&words).unwrap().changed.unwrap();
    assert_eq!(
        (changed.phases.warning_seconds, changed.pad.health),
        (90, 70)
    );
}

#[test]
fn a_balance_report_refuses_what_it_cannot_use() {
    for (word, why) in [
        ("seeds=1", "seeds"),
        ("from=-1", "from"),
        ("land=lava", "land"),
        ("rules=no/such/folder", "no/such/folder/phases.json"),
        ("calm_seconds=100", "phases"),
        ("weather.rain=1", "weather"),
        ("phases.calm=100", "calm"),
        ("phases.calm_seconds=soon", "soon"),
        ("phases.calm_seconds=\"soon\"", "sequence"),
        ("pad.health=0", "pad health"),
        ("pad.health.most=5", "health"),
        ("chains.on=false", "chains"),
        ("faster", "faster"),
    ] {
        let error = setup(&[word]).err().expect(word);
        assert!(error.contains(why), "{word}: {error}");
    }
}
