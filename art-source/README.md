# Art and sound guide

Editable source files live here, such as Blender files. Finished files go in `game/art/` and `game/audio/`, each with a row in `game/CREDITS.csv`.

Milestone 2 starts in plain grey shapes, so nothing waits for art. Final art starts only after the fall loop passes its fun test.

## The look

Low-poly 3D, industrial but futuristic. The planet starts lonely and vast, then grows warm and lived-in. Ground stays cold and quiet. Warmth comes from two things only: people and slag.

- Build big, readable shapes. On a phone, a building must be recognisable by its outline alone.
- Leave out detail that cannot be seen at the normal camera distance.
- Show wear with shape and `RUST`, not with noisy textures.
- New colonies have few lamps. Settled ones have many.

## Colour

[`game/art/palette.gd`](../game/art/palette.gd) is the only place colours are defined. In a script, write `Palette.SLAG`.

| Colours | Use |
| --- | --- |
| `ASH_DARK`, `ASH`, `ASH_LIGHT`, `DUST` | Ground, rock, sky and old wreckage |
| `HULL_DARK`, `HULL`, `HULL_LIGHT`, `RUST` | Buildings, vehicles and crew suits |
| `LAMP` | Windows and work lights: somebody is home |
| `SLAG_CORE`, `SLAG`, `SLAG_DULL` | Molten or hot metal, from hottest to coolest. See [Cooling slag](#cooling-slag) |
| `DANGER` | Where slag will land, and anything about to be lost |
| `SHIELD` | Shields and the area they protect |
| `MACHINE` | Hostile machines |

The colours in the last four rows carry meaning, so never use them as decoration.

Colour is never the only signal, because some of these colours look alike to colour-blind players. These are the closest pairs, and what must tell them apart:

| Pair | Hard to tell apart with | Told apart by |
| --- | --- | --- |
| `SLAG_CORE` and `LAMP` or `HULL_LIGHT` | Any eyesight | Lamps and hulls are steady and part of a building. Hot metal flickers and smokes |
| `SLAG_DULL` and `RUST` | Red-blindness | Dull slag still glows and smokes. Cold slag does neither |
| `DANGER` and `HULL` | Red- and green-blindness | The stripes and dark edge of a landing zone, which must also show over buildings |
| `DANGER` and `ASH_LIGHT` | Red-blindness | The same stripes and dark edge |
| `SLAG` and `DANGER` | Blue-blindness | Hot metal is a solid, smoking lump. A landing zone is a flat ring |
| `MACHINE` and `HULL` | Blue-blindness | The sharp outline of a machine |
| `SHIELD` and `MACHINE` | Green-blindness | A smooth dome or line against a sharp outline |

So each meaning always has its own shape or movement:

- **Landing zones:** a striped ring with an `ASH_DARK` edge. A larger ring means a larger fall.
- **Shields:** a smooth, unbroken dome or line.
- **Machines:** sharp, angular outlines, such as jointed legs. A smooth, round machine is too easy to mistake for a shield.
- **Hot metal:** flickers, and gives off smoke or sparks.

### Cooling slag

Slag cools in steps, and each step loses rare metal. Players must notice every drop, so change the look at once instead of fading it.

| `heat` | Colour | Smoke |
| --- | --- | --- |
| 3 | `SLAG_CORE`, white | Thick, with sparks |
| 2 | `SLAG`, orange | Thick |
| 1 | `SLAG_DULL`, red | A thin wisp |
| 0 | `RUST`, with no glow | None |

## Models

- Use `.glb`, with 1 unit to 1 metre, the origin at ground level in the centre, and the front facing +Z. Things that fly have their origin in the middle.
- One map tile is 4 metres, so a region is 256 metres across.
- Repaint pack models in the palette before adding them. A model in its original colours is not finished.
- Name files after what they are in the game, in `snake_case`, such as `landing_pad.glb`.
- Keep each pack in its own folder, such as `game/art/kenney/`.

| Pack | Author | Licence on its page |
| --- | --- | --- |
| [Space Kit](https://kenney.nl/assets/space-kit) | Kenney | CC0 |
| [Space Base Bits](https://kaylousberg.itch.io/space-base-bits) | Kay Lousberg | CC0 |
| [Sci-Fi Essentials Kit](https://quaternius.com/packs/scifiessentialskit.html) | Quaternius | CC0 |

The licence file inside each download also says CC0.

### Repainting a pack model

1. Unpack the packs into folders called `kenney`, `kaykit` and `quaternius`, outside this repository.
2. Add the model to [`repaint.json`](repaint.json). It pairs each original colour with a palette colour.
3. Run `python3 art-source/repaint.py <that folder>`. It needs numpy and Pillow.
4. Look at the result in Godot, then add its credits row.

All models share one small texture, `game/art/palette.png`. The script draws it from `palette.gd`, so run the script again after changing a colour, never edit the texture by hand.

Each model has up to two materials. `paint` is lit normally. `glow` gives off its own light over a black base colour. The slag model comes in orange. For another step of heat, replace its `glow` material with one that glows in that step's colour. For cold slag, use one in `Palette.RUST` with no glow. Turning the glow off alone leaves slag black.

## Sound

- Every event the simulation sends needs something the player can see or hear. An event with neither is a bug.
- Anything important needs both, so the game can be played on mute and by players who cannot hear.
- Low, heavy sounds belong to slag. Short, dry clicks belong to the interface. Human voices and radio chatter belong to crews.
- Use `.wav` for short effects and `.ogg` for music and loops. Export at 44.1 kHz, and use mono for anything placed in the world.
- Vary sounds that repeat often. The same impact ten times in a row sounds broken.
- A phone speaker plays almost nothing below 250 Hz. A low sound needs overtones above that to be heard at all.

### Sounds made by code

`audio/make_effects.py`, `audio/make_music.py` and `audio/make_places.py` make every sound in the game. They need numpy, and the music and places also need ffmpeg.

1. Change or add a function, and its row in the `EFFECTS` table. The table sets how loud each sound is, so the whole mix is in one place.
2. Run `python3 art-source/audio/make_effects.py <name>`. Several versions of a sound end in `_1`, `_2` and so on, and the game picks between them.
3. Import the project in Godot, then run the check, which plays every example event in `crates/sim/FORMATS.md`:

```sh
godot --headless --path game --script ../art-source/audio/check_sound.gd
```

`game/audio/game_sound.gd` picks the sound for each event. An event with a silent answer must be listed there with a reason.

### Places

`audio/make_places.py` makes the background loops, and `game/audio/place_sound.gd` plays them from the snapshot. They are quieter than the music and have their own bus, `Places`.

| Loop | Heard |
| --- | --- |
| `wind_open` | Everywhere, all the time |
| `wind_canyon` | Instead of the open wind, as `enclosed` goes from 0 to 1. Nothing sets it until the game draws canyons |
| `pad_hum` | At the pad, when the camera is close |
| `pad_hum_hurt` | Instead of the hum, while the pad has a third of its health or less |
| `work_gather`, `work_repair` | Where a crew is at work, when the camera is close. Silent while paused |

- A loop holds only steady sound. Separate hits belong to events in `game_sound.gd`, or the two sound like a mistake.
- After a change, import the project and run `godot --headless --path game --script ../art-source/audio/check_places.gd`.

### Music

The music is one 16-bar loop in four layers of the same length, so any of them can fade in or out at any moment.

| Layer | Heard |
| --- | --- |
| `calm` | Always, but quieter in danger. Silent once the pad is lost |
| `pulse` | Grows through the warning, stays through the fall and salvage, and returns in a calm when the pad is badly hurt |
| `fall` | While slag comes down |
| `salvage` | During the race for metal |

## Licences and AI

- Use CC0 first and CC BY with credit second. Fonts use the Open Font License.
- Do not use anything non-commercial, no-derivatives or of unknown origin.
- AI tools may make any kind of art or sound, including models. The tool's terms must allow the result to be shared under one of the licences above.
- Set `ai_made` to `yes` for anything an AI tool made, and name the tool in the `source` column. Steam requires AI-made content to be disclosed.
- AI-made work follows the same palette, shape and size rules as everything else.
