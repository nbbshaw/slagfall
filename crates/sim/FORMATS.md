# Commands, events and snapshot

The simulation takes commands in and gives events and a snapshot out. Nothing else crosses this boundary. A test checks that the examples here match what the simulation really says.

The examples are JSON. In Godot, the bridge (`crates/bridge/`) turns each message into a `Dictionary` with the same keys, and whole numbers stay whole.

## Units

| What | Unit |
| --- | --- |
| Time | Steps. 10 steps are one second at normal speed (`STEPS_PER_SECOND`). |
| Position, radius | 256 units are one map tile (`UNITS_PER_TILE`), the same unit Planet uses for height. `x` and `y` run from 0 up to, but not including, `map_size`. The tile is `x / 256`, rounded down. |
| Slag size | 1 small, 2 medium, 3 large |
| Health | Whole numbers, from 0 to `max_health` |
| Ids | Whole numbers from 1. Crews, shields and piles keep theirs for the whole run. Zone ids start again with each fall. |

**Pause and speed belong to the interface.** It decides how many steps to run for each frame, and draws movement smoothly between two steps. Pause means running none. Neither is a command, and neither can change a result.

## How the loop works

The numbers are in `game/data/fall_loop.json`.

- **Shields** protect whatever is inside their radius. Slag that comes down on a working shield damages it and burns up, leaving no metal. If the hit is as much as the shield has left, it breaks and the slag lands at full size. A broken shield protects nothing until a crew repairs it. A shield that was built or moved protects nothing until it is set up.
- **Slag that lands** hurts every exposed crew within its blast, and the pad if the blast reaches it, unless a working shield covers them.
- **Crews** are safe only while sheltering at the pad. Being near the pad is not enough. A crew with no health left is down: it refuses orders until the next calm, then comes back at the pad, healed. A sheltering crew heals slowly.
- **Fallen slag** holds ordinary and rare metal. The rare metal is all there when it lands and gone when it is cold. Crews gather rare metal first.
- **Metal** pays for repairs. Metal and rare metal pay for shields, and each new shield costs more than the last.
- **The run ends** when the pad has no health left, or after the salvage of the last fall.

## Commands in

```json
{"step":0,"type":"move_crew","crew":9,"x":1,"y":1}
{"step":250,"type":"gather","crew":2,"pile":5}
{"step":1600,"type":"shelter_crew","crew":3}
{"step":1600,"type":"move_shield","shield":1,"x":8620,"y":8120}
{"step":2200,"type":"repair_shield","crew":2,"shield":1}
{"step":2550,"type":"repair_pad","crew":1}
{"step":5232,"type":"build_shield","x":7920,"y":8420}
```

- `step` is the step the simulation is on now, from the snapshot.
- A command takes effect at once and returns its events straight away, even while paused.
- Every command returns at least one event. One that is not allowed, or cannot be read, returns `order_refused` and changes nothing.
- An order to where the crew already stands returns `crew_ordered` and then `crew_arrived` at once.
- Giving a crew the order it already has is safe. It does not start again.
- A replay is the seed, the rules file and the commands in order.

| Type | Fields | What it does |
| --- | --- | --- |
| `move_crew` | `crew`, `x`, `y` | Sends a crew in a straight line to a position. |
| `shelter_crew` | `crew` | Sends a crew to shelter at the pad. |
| `gather` | `crew`, `pile` | Sends a crew to gather a pile until it is empty. |
| `repair_pad` | `crew` | Sends a crew to repair the pad. It is not sheltered while it works. |
| `repair_shield` | `crew`, `shield` | Sends a crew to repair a shield. It follows if the shield moves. |
| `build_shield` | `x`, `y` | Pays for a new shield and starts setting it up. No crew is needed. |
| `move_shield` | `shield`, `x`, `y` | Moves a shield and starts setting it up again. |

A new order to a crew replaces the old one.

## Events out

Events come oldest first. Each has the `step` it happened on and a `type`. Every event that happens somewhere has `x` and `y`, for placing an effect.

```json
{"step":0,"type":"order_refused","reason":"no_such_crew"}
{"step":0,"type":"crew_ordered","crew":1,"task":"move","x":16383,"y":0}
{"step":354,"type":"crew_arrived","crew":3,"task":"gather","x":12591,"y":10175}
{"step":364,"type":"metal_gathered","crew":3,"pile":9,"x":12591,"y":10175,"metal":1,"rare_metal":0}
{"step":754,"type":"crew_finished","crew":3,"reason":"pile_empty","x":12591,"y":10175}
{"step":1500,"type":"phase_started","phase":"warning","fall":1,"ends_at_step":1950}
{"step":1500,"type":"zone_forecast","zone":1,"x":8109,"y":8854,"radius":768,"likely_size":2,"blast_radius":1024}
{"step":1600,"type":"shield_placed","shield":1,"x":8620,"y":8120,"ready_at_step":1750}
{"step":1750,"type":"shield_ready","shield":1,"x":8620,"y":8120}
{"step":1957,"type":"slag_landed","zone":3,"pile":11,"x":7293,"y":6544,"size":2}
{"step":2003,"type":"shield_held","shield":1,"zone":1,"x":7954,"y":8556,"size":2,"damage":70,"health":20}
{"step":2162,"type":"shield_failed","shield":1,"zone":2,"x":8303,"y":7772,"size":2,"damage":20}
{"step":2162,"type":"pad_damaged","zone":2,"x":8320,"y":8320,"size":2,"damage":30,"health":120,"shield":"failed"}
{"step":2413,"type":"shield_repaired","shield":1,"crew":2,"x":8620,"y":8120,"health":2}
{"step":2557,"type":"slag_cooled","pile":11,"x":7293,"y":6544}
{"step":2708,"type":"pad_repaired","crew":1,"x":8320,"y":8320,"health":122}
{"step":4923,"type":"crew_hurt","crew":1,"zone":2,"x":8303,"y":7772,"size":3,"damage":100,"health":0,"shield":"failed"}
{"step":5700,"type":"crew_recovered","crew":1,"x":8320,"y":8320}
{"step":8550,"type":"run_ended","outcome":"survived","fall":3,"rare_metal":9}
```

