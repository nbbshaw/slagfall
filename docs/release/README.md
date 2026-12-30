# Releasing Slagfall

Groundwork for the public release, which is [milestone 5](../../ROADMAP.md). Nothing here has been submitted to a store. Store rules change often, so check them again before acting. Last checked: 30 December 2026.

## Rules for every release

- No ads, tracking or loot boxes.
- Every AI-made asset is marked in [game/CREDITS.csv](../../game/CREDITS.csv). Steam and itch.io require AI-made content to be disclosed.
- Every Android release is signed with the same key, wherever it is downloaded. Android refuses an update signed with a different key. The key never goes in this repository.
- The Git tag matches the version name, such as `v1.0.0`, and the Android version code goes up every time.

## F-Droid

F-Droid builds the game and the engine from source. [io.github.nbbshaw.slagfall.yml](io.github.nbbshaw.slagfall.yml) is a draft of the recipe. **It has not been run yet.** It follows the recipe of [another Godot and Rust game](https://gitlab.com/fdroid/fdroiddata/-/blob/master/metadata/org.seishingakuen.shougibu.yml) that F-Droid already ships.

What F-Droid asks for:

- At least six months of active public development. This repository became public on 30 December 2026.
- A working game, not a demo.
- Only free software in the app and its build tools. Store payment libraries, such as Google Play's, must stay out of this build.
- Store text and pictures in this repository, in the [Fastlane layout](https://gitlab.com/snippets/1895688).

### Make the build repeatable

F-Droid can publish the game under our own key, but only if its build matches ours byte for byte. This has to work for the first F-Droid release, because the key cannot be changed later.

The Rust library contains the paths of the folders it was built in, so two computers produce different files. On Linux, one code generation unit and `--remap-path-prefix` for the repository and Cargo folders gave identical files from two different folders. The Android build needs the same settings and its own test.

Put these settings in `builds/build_library.py`. Do not set `RUSTFLAGS` in the recipe, because Cargo would then ignore the script's flag for 16 KB memory pages, which Google Play requires.

### Keep the engine complete

Do not turn off engine modules in the Android export template to make it smaller. The Rust library looks up every engine class when it starts, and fails if one is missing.
