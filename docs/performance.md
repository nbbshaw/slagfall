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
| Memory | At most 300 MB more than an empty screen, so about 750 MB in all on the phone measured here | *Guess*. It was 600 MB in all until the new look was measured at 650 to 717 MB, but about 450 of that is there before the game draws anything, and we can't change it. From February 2027 Google Play allows games [2.25 GB on a 4 GB phone](https://support.google.com/googleplay/android-developer/answer/18852573), counted differently |
| Start | The menu shows within 3 seconds | *Guess* |
| Battery | 15% an hour while playing | *Guess* |
| Paused | At most half the processor use of playing | *Guess* |
| Download | 100 MB | Half the size at which Google Play [warns people on mobile data](https://support.google.com/googleplay/android-developer/answer/9859372) |

## Budgets for models

All of these are *guesses*, set from the readings below. They leave room for textures and more detail than the first models had.

| One model | Triangles in the file | Draw calls |
| --- | --- | --- |
| One tile of belt, pipe, road or wall | 150 | 1 |
| A crossing of two belts, whole or broken | 190 | 1 |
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

All of this is from one Pixel 11 Pro XL with Android 17, on 30 and 31 December 2026 and 1 January 2027.

### Upgrade and Waves

Build bcfd610, a normal build with the new look, upgrades and waves switched on, played on a hard map on 1 January. It was charging, with the sound on, and the app's data was not cleared. Each row was measured once.

| What | Slowest frame | Frames over 33 ms | Processor use, of one core |
| --- | --- | --- | --- |
| First 5 seconds of New run | **450 ms** | 2 | |
| First 5 seconds after Play again | 158 ms | 3 | |
| First 5 seconds after Continue | 225 ms | 3 | |
| Playing at normal speed, 30 seconds | 33 ms | 0 | 66% |
| A fall, with the first finished gun and generator | none was slow | 0 | 62% |
| First wave, three machines | 33 ms | 0 | 63% |
| A fall at 4x speed, a shield breaks | 33 ms | 0 | 68% |
| A wave, two guns firing and one breaking | 33 ms | 0 | 61% |
| Closest zoom over about five craters, after the second fall | 33 ms | 0 | 60% |
| Closest zoom over craters and hot slag, after the third fall | 33 ms | 0 | 65% |
| Playing at 200% text, 9 seconds | 58 ms | 2 | 65% |
| Settings scrolling at 200% text | 117 ms | 4 | 60% |
| Credits scrolling at 200% text | 167 ms | 2 | 45% |
| Paused, 30 seconds, at 15 frames a second | 217 ms, once | | 18% |

The rows of falls, waves, craters and play at 200% text leave out the first moment after Resume, which takes one or two frames of 83 to 158 ms. Only play at 200% text had slow frames after that. The slow frames while scrolling come at the same kind of moment, when the game goes back from 15 to 60 frames a second.

Memory was 702 MB in the first fall and 704 MB after the third, so it does not grow during a run. The screen stayed at 60 Hz. Android gave no heat warning, and the battery reached 32.9 °C. Graphics times, later falls and a cold start were not measured.

### Later falls and large text

Build c5b1d87, the same check on the next version, played to the end of the seventh fall on 1 January.

| What | Slowest frame | Frames over 33 ms | Processor use, of one core |
| --- | --- | --- | --- |
| New run | 375 ms | 2 | |
| Continue | 308 ms | 2 | |
| Falls 4 to 7, some with machines, at 1x to 4x speed | 108 ms | 1 or 2 each time, all but one at Resume | 59 to 76% |
| Closest zoom over the craters after falls 5, 6 and 7 | 133 ms | 1, at Resume | 64 to 73% |
| Playing at 200% text | 108 ms | 3 | 60% |

| Memory | In all | Graphics part |
| --- | --- | --- |
| A continued run, text at 100% | 669 MB | 369 MB |
| Text set to 200% | **846 MB** | 526 MB |
| Text set back to 100% | 845 MB | 526 MB |

### The first run after installing

Builds [257](https://github.com/nbbshaw/slagfall/pull/257) and [301](https://github.com/nbbshaw/slagfall/pull/301), made only for timing, 31 December. The app's data was cleared before each test unless the row says otherwise, so the phone had no saved shaders. One run each.

| From New run to the map | Slowest frame | Frames over 33 ms in the first 5 seconds |
| --- | --- | --- |
| New look, nothing prepared in the menu | **2,194 ms** | 2 |
| Plain look, before [pull request 300](https://github.com/nbbshaw/slagfall/pull/300) | 1,785 ms | 45 |
| Plain look, prepared, 10 seconds after the menu | 336 ms | 51 |
| New look, prepared, 10 seconds after the menu | 448 ms | 50 |
| The same without clearing the data | 330 ms | 51 |
| New look, 1 second after the menu, with 7 of 13 things still waiting | 895 ms | 38 |
| New look, prepared and also drawn once | 466 ms | 43 |

Preparing took most of the first two seconds of the menu, in frames of 60 to 135 ms. After that, the menu with the new look still had 83 frames over 33 ms in 9 seconds. With nothing prepared it had none.

| Opening the globe before any region | Slowest frame | Frames over 33 ms in the next 5 seconds, standing |
| --- | --- | --- |
| Android's automatic frame rate, Godot's default | 483 ms | 29 of 260 |
| Without it, in a second start that kept the data | 503 ms | 0 of 300 |

### A fall and a crowd of enemies

Build 257 again, plugged in, at a limit of 60 frames a second.

| Region screen | Frames over 33 ms | Graphics time a frame | Draw calls | Triangles |
| --- | --- | --- | --- | --- |
| A whole fall with the new look | 2 of 3,707, the slowest 86 ms | 8.7 ms | 72 | 27,846 |
| Without enemies, twice | 0 of 1,776 | 7.4 ms | 78 and 81 | 29,667 |
| 40 enemies walking, twice | 1 of 1,797 | 6.8 and 7.1 ms | 97 and 96 | 52,087 |
| 40 enemies walking while slag falls | 1 of 1,768 | 7.3 ms | 95 | 47,873 |

All scripts together took 1.33 to 1.38 ms in the middle frame while the enemies walked, against 1.18 and 1.30 without them.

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
| Memory | 552 MB after starting, 503 MB at the end of the run | Met |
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

Build 0e1ae96 on 31 December, where the sounds of places stop in a long pause and one music track plays instead of four. It was charging, and the phone itself was muted.

| What | Processor use, of one core |
| --- | --- |
| Playing | 63 and 64% |
| Paused, the game's sound on | 21% |
| Paused, the game's sound off | 22% |

Paused is now a third of playing. The game used 636 MB while playing. Of that, 103 MB is ten pictures the size of the screen: five belong to the game, and five to the ordinary Android window that Godot keeps behind it.

### The new look

Build 2ca8398, made only for timing, from [pull request 184](https://github.com/nbbshaw/slagfall/pull/184). It compares the first finished models and ground with the textured models and ground that replace them. It ran at a limit of 60 frames a second, plugged in. Each stage lasted 15 seconds and was repeated in the opposite order, except the last row. Nothing fell in this build.

| Region screen | Frames over 33 ms | Graphics time a frame, each time | Draw calls | Triangles |
| --- | --- | --- | --- | --- |
| Old models and ground | 0 of 1,800 | 12.1 and 12.0 ms | 101 | 34,360 |
| New models and ground, no shadows | 1 of 1,798 | 10.5 and 10.6 ms | 125 | 93,530 |
| The same with 55 shadows, 128 glows and walking crews | 2 of 1,792 | 10.5 and 10.6 ms | 125 | 93,530 |
| The same from the closest zoom, 24 m | 0 of 1,800 | 10.3 and 10.8 ms | 44 | 30,578 |
| New look with the sun's real shadows instead, once | 0 of 900 | 9.4 ms | **219** | 178,570 |

Do not read the graphics times closer than about 2 ms. The phone changes its clock speed, and in a later start the second row took 10.6 ms the first time and 8.7 ms the second. So the new look is no heavier than the old one, but it is not proven lighter.

| First time something is shown | Slowest frame |
| --- | --- |
| New models | 29 to 35 ms |
| New ground, first start after installing | **960 ms** |
| Shadows and glows | 53 to 77 ms |
| Opening the globe, after the region screen | 255 and 483 ms, then 30 frames a second, probably until the first region opened |

The new ground froze only in the first of four starts. The later ones did not time it by itself, so they do not show whether the freeze comes back.

Shaders that work out the sun themselves, instead of using Godot's lighting, were tried on the new models and ground. Both rows started fresh, with the phone's saved shaders in place:

| | Memory with the new look | With shadows and glows | Above that start's empty screen |
| --- | --- | --- | --- |
| Godot's lighting | 667 MB | 656 MB | 225 and 214 MB |
| Own sun | 644 MB | 643 MB | 209 and 208 MB |

### What fills the memory

Build 038295e, made only for this, from [pull request 177](https://github.com/nbbshaw/slagfall/pull/177). It draws one kind of thing after another and waits 10 seconds each time. It ran twice from a fresh start.

| Step | Memory added, both runs |
| --- | --- |
| Empty screen | 443 and 432 MB in all |
| First 3D view, with nothing in it | 45 and 50 MB |
| Plain material without light | 13 and 10 MB |
| Material that works out the sun itself | 3 and 4 MB |
| Four kinds of lit material, each when first drawn | 9 to 34 MB |
| The same four, together with three unlit ones, once the driver has given some back | 46 and 42 MB for all seven |
| The land's material, when first drawn | 32 and 36 MB |
| **Region screen, without land or models** | **91 and 89 MB**, of which 74 and 75 MB is graphics memory |
| Region screen with land and models, at the end | 706 and 694 MB in all |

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
| Memory, region screen with land on, after all the stages | **672 MB**, the same at every map resolution. This includes what the globe left behind |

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

### Made faster since

Before and after on a computer, for changes merged on 30 December 2026. None of it has been measured on a phone.

| What | Before | After |
| --- | --- | --- |
| Sound and other background threads in a long pause ([135](https://github.com/nbbshaw/slagfall/pull/135)) | 1.69% of a core | 1.08% |
| One step and everything that follows it, 3 crews, calm ([166](https://github.com/nbbshaw/slagfall/pull/166)) | 0.66 ms | 0.50 ms |
| The same in a warning | 0.76 ms | 0.58 ms |
| The same in salvage | 0.77 ms | 0.55 ms |
| Placing the map's words, 18 piles, each frame ([176](https://github.com/nbbshaw/slagfall/pull/176)) | 0.10 ms | 0.03 to 0.07 ms |
| Copying the game state, 3 crews ([189](https://github.com/nbbshaw/slagfall/pull/189)) | 0.06 ms | 0.05 ms |
| Copying the game state, 100 crews | 0.39 ms | 0.25 ms |

## What this means

- **The fall loop is light enough for a fast phone.** Nothing here should delay the first playtest. A cheaper phone still has to be tried.
- **The new look is smooth in a normal game,** with its shadows, glows, craters, buildings and enemies. It has been on since 1 January.
- **The first New run after installing froze the game for about two seconds, in both looks.** A phone takes most of a second to prepare each kind of material that the sun lights, the first time it appears. Since [pull request 300](https://github.com/nbbshaw/slagfall/pull/300) this happens while the menu shows, and a third to half a second is left. Most of that is making the region screen, not drawing it.
- **Android's automatic frame rate is off,** with `swappy_mode` in `project.godot`. After every long frame it seemed to halve the frame rate for seconds. Without it, New run stops once and is then even: 2 frames over 33 ms in 5 seconds, where there were about 50. A phone too slow for 60 frames a second now gets an uneven rate instead of a steady 30. If that looks bad, put it back.
- **Going back to the full rate costs one or two long frames,** 83 to 158 ms after Resume. The picture stood still just before, so it is felt as a short delay, not as a stutter. At 15 frames a second a frame already lasts 67 ms, which probably explains most of it. This can wait until the game is polished. Pausing at 30 frames a second would shorten it, but use more battery.
- **40 enemies at once are fine.** They add about 20 draw calls and 22,000 triangles.
- **Keep the shadows drawn into the ground.** The sun's real shadows ran as smoothly here, but take 219 draw calls against a target of 150, and nearly twice the triangles.
- **Land is the dearest thing on the screen,** at 2.7 ms of graphics time in the second timing build. The models cost nothing that could be measured there.
- **A cheaper phone may need a lower map resolution.** Three quarters saves 30% of the graphics time. It does not save memory.
- **Memory is inside its new target, with little to spare.** The new look adds 200 to 262 MB to an empty screen, and the limit is 300. A run with it used 704 MB after three falls, about 250 above an empty screen. The target was loosened, the game did not get smaller. Whether a phone with 4 GB copes is unknown until one is tried.
- **Changing the text size filled a store that never shrinks.** Godot copies each new letter to the graphics chip through a store that may grow to 128 MB and stays that large. At 200% text it filled up, and the game went over its memory target. `project.godot` now stops it at 32 MB. On a computer, in a window with as many pixels as the phone, the change of size then adds 8 MB instead of 102. When the store is full the game waits a moment for the graphics chip, which New run may also do once. Measure both on a phone.
- **Look for memory in the region screen first.** It adds about 90 MB before any land or model. On a computer the same step adds about 21 MB to Godot's own count, against 43 on the phone, and nothing large could be found to remove.
- **Lighting is a smaller part than a computer suggested.** Our own sun saves at most 22 MB on the phone, not the 100 MB measured on a computer, so it is not worth changing the shaders for. Still reuse a lit material where one fits, because each new kind keeps roughly 10 MB.
- **A phone that can't keep up draws the map at three quarters of the resolution,** once, by itself. No phone slow enough to need it has been tried.
- **Opening the globe still freezes twice, for about half a second and a fifth of a second.** It was over a second each time.
- **A pause uses less than a third of the processor time of playing,** so the target is met with room to spare. It was half before the sounds changed.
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
