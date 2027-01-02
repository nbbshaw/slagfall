//! The balance report: what happens when each automatic player plays the same seeds.

use std::fmt::Write;

use serde_json::{Map, Value};
use slagfall_planet::{Region, RegionPos};
use slagfall_sim::{Changes, Rules};

use super::{Calm, Causes, Fight, Move, Plan, Run, Shelter, play};
use crate::shipped::{shipped_content, shipped_rules};

const PLAYERS: [(Plan, &str); 19] = [
    (Plan::ABSENT, "Does nothing"),
    (Plan::CAREFUL, "Always shelters"),
    (Plan::WATCHFUL, "Shelters when in reach"),
    (Plan::SELECTIVE, "Shelters when larger slag is in reach"),
    (Plan::SIZE_ONLY, "Shelters while larger slag is coming"),
    (Plan::BOLD, "Never shelters"),
    (Plan::GREEDY, "Never shelters or repairs"),
    (Plan::GUARDING, "Always shelters, moves its shield"),
    (Plan::CATCHING, "Size only, best shield spot"),
    (Plan::CATCHING_ALONE, "Best shield spot, builds none"),
    (Plan::CATCHING_ALL, "Size only, best spot for all shields"),
    (Plan::EVERYTHING, "Makes every choice"),
    (
        Plan::KIND_READER,
        "Best spot for all shields, hides from all of a shower",
    ),
    (Plan::ROUTINE, "One wall, a beacon beside it, every fall"),
    (Plan::ROUTINE_WITH_GUN, "The same with a gun"),
    (
        Plan::ROUTINE_WITH_SHIELDS,
        "The same with a gun and more shields",
    ),
    (Plan::LEAVING, "Leaves zones that show exactly"),
    (Plan::RELYING, "Works on there until the drill"),
    (
        Plan::ROUTINE_WITH_MAGNET,
        "The same with those and the magnet beacon",
    ),
];

fn sells(rules: &Rules, what: fn(&Changes) -> bool) -> bool {
    let mut parts = rules.upgrades.iter().flat_map(|all| &all.parts);
    parts.any(|part| part.on && what(&part.changes))
}

/// Whether these rules have what makes this player different. Otherwise it would do the same as
/// another player, and neither could ever be best alone.
fn plays(rules: &Rules, plan: Plan) -> bool {
    let is_magnet =
        |part: &Changes| matches!(part, Changes::Beacon { bought_at, .. } if bought_at.is_none());
    if plan.magnet && !sells(rules, is_magnet) {
        return false;
    }
    if plan.defends.routine {
        let has_all = rules.waves.is_some() && rules.walls.is_some() && rules.beacon.is_some();
        return has_all && (plan.defends.guns == 0 || rules.guns.is_some());
    }
    let rough = rules.falls.rough.is_some();
    let drill = rules.trainings.as_ref();
    let drill = drill.is_some_and(|all| all.evacuation_drill.is_some());
    match plan {
        Plan::KIND_READER => rules.shapes.is_some(),
        Plan::LEAVING => rough,
        Plan::RELYING => rough && drill,
        _ => true,
    }
}

/// Players who look at where slag will land before they shelter.
const READERS: [Plan; 2] = [Plan::WATCHFUL, Plan::SELECTIVE];

/// Players who do well in different ways. Each choice is judged by every one of them that makes
/// it, because a single player may make it badly.
const JUDGES: [Plan; 6] = [
    Plan::CAREFUL,
    Plan::WATCHFUL,
    Plan::SIZE_ONLY,
    Plan::GUARDING,
    Plan::CATCHING,
    Plan::EVERYTHING,
];

/// Left out while the rules have it switched off.
const FETCHING: &str = "Fetching a crew";
const HIRING: &str = "Hiring a crew";

