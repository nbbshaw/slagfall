# Folder layout

Each folder has one owning area. The owning lead decides how it is organised inside, and other areas ask before changing it.

| Folder | Area | What goes there |
| --- | --- | --- |
| `crates/sim/` | Simulation | The rules of the game in Rust: falls, colonies, squads, saves |
| `game/data/` | Simulation | Buildings, units and events as data files |
| `crates/planet/` | Planet | Globe and local map generation in Rust |
| `game/scenes/`, `game/scripts/`, `game/project.godot` | Interface | Screens, input, camera and game flow in Godot |
| `game/text/` | Shared: Story owns `voices.csv`, `voices.json`, `people.csv` and `planets.csv`, Interface owns the other files | Every word the player reads, ready for translation |
| `game/art/`, `game/audio/`, `game/CREDITS.csv` | Art and sound | Finished assets and their credits |
| `art-source/` | Art and sound | Editable source files, such as Blender files |
| `builds/`, `.github/workflows/`, `game/export_presets.cfg` | Builds | Packaging and automatic builds for each platform |
| `docs/release/` | Release and community | Store requirements and the draft F-Droid recipe |
| The rest of `docs/`, `tools/`, files in the top folder | Shared | Any area may change these, in a separate small pull request |

`crates/bridge/` and `game/slagfall.gdextension` connect the crates to Godot. Builds owns their setup for each platform, and Simulation owns the functions the bridge exposes.

## Text files

`game/text/` holds one CSV file for each part of the game, so that people do not all edit the same one:

- `screen.csv` has buttons, warnings and notices. A new screen gets its own file, such as `menu.csv`.
- `voices.csv` has what the ship's computer, the crews and events say. `voices.json` says which lines fit which moment. A group of Tally's lines that jokes also names a `plain` line with the same facts, for players who turn the jokes down.
- `receipt.csv` and `receipt.json` have Tally's receipt at the end of a run. To add a line about something that is counted, put it under `facts` with the name of its count, and its words in the CSV file.
- `people.csv` has numbered lists: names, old jobs, reasons for coming and habits. A run remembers a person by those numbers, so add new entries at the end of a list, and never move or remove one.
- `planets.csv` has the names a planet can have. The seed picks one, so adding, moving or removing a name after a release that shows them would rename planets that players know.

Each CSV has the columns `keys`, `en`, one for each other language, and `_notes` for translators, which Godot ignores. Text that changes with a number also has a `?plural` column straight after `keys`.

- A key is a dotted name that starts with its file, such as `screen.phase.calm`. It is never the English text. In `voices.csv` it starts with the speaker instead, such as `tally.death.1`.
- Write whole sentences with named blanks, such as `{crew}`. Never build a sentence from pieces, because word order differs between languages.

## Where areas meet

- **Simulation and Planet:** Planet turns a seed into regions and local maps. Simulation reads those and never generates terrain itself.
- **Simulation and Interface:** Interface sends player commands and draws the state it gets back. It never changes simulation state directly.
- **Everyone and Art:** use placeholder shapes until an asset is ready. Do not wait for art.

Agree on a change to a shared boundary in an issue before either side builds on it.
