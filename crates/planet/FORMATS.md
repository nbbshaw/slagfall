# Planet data

A planet is made from a seed and a size, and never changes. Simulation, Interface and Art read it. A test pins its checksums on every platform.

```rust
let planet = Planet::new(seed, PlanetSize::Tiny);
let home = planet.landing_region();
let kind = planet.kind(home);
```

**Not here yet:** the land inside the regions of a planet. `Region::generate(seed, RegionPos)` still makes land on a flat grid until `planet.region(id)` replaces it. That will return the same `Region`, so tiles, heights, fall risk and the landing site keep their format. It will also know its own kind.

## The planet

| Field | Values | Meaning |
| --- | --- | --- |
| `seed` | any 64-bit number | |
| `size` | 1 `Tiny`, 2 `Small`, 3 `Medium`, 4 `Large` | 6, 24, 54 or 96 regions. The number is the regions along each edge of a cube face. |
| `heat` | 0 to 4 | Hotter planets have less polar ice. |
| `spin` | 0 to 4 | Faster planets have more slag seas. A planet without slag seas should not show it, because it changes nothing there. |
| `opponents` | list of numbers | 0 machines, 1 the wilds. This is who is there at the start. Who holds a region later is up to Simulation. |
| `kinds` | one number for each region | See below. |
| `landing_region` | region id | Where every governor of this planet first lands. |
| `checksum()` | 64-bit number | Covers everything above, but not the land. A save can keep it to notice a planet that came back different. |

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

Four regions meet at most corners, but only three at the eight corners of the cube.

## Kinds of region

0 glass desert, 1 slag sea, 2 fungus forest, 3 polar ice, 4 canyon, 5 megastructure, 6 caves.

No planet has caves yet, because they need a second layer of land.

At least three quarters of a region's tiles will be land of its own kind, and the landing pad always stands on it. Kinds mix only near the edges.

The level patch around the landing site is always plain ground that crews can stand on, never molten slag or anything else that hurts them.

## Ground

Each tile has one ground number: 0 dust, 1 rock, 2 old slag, 3 glass, 4 molten slag, 5 fungus, 6 ice, 7 ruin.

Only 0 to 2 are used so far. The numbers describe the land. What each one does to crews and buildings is for Simulation to decide.

## For everyone who reads this

- **Accept numbers you do not know.** Kinds, grounds and opponents get new numbers at the end. Draw or treat an unknown ground as dust.
- **Numbers are permanent** once players keep their saves. A number is never reused.
- **`GENERATOR_VERSION` covers all of this**, so any change to how a planet is chosen raises it.
- **Save** the seed, the size, `GENERATOR_VERSION` and region ids. The checksum is optional. Do not save anything else from here.
- **For drawing only:** everything in the `drawing` module (the globe's radius, the direction of a place and the region under a tap) uses decimals, which can differ between platforms. Never use it for a rule.
- **Godot** should get the seed as text, and region ids both as `face`, `x`, `y` and as the single index.
