# Contributing to Slagfall

Thank you for helping. New here? Say hello or ask anything in [Discussions](https://github.com/nbbshaw/slagfall/discussions). Small fixes, such as a typo or an unclear step, need no issue first: open a pull request.

## Making a change

1. For anything beyond a small fix, pick or open an issue. For anything large, agree on the approach there first.
2. Branch from `main`, for example `sim/fall-forecast` or `ui/build-menu`. Start the name with the area you are working in.
3. Keep the change small and inside one area. If it needs another area to change, say so in the pull request and tell that area's lead. [docs/layout.md](docs/layout.md) lists the areas.
4. Run the checks below, then open a pull request.

`main` only takes pull requests. They are squashed into one commit, so the pull request title becomes the commit message.

## Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
python3 tools/check_credits.py
python3 builds/build_library.py
godot --headless --path game --import
tools/run_godot_checks.sh godot
```

New files named `*_tests.gd` in `game/scripts/tests/` are included automatically.

For now, these local checks decide each merge. They must pass on the exact commit that is merged. Reviewed pull requests are usually merged together in one batch, and then they must pass on the whole batch.

GitHub runs the same checks on `main` after each merge, and also builds the game and starts it on Windows, Linux and Android. If merges come quickly, it tests only the newest one. If `CI passed` fails on `main`, fix the cause or take it out before merging anything else. A build for the project's own testing can go out as soon as its files are there, if the local checks passed on that commit. Say what has not run yet. Give other people a build only from a commit where `CI passed`. Mac and iPhone are checked only before a release, or when someone starts `Apple builds` by hand.

GitHub does not test a pull request by itself, except for the quick checks on one from a fork. Add the label `full build` to run the full set, for example when a change could behave differently on another system, changes how the game is built, or needs a build that someone can download.

## Review

- Someone other than the author reviews every pull request. This includes changes written by AI agents, where a separate agent must do the review.
- Several agents may share one GitHub account, and GitHub does not let an account approve its own pull request. In that case the reviewer leaves a comment that starts with `Review: approved` or `Review: changes needed` and names the commit reviewed. A new push needs a new review.
- All review conversations must be resolved before a merge.

## Rules for the game

- **Nothing ignores the player.** Every action changes something they can see or hear straight away.
- **Every forecast forces a trade-off.** If one answer is always best, change the feature.
- **Hidden simulation is cut.** If players cannot notice a system, it does not ship.
- **There is always a way out.** Players can lose a lot, but never face a turn with no options.

Every screen and effect also follows the [accessibility rules](docs/accessibility.md).

## Rules for the code

- **The simulation is repeatable.** The same seed and inputs give the same result on every platform. In `crates/`, do not read the clock, use unseeded randomness, or depend on hash map order. Floating point results can differ between platforms, so prefer integers or fixed point for simulation state.
- **The simulation does not know about Godot.** `crates/sim` and `crates/planet` must build and test without the engine.
- **Content is data.** Buildings, units and events belong in `game/data/`, not in code.
- **Saves are versioned.** A change to saved data needs a way to load older saves.

## Art, sound and fonts

- Use CC0 first, CC BY with credit second, and the Open Font License for fonts. Do not add anything non-commercial, no-derivatives, or of unknown origin.
- Add every file to `game/CREDITS.csv` in the same pull request. One row may cover a folder with a pattern such as `art/kenney/*`.
- Set the `ai_made` column to `yes` for anything made with an AI image, sound or model tool. The credits and store pages rely on it.

## Using AI tools

You may use AI tools. You are still responsible for what you submit: read it, test it, and be ready to explain it. Mark AI-made art, sound and models in `game/CREDITS.csv` as described above.

## Licence of your contribution

By contributing code, you agree to license it under the [Mozilla Public License 2.0](LICENSE). Only submit work you have the right to share.
