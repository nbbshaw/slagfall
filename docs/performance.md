# Running well on phones

The game must stay smooth on an ordinary Android phone, without draining it. One phone has been measured so far, and it is among the fastest sold. The targets marked *guess* stay guesses until a cheaper phone has been tried.

## Targets

| What | Target | Why |
| --- | --- | --- |
| Smoothness, milestone 2 | 60 frames a second. At most 1 frame in 100 takes longer than 33 ms | *Guess*. The fast phone does far better, so this leaves room for slower ones |
| Smoothness, hundreds of colonists | Never below 30 frames a second for long | *Guess* |
| Worst case | Far fewer than 1 frame in 4 over 50 ms | Google Play counts a session as [slow](https://developer.android.com/games/optimize/vitals/slow-session) past that |
| Work per simulation step | 4 ms on the phone, for simulation and map together | *Guess*: a quarter of a frame at 60 a second |
| Drawing | 200,000 triangles and 150 draw calls a frame | *Guess*. An Arm demo with crowds drew about [210,000 at 30 frames a second](https://developer.android.com/games/optimize/geometry) |
| Memory | 600 MB for the whole app | *Guess* |
| Start | The menu shows within 3 seconds | *Guess* |
| Battery | 15% an hour while playing | *Guess* |
| Paused | At most half the processor use of playing | *Guess* |
| Download | 100 MB | Half the size at which Google Play [warns people on mobile data](https://support.google.com/googleplay/android-developer/answer/9859372) |

## Measured on a phone

Build d824c23 on a Pixel 11 Pro XL with Android 17, on 30 December 2026: one run of all six falls, 23 minutes. The generated land, finished models and effects were not in this build. The phone was charging, so battery use is unknown.

| What | Result | Target |
| --- | --- | --- |
| Frame rate | 60 a second, held by the cap. The screen stayed at 120 Hz | Met |
| Frames over 17 ms | 1.11% of 83,586. Taking screenshots probably caused some | |
| Frames over 33 ms | 0.02% | Met |
| Frames over 50 ms | 2 frames | Met |
| Slowest stretch, the last fall with many piles | 1.42% over 17 ms, none over 33 ms | Met |
| Falls at 4x speed | No slower than at normal speed | |
| Memory | 552 MB after starting, 503 MB at the end of the run | Met, with little room |
| Heat | No warning from Android. The battery went from 30.7 to 33.8 °C in 10 minutes and ended at 31.2 °C | |
| Menu shows after a cold start | 2.1 to 2.8 seconds, measured once | Met |
| Processor use | 44 to 55% of one core playing, 44% paused | **Paused: missed** |

## Measured on a computer

Measured on 30 December 2026 on a Linux computer without a graphics card, so the counts carry over to a phone but the times do not.

| What | Result |
| --- | --- |
| Android download | 36 MB, most of it Godot |
| One step with 3 crews | about 0.1 ms |
| One step with 100 crews | about 1 ms. Half is copying the snapshot into Godot, most of the rest is updating the map |
| Fall loop, first warning | 59 draw calls, 8,400 triangles |
| Fall loop, end of a run with all metal left lying | 93 draw calls, 14,800 triangles |
| One crew figure | 288 triangles |
| One walker | 7,494 triangles in the file, about 3,100 drawn from the usual camera distance, and 2 draw calls |
| 100 walkers | 229 draw calls and 313,000 triangles, with the controls |

## What this means

- **The fall loop is light enough for a fast phone.** Nothing here should delay the first playtest. A cheaper phone still has to be tried.
- **Pausing should save power, and does not.** The game draws just as many frames while nothing moves. Drawing fewer while paused should fix it.
- **Memory is close to the target before the land and models are switched on.** Nobody knows yet what fills it. Find out before adding much more.
- **Limit the walker to about 10 on screen.** A crowd needs a model of 500 triangles or fewer, drawn in one call with `MultiMesh`. From the usual distance a walker is about a dozen pixels tall, so most of its triangles are smaller than a pixel.
- **Hundreds of colonists need a lighter snapshot.** Its cost grows with every crew, and all of it lands in one frame. Solve this in milestone 3, not before.

## How to measure

On a computer, after `python3 builds/build_library.py --release`:

```sh
godot --headless --path game --script ../tools/measure_performance.gd   # time per step
godot --path game --script ../tools/measure_performance.gd              # what is drawn
```

To try a crowd, temporarily add crews to the rules in `game/data/`. The rules allow 100.

On a phone, use a release build. With the phone connected to a computer, `adb shell dumpsys SurfaceFlinger --timestats` and `adb shell dumpsys meminfo io.github.nbbshaw.slagfall` give frame times and memory. By hand, play for 10 minutes, including one whole fall, starting with a full battery and a cool phone. "More" shows the phone's model, the frame rate and the slowest recent frame. Write those down at the start and the end, with the battery used and whether the phone got hot. Emulators only show that the game starts, never how fast it is.

Measure again when a change adds a model, an effect or a new kind of thing in the snapshot, and update this page.
