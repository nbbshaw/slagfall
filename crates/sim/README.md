# The simulation

All the rules of Slagfall, with no game engine. [FORMATS.md](FORMATS.md) says what goes in and what comes out.

## Where things are

Each feature has a folder in `src/` with its state and rules in `mod.rs`, and the meaning of its numbers in `rules.rs`. The numbers themselves are in `game/data/`, in a file of the same name, and its tests are in `tests/rules/`.

| Folder or file | What it holds |
| --- | --- |
| `sim.rs` | The whole state, the player's orders, and the order in which features act in a step |
| `clock.rs` | Steps, phases, falls and the end of the run. Its numbers are in `phases.json` |
| `falls/` | The forecast, the kinds of fall, and slag coming down. The numbers of the kinds are in `shapes.json`, and are off for now. Zones that show only roughly at first are in `rough.rs`, with a switch of their own in `falls.json`. Code that tells the player where a zone is asks `known_area` |
| `pad/` | The landing pad |
| `shields/` | Building, moving and breaking shields, and what they cover |
| `crews/` | Walking, sheltering, work, injury and treatment |
| `salvage/` | Metal on the ground, cooling and gathering. What shields leave of slag is in `scrap.rs` |
| `scouting/` | Which ground has been seen, and what stays hidden on the rest. Code that puts something on the map asks `is_seen` before it tells the player |
| `lengths/` | How many falls a map has and how fast they grow. Its rules put the numbers into those of `falls`, `stages` and `questions` as a run starts, so read them there and never in `lengths.json`. |
| `stages/` | Scout, clear, secure and settle, and the proving fall that ends a region |
| `buildings/` | Buildings on the grid. A kind that only stands there is just an entry in `buildings.json`. One that does something adds an optional field for that to `BuildingKind` |
| `machines/` | Sites with machines left from before, and what crews and slag do to them. What breaks a site does not ask what kind it is |
| `people/` | The named people in each crew, and what they remember. Their words are in `game/text/people.csv`, and `people.json` says how long each list is |
| `paths/` | Which steps the land allows, and the shortest way over it. Belts use it, and crews when `walk_around` is true in `crews.json` |
| `production/` | What buildings make and belts carry, worked out from change to change. `chains/` uses it |
| `chains/` | Goods, drills, workshops, and the belts between them. New goods, drills and workshops are just entries in `chains.json` |
| `stores/` | Storehouses: who takes goods from them, and what happens when one is broken. Off for now. The goods themselves are in `chains/stores.rs` |
| `power/` | Generators, and what shields lose while there is too little power |
| `blueprints/` | Placing a group of buildings and belts with one order. Off for now |
| `settled/` | A region that was won, once an administrator runs it. Off for now, and nothing uses it until there is a second region |
| `questions/` | Questions the player answers during calm. The audit, a bet, is the only one so far |
| `fetching/` | Bringing home a crew that is down, and what that saves |
| `upgrades/` | One improvement and then a choice of parts, for a crew, a shield, a building or a fighter. Rules that depend on a number a part can change ask here for it, such as `shield_radius(id)` |
| `beacon/` | The slag beacon: calling slag to another place |
| `charges/` | What crews take along to empty hot slag faster |
| `walls/` | Walls of cold slag around the pad: raising them, what they stop and what they trap |
| `masts/` | Watch masts, near which landing zones show exactly sooner. They need buildings and `rough` in `falls.json`. Off for now |
| `waves/` | Waves of enemies that march on the pad: when they come, their way, and fighting them. `kinds.rs` says what else comes than marchers, `climbing.rs` how climbers get over walls, and `roofs.rs` what a roof keeps off the machines near it, all off for now |
| `guns/` | Guns against enemies: setting them up, moving them and shooting. New ones are just entries in `guns.json` |
| `fighters/` | Machines the player buys to fight enemies, called guard rigs in the game: sending them, sheltering, mending and wrecks |
| `rams/` | Fighters with a plow instead of a gun, called ram rigs in the game: buying them, and hitting enemies hard from close by, which shoves them back or towards slag. Off for now |
| `mortars/` | Mortars that throw shells at groups of enemies and take goods for each from a store that a belt fills, or from a storehouse nearby. A crew sets them up by the code in `guns/`. Off for now |
| `trainings/` | What the governor learns during a run: the cards in calm, and what each training does. Off for now |
| `lobbers/` | What sets lobbers apart from other enemies: standing out of reach, throwing shells and walking away. Off for now |
| `lasting/` | The upgrades that last from run to run. `record.rs` is what is kept between runs, and a run never looks at it: it is started with a `Carried`, as with a seed. Off for now |
| `menders/` | Small drones that mend belts, guns or walls by themselves: looking for work, paying for it, sheltering and falling. Off for now |
| `mines/` | Mines that crews bury on the way of an announced wave. Off for now |
| `weather/` | Which falls have weather, and what it does. Only the cold snap comes today, because every run is on canyon land |
| `opponents/` | How the hive and rival companies respond to the way the player plays. `nests/` is the hive's hold on a region, off for now, with its numbers in `hive.json`. Nothing uses the companies yet |
| `roads/` | Laying, cutting and mending roads. `paths/roads.rs` finds the ways that use them |
| `loss/` | Death in a crew that is left lying, the goodbye, memorials, and new people. It needs people and buildings |
| `carry/` | Bringing gathered metal home, on foot or by truck |
| `trucks/` | Building trucks, driving them, and what slag does to them. A driver's speed on roads is chosen in `Sim::route` |
| `hiring/` | Hiring more crews than a run starts with, and feeding them |
| `levels/` | Levels of the command center. Each brings a crew that is good at gathering or at building, and eats nothing |
| `supply_orders/` | Orders that the outpost fills with goods, for metal, for a relief crew that helps for one fall, or in place of the rare metal of a new shield. Its rules are in `supply_orders.json`. Off for now |
| `save/` | Writing a run out and reading it back |
| `messages.rs` | Commands, events and the snapshot |

