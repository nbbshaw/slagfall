Packaging for each platform. The Builds lead owns this folder.

## Run the game on your computer

```sh
python3 builds/build_library.py   # after every change to the Rust code
godot --path game
```

This builds `crates/bridge`, which holds the simulation and planet code, and puts it in `game/bin/` where Godot looks for it. Git ignores that folder.

## Automatic builds

Every pull request and every merge to `main` runs [builds.yml](../.github/workflows/builds.yml):

1. Build the Rust library for each system, including iPhone.
2. Export the game for Windows and Linux on ARM and x86, for Mac, and for Android.
3. Start each exported game on its own system and check that the Rust library runs and the simulation gives the checksum in `crates/sim/tests/platform_check.json`. Android uses an emulator.
4. Offer one download for each system at the bottom of the run's page.

Downloads from `main` last 30 days. You must be signed in to GitHub to get them.

## Limits

- Nothing is signed for a store yet. Windows and Mac warn before opening the game.
- Every Android build has a new test key, so remove the old build from the phone before installing a newer one.
- iPhone code is only compiled. Packaging it needs an Apple developer account.
