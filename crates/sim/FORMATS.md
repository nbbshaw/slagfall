# Commands, events and snapshot

The simulation takes commands in and gives events and a snapshot out. Nothing else crosses this boundary. A test checks that the examples here match what the simulation really says.

The examples are JSON. In Godot, the bridge (`crates/bridge/`) turns each message into a `Dictionary` with the same keys, and whole numbers stay whole.

## Units

| What | Unit |
| --- | --- |
| Time | Steps. 10 steps are one second at normal speed (`STEPS_PER_SECOND`). |
| Position, radius | 256 units are one map tile (`UNITS_PER_TILE`), the same unit Planet uses for height. `x` and `y` run from 0 up to, but not including, `map_size`. The tile is `x / 256`, rounded down. |
| Slag size | 1 small, 2 medium, 3 large |
| Ids | Whole numbers from 1. A crew keeps its id. Zone ids start again with each fall. |

**Pause and speed belong to the interface.** It decides how many steps to run for each frame, and draws movement smoothly between two steps. Pause means running none. Neither is a command, and neither can change a result.

## Commands in

```json
{"step":0,"type":"move_crew","crew":1,"x":7800,"y":8192}
```

- `step` is the step the simulation is on now, from the snapshot.
- A command takes effect at once and returns its events straight away, even while paused.
- Every command returns at least one event. One that is not allowed, or cannot be read, returns `order_refused` and changes nothing.
- An order to where the crew already stands returns `crew_ordered` and then `crew_arrived` at once.
- A replay is the seed, the rules file and the commands in order.

| Type | Fields | What it does |
| --- | --- | --- |
| `move_crew` | `crew`, `x`, `y` | Sends a crew in a straight line to a position. A new order replaces the old one. |

## Events out

Events come oldest first. Each has the `step` it happened on and a `type`.

```json
{"step":0,"type":"crew_ordered","crew":1,"x":7800,"y":8192}
{"step":0,"type":"order_refused","reason":"no_such_crew"}
{"step":4,"type":"crew_arrived","crew":1,"x":7800,"y":8192}
{"step":1500,"type":"phase_started","phase":"warning","fall":1,"ends_at_step":1950}
{"step":1500,"type":"zone_forecast","zone":1,"x":14881,"y":12054,"radius":768,"likely_size":3}
{"step":1991,"type":"slag_landed","zone":3,"x":9607,"y":2748,"size":3}
```

| Type | When |
| --- | --- |
| `crew_ordered` | A crew accepted an order. `x` and `y` are where it is going. |
| `order_refused` | An order was not allowed. `reason` is `not_understood`, `wrong_step`, `no_such_crew` or `outside_map`. `not_understood` covers an unknown type, a missing field, a fraction or a number that is far too large, and means a bug in the interface. |
| `crew_arrived` | A crew reached the place it was sent. |
| `phase_started` | `phase` is `calm`, `warning`, `fall` or `salvage`. `fall` counts from 1 and goes up when calm begins. The first calm has no event, because the game starts in it. |
| `zone_forecast` | One for each landing zone, as the warning starts. `x` and `y` are the centre. |
| `slag_landed` | One for each zone, during the fall. It lands somewhere inside the zone, and may be one size away from the forecast. |

## State snapshot

A read-only picture for drawing. It never holds what the player should not know, such as where slag will really land.

```json
{"seed":"42","step":0,"map_size":16384,"phase":"calm","fall":1,"phase_ends_at_step":1500,"crews":[{"id":1,"x":7680,"y":8192,"target_x":7680,"target_y":8192},{"id":2,"x":8192,"y":7680,"target_x":8192,"target_y":7680},{"id":3,"x":8704,"y":8192,"target_x":8704,"target_y":8192}],"zones":[]}
```

- `seed` is a signed 64-bit number, the same one Godot passed in. It is text because some JSON readers round large numbers. The simulation and Planet use the same 64 bits as an unsigned number.
- `zones` holds slag that has not landed yet. Each has the same fields as `zone_forecast`.

## Coming with the fall loop

Milestone 2 adds these. Names and fields may still change, so use them for planning only.

| Kind | Planned |
| --- | --- |
| Commands | `shelter_crew`, `place_shield`, `repair`, `gather` |
| Events | `crew_sheltered`, `crew_hurt`, `shield_placed`, `shield_held`, `shield_failed`, `building_damaged`, `building_repaired`, `building_lost`, `metal_gathered`, `slag_cooled`, `run_ended` |
| Snapshot | Metal and rare metal, landing pad, shields, crew name and health, slag on the ground with its heat and value |

## Changing these formats

Adding a type or a field to events or the snapshot is safe, so readers must ignore ones they do not know. Rules files and recordings are strict: an unknown or missing field is an error, so a new rule must be added to them in the same pull request. Recordings are for tests and do not carry over between versions. Renaming or removing one needs the agreement of the leads who use it. Update this file in the same pull request.

## Checking that platforms agree

`platform_check()` plays `tests/platform_check.json`, a recorded run, and returns a checksum of every event and of the state after every step, as 16 hexadecimal digits. Every platform must return the same text. The recording holds its own rules, so tuning `game/data/fall_loop.json` does not change it. When a change to the rules in Rust is meant to change the result, update the checksum in that file and say so in the pull request.
