# Art and sound guide

Editable source files live here, such as Blender files. Finished files go in `game/art/` and `game/audio/`, each with a row in `game/CREDITS.csv`.

Milestone 2 starts in plain grey shapes, so nothing waits for art. Final art starts only after the fall loop passes its fun test.

## The look

The style is called **Foundry frontier**: heavy, patched buildings that a foundry crew made to stand under falling metal. The planet starts lonely and vast, then grows warm and lived-in. Ground stays cold and quiet. Warmth comes from two things only: people and slag.

Shapes:

- Build big, readable shapes. On a phone, a building must be recognisable by its outline alone, in grey, from the farthest zoom.
- Give buildings a wide base, walls that slope in, thick ribs on the outside, and a steep roof of plates that sheds falling metal to one side.
- Cut corners off. Never round them, except on tanks, domes and helmets.
- Buildings are dark, so give the edges of their roofs a paler line, in `HULL`. Never use `HULL_LIGHT` there: from far away it looks like a crew, or like the puffs above hot metal.
- One `PAINT` panel and one lit opening on each building. New colonies have few lamps. Settled ones have many.

Size:

- People are drawn 1.2 times life size, about 2.2 metres tall, and a crew is three people. Doors, ladders, windows and rails fit that person. No home is lower than 4 metres.

Surface:

- Surfaces have texture: bolts, plate joints, scratches, stones and scraped edges, with soot where smoke comes out. It is laid over the palette colour, so the palette can still be swapped for colour-blind players. It may never change which palette colour a surface seems to have. It must fade out at the farthest zoom.
- Keep parts that carry a meaning plain: lamps, hot metal, shields and hostile machines.

Light:

- The sun is low and comes from the left, and is warm once the ground has its textures (`GroundLight.warm`), so that shadows fall to the right and can be seen from the camera. Never draw a cast shadow into a model. [`GroundLight`](../game/art/terrain/ground_light.gd) draws the shadows of everything, the warm glow around hot metal and the craters into the ground, so that they bend with it. Never lay a wide flat shape on generated land, because a slope swallows half of it.

## Colour

The scheme is called Verdigris: a dark red desert, sooty steel, and the green of old copper as the paint of our own side. Nothing else in the game is that green, so players find their base at a glance.

[`game/art/palette.gd`](../game/art/palette.gd) is the only place colours are defined. In a script, write `Palette.SLAG`.

