# Planet data

A planet is made from a seed and a size, and never changes. Simulation, Interface and Art read it. A test pins its checksums on every platform.

```rust
let planet = Planet::new(seed, PlanetSize::Tiny);
let home = planet.landing_region();
let land = planet.region(home);
```

`planet.region(id)` gives the land of one region as a `Region`: 64 by 64 tiles with heights, ground and fall risk, the landing site, and its kind.

`planet.surface()` gives the height and kind at any place on the globe, for drawing it. That is the same land as in the regions, except within 8 tiles of a landing pad, where the region levels the ground. Both can be used from several threads at once.

`Region::generate(seed, RegionPos)` still makes land on a flat grid until Simulation has moved to `planet.region`. New code should not use it.

## The planet

| Field | Values | Meaning |
| --- | --- | --- |
| `seed` | any 64-bit number | |
| `size` | 1 `Tiny`, 2 `Small`, 3 `Medium`, 4 `Large` | 6, 24, 54 or 96 regions. The number is the regions along each edge of a cube face. |
| `heat` | 0 to 4 | Hotter planets have less polar ice. |
| `spin` | 0 to 4 | Faster planets have more slag seas. A planet without slag seas should not show it, because it changes nothing there. |
| `kinds` | one number for each region | See below. |
| `landing_region` | region id | Where every governor of this planet first lands. |
| `checksum()` | 64-bit number | Covers everything above, but not the land. A save can keep it to notice a planet that came back different. |

6 regions have room for only two steps of each: heat 0 and 1 give two ice regions and 2 to 4 give one, and spin 0 to 2 give one slag sea and 3 and 4 give two. A screen should show the number of ice regions and slag seas there, not the level.

Rules that hold for every seed:

- 6 regions have 4 or 5 different kinds, and at most 2 of any one. 24 regions have at least 5 kinds. 54 and 96 have every kind that can be made.
- There is always polar ice, and only on the two faces that hold the poles.
- The landing region is never ice, and is at most 3 borders from ice. It is a glass desert, a canyon or a megastructure when one of those is near enough.

## Region ids

A globe is a cube wrapped onto a sphere. A region id is `face` (0 to 5), `x` and `y` (each from 0 up to, but not including, the size number). Faces 4 and 5 hold the poles. `size.index(id)` gives the region's place in lists such as `kinds`: face by face, then row by row.

On a region's map, `x` grows to the right and `y` grows down, as seen from above the ground. Up is the edge where `y` is 0.

`size.neighbour(id, side)` gives the region across an edge. Its map may be turned, so it also gives:

- `enters`: the edge of the new region that you come in by
- `reversed`: whether tiles along that edge are counted the other way. If so, tile 10 of one edge touches tile 53 of the other.

| Side | Number |
| --- | --- |
| Left | 0 |
| Right | 1 |
| Up | 2 |
| Down | 3 |

A neighbour's map can be turned but never mirrored, so `enters` and `reversed` are enough to place it.

`size.tile_beyond(id, x, y)` gives the real tile up to one region past an edge.

Four regions meet at most corners, but only three at the eight corners of the cube.

## Kinds of region

0 glass desert, 1 slag sea, 2 fungus forest, 3 polar ice, 4 canyon, 5 megastructure, 6 caves.

No planet has caves yet, because they need a second layer of land.

At least three quarters of a region's tiles are land of its own kind, and the landing pad always stands on it. Kinds and heights mix only within 8 tiles of an edge.

The level patch around the landing site is always plain ground that crews can stand on, inside the area of the region's own kind. It is never molten slag or anything else that hurts them.

## Ground

Each tile has one ground number: 0 dust, 1 rock, 2 old slag, 3 glass, 4 molten slag, 5 fungus, 6 ice, 7 ruin.

The numbers describe the land. What each one does to crews and buildings is for Simulation to decide.

## Walking

Crews and machines on foot cross between tiles that share a side when the heights differ by at most `WALKABLE_STEP` (192) and neither tile is molten slag. `region.can_step(from, to)` is that rule, and `region.reachable_from(tile)` gives every tile that can be walked to from one, and `region.steps_from(tile)` how many steps each takes. Nothing else should have its own copy.

## Sites

Sites are the places on the land worth going to. `region.sites(seed)` gives them, always the same list for the same land and seed. It works on every `Region`, also `Region::generate` and `Region::flat`. It is a separate call, so land and its checksums do not depend on it. **No run uses sites yet.**