| Type | When |
| --- | --- |
| `phase_started` | `phase` is `calm`, `warning`, `fall` or `salvage`. `fall` counts from 1 and goes up when calm begins. The first calm has no event, because the game starts in it. |
| `zone_forecast` | One for each landing zone, as the warning starts. `x` and `y` are the centre. The slag lands within `radius` of it, and hurts crews within `blast_radius` of where it lands if it is the likely size. So a crew is out of reach beyond the two added together, unless the slag turns out larger. |
| `slag_landed` | Slag reached the ground and became `pile`. It lands somewhere inside its zone, and may be one size away from the forecast. The sizes always add up to the forecast total. |
| `slag_cooled` | A pile is cold and its rare metal is gone. Piles emptied before that have no such event. |
| `shield_placed` | A shield was built or moved. |
| `shield_ready` | A shield finished setting up and now protects. |
| `shield_held` | A shield stopped a piece of slag. There is no `slag_landed` for it. `x` and `y` are where it hit. |
| `shield_failed` | A piece of slag broke a shield. `slag_landed` for the same `zone` follows. |
| `shield_repaired` | Once a second while a crew repairs a shield. |
| `pad_damaged`, `crew_hurt` | `zone` and `size` say which slag did it. `shield` says why nothing stopped it: `none` reached that far, one was `down` (broken earlier or still being set up), or one `failed` under this slag. `x` and `y` are the pad or the crew, not the impact. |
| `pad_repaired` | Once a second while a crew repairs the pad. |
| `crew_ordered` | A crew accepted an order. `x` and `y` are where it is going. |
| `crew_arrived` | A crew reached the place it was sent. With `"task":"shelter"` it is now safe. |
| `crew_finished` | A crew stopped work. `reason` is `pile_empty`, `repaired` or `no_metal`. |
| `crew_recovered` | A sheltering crew is fully healed, or a crew that was down is back at the pad. |
| `metal_gathered` | Once a second while a crew gathers, with what it gained. |
| `order_refused` | `reason` is one of those below. |
| `run_ended` | `outcome` is `survived` or `pad_lost`. Nothing happens after it. |

Reasons for `order_refused`: `wrong_step`, `run_over`, `outside_map`, `no_such_crew`, `no_such_pile`, `no_such_shield`, `crew_down`, `nothing_to_repair`, `not_enough_metal`, `not_enough_rare_metal` and `not_understood`. The last covers an unknown type, a missing field, a fraction or a number that is far too large, and means a bug in the interface.

## State snapshot

A read-only picture for drawing. It never holds what the player should not know, such as where slag will really land. This example shows one crew, zone and pile of several.

```json
{"seed":"-344","step":2100,"map_size":16384,"phase":"fall","fall":1,"last_fall":3,"phase_ends_at_step":2250,"outcome":null,"metal":315,"rare_metal":0,"shield_metal_cost":20,"shield_rare_metal_cost":10,"pad":{"x":8320,"y":8320,"radius":640,"health":150,"max_health":150},"shields":[{"id":1,"x":8620,"y":8120,"radius":1024,"health":20,"max_health":90,"ready_at_step":1750}],"crews":[{"id":1,"name":"Anvil","x":9546,"y":12496,"target_x":9549,"target_y":13837,"task":"gather","health":100,"max_health":100}],"zones":[{"zone":2,"x":7895,"y":7729,"radius":768,"likely_size":3,"blast_radius":1536}],"piles":[{"id":12,"x":10314,"y":14434,"size":2,"metal":20,"rare_metal":17,"heat_percent":81}]}
```

- `seed` is a signed 64-bit number, the same one Godot passed in. It is text because some JSON readers round large numbers. The simulation and Planet use the same 64 bits as an unsigned number.
- `fall` out of `last_fall` is how far the run has come. `outcome` is `null` until the run ends.
- `shield_metal_cost` and `shield_rare_metal_cost` are the price of the next shield.
- A shield works when it has health and `step` has reached `ready_at_step`.
- A crew's `task` is `idle`, `move`, `shelter`, `gather`, `repair_pad` or `repair_shield`. It is there when its position equals its target.
- `zones` holds slag that has not come down yet. Each has the same fields as `zone_forecast`.
- `piles` holds metal on the ground. `size` is 0 for metal that was there before the first fall. `heat_percent` falls from 100 to 0 as slag cools.

## Changing these formats

Adding a type or a field to events or the snapshot is safe, so readers must ignore ones they do not know. Rules files and recordings are strict: an unknown or missing field is an error, so a new rule must be added to them in the same pull request. Recordings are for tests and do not carry over between versions. Renaming or removing one needs the agreement of the leads who use it. Update this file in the same pull request.

## Checking that platforms agree

`platform_check()` plays `tests/platform_check.json`, a recorded run on flat land, and returns a checksum of one generated region, every event and of the state after every step, as 16 hexadecimal digits. Every platform must return the same text. The run has every type of command and event at least once. The recording holds its own rules, so tuning `game/data/fall_loop.json` does not change it. When a change to the rules in Rust or to the generated land is meant to change the result, update the checksum in that file and say so in the pull request.