## Adding a feature

Keep to your own files as far as you can, so that people can work side by side. In the shared files, a feature should need about one line in each place.

1. **State:** one struct in your folder, and one field for it in `Sim`. If the game can do without the feature, make the field an `Option` with `#[serde(default, skip_serializing_if = "Option::is_none")]`. State that is `None` is not in the checksum, so old recordings stay valid.
2. **Numbers:** a struct with a `check()`, an `Option` field in `Rules` with the same `serde` line, a name in `Rules::FILES`, and a line in `Rules::from_files`, in `Rules::check` and in `version_of` in `save/mod.rs`. Add `"on": false` to the content file to switch the feature off.
3. **Orders and events:** your own `enum` with `#[serde(tag = "type", rename_all = "snake_case")]`. Add it as the last variants of `Order` and `EventKind`, marked `#[serde(untagged)]`, such as `#[serde(untagged)] Carrying(CarryingEvent)`.
4. **Acting:** a call in `Sim::advance`, or in `Sim::next_phase` for what happens as a phase begins. The order of the calls changes results, so agree it with the simulation lead.
5. **Snapshot:** a view of what the player may know, added to `Snapshot`.
6. **Recording:** a file in `tests/` whose rules switch the feature on, with every order and event it has. Give it any text as its `"checksum"`, `"land": "generated"` if the feature needs more than flat land, and add it to `RECORDINGS` in `replay.rs`.
7. **Saving:** a `VERSION`, a section in `Sim::save` and `Sim::load`, and a `check_saved_…()` that refuses any state your code could not go on from. A state that is `None` has no section. Leave out what can be worked out again. Later, when the saved state or its rules change shape or meaning, raise only your own `VERSION` (not when old saves still read the same and only what happens next is new), and run the command below to renew the sample saves. A test tells you if you forget. For now that ends older runs, and `FORMATS.md` says until when.
8. **Guide:** explain the messages in `FORMATS.md`.

Then run `cargo run -p slagfall-sim --example update_recordings`. It works out the checksums again and updates the examples in `FORMATS.md`, and makes new sample saves if a `VERSION` was raised or a recording shows more. Only recordings you meant to change should move.

When two pull requests change the same recording, the second to merge takes in `main` and runs the command again. Never edit a checksum by hand.

## Checking the balance

`cargo run --release -p slagfall-sim --example balance` plays automatic players over 300 seeds and prints a report in Markdown: who survives, what they gather, which fall hurts them and why, and whether each choice in the game is worth making. It takes about 7 seconds a seed, so half an hour for 300. Parts such as `seeds=50 from=50` can run at the same time.

To try a change without editing `game/data/`, name the file and the number. The report then shows both sets of numbers side by side:

```sh
cargo run --release -p slagfall-sim --example balance -- phases.warning_seconds=60 pad.health=80
```

