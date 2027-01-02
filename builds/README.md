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

`main` runs [builds.yml](../.github/workflows/builds.yml) after merges, and a pull request runs it only with the label `full build`. When merges come quickly, `main` skips to the newest commit, so not every commit there has downloads. The steps are:

1. Build the Rust library for each system.
2. Export the game for Windows and Linux on ARM and x86, and for Android.
3. Start each exported game on its own system. Check that the Rust library runs and the simulation gives the checksum in `crates/sim/tests/platform_check.json`. Android uses an emulator, which also runs the planet tests.
4. At the same time as step 3, offer one download for each system at the bottom of the run's page. Phones need `Slagfall-android-arm64.apk`. Unless you test for the project, take one from a run with a green check mark, because in other runs a check has failed or is still going.

[apple.yml](../.github/workflows/apple.yml) does the same for Mac, and compiles the iPhone code. Hosted Macs are often busy, so merges and test builds do not run it. The playtest release below runs it on its commit and stops if it fails. To run it at any other time, open "Apple builds" under Actions and choose "Run workflow", for example after a change that could behave differently on a Mac.

Downloads from `main` last 30 days. You must be signed in to GitHub to get them.

## Playtest releases

Testers without a GitHub account need a release. Start [playtest.yml](../.github/workflows/playtest.yml) by hand with a number and a commit of `main` whose checks passed. It first runs the Mac and iPhone checks on that commit, which takes about 15 to 60 minutes. If they pass, it reuses the tested Windows and Android files, and makes a draft unless you choose to publish. If GitHub had no free Mac, choose "Re-run failed jobs" on the run's page. [playtest_notes.md](playtest_notes.md) is the text that testers see.

Publishing makes the tag `playtest-N`. GitHub may refuse that when the workflow files have changed on `main` since the chosen commit. If it does, push the tag for that commit yourself, then start the workflow again.

## Android test key

Android installs a newer build over the old one, and keeps the saves, only if both have the same key. Phone apps from `main` are signed with one lasting test key. It is only for test builds, never for a public release.

- The key is the secret `ANDROID_TEST_KEY` in the GitHub environment `android-test-key`, which must be limited to `main`. Pull requests then cannot read it, whatever they change, and keep a throwaway key. Without the secret, `main` does too.
- [sign_trial.yml](../.github/workflows/sign_trial.yml) signs the app of a pull request's passed checks, for a trial that is not merged. The pull request needs the label `full build`, because only a full run makes an app. Start it by hand on `main` with the run's number.
- [make_test_key.ps1](make_test_key.ps1) makes the key on Windows. The owner of the repository keeps the file. If it is lost, make a new one and remove the app from the phone once.

To set it up, the owner of the repository does this, in this order. GitHub makes the environment without a limit when `main` first uses it, and a key added before the limit could be read from any branch.

1. In the repository's Settings, open Environments and then `android-test-key`. Create it if it is missing.
2. Under "Deployment branches and tags", choose "Selected branches and tags" and add `main` as the only rule.
3. Run `make_test_key.ps1` in PowerShell. It saves the key file and copies the secret.
4. In the same environment, add an environment secret named `ANDROID_TEST_KEY` and paste. Never add it as a repository secret, because every branch could read that.

Afterwards, the job "Offer the downloads" on `main` must show a certificate, not "No lasting key here".

## Repeatable builds

The same commit gives the same Rust library in any folder, because `build_library.py` leaves local folder names out. F-Droid relies on this. The library also holds the name of its commit, which it reads from Git, so that a saved run says which build made it. It ends in `-changed` if the Rust code has changes that are not committed. To check that builds repeat, build with `--release` in two copies of the repository and compare the files in `game/bin/`.

## F-Droid trial

[fdroid.yml](../.github/workflows/fdroid.yml) builds the Android app with F-Droid's own tools, from the draft recipe in `docs/release/`. It compiles the engine from source, which is slow, so start it by hand. It also runs on pull requests that change the recipe or the trial itself, if they have the label `full build`. It publishes nothing and does not block a merge.

## Limits

- Nothing is signed for a store yet. Windows and Mac warn before opening the game.
- Android builds of pull requests have a new throwaway key each, so remove the old build from the phone before installing one. Removing it deletes its saves and play logs.
- iPhone code is only compiled. Packaging it needs an Apple developer account.
