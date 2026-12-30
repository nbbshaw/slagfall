# Slagfall

A free, open source colony game about taking a hostile planet one region at a time, while molten slag rains from a shattered moon.

You are the elected governor. Scout a region, clear it, secure it against the falls, and settle people there. The slag is the main danger and the most valuable resource. Every run generates a new planet.

**Status:** early. You can try a rough test build of one region, made of simple shapes. [builds/README.md](builds/README.md#automatic-builds) says where the downloads are, and the [roadmap](ROADMAP.md) says what comes next.

## What it is built with

- [Godot 4.8](https://godotengine.org/download/archive/4.8-stable/), with GDScript for the interface and game flow
- Rust for the simulation and planet generation
- Planned for iOS, Android, Linux, macOS and Windows, on ARM and x86 for the three desktop systems

## Getting started

Install Godot 4.8 and [Rust](https://rustup.rs), then:

```sh
cargo test --workspace            # simulation and planet code
python3 builds/build_library.py   # build the Rust library for Godot
godot --path game --editor        # open the game project
```

[CONTRIBUTING.md](CONTRIBUTING.md) covers how to make a change, and [docs/layout.md](docs/layout.md) says what each folder is for.

## Ways to help

You do not need to write code. Useful things right now:

- Follow the steps above and [report](https://github.com/nbbshaw/slagfall/issues/new/choose) anything that fails or confuses you.
- Suggest an idea, or ask a question in [Discussions](https://github.com/nbbshaw/slagfall/discussions).
- Point us to free art or sound that fits. [CONTRIBUTING.md](CONTRIBUTING.md) lists the licences we can use.
- Pick a [good first issue](https://github.com/nbbshaw/slagfall/labels/good%20first%20issue), when one is open.

## Licence

Code is under the [Mozilla Public License 2.0](LICENSE). Art, sound and fonts keep their own free licences, listed file by file in [game/CREDITS.csv](game/CREDITS.csv).