/// Each choice, how often a run made it if that is counted, and how to give it up.
type Choice = (&'static str, Option<fn(&Run) -> u32>, fn(&mut Plan));
const MAGNET: &str = "Buying the magnet beacon";
const UPGRADING: &str = "Upgrading crews and shields";
const CHOICES: [Choice; 20] = [
    ("Paying to treat a crew", Some(|run| run.treated), |plan| {
        plan.treats = false
    }),
    ("Building another shield", Some(|run| run.built), |plan| {
        plan.builds = false
    }),
    ("Moving a shield", Some(|run| run.moved), |plan| {
        plan.moves = Move::Never
    }),
    (POWERING, Some(|run| run.generators), |plan| {
        plan.powers = false
    }),
    (UPGRADING, Some(|run| run.upgraded), |plan| {
        plan.upgrades = &[]
    }),
    (MAGNET, Some(|run| run.magnets), |plan| plan.magnet = false),
    (FETCHING, Some(|run| run.fetched), |plan| {
        plan.fetches = false
    }),
    (HIRING, Some(|run| run.hired), |plan| plan.hires = 0),
    ("Repairing", None, |plan| plan.repairs = false),
    ("Sheltering", None, |plan| plan.shelter = Shelter::Never),
    (IN_WEATHER, None, |plan| plan.minds_weather = false),
    (AGAINST_WAVES, None, |plan| plan.fights = Fight::Never),
    (TO_THE_LAST, None, |plan| plan.fights = Fight::LeaveOne),
    (GUNS, Some(|run| run.guns), |plan| plan.defends.guns = 0),
    (WALLS, Some(|run| run.walls), |plan| {
        plan.defends.walls = false
    }),
    (FIGHTERS, Some(|run| run.fighters + run.rams), |plan| {
        plan.fighters = 0
    }),
    (RAMS, Some(|run| run.rams), |plan| plan.rams = 0),
    (GUN_PARTS, Some(|run| run.gun_parts), |plan| {
        plan.gun_parts = &[]
    }),
    (FIGHTER_PARTS, Some(|run| run.fighter_parts), |plan| {
        plan.fighter_parts = &[]
    }),
    (TRAINING, Some(|run| run.trainings), |plan| {
        plan.trains = false
    }),
];

const POWERING: &str = "Building generators";

/// There is nothing to judge about this one while weather is switched off.
const IN_WEATHER: &str = "Coming in from bad weather";

/// The same for these while waves are switched off.
const AGAINST_WAVES: &str = "Fighting enemies";
/// Without it, calm waits for the enemy that is left, and crews gather in that time.
const TO_THE_LAST: &str = "Wrecking the last enemy of a wave";
const GUNS: &str = "Putting up guns";
/// The players raise walls only where enemies come.
const WALLS: &str = "Raising walls against enemies";
/// Also using the free one. Without it, that one stands at the pad.
const FIGHTERS: &str = "Buying and sending fighters";
const GUN_PARTS: &str = "Fitting parts to guns";
const FIGHTER_PARTS: &str = "Fitting parts to fighters";
const TRAINING: &str = "Training the governor";

/// Without it, the player buys a fighter with a gun for the same place.
const RAMS: &str = "Buying a ram instead of a gun";

/// A choice that the rules switch off says nothing about the players.
fn offers(rules: &Rules, choice: &str) -> bool {
    match choice {
        POWERING => rules.power.is_some(),
        UPGRADING => rules.upgrades.is_some(),
        MAGNET => plays(rules, Plan::ROUTINE_WITH_MAGNET),
        FETCHING => rules.fetching.is_some(),
        HIRING => rules.hiring.is_some(),
        IN_WEATHER => rules.weather.is_some(),
        AGAINST_WAVES | TO_THE_LAST => rules.waves.is_some(),
        GUNS => rules.guns.is_some(),
        WALLS => rules.waves.is_some() && rules.walls.is_some(),
        FIGHTERS => rules.fighters.is_some(),
        RAMS => rules.rams.is_some(),
        GUN_PARTS => {
            rules.guns.is_some() && sells(rules, |part| matches!(part, Changes::Gun { .. }))
        }
        FIGHTER_PARTS => {
            rules.fighters.is_some() && sells(rules, |part| matches!(part, Changes::Fighter { .. }))
        }
        TRAINING => rules.trainings.is_some(),
        _ => true,
    }
}

/// The player who makes only the choices that are offered. While a feature is off, one who never
/// uses it plays the very same runs, so they are played once.
fn as_offered(offered: &[bool; CHOICES.len()], mut plan: Plan) -> Plan {
    for ((.., give_up), offered) in CHOICES.iter().zip(offered) {
        if !offered {
            give_up(&mut plan);
        }
    }
    plan
}

/// The judges who make a choice, each with the same player who never does. None of them uses a
/// beacon, so one of the others judges the magnet, and only that.
fn judges(give_up: fn(&mut Plan)) -> impl Iterator<Item = (Plan, Plan)> {
    let all = JUDGES.into_iter().chain([Plan::ROUTINE_WITH_MAGNET]);
    let pairs = all.map(move |plan| {
        let mut without = plan;
        give_up(&mut without);
        (plan, without)
    });
    pairs.filter(|(plan, without)| plan != without && (!plan.magnet || !without.magnet))
}

/// Seeds that matter by themselves, played whatever the others are.
const NAMED_SEEDS: [(u64, &str); 2] = [
    (1, "Seed 1, which testers play"),
    (4191, "Seed 4191, proposed as a new player's first map"),
];

/// The most runs, in percent, that a player who does nothing may survive.
const MOST_ABSENT_SURVIVALS: f64 = 30.0;

/// A plan counts as always best if it is best alone on more seeds than this, in percent.
const MOST_OFTEN_BEST: f64 = 70.0;

/// It also does if it hauls this much more than the next plan on average, in percent.
const MOST_AHEAD: f64 = 10.0;

const HELP: &str = "Give any of these, in any order:
  seeds=300               how many seeds to play, from 2 to 100000
  from=0                  the first seed. Check a change on seeds that did not help choose it
  land=flat               flat or generated
  rules=some/folder       rules to compare with the shipped ones: a changed copy of game/data/
  phases.warning_seconds=60 a number from game/data/ to change, as file.name=value";

/// What to play.
pub struct Setup {
    pub seeds: u64,
    pub from: u64,
    pub generated_land: bool,
    /// The changes as they were typed, for the report.
    pub changes: Vec<String>,
    /// The shipped rules with the changes made, if there are any.
    pub changed: Option<Rules>,
}

impl Setup {
    pub fn read(words: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut setup = Self {
            seeds: 300,
            from: 0,
            generated_land: false,
            changes: Vec::new(),
            changed: None,
        };
        let words: Vec<String> = words.collect();
        // First, because the other changes are made to these files.
        let mut folders = words.iter().filter_map(|word| word.strip_prefix("rules="));
        let folder = folders.next();
        if folders.next().is_some() {
            return Err(format!("Only one folder of rules.\n{HELP}"));
        }
        let mut files = Map::new();
        for name in Rules::FILES {
            let text = match folder {
                Some(folder) => {
                    let path = format!("{folder}/{name}.json");
                    std::fs::read_to_string(&path).map_err(|why| format!("{path}: {why}"))?
                }
                None => shipped_content(name),
            };
            let file = serde_json::from_str(&text).map_err(|why| format!("{name}.json: {why}"))?;
            files.insert(name.to_owned(), file);
        }
        for word in words {
            let Some((name, value)) = word.split_once('=') else {
                return Err(format!("{word} has no value.\n{HELP}"));
            };
            match (name, value) {
                ("seeds", _) => {
                    let seeds = value.parse().ok();
                    let seeds = seeds.filter(|seeds| (2..=100_000).contains(seeds));
                    setup.seeds = seeds.ok_or_else(|| format!("{value} seeds?\n{HELP}"))?;
                }
                ("from", _) => {
                    let from = value.parse().ok();
                    let from = from.filter(|from| (0..=1_000_000_000).contains(from));
                    setup.from = from.ok_or_else(|| format!("Start from {value}?\n{HELP}"))?;
                }
                ("rules", _) => setup.changes.push(word),
                ("land", "flat") => setup.generated_land = false,
                ("land", "generated") => setup.generated_land = true,
                ("land", _) => return Err(format!("{value} land?\n{HELP}")),
                _ => {
                    change(&mut files, name, value)?;
                    setup.changes.push(word);
                }
            }
        }
        if !setup.changes.is_empty() {
            setup.changed = Some(Rules::from_files(|name| files[name].to_string())?);
        }
        Ok(setup)
    }

    pub fn land(&self, seed: u64) -> Region {
        if self.generated_land {
            Region::generate(seed, RegionPos { x: 0, y: 0 })
        } else {
            Region::flat()
        }
    }
}

/// Changes one number, or adds one that its file leaves out. Reading the rules refuses a name that
/// they do not have, so a typing mistake is noticed. A file that is switched off is not read, so
/// there the number must exist. `guns.powder.on=true` changes one inside another.
fn change(files: &mut Map<String, Value>, name: &str, value: &str) -> Result<(), String> {
    let known = || Rules::FILES.join(", ");
    let (file, key) = name
        .split_once('.')
        .ok_or_else(|| format!("Put the file before {name}, one of: {}", known()))?;
    let content = files
        .get_mut(file)
        .ok_or_else(|| format!("There is no file {file}, only: {}", known()))?;
    let first = key.split('.').next().unwrap_or(key);
    if content.get(first).is_none() && content.get("on") == Some(&Value::Bool(false)) {
        return Err(format!(
            "There is no {key} in {file}.json, which is switched off"
        ));
    }
    let value = serde_json::from_str(value).map_err(|why| format!("{name}={value}: {why}"))?;
    let Some((outer, inner)) = key.split_once('.') else {
        content[key] = value;
        return Ok(());
    };
    content
        .get_mut(outer)
        .and_then(Value::as_object_mut)
        .ok_or_else(|| format!("{outer} in {file}.json holds no numbers of its own"))?
        .insert(inner.into(), value);
    Ok(())
}

/// Runs of the same seeds in the same order, for each player.
struct Played {
    /// In the order of `PLAYERS`. Empty for one that does not play with these rules.
    players: Vec<Vec<Run>>,
    /// The plans that only judging the choices needs.
    others: Vec<(Plan, Vec<Run>)>,
    /// In the order of `NAMED_SEEDS`, and then of `PLAYERS`.
    named: Vec<Vec<Option<Run>>>,
    /// Whether the rules offered each of `CHOICES`.
    offered: [bool; CHOICES.len()],
}

impl Played {
    fn new(setup: &Setup, rules: &Rules) -> Self {
        let playing = PLAYERS.map(|(plan, _)| plays(rules, plan).then_some(plan));
        let mut players = vec![Vec::new(); PLAYERS.len()];
        let mut others: Vec<(Plan, Vec<Run>)> = Vec::new();
        let offered = CHOICES.map(|(choice, ..)| offers(rules, choice));
        for (_, plan) in CHOICES.iter().flat_map(|(.., give_up)| judges(*give_up)) {
            let plan = as_offered(&offered, plan);
            let mut known = playing.iter().flatten();
            let known = known.any(|one| as_offered(&offered, *one) == plan)
                || others.iter().any(|(one, _)| *one == plan);
            if !known {
                others.push((plan, Vec::new()));
            }
        }
        for seed in setup.from..setup.from + setup.seeds {
            let land = setup.land(seed);
            for (plan, runs) in playing.iter().zip(&mut players) {
                runs.extend(plan.map(|plan| play(plan, seed, rules, land.clone())));
            }
            for (plan, runs) in &mut others {
                runs.push(play(*plan, seed, rules, land.clone()));
            }
        }
        let named = NAMED_SEEDS.map(|(seed, _)| {
            let one = |plan| play(plan, seed, rules, setup.land(seed));
            playing.iter().map(|plan| plan.map(one)).collect()
        });
        Self {
            players,
            others,
            named: named.into(),
            offered,
        }
    }

    fn offers(&self, choice: &str) -> bool {
        let found = CHOICES.iter().position(|(name, ..)| *name == choice);
        self.offered[found.expect("the choice is in CHOICES")]
    }

    fn of(&self, plan: Plan) -> &[Run] {
        let plan = as_offered(&self.offered, plan);
        if let Some((_, runs)) = self.others.iter().find(|(one, _)| *one == plan) {
            return runs;
        }
        let mut played = PLAYERS.iter().zip(&self.players);
        let found = played
            .find(|((one, _), runs)| !runs.is_empty() && as_offered(&self.offered, *one) == plan);
        found.expect("the plan was played").1
    }
}

fn index_of(plan: Plan) -> usize {
    let found = PLAYERS.iter().position(|(one, _)| *one == plan);
    found.expect("the plan is in PLAYERS")
}

/// The whole report, as Markdown.
pub fn report(setup: &Setup) -> String {
    let shipped = shipped_rules();
    let falls = Rules::most_falls;
    let most_falls = falls(&shipped).max(setup.changed.as_ref().map_or(0, falls));
    let mut sets = vec![Played::new(setup, &shipped)];
    sets.extend(setup.changed.iter().map(|rules| Played::new(setup, rules)));

    let mut text = String::from("# Balance report\n\n");
    let land = if setup.generated_land {
        "generated"
    } else {
        "flat"
    };
    let (first, next) = (setup.from, setup.from + setup.seeds);
    line(
        &mut text,
        &format!(
            "Each automatic player played seeds {first} to {} on {land} land. They play simply and never learn, so this shows where the numbers lean, not whether the game is fun.",
            next - 1
        ),
    );
    if !setup.changes.is_empty() {
        let changes = setup.changes.join("`, `");
        line(
            &mut text,
            &format!(
                "Where two values stand as `before → after`, the first is with the shipped numbers and the second with `{changes}`. If these seeds helped you choose the change, check it on others by adding `from={next}`."
            ),
        );
    }

    text += "## Questions\n\n";
    line(
        &mut text,
        "± is the margin around an average: the true average over all seeds lies within it about 19 times in 20. Another set of seeds has a margin of its own, so two reports can differ by more.",
    );
    questions(&mut text, &sets);

    text += "## Results\n\n";
    line(
        &mut text,
        "Averages for one run. Haul is the rare metal gathered, less what treating crews cost. Score is the rare metal left at the end, as the game shows it. A run that survives beats one that does not, and haul decides between runs that both survive. Best alone is the share of seeds on which a player beat all the others, and tied is the share on which it shared first place.",
    );
    let mut played = setup.changed.iter().chain([&shipped]);
    let deadly = played.any(|rules| rules.loss.is_some());
    let best: Vec<Vec<Best>> = sets.iter().map(often_best).collect();
    table(
        &mut text,
        &[
            "Survived",
            "Best alone",
            "Tied",
            "Haul",
            "Score",
            "Pad health",
            "Shields",
            "Crews down",
            // Only while loss is on.
            "Deaths",
        ][..if deadly { 9 } else { 8 }],
        &sets,
        |set, player, runs| {
            vec![
                percent(share(runs, survived)),
                percent(best[set][player].alone),
                percent(best[set][player].tied),
                whole(mean(runs, haul)),
                whole(mean(runs, score)),
                whole(mean(runs, |run| f64::from(run.pad_health))),
                tenth(mean(runs, |run| run.shields as f64)),
                tenth(mean(runs, |run| f64::from(run.downs()))),
                hundredth(mean(runs, |run| f64::from(run.deaths))),
            ]
        },
    );

    choices(&mut text, &sets);
    named_seeds(&mut text, &sets);

    text += "## Time with nothing to do\n\n";
    line(
        &mut text,
        "The share of calm in which standing crews did no work, because there was none left or because the player gave them none.",
    );
    table(
        &mut text,
        &["First calm", "Later calms"],
        &sets,
        |_, _, runs| {
            let idle = |calm: fn(&Run) -> &Calm| {
                let idle: u32 = runs.iter().map(|run| calm(run).idle).sum();
                let all: u32 = runs.iter().map(|run| calm(run).all).sum();
                if all == 0 {
                    "–".to_owned()
                } else {
                    percent(100.0 * f64::from(idle) / f64::from(all))
                }
            };
            vec![idle(|run| &run.first_calm), idle(|run| &run.later_calms)]
        },
    );

    let names: Vec<String> = (1..=most_falls)
        .map(|fall| format!("Fall {fall}"))
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    text += "## First loss\n\n";
    line(
        &mut text,
        "The share of runs in which each fall was the first to hurt a crew, hit the pad or break a shield.",
    );
    let columns: Vec<&str> = names.iter().copied().chain(["Never"]).collect();
    table(&mut text, &columns, &sets, |_, _, runs| {
        let falls = (0..most_falls as usize).map(Some).chain([None]);
        falls
            .map(|fall| percent(share(runs, |run| first_loss(run) == fall)))
            .collect()
    });
    let mut by_fall = |title: &str, about: &str, cell: fn(&[&Run], usize) -> String| {
        let _ = write!(text, "## {title}\n\n");
        line(&mut text, about);
        table(&mut text, &names, &sets, |_, _, runs| {
            (0..most_falls as usize)
                .map(|fall| {
                    let reached: Vec<&Run> =
                        runs.iter().filter(|run| run.harm.len() > fall).collect();
                    if reached.is_empty() {
                        "–".to_owned()
                    } else {
                        cell(&reached, fall)
                    }
                })
                .collect()
        });
    };
    by_fall(
        "Pads lost in each fall",
        "Of the runs that got as far as that fall.",
        |runs, fall| {
            let lost = |run: &&&Run| !run.survived && run.last_fall as usize == fall + 1;
            percent(100.0 * runs.iter().filter(lost).count() as f64 / runs.len() as f64)
        },
    );
    by_fall(
        "Pad damage in each fall",
        "The average for the runs that got that far.",
        |runs, fall| {
            let total: u32 = runs.iter().map(|run| run.harm[fall].pad_damage).sum();
            tenth(f64::from(total) / runs.len() as f64)
        },
    );
    by_fall(
        "Crews down in each fall",
        "The average for the runs that got that far.",
        |runs, fall| {
            let total: u32 = runs.iter().map(|run| run.harm[fall].downs).sum();
            hundredth(f64::from(total) / runs.len() as f64)
        },
    );

    let mut causes = |title: &str, hits: fn(&Run) -> &Causes| {
        let _ = write!(text, "## {title}\n\n");
        line(&mut text, "Hits in one run, by why no shield stopped them.");
        let names = [
            "No shield there",
            "Broken earlier",
            "Setting up",
            "Broke through",
        ];
        table(&mut text, &names, &sets, |_, _, runs| {
            let kinds: [fn(&Causes) -> u32; 4] = [
                |hits| hits.no_shield,
                |hits| hits.broken,
                |hits| hits.setting_up,
                |hits| hits.failed,
            ];
            kinds
                .iter()
                .map(|kind| hundredth(mean(runs, |run| f64::from(kind(hits(run))))))
                .collect()
        });
    };
    causes("Why the pad was hit", |run| &run.pad_hits);
    causes("Why crews were hit", |run| &run.crew_hits);
    text += "## Rules\n\n";
    line(
        &mut text,
        "The numbers behind this report. Compare it only with one that has the same seeds and land.",
    );
    rules_used(&mut text, "Shipped", &shipped);
    if let Some(changed) = &setup.changed {
        rules_used(&mut text, "Changed", changed);
    }
    text.truncate(text.trim_end().len());
    text.push('\n');
    text
}

fn rules_used(text: &mut String, name: &str, rules: &Rules) {
    let rules = serde_json::to_value(rules).expect("rules can be written");
    let _ = write!(text, "{name}:\n\n```\n");
    for file in Rules::FILES {
        // A feature that is switched off has no rules.
        if let Some(rules) = rules.get(file) {
            let _ = writeln!(text, "{file}: {rules}");
        }
    }
    text.push_str("```\n\n");
}

/// The design's own rules, asked of the runs.
fn questions(text: &mut String, sets: &[Played]) {
    let names = ["Shipped numbers", "Changed numbers"];
    for (name, set) in names.iter().zip(sets) {
        if sets.len() > 1 {
            let _ = write!(text, "### {name}\n\n");
        }
        for (question, yes, detail) in ask(set) {
            let answer = if yes { "Yes" } else { "**No**" };
            let _ = writeln!(text, "- {question} {answer}. {detail}");
        }
        text.push('\n');
    }
    let [before, after] = sets else { return };
    text.push_str("### What the change did to the haul\n\n");
    for ((_, name), (before, after)) in PLAYERS
        .iter()
        .zip(before.players.iter().zip(&after.players))
    {
        if before.is_empty() || after.is_empty() {
            continue;
        }
        let gain = Difference::between(before, after, haul);
        let _ = writeln!(text, "- {name}: {}", gain.text());
    }
    text.push('\n');
}

fn ask(set: &Played) -> Vec<(&'static str, bool, String)> {
    let absent = set.of(Plan::ABSENT);
    let lasted = share(absent, survived);
    let unhurt = share(absent, |run| !run.harm[0].any);

    let careful = set.of(Plan::CAREFUL);
    let mut reading_pays = false;
    let mut readings = Vec::new();
    for reader in READERS {
        let gain = Difference::between(careful, set.of(reader), haul);
        let safety = Difference::between(careful, set.of(reader), survival);
        reading_pays |= gain.is_more() && !safety.is_less();
        readings.push(format!(
            "\"{}\" hauls {} against always sheltering, and survives {} against {}.",
            PLAYERS[index_of(reader)].1,
            gain.text(),
            percent(share(set.of(reader), survived)),
            percent(share(careful, survived))
        ));
    }
    if !reading_pays {
        readings.push("These players read the forecast in a simple way, so this may say more about them than about the rules.".to_owned());
    }

    let best = often_best(set);
    let often = highest(best.iter().map(|best| best.alone));
    let hauls: Vec<f64> = set
        .players
        .iter()
        .map(|runs| {
            if runs.is_empty() {
                0.0
            } else {
                mean(runs, haul)
            }
        })
        .collect();
    let richest = highest(hauls.iter().copied());
    let others = hauls.iter().enumerate().filter(|(one, _)| *one != richest);
    let next = others.map(|(_, haul)| *haul).fold(0.0, f64::max);
    let ahead = if next > 0.0 {
        100.0 * (hauls[richest] / next - 1.0)
    } else {
        0.0
    };

    let unused: Vec<String> = CHOICES
        .iter()
        .filter(|(name, _, give_up)| {
            set.offers(name)
                && !judges(*give_up).any(|(with, without)| is_missed(set.of(with), set.of(without)))
        })
        .map(|(name, _, give_up)| {
            let players = match judges(*give_up).count() {
                1 => "the only player who makes it".to_owned(),
                many => format!("any of the {many} players who make it"),
            };
            format!("{} is not missed by {players}.", *name)
        })
        .collect();

    let runs = || {
        let others = set.others.iter().map(|(_, runs)| runs);
        set.players.iter().chain(others).flatten()
    };
    let stuck = runs().filter(|run| run.stuck).count();
    let waited = runs().filter(|run| run.longest_wait > 0).count();
    let longest = runs().map(|run| run.longest_wait).max().unwrap_or(0);
    vec![
        (
            "Does doing nothing usually lose?",
            lasted < MOST_ABSENT_SURVIVALS,
            format!(
                "It survives {} of runs, and the limit is {}. It loses nothing in the first fall on {} of seeds.",
                percent(lasted),
                percent(MOST_ABSENT_SURVIVALS),
                percent(unhurt)
            ),
        ),
        (
            "Does reading the forecast beat hiding from every fall?",
            reading_pays,
            readings.join(" "),
        ),
        (
            "Is every plan sometimes the wrong one?",
            best[often].alone <= MOST_OFTEN_BEST && ahead <= MOST_AHEAD,
            format!(
                "\"{}\" is best alone most often, on {} of seeds, and the limit is {}. \"{}\" has the largest haul on average, {ahead:.1}% more than the next, and the limit is {}.",
                PLAYERS[often].1,
                percent(best[often].alone),
                percent(MOST_OFTEN_BEST),
                PLAYERS[richest].1,
                percent(MOST_AHEAD)
            ),
        ),
        (
            "Does some good player miss each choice when it is taken away?",
            unused.is_empty(),
            if unused.is_empty() {
                "The table of choices has the details.".to_owned()
            } else {
                format!("{} The table of choices has the details.", unused.join(" "))
            },
        ),
        (
            "Does calm always offer a way out?",
            stuck == 0,
            format!(
                "In {stuck} of {} runs there was a calm in which no order could change anything. In {waited} runs there was such a wait in some phase, and the longest was {longest} seconds.",
                runs().count()
            ),
        ),
    ]
}

/// What the choices are worth to a player who makes them all.
fn choices(text: &mut String, sets: &[Played]) {
    text.push_str("## What each choice is worth\n\n");
    line(
        text,
        "What changes for players who do well in different ways when they never make one choice. Haul leaves out what shields and upgrades cost, and score does not. A choice is missed if the haul or survival falls by more than the margin. One that no player misses may not be worth having, but these players may also use it badly.",
    );
    text.push_str("| Choice | Player | Times a run | Haul without it | Score without it | Survives without it | Missed |\n");
    text.push_str("| --- | --- | ---: | ---: | ---: | ---: | --- |\n");
    for (name, times, give_up) in CHOICES {
        if !sets.iter().any(|set| set.offers(name)) {
            continue;
        }
        for (with, without) in judges(give_up) {
            let cell = |value: &dyn Fn(&[Run], &[Run]) -> String| {
                let one = |set: &Played| value(set.of(with), set.of(without));
                sets.iter().map(one).collect::<Vec<_>>().join(" → ")
            };
            let _ = writeln!(
                text,
                "| {name} | {} | {} | {} | {} | {} | {} |",
                PLAYERS[index_of(with)].1,
                cell(&|with, _| match times {
                    Some(times) => tenth(mean(with, |run| f64::from(times(run)))),
                    None => "–".to_owned(),
                }),
                cell(&|with, without| Difference::between(with, without, haul).text()),
                cell(&|with, without| Difference::between(with, without, score).text()),
                cell(&|with, without| format!(
                    "{}, not {}",
                    percent(share(without, survived)),
                    percent(share(with, survived))
                )),
                cell(&|with, without| {
                    let missed = is_missed(with, without);
                    if missed { "yes" } else { "no" }.to_owned()
                }),
            );
        }
    }
    text.push('\n');
}

fn is_missed(with: &[Run], without: &[Run]) -> bool {
    Difference::between(with, without, haul).is_less()
        || Difference::between(with, without, survival).is_less()
}

fn named_seeds(text: &mut String, sets: &[Played]) {
    for (index, (_, title)) in NAMED_SEEDS.iter().enumerate() {
        let _ = write!(text, "## {title}\n\n");
        let columns = ["Result", "Haul", "Score", "Crews down", "First loss"];
        table(text, &columns, sets, |set, player, _| {
            let run = sets[set].named[index][player].as_ref();
            let run = run.expect("only who plays has a row");
            let result = if run.survived {
                "survived".to_owned()
            } else {
                format!("lost in fall {}", run.last_fall)
            };
            vec![
                result,
                run.haul.to_string(),
                run.score.to_string(),
                run.downs().to_string(),
                first_loss(run).map_or("never".to_owned(), |fall| format!("fall {}", fall + 1)),
            ]
        });
    }
}

/// How often a player came first, in percent of the seeds.
#[derive(Clone, Default)]
struct Best {
    alone: f64,
    tied: f64,
}

fn often_best(set: &Played) -> Vec<Best> {
    let seeds = set.players[0].len();
    let one = 100.0 / seeds as f64;
    let mut wins = vec![Best::default(); set.players.len()];
    for seed in 0..seeds {
        // Haul does not tell two lost runs apart.
        let result = |runs: &Vec<Run>| {
            let run = runs.get(seed).filter(|run| run.survived);
            run.map(|run| run.haul)
        };
        let results: Vec<Option<u32>> = set.players.iter().map(result).collect();
        let best = results.iter().max().expect("there are players");
        let first = results.iter().filter(|result| *result == best).count();
        for (result, wins) in results.iter().zip(&mut wins) {
            if result == best && first == 1 {
                wins.alone += one;
            } else if result == best {
                wins.tied += one;
            }
        }
    }
    wins
}

fn highest(values: impl Iterator<Item = f64>) -> usize {
    let highest = values
        .enumerate()
        .max_by(|one, other| one.1.total_cmp(&other.1));
    highest.expect("there are players").0
}

/// How much more of something the second runs have, seed by seed. About 19 times in 20, the
/// true mean over all seeds is within `margin` of this one.
struct Difference {
    mean: f64,
    margin: f64,
}

impl Difference {
    fn between(before: &[Run], after: &[Run], value: fn(&Run) -> f64) -> Self {
        let count = before.len() as f64;
        let pairs = before.iter().zip(after);
        let each = pairs.map(|(before, after)| value(after) - value(before));
        let mean = each.clone().sum::<f64>() / count;
        let spread = each.map(|one| (one - mean).powi(2)).sum::<f64>() / (count - 1.0);
        let margin = 1.96 * (spread / count).sqrt();
        Self { mean, margin }
    }

    fn is_more(&self) -> bool {
        self.mean > self.margin
    }

    fn is_less(&self) -> bool {
        self.mean < -self.margin
    }

    fn text(&self) -> String {
        // Adding zero turns -0 into 0.
        let mean = (self.mean * 10.0).round() / 10.0 + 0.0;
        format!("{mean:+.1} (±{:.1})", self.margin)
    }
}

/// The first fall that cost something, counted from 0.
fn first_loss(run: &Run) -> Option<usize> {
    run.harm.iter().position(|harm| harm.any)
}

fn survived(run: &Run) -> bool {
    run.survived
}

fn survival(run: &Run) -> f64 {
    f64::from(u8::from(run.survived))
}

fn score(run: &Run) -> f64 {
    f64::from(run.score)
}

fn haul(run: &Run) -> f64 {
    f64::from(run.haul)
}

fn mean(runs: &[Run], value: impl Fn(&Run) -> f64) -> f64 {
    runs.iter().map(value).sum::<f64>() / runs.len() as f64
}

fn share(runs: &[Run], is: impl Fn(&Run) -> bool) -> f64 {
    mean(runs, |run| if is(run) { 100.0 } else { 0.0 })
}

fn percent(value: f64) -> String {
    format!("{value:.0}%")
}

fn whole(value: f64) -> String {
    format!("{value:.0}")
}

fn tenth(value: f64) -> String {
    format!("{value:.1}")
}

fn hundredth(value: f64) -> String {
    format!("{value:.2}")
}

fn line(text: &mut String, words: &str) {
    text.push_str(words);
    text.push_str("\n\n");
}

/// One row for each player. `cells` gets which set of rules, which player and the runs.
fn table(
    text: &mut String,
    columns: &[&str],
    sets: &[Played],
    cells: impl Fn(usize, usize, &[Run]) -> Vec<String>,
) {
    let _ = writeln!(text, "| Player | {} |", columns.join(" | "));
    let _ = writeln!(text, "| --- |{}", " ---: |".repeat(columns.len()));
    for (player, (_, name)) in PLAYERS.iter().enumerate() {
        if sets.iter().all(|set| set.players[player].is_empty()) {
            continue;
        }
        let mut row = vec![Vec::new(); columns.len()];
        for (set, played) in sets.iter().enumerate() {
            let runs = &played.players[player];
            let values = if runs.is_empty() {
                vec!["–".to_owned(); columns.len()]
            } else {
                cells(set, player, runs)
            };
            for (cell, value) in row.iter_mut().zip(values) {
                cell.push(value);
            }
        }
        let row: Vec<String> = row.iter().map(|cell| cell.join(" → ")).collect();
        let _ = writeln!(text, "| {name} | {} |", row.join(" | "));
    }
    text.push('\n');
}
