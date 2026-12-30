Packaging for each platform. The Builds lead owns this folder.

## Run the game on your computer

```sh
python3 builds/build_library.py   # after every change to the Rust code
godot --headless --path game --import   # the first time, and after changes to scenes or art
godot --path game
```

This builds `crates/bridge`, which holds the simulation and planet code, and puts it in `game/bin/` where Godot looks for it. Git ignores that folder.

To export, install Godot's export templates, then build the smaller and faster release library first:

```sh
python3 builds/build_library.py --release linux.x86_64
builds/export_game.sh godot linux-x86_64
```

The download appears in `dist/downloads/`. Both scripts list the other platforms.

## Automatic builds

Every pull request runs [builds.yml](../.github/workflows/builds.yml), and so does `main`. When merges come quickly, `main` skips to the newest commit, so not every commit there has downloads. The steps are:

1. Build the Rust library for each system.
2. Export the game for Windows and Linux on ARM and x86, and for Android.
3. Start each exported game on its own system. Check that the Rust library runs and the simulation gives the checksum in `crates/sim/tests/platform_check.json`. Android uses an emulator, which also runs the planet tests.
4. Offer one download for each system at the bottom of the run's page. Phones need `Slagfall-android-arm64.apk`.

[apple.yml](../.github/workflows/apple.yml) does the same for Mac, and compiles the iPhone code. It runs on every merge to `main`, and on pull requests that change the builds. It does not block a merge, because hosted Macs are often busy.

Downloads from `main` last 30 days. You must be signed in to GitHub to get them.

## Playtest releases

Testers without a GitHub account need a release. Start [playtest.yml](../.github/workflows/playtest.yml) by hand with a number and a commit of `main` whose checks passed. It reuses the tested Windows and Android files, and makes a draft unless you choose to publish. [playtest_notes.md](playtest_notes.md) is the text that testers see.

Publishing makes the tag `playtest-N`. GitHub may refuse that when the workflow files have changed on `main` since the chosen commit. If it does, push the tag for that commit yourself, then start the workflow again.

## Repeatable builds

The same commit gives the same Rust library in any folder, because `build_library.py` leaves local folder names out. F-Droid relies on this. The library also holds the name of its commit, which it reads from Git, so that a saved run opens only in the build that made it. It ends in `-changed` if the Rust code has changes that are not committed. To check that builds repeat, build with `--release` in two copies of the repository and compare the files in `game/bin/`.

## F-Droid trial

[fdroid.yml](../.github/workflows/fdroid.yml) builds the Android app with F-Droid's own tools, from the draft recipe in `docs/release/`. It compiles the engine from source, which is slow, so start it by hand. It also runs on pull requests that change the recipe or the trial itself. It publishes nothing and does not block a merge.

## Limits

- Nothing is signed for a store yet. Windows and Mac warn before opening the game.
- Every Android build has a new test key, so remove the old build from the phone before installing a newer one.
- iPhone code is only compiled. Packaging it needs an Apple developer account.
