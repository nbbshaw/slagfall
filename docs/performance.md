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

## Budgets for models

All of these are *guesses*, set from the readings below. They leave room for textures and more detail than the first models had.

| One model | Triangles in the file | Draw calls |
| --- | --- | --- |
| One tile of belt, pipe, road or wall | 150 | 1 |
| Crews, small machines and carried goods | 1,000, and at most 500 drawn from the usual distance | 1 |
| Vehicles and buildings | 2,500 | 1 |
| Landmarks, one or two on screen | 6,000 | 1 |

- **On screen:** 120,000 triangles for all models together. The rest of the 200,000 is for land, effects and controls.
- **Moving parts:** each adds one draw call.
- **Simpler versions for a distance:** make them by hand. The ones Godot makes by itself take the limbs and lamps off these models.
- **Textures:** 10 MB of graphics memory for all models together, on shared sheets with one shared material. Import them as "VRAM Compressed" with mipmaps. A sheet of 2048 by 2048 pixels without transparency then takes 2.8 MB instead of 22.4, and one of 1024 takes 0.7 MB instead of 5.6.
- **Texture reads:** one more for each pixel of a model. The ground fills the screen, so a new read there has to replace an old one.
- **Bumps:** only within that one read, and only if pictures from the usual distance show the need. Otherwise bake shading into the sheet.
- **If memory goes over the target,** halve the sheets before cutting shapes. A lower map resolution did not help.

## Measured on a phone

All of this is from one Pixel 11 Pro XL with Android 17, on 30 December 2026.

### A whole run

Build d824c23: one run of all six falls, 23 minutes. The generated land, finished models and effects were not in this build. The phone was charging, so battery use is unknown.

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
| Processor use | 44 to 55% of one core playing, 44% paused | Paused: missed, fixed since |

### Pausing

Build b6e6fa5, which draws 15 frames a second from 1.5 seconds after the last touch while nothing moves. Not charging, about 30 seconds each.

| What | Processor use, of one core | Frames a second |
| --- | --- | --- |
| Playing, warning and fall | 65% | 60 |
| Playing, music on | 65% | 60 |
| Playing, music off | 63% | 60 |
| Paused | 32% | 15 |
| Paused with "More" open | 31% | 15 |

Paused is 49% of playing, so the target is only just met. One reading is too little to say what music costs.

### The second timing build

Build 7fc1649, made only for timing, from [pull request 141](https://github.com/nbbshaw/slagfall/pull/141). It ran at a limit of 60 frames a second, plugged in, and went through the first three stages twice, the second time backwards. Both times agreed within 0.1 ms, so these figures can be compared. The stages stood still for 20 seconds each.

| Region screen | Frames over 33 ms | Graphics time a frame |
| --- | --- | --- |
| Land and models off | 0 of 2,400 | 9.0 ms |
| Land on | 0 of 2,400 | 11.8 ms |
| Land and models on | 0 of 2,401 | 11.8 ms |
| A whole fall, land and models on | 2 of 4,613, the slowest 35 ms | 9.0 ms |

| Map resolution, land on | Graphics time a frame |
| --- | --- |
| Full | 11.8 ms |
| Three quarters | 8.3 ms |
| Six tenths | 7.1 ms |

| Other | Result |
| --- | --- |
| Paused at 15 frames a second, four sounds playing | 30% of one core |
| The same with every sound stopped | 19% |
| First zoom into a region | slowest frame 28 ms. The freeze is gone |
| Opening the globe | **two frames over a second, 1,286 and 1,080 ms** |
| Memory, empty screen | 448 MB |
| Memory, region screen with land on, after all the stages | **672 MB**, the same at every map resolution |

### The first timing build

Build 9e09264, made only for timing, from [pull request 103](https://github.com/nbbshaw/slagfall/pull/103). The region screen stood still on a paused run, with 12 or 13 piles, for 20 seconds each. Nothing fell and the camera did not move.

| Region screen | Frames over 33 ms | Triangles | Draw calls | Memory |
| --- | --- | --- | --- | --- |
| Land and models off | 0 of 1,223 | 10,068 | 57 | 599 MB |
| Land on | 0 of 2,379 | 21,854 | 61 | 599 MB |
| Land and models on | **12 of 1,184** | 23,808 | 59 | **615 MB** |

Do not compare these three by frame time. The build had no frame limit, so frames waited for the 120 Hz screen and took either 8.3 or 16.7 ms, and the phone changes its clock speed as it goes. The middle frame of each fits 60 frames a second.

| Planet | Result |
| --- | --- |
| Making a globe, any size | 35 to 41 ms, slowest 60 ms |
| Making a region with its scenery | 108 to 132 ms, slowest 151 ms |
| Land ready during the zoom | after 117 to 184 ms. The camera can wait for 720 ms |
| Globe standing still | 13 of 1,182 frames over 33 ms, 92,670 triangles, 18 draw calls, 559 MB |
| First zoom | **one frame of 1,006 ms** |
| The other 11 zooms | slowest frame 34 ms |

What Android says the memory was used for, in MB:

| | Empty screen | Region screen, land and models on |
| --- | --- | --- |
| Program memory (native heap) | 142 | 243 |
| Graphics memory | 229 | 302 |
| Code | 60 | 61 |
| Everything | 448 | 615 |

## Measured on a computer

Measured on 30 December 2026 on a Linux computer without a graphics card, so the counts carry over to a phone but the times do not.

| What | Result |
| --- | --- |
| Android download | 41 MB, most of it Godot |
| One step with 3 crews | about 0.1 ms |
| One step with 100 crews | about 1 ms. Half is copying the snapshot into Godot, most of the rest is updating the map |
| Fall loop, first warning | 59 draw calls, 8,400 triangles |
| Fall loop, end of a run with all metal left lying | 93 draw calls, 14,800 triangles |
| One crew figure | 288 triangles |
| One walker | 7,494 triangles in the file, about 3,100 drawn from the usual camera distance, and 2 draw calls |
| 100 walkers | 229 draw calls and 313,000 triangles, with the controls |

## What this means

- **The fall loop is light enough for a fast phone.** Nothing here should delay the first playtest. A cheaper phone still has to be tried.
- **Generated land and the first finished models are smooth enough to switch on.** The slow frames of the first build did not come back, not even during a fall. When to do it is a design choice.
- **Land is the dearest thing on the screen,** at 2.7 ms of graphics time. The models cost nothing that could be measured.
- **A cheaper phone may need a lower map resolution.** Three quarters saves 30% of the graphics time. It does not save memory.
- **Memory is over its target** once the globe and a region with land have been shown. This is the largest open problem for phones with little memory.
- **Sound takes more than a third of the processor use in a pause.**
- **Opening the globe freezes twice for about a second.** Preparing the shaders there cured the first zoom, but the wait only moved.
- **Pausing now halves the processor use**, with nothing to spare. Anything that keeps working during a pause will miss the target.
- **At least two thirds of the memory is there before anything is drawn.** On a computer, an empty Godot project uses about as much as this game does at that point, so most of it is probably the engine and the graphics driver. The game's own share is what comes on top, 168 MB in the first timing build and 224 MB in the second, and that is what to watch.
- **Limit the walker to about 10 on screen.** A crowd needs a model that draws 500 triangles or fewer from the usual distance, in one call with `MultiMesh`. From the usual distance a walker is about a dozen pixels tall, so most of its triangles are smaller than a pixel.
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