| Colours | Use |
| --- | --- |
| `ASH_DARK`, `ASH`, `ASH_LIGHT`, `DUST` | Ground, rock, sky and old wreckage |
| `HULL_DARK`, `HULL`, `HULL_LIGHT`, `PAINT` | Buildings, vehicles and crew suits. `PAINT` is the paint of our own side. `HULL_LIGHT` is also the puffs above hot metal, so they can be counted against the ground |
| `LAMP` | Windows and work lights: somebody is home |
| `PLANT` | Crops in farms, and never wild ground |
| `SLAG_COLD` | Slag that has gone cold |
| `OLD_RUST` | Rust that is nobody's paint: hostile machines and their sites, old wrecks and copper. Our own broken buildings keep their `PAINT` |
| `SLAG_CORE`, `SLAG`, `SLAG_DULL` | Molten or hot metal, from hottest to coolest. See [Cooling slag](#cooling-slag) |
| `DANGER` | Where slag will land, and anything about to be lost |
| `SHIELD` | Shields and the area they protect |
| `MACHINE` | Hostile machines |
| `FOG`, `FROST`, `GRIT`, `WIND`, `FLARE` | Weather: acid fog, cold snap, dust storm, gale, solar flare |

The colours in the last five rows carry meaning, so never use them as decoration.

Colour is never the only signal, because some of these colours look alike to colour-blind players. These are the closest pairs, and what must tell them apart:

| Pair | Hard to tell apart with | Told apart by |
| --- | --- | --- |
| `SLAG_CORE` and `LAMP` or `HULL_LIGHT` | Any eyesight | Hot metal is a lump with a dark crust around its sides and puffs of smoke. Lamps and hulls are steady and part of a building. Crews are upright and have a name label |
| `SLAG_DULL` and `SLAG_COLD` or `PAINT` | Red-blindness | Dull slag glows and has a puff of smoke. Cold slag has neither |
| `DANGER` and `HULL` | Red- and green-blindness | The stripes and dark edge of a landing zone, which must also show over buildings |
| `DANGER` and `ASH_LIGHT` | Red-blindness | The same stripes and dark edge |
| `SLAG` and `DANGER` | Blue-blindness | Hot metal is a solid, smoking lump. A landing zone is a flat ring |
| `MACHINE` and `HULL` | Blue-blindness | The sharp outline of a machine |
| `SHIELD` and `MACHINE` | Green-blindness | A smooth dome or line against a sharp outline |

So each meaning always has its own shape or movement:

- **Landing zones:** a striped ring with an `ASH_DARK` edge. A larger ring means a larger fall. The dashed outline of the blast has the same dark edge, because `DANGER` alone is too faint on the ground.
- **Shields:** a smooth, unbroken dome or line.
- **Machines:** sharp, angular outlines, such as jointed legs. A smooth, round machine is too easy to mistake for a shield.
- **Hot metal:** a lump with a dark crust around its sides, and puffs of smoke above it. Its brightness is steady: piles that flickered together could break the flash limit below.

### Colour-blind friendly colours

Players can choose a second set of colours. It changes only the colours that are hard to tell apart, and only where they carry a meaning:

| Meaning | Usual colour | Friendly colour |
| --- | --- | --- |
| `DANGER` | Pink | Violet |
| `SHIELD` | Blue | Pale cyan |
| `MACHINE` | Violet | Bright yellow-green |
| `SLAG_DULL` | Red | Brighter red |
| Cold slag | Rust brown | Grayish violet |

- In a script, write `Palette.shown(Palette.DANGER)`, and `Palette.slag(heat)` for a pile. Never keep a copy of the colour, because the player can switch at any time.
- Every rule above holds for both sets. The new `DANGER` is clear of `HULL` for every kind of colour blindness, but shapes still have to do their part.
- Finished models read their colours from a shared texture. Where one shows a meaning, such as hot slag or the lights of a machine, draw `Repainted.copy()` of its mesh while the friendly colours are on.
- The icons keep their usual colours. Their outlines and puffs tell them apart.

### Cooling slag

Slag cools in steps, and each step loses rare metal. Players must notice every drop, so change the look at once instead of fading it.

| `heat` | Model | Colour | Puffs |
| --- | --- | --- | --- |
| 3 | `lump_3.glb` | `SLAG_CORE`, white | Three |
| 2 | `lump_2.glb` | `SLAG`, orange | Two |
| 1 | `lump_1.glb` | `SLAG_DULL`, red | One |
| 0 | `lump_0.glb` | `SLAG_COLD`, with no glow | None |

The puffs are small, solid shapes, not see-through smoke, so they cost a phone little and also work standing still. [`SlagEffects`](../game/art/slag/slag_effects.gd) adds them.

## Ground

[`LandMaterial`](../game/art/terrain/land_material.gd) draws all the land of a region on one mesh, in one draw call. Give it the planet generator's ground numbers. Each kind has a pattern as well as a colour:

| Number | Ground | Look |
| --- | --- | --- |
| 0 | Dust | `DUST` with wind ripples, grit and small stones |
| 1 | Rock | Rough, layered `ASH` slabs with `ASH_DARK` cracks |
| 2 | Old slag | `ASH_DARK` crusts with `ASH` rims, and never a warm colour, because it cannot be collected |
| 3 | Glass | Large, dark shards with thin, straight glints |
| 4 | Molten slag | `ASH_DARK` plates with `SLAG_DULL` cracks, darkened. This is the one ground allowed a slag colour, and only in thin cracks that do not flicker |
| 5 | Fungus | Clumps of round `HULL_DARK` caps |
| 6 | Ice | A smooth `ASH` sheet with long, pale cracks |
| 7 | Ruin | Square `HULL_DARK` floor plates, ribbed, bolted and broken at the corners, with dark walls |

The light and shadow of stones, cracks and plates are drawn into the patterns, from the direction of the sun in `region_screen.tscn`. If the sun moves, change `SUN` in `terrain.py` and in `GroundLight`, and run `terrain.py` again. Working them out in the game would cost a phone too much, because the ground fills the screen. For the same reason, never give the ground another texture to read. `GroundLight` already uses one.

Any other number is drawn as dust. Kinds 3 to 7 are not on any map yet.

Give `LandMaterial` the generator's fall risk as well, and it marks sheltered ground: 48 or less, where level ground has 96. That ground is darker, with an uneven `ASH_LIGHT` line around it and a darker rim inside the line, like the shadow of a ledge. The line alone shows shelter on ground that is already dark. Molten slag is never marked, because no crew can stand on it. It is never pink, blue, striped or perfectly round, so it cannot pass for a landing zone or a shield.

- To add a kind, draw its pattern in [`terrain.py`](terrain.py) and add its colours to `LandMaterial`, in the generator's order. `terrain_tests.gd` compares the two.
- Each pattern keeps a set average, so that detail never makes the ground lighter as a whole.
- Landing zones can fall anywhere, so keep every ground dark enough for `DANGER` to have 3:1 contrast on it, measured in the game's light. Lit ground looks brighter than its palette colour. Use `ASH_LIGHT` only for thin lines and small shapes, such as rocks and crater rims, never for a large area.
- The four rocks in `game/art/terrain/` are decoration. They stay under 1 metre tall, because taller ones hide slag and landing zones behind them. Keep them off the landing site.

## Effects

The full list of accessibility rules is in [docs/accessibility.md](../docs/accessibility.md).

- **Flashes:** no more than 3 bright flashes in any one second across the whole screen, at every game speed. When the limit is reached, play the effect without its flash. Ask `FlashLimit.allow()` before every large flash, and never flash in `SLAG_DULL`, because the limit for saturated red is stricter.
- **Reduced motion:** every effect has a version that gives the same information without flicker, shake, spreading rings or moving stripes.
- **Landings past the limit:** they show only a dim ring, a thin dim streak, the crater and the metal. Their colours are too dark to be part of a flash (`SlagEffects.dimmed()`), and nothing covers the white-hot metal and uncovers it again. So any number of pieces can land together, however the rules place them.
- **Close to the camera:** the bright parts of an impact are drawn smaller when the camera is nearer than 60 metres, so they never fill the screen. The closest zoom may be 24 metres. Measure the flashes again before it goes closer.
- **Huge slag:** size 4 is larger, but its ring and thin streak are no wider and its crater no taller than at size 3.
- **Nothing lingers:** smoke from an impact is gone within 2 seconds. A crater or the glow of the metal shows what lasts.
- **Weather:** flat marks that lie on the ground ([`GroundWeather`](../game/art/weather/ground_weather.gd)), in a shape of its own for each kind: wavy bars for acid fog, frost stars for a cold snap, swarms of pointed grains for a dust storm, arrows for a gale and small suns for a solar flare. While it is only forecast, the marks wait outside the map. Once it is here, they cover the ground. Acid fog leaves the shelter and working shields clear, so a place without bars is safe. The marks lie under landing zones and keep off the outlines of blasts. Weather never tints, brightens or covers the whole view, because that would hide slag, could flash and cost a phone too much.
- Prefer a few small, solid, low-poly chunks and sparks to large, soft smoke. Use unlit materials. Do not use particle lights, shadows or effects that read the screen behind them.

These limits keep phones fast. They are guesses until a real phone is measured. The triangles and textures that models may use are in [docs/performance.md](../docs/performance.md).

| What | Limit |
| --- | --- |
| See-through effects at the closest zoom | One full screen in total, counting every overlapping layer |
| Particles | About 40 for each impact and 200 at once. Test with 4 impacts together |
| Smoke puffs | About 6 for each impact |
| Walkers | About 10 on screen |

## Models

- Use `.glb`, with 1 unit to 1 metre, the origin at ground level in the centre, and the front facing +Z. Things that fly have their origin in the middle.
- One map tile is 4 metres, so a region is 256 metres across.
- Repaint pack models in the palette before adding them. A model in its original colours is not finished.
- Name files after what they are in the game, in `snake_case`, such as `landing_pad.glb`.
- Keep each pack, or each person's set of work, in its own folder, such as `game/art/kenney/`. Give the folder one row in the credits for each source.
- Only the art lead changes `palette.gd`, because every model depends on it. Ask if a colour is missing.

| Pack | Author | Licence on its page |
| --- | --- | --- |
| [Space Kit](https://kenney.nl/assets/space-kit) | Kenney | CC0 |
| [Space Base Bits](https://kaylousberg.itch.io/space-base-bits) | Kay Lousberg | CC0 |
| [Sci-Fi Essentials Kit](https://quaternius.com/packs/scifiessentialskit.html) | Quaternius | CC0 |

The licence file inside each download also says CC0.

### Repainting a pack model

1. Unpack the packs into folders called `kenney`, `kaykit` and `quaternius`, outside this repository.
2. Add the model to a file in [`repaint/`](repaint). Each file fills the folder of the same name in `game/art/`, and pairs each original colour with a palette colour.
3. Run `python3 art-source/repaint.py <that folder>`. It needs numpy and Pillow.
4. Look at the result in Godot, then add its credits row.

All models share one material and two tiny textures: `palette.png` for paint and `palette_glow.png` for light. The script draws both from `palette.gd`, so run it again after changing a colour, and never edit them by hand. The textures have 32 places, one for each colour in the order of `palette.gd`. Add new colours at the end, so that finished models keep theirs.

Colours listed under `glow` give off light and show their exact colour in any lighting. Set `join` for a model made of several parts that never move on their own, so that it takes one draw call.

### Models made in Blender

Slagfall's own crews, buildings and devices are built in Blender by the scripts in [`models/`](models), so anyone can change one and get the same file as everybody else.

1. Install Blender as a Python module, in a virtual environment outside this repository: `pip install bpy==5.3.1 numpy pillow`. It needs Python 3.13 and about 1 GB.
2. Add a function to one of the files, and to its `MODELS` list. [`kit.py`](models/kit.py) has the shapes, and explains the directions.
3. Run `python3 art-source/models/build.py <name>`. Add `--blend file.blend` to open the result in Blender. The game reads only the `.glb` files, so bring any change back into the script.
4. Import the project in Godot, and look at the model with [`preview.gd`](models/preview.gd), at the closest and the farthest zoom, in colour and in grey. A player must know it by its outline alone.

Every model shares one material, [`model.tres`](../game/art/surface/model.tres). It takes the colour from the palette, and [`surface.png`](../game/art/surface/surface.png) lays joints, bumps, dirt and chipped paint over it. [`surface.py`](models/surface.py) draws that sheet. The kit also saves how much light reaches each corner, which edges are worn, and how much soot is on it. Colours with a meaning, lamps and hot slag stay plain, so that they always look the same.

In the `.import` file of a new model, set `import_script/path` to `res://art/surface/import_model.gd`, which gives it that material, and `meshes/generate_lods` to `false`, because Godot's simpler versions lose lamps and limbs.

The kit stops when a model has more triangles than its limit, or uses a colour with a meaning without saying so. A model that can be destroyed also gets a version whose name ends in `_broken`.

## Icons

The icons in `game/art/icons/` are for buttons and panels. [`icons.py`](icons.py) holds their shapes and draws them in the palette. Change the script and run `python3 art-source/icons.py`, never edit the SVG files by hand.

- Show them at 24 layout units or larger. The puffs over hot slag must be easy to count, because they tell the steps of heat apart without colour.
- Give each icon its own outline, and look at it in grey at 24 units before adding it.
- Import them as `DPITexture`, which Godot redraws sharply at every screen scale. It does not work on 3D labels.

### Plates, line icons and the font

The interface is made of bolted steel plates.

- [`plates.py`](plates.py) draws `game/art/plates/`. Each plate is 48 by 48 units. Use it in a `StyleBoxTexture` with texture margins of 12 on every side. Tile `warning` from side to side with `AXIS_STRETCH_MODE_TILE_FIT`, and stretch all the others. No plate may be smaller than 24 units.
- `panel` has rivets and wants at least 48 units of height. `panel_low`, `notice`, `machines`, `text_box`, `tag` and `tag_chosen` have smaller cuts for small things.
- `button_chosen` has a light strip along its top, which tells it apart without colour, so keep words 5 units from the top. `button_main` is for the main action of a panel. `notice` also carries hints.
- `warning_friendly` and `machines_friendly` take the place of `warning` and `machines` while `Palette.colour_blind_friendly` is on.
- Words on a plate are `#efe8d4`, and `#a6a7a2` on `button_off`. The script prints both, and stops when words have a contrast below 4.5 to 1 on any plate.
- [`line_icons.py`](line_icons.py) draws `game/art/line_icons/`, white icons for buttons. Show them at 16 units or larger, in the colour of the words beside them, and only on a dark plate.
- The font is Saira Semi Condensed, in `saira_semibold.ttf` and `saira_bold.ttf`, cut by [`make_saira.py`](fonts/make_saira.py). Add no more weights, because each costs memory. Its digits differ in width, so switch on the feature `tnum` for clocks and counters. It has no Cyrillic, Greek or ◆, so it needs fallback fonts.

## App icon

The icon is the broken moon, chosen by the project owner. `app_icon/render.py` draws it in Blender as `moon.png`, and `app_icon/make.py` makes every size from that. Change the scripts, never the finished files in `game/art/app_icon/`.

- `icon.png` is for Linux, Windows and the game's window. `export/` holds the files that go into the Mac and Android builds only, so Godot does not import them.
- Android cuts the icon to its own shape. Only the middle 66 of its 108 units is always visible, and the moon and its pieces stay inside it.
- `app_icon/one_colour.py` draws the one-colour version that Android tints to match the phone's theme. It is traced from the full icon: same cracks, same pieces. Keep the two alike. It also holds one-colour versions of five other icons, for a later choice of icon in the settings.
- `make.py <folder>` also makes the pictures for Google Play (512 pixels) and Apple (1024 pixels).

## Sound

- Every event the simulation sends needs something the player can see or hear. An event with neither is a bug.
- Anything important needs both, so the game can be played on mute and by players who cannot hear.
- Low, heavy sounds belong to slag. Short, dry clicks belong to the interface. Human voices and radio chatter belong to crews.
- Use `.wav` for short effects and `.ogg` for music and loops. Export at 44.1 kHz, and use mono for anything placed in the world.
- Vary sounds that repeat often. The same impact ten times in a row sounds broken.
- No hiss, static or steady noise. Build sounds from notes, such as struck stone, metal, wood or glass. Noise is only for the first instant of a crack.
- A phone speaker plays almost nothing below 250 Hz. A low sound needs overtones above that to be heard at all.

### Effects

Most effects are generated with Stable Audio 3 and picked from several takes. `audio/prepare_effects.py` trims the picked recordings, sets their loudness and writes them into the game. The full recordings are too large for this repository. `audio/records/` holds the description, model and seed that made each one.

We release our rights in these files under CC0. AI-made audio may have no copyright in some countries. We made them under the Stability AI Community License, which bars us from using them to build foundational AI models: https://stability.ai/community-license-agreement

`audio/make_places.py` makes the background sounds. All of these scripts need numpy, and most need ffmpeg.

1. Change the effect's row in the `EFFECTS` table. It sets how loud the sound is and which takes are used. Set loudness only there. The `SPEEDS` table plays one take at slightly different speeds, for sounds that repeat often and have few takes.
2. Run `python3 art-source/audio/prepare_effects.py <folder with the recordings> <name>`. Several versions of a sound end in `_1`, `_2` and so on, and the game picks between them.
3. Import the project in Godot, then run the check, which plays every example event in `crates/sim/FORMATS.md`:

```sh
godot --headless --path game --script ../art-source/audio/check_sound.gd
```

`game/audio/game_sound.gd` picks the sound for each event. An event with a silent answer must be listed there with a reason.

### Places

`audio/make_places.py` makes the background sounds, and `game/audio/place_sound.gd` plays them from the snapshot. The music leads, so they stay at least 15 dB under it. They have their own bus, `Places`.

| Sound | Heard |
| --- | --- |
| `wind_*` | Everywhere. Each kind of land has its own, chosen with `PlaceSound.land`. It stays `open` until the game draws the planet's land |
| `pad_hum`, `pad_hum_hurt` | At the pad. It is hurt with a third of its health or less |
| `work_gather`, `work_repair` | Where a crew is at work. Silent while paused |
| `shield_hum` | At a shield that protects now. Silence means that it does not |
| `slag_hot` | At slag that still holds rare metal, quieter at each step of heat |

- In a pause, every place falls silent once the game draws fewer frames, and goes on from the same moment with the run. Playing them costs a phone work. The music plays on, so that a pause is never empty.
- Everything but the wind gets louder as the camera comes closer. Only the closest few of each kind play.
- Each sound has several versions, and the game picks between them. The wind and the pad also change slowly to another version every minute or so. To add a version, add a line to `LOOPS`.
- Never fill a place with steady noise, because players hear it as static. Build it from things they can recognise, such as gusts that whistle, insects, bubbles, embers and engines. The script stops if a sound is too much like static.
- Steady notes are D or A, which fit all of the music. Tunes belong to the music. A shield follows the notes of `shield_ready` instead.
- The loops of work sites have no separate hits. Those belong to events in `game_sound.gd`, or the two sound like a mistake.
- `audio/prepare_places.py` turns a generated recording into a loop at the same level. A loop that is too much like static needs a reason in its `ALLOWED` table. How each recording was generated is in `audio/records/`, and it needs its own row in `CREDITS.csv`.
- Leave out lone sounds that nothing on screen explains, such as a far-off creak, a drip or a ping. Players hear them as random noise.
- Keep the wind a little lonely. Warmth belongs to the pad and to crews.
- After a change, import the project and run `godot --headless --path game --script ../art-source/audio/check_places.gd`.

### Music

One whole track plays at a time, and `game/audio/run_music.gd` fades it into the next as the phase changes. There is no silence in between.

| Track | Heard |
| --- | --- |
| `calm_1` to `calm_5` | In the calm |
| `warning` | While slag is on its way |
| `fall` | While slag comes down |
| `salvage` | During the race for metal |
| `menu` | In the menu, and after the end of a run |
| `win`, `loss` | Once, when a run ends |

- A calm goes on with the track of the last one, from where it stopped. When that track ends, the next one starts. To add a calm track, add `calm_6.ogg`.
- Only the track that plays and the next one are in memory. Playing one track also costs a phone less than layers do.
- All of the music is generated with Stable Audio 3 and picked from several takes. `audio/prepare_track.py` cuts a recording, makes loops and sets the loudness: -20 LUFS for calm, menu and loss, -18 for warning, salvage and win, and -16 for the fall.
- `audio/records/` says how each track was made. The `edited` line there is the command that made the file in the game.
- A loop sounds best when it is a whole number of bars. Give `--loop` its length in seconds.
- `win` and `loss` start with about 2 silent seconds, because `run_survived` or `pad_lost` plays at the same moment. The menu's music follows them.
- Music is most of the size of the game's sound, so keep an eye on it when you add a track.

## Licences and AI

- Use CC0 first and CC BY with credit second. Fonts use the Open Font License.
- Do not use anything non-commercial, no-derivatives or of unknown origin.
- AI tools may make any kind of art or sound, including models. The tool's terms must allow the result to be shared under one of the licences above.
- Set `ai_made` to `yes` for anything an AI tool made, and name the tool in the `source` column. Steam requires AI-made content to be disclosed.
- AI-made work follows the same palette, shape and size rules as everything else.
