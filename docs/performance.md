# Running well on phones

The game must stay smooth on an ordinary Android phone, without draining it. Nobody has measured it on a real phone yet. Until then, the targets marked *guess* are starting points, and the first phone test should correct them.

## Targets

| What | Target | Why |
| --- | --- | --- |
| Smoothness, milestone 2 | 60 frames a second. At most 1 frame in 20 takes longer than 33 ms | *Guess* |
| Smoothness, hundreds of colonists | Never below 30 frames a second for long | *Guess* |
| Worst case | Far fewer than 1 frame in 4 over 50 ms | Google Play counts a session as [slow](https://developer.android.com/games/optimize/vitals/slow-session) past that |
| Work per simulation step | 4 ms on the phone, for simulation and map together | *Guess*: a quarter of a frame at 60 a second |
| Drawing | 200,000 triangles and 150 draw calls a frame | *Guess*. An Arm demo with crowds drew about [210,000 at 30 frames a second](https://developer.android.com/games/optimize/geometry) |
| Memory | 600 MB for the whole app | *Guess* |
| Battery | 15% an hour while playing, and less while paused | *Guess* |
| Download | 100 MB | Half the size at which Google Play [warns people on mobile data](https://support.google.com/googleplay/android-developer/answer/9859372) |

## Measured so far

Measured on 30 December 2026 on a Linux computer without a graphics card, so the counts carry over to a phone but the times do not. A phone will be slower.

| What | Result |
| --- | --- |
| Android download | 38 MB, most of it Godot. It was 32 MB before the first sounds and extra models |
| One step with 3 crews | about 0.1 ms |
| One step with 100 crews | about 1 ms. Half is copying the snapshot into Godot, most of the rest is updating the map |
| Fall loop, first warning | 59 draw calls, 8,400 triangles |
| Fall loop, end of a run with all metal left lying | 93 draw calls, 14,800 triangles |
| One crew figure | 288 triangles |
| One walker | 7,494 triangles in the file, about 3,100 drawn from the usual camera distance, and 2 draw calls |
| 100 walkers | 229 draw calls and 313,000 triangles, with the controls |

## What this means

- **The fall loop is light.** Nothing here should delay the first playtest.
- **Limit the walker to about 10 on screen.** A crowd needs a model of 500 triangles or fewer, drawn in one call with `MultiMesh`. From the usual distance a walker is about a dozen pixels tall, so most of its triangles are smaller than a pixel.
- **Hundreds of colonists need a lighter snapshot.** Its cost grows with every crew, and all of it lands in one frame. Solve this in milestone 3, not before.

## How to measure

On a computer, after `python3 builds/build_library.py --release`:

```sh
godot --headless --path game --script ../tools/measure_performance.gd   # time per step
godot --path game --script ../tools/measure_performance.gd              # what is drawn
```

To try a crowd, temporarily add crews to the rules in `game/data/`. The rules allow 100.

On a phone, use a release build. Play for 10 minutes, including one whole fall, starting with a full battery and a cool phone. "More" shows the phone's model, the frame rate and the slowest recent frame. Write those down at the start and the end, with the battery used and whether the phone got hot. Emulators only show that the game starts, never how fast it is.

Measure again when a change adds a model, an effect or a new kind of thing in the snapshot, and update this page.