| Field | Values | Meaning |
| --- | --- | --- |
| `kind` | 0 metal, 1 ice, 2 depot, 3 guard post, 4 repair bay, 5 factory, 6 sulphur, 7 copper, 8 sand | 2 to 5 hold machines. |
| `at` | tile | Where the middle of the site is. |
| `richness` | 0 to 255 | How much there is, in percent of an ordinary site of its kind. Always 100 for machines. What 100 is worth is for Simulation's data files to say. |

- A site's id is its place in the list, counted from 1. The list is in order of `kind`.
- New kinds get the next number. They are placed after all earlier kinds and give way to them (`PLACING_ORDER` in `src/site.rs`), so they never move a site or change its id.
- Crews can walk from the landing pad to every site and to the eight tiles around it. No two sites share a tile, and none is within 8 tiles of the region's edge.
- Any kind can be missing from a region.
- Every region has metal near the pad. A crew walks at most 14 steps to it in every region measured. Metal further out is richer, and lies where falls are more likely.
- Canyons have the least metal and slag seas the most. Ice is only in polar ice.
- Each kind of land has two more materials, with a small deposit of each near the pad (100) and a large one a long walk out in the open (250). The island in a few slag seas has no room for all of them.

| Land | Materials beside metal |
| --- | --- |
| Glass desert | Sulphur, sand |
| Slag sea | Sulphur, sand |
| Fungus forest | Copper, sand |
| Polar ice | Ice (three deposits), copper |
| Canyon | Sulphur, copper |
| Megastructure | Sulphur, copper |

- There is one of each kind of machine site, at least 12 tiles from the pad and 10 from each other. The factory is the main site and at least 16 tiles from the pad, so that crews have to go and find it. A slag sea has none, because crews could not get away from them on the pad's small island. They can come there once islands are linked.
- Deposits with a richness of 100 or less are at least 7 tiles from a guard post, because guards see 5 tiles.
- No other site is within 5 tiles of the middle of the pad, so there is free ground on every side of it for the first buildings.
- Sites never change. What is left at one, its health and its owner belong to the simulation.
- Pass the planet's seed, not a number of the run's own. Then a returning governor finds the same sites, and a save needs no second seed.
- A save made before a kind was added knows fewer sites than the list has. The extra ones are at the end, and start as they would in a new run.
- Once a run uses sites, any change to the list of an existing kind raises `GENERATOR_VERSION`: how many there are, where, and how rich. So does a change to the walking rule that alters the list. Adding a kind at the end does not.

## For everyone who reads this

- **Accept numbers you do not know.** Kinds, grounds and sites get new numbers at the end. Draw or treat an unknown ground as dust, and skip an unknown site.
- **Numbers are permanent** once players keep their saves. A number is never reused.
- **`GENERATOR_VERSION` covers all of this**, so any change to how a planet is chosen raises it.
- **Save** the seed, the size, `GENERATOR_VERSION` and region ids. The checksum is optional. Do not save anything else from here. From the first public release on, every old generator stays in the code with its checksums, and a planet keeps the version it was made with. So older saves still load. Before that, a change may end old saves with a clear message.
- **For drawing only:** everything in the `drawing` module (the globe's radius, the direction of a place, and the region or tile under a direction) uses decimals, which can differ between platforms. Never use it for a rule.
- **Godot** should get the seed as text, written as the signed 64-bit number that `crates/sim/FORMATS.md` uses, and region ids both as `face`, `x`, `y` and as the single index.

## Adding a kind of site

Add its number to `SiteKind`, at the end of the type, `SiteKind::ALL` and `PLACING_ORDER`, and what it looks for in each kind of land to `wishes` in `src/site.rs`. The checksums in `tests/sites.rs` change, but only because the lists got longer.

## Changing one kind of land

Each kind has one file in `src/land/` and one in `tests/kinds/`. A change to a kind should touch only those two, plus:

- `GENERATOR_VERSION`, which goes up whenever land changes
- the checksums in `tests/surface.rs`, which cover the mixed edges

If two pull requests change them at once, the second one to merge takes the next version and runs the tests again for new checksums. `cargo run --release -p slagfall-planet --example preview -- 1 2 > preview.ppm` draws a planet. The first number is the seed and the second the size.