This also switches on what is off for now, with `shapes.on=true`, or takes something out, with `guns.on=false`. A feature inside another file works the same: `guns.powder.on=true`. A comparison plays both sets of numbers, so it takes twice as long.

To change many numbers, copy `game/data/` to another folder, edit the copy and add `rules=path/to/folder`. The report ends with the rules it used.

`seeds=1000` plays more seeds, `from=300` starts at another seed, and `land=generated` uses generated land. Once you have chosen a change, check it on seeds that you did not use to choose it.

The players are in `tests/players/mod.rs`. A feature that gives the player a new choice needs a player who makes it in `JUDGES`, and a row in `CHOICES`, both in `report.rs`. How they use guns and walls is in `tests/players/defend.rs`, and fighters and rams in `tests/players/fighters.rs`. A player who needs a feature stays out of the report while it is off: see `plays` in `report.rs`. The players are simple, so a surprising answer may come from how they play. They cannot say whether the game is fun.

## Production without simulating belts

`production/` keeps the goods of one region as steady flows. They change only when something happens: a store fills or runs low, a deposit runs dry, a belt is cut or mended, goods are spent. Between two changes, any number of steps is one sum.

- A region on screen and one in the background use the same sums. Moving on by 1,000 steps at once gives exactly the state that 1,000 single steps give, and reading a region changes nothing, so looking at it or leaving it can never gain or lose goods.
- Items on a belt are only drawn, from `goods_an_hour`. The time they spend on the way is not counted.
- For this to work, a building makes one kind of goods in a fixed time, and goods never travel in a loop. Speeds may change at a moment, but not drift.
- A building that is broken or unfinished is stopped with `set_stopped`. `set_trickle` lets a drill go on slowly once its deposit is empty. A `Deposit` outlives its drill, and is passed to the next one.
- `Production` can be a field of a feature's saved state. Reading it back checks it. The feature still checks that its step and the ids it keeps fit the rest of the run.
- Before saving a region or comparing its checksum, move it on to the current step.

The tests compare it with a model that moves every item by itself. To time the two on many regions:

```sh
cargo build --release -p slagfall-sim --example background
time target/release/examples/background items 96
time target/release/examples/background calculated 96
```

## Falls in settled regions

`Sim::settle()` turns a won run into a `Settled` region: its buildings and belts, and the places its shields cover. It has no crews, no metal on the ground and no clock. The numbers are in `settled.json`.

- The planet has one clock for falls, so whoever keeps it calls `expect_fall(fall, starts_on_step)`, and `advance_to(step)` does the rest. It jumps from one landing or repair to the next. A region on screen runs the same code in smaller jumps.
- The slag is the same `forecast` as in a run, and stays as heavy as the fall that the region was settled after. It only cuts belts, by the same rule as in a run. No metal comes from it.
- Settling finishes and repairs every building and shield. From then on they and the pad take no damage. In a run, a shield can break and let slag through to a belt, so there a fall may cut more.
- After each fall the administrator mends one belt at a time, the one cut nearest to the pad first, as long as that fall's metal lasts. If it runs out, the cuts that are left wait for the next fall. So do belts that were already cut when the region was settled.
- `Settled::save` and `Settled::load` work like those of a run: the rules are in the save, the land is made again from the seed, and a save that makes no sense is refused. It is a text of its own, which `Sim::load` refuses.
- As a fall begins, all mending stops, also a repair due on that very step. Then goods leave the pad, up to a limit.
- What lies in a storehouse stays there. Goods are sent only from the pad.
- `set_priority` says what the administrator cares about most, from the next fall on. **Supply** sends more goods and has less metal for mending. **Grow** sends fewer and uses up some of what is left on the pad, for points towards the next level of the colony. **Fortify** saves metal that a fall did not need, for a bad one. It is what a region starts with. Metal that was saved stays when the priority changes.
- A drill in a settled region never stops. Once its deposit is empty it goes on at a quarter of its speed, and `drills_on_empty` names it, so that a screen can say why less is coming. In a region that is still being fought over, an empty deposit stays empty.
- A region cannot send more than its lines make. If they make less than the limit, supply gains nothing, and a screen should say so.

To see whether supply and fortify are both worth picking, on 600 random layouts:

```sh
cargo run --release -p slagfall-sim --example administrators
```

Add ` -- supply.metal_a_fall=5` to try another number.

With the numbers that ship, each sends more than the other on about half of the layouts: supply mostly with one line, fortify mostly with four.
