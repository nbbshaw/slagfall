# How the interface is put together

The game shows one screen at a time. `game/scenes/main.tscn` only switches between them.

| Part | Where |
| --- | --- |
| Screen switcher | `game/scripts/main.gd` |
| The region screen, with its map, panels and orders | `game/scenes/region/`, `game/scripts/region/` |
| The planet as a globe, and the zoom into a region. Nothing opens it before milestone 3 | `game/scenes/globe/`, `game/scripts/globe/` |
| What every screen shares: theme, safe area, text size, motion | `game/scenes/ui/`, `game/scripts/ui/` |
| The main menu, settings, credits and the question before leaving a run | `game/scenes/menu/`, `game/scripts/menu/` |
| Placing, repairing and removing buildings. A new kind needs its name in `game/text/buildings.csv`, as `buildings.kind.<kind>` | `game/scenes/buildings/`, `game/scripts/buildings/` |
| Placing and moving the slag beacon | `game/scenes/beacon/`, `game/scripts/beacon/` |
| Laying, mending and taking up belts, deposits, and how drills and workshops get on. New goods need their name in `game/text/chains.csv`, as `chains.goods.<goods>` | `game/scenes/chains/`, `game/scripts/chains/` |
| Laying and mending roads | `game/scenes/roads/`, `game/scripts/roads/`, `game/text/roads.csv` |
| Choosing a place for a new shield | `game/scenes/shields/`, `game/scripts/shields/`, `game/text/shields.csv` |
| Raising slag walls around the pad | `game/scenes/walls/`, `game/scripts/walls/` |
| Setting up, moving and loading the ground gun, on the screens for buildings | `game/scripts/guns/`, `game/text/guns.csv` |
| Fitting upgrades to a crew, a shield, a building or all guard rigs. A new part needs its name in `game/text/upgrades.csv`, as `upgrades.part.<upgrade>`, and one for a building its model in `building_shape.gd` | `game/scenes/upgrades/`, `game/scripts/upgrades/` |
| Buying, driving, leaving and repairing trucks, and what crews carry home. Off in `game/data/trucks.json` and `game/data/carry.json` | `game/scenes/trucks/`, `game/scripts/trucks/` |
| Vents far from the outpost, of which one opens after each fall. Off as `vents` in `game/data/salvage.json` | `game/scripts/vents/`, `game/text/vents.csv` |
| Bringing home crews that are down. Off in `game/data/fetching.json` | `game/scripts/fetching/`, `game/text/fetching.csv` |
| People who die, goodbyes, and placing and building memorials. Off in `game/data/loss.json` | `game/scenes/loss/`, `game/scripts/loss/`, `game/text/loss.csv` |
| Hiring crews and feeding them. Off in `game/data/hiring.json` | `game/scenes/hiring/`, `game/scripts/hiring/`, `game/text/hiring.csv` |
| What everything that is put on the map shares: the preview, what a second tap does, the row of words | `game/scripts/placing/` |
| Hints for new players | `game/scenes/hints/`, `game/scripts/hints/` |
| What Tally and the crews say during a run, and the counts for milestones and the receipt. Off with `enabled` in `game/text/comms_pacing.json` | `game/scenes/comms/`, `game/scripts/comms/` |
| The card for the audit, a bet offered during calm. Off with `game/data/questions.json`, and never in a player's first run | `game/scenes/questions/`, `game/scripts/questions/` |
| Scouting: ground nobody has seen, ground nobody is near, and what is hidden there. Off in `game/data/scouting.json` | `game/scenes/scouting/`, `game/scripts/scouting/` |
| The four stages of taking a region, and the button that calls the last stand. Off in `game/data/stages.json` | `game/scenes/stages/`, `game/scripts/stages/` |
| The list of everything that is stored | `game/scripts/stores/`, `game/text/stores.csv` |
| The panel of the outpost, where the player buys its next level and picks a crew. Switched on and off by the simulation | `game/scenes/levels/`, `game/scripts/levels/`, `game/text/levels.csv` |
| The button that ends a run once it is safe | `game/scripts/finish/`, `game/text/finish.csv` |
| Waves of enemies: the way they walk, the enemies and their hits | `game/scenes/waves/`, `game/scripts/waves/` |
| Lobbers, enemies that throw shells from far away: the shells in the air and the marks where they land | `game/scripts/lobbers/`, `game/text/lobbers.csv` |
| The hive: its nests, pods and watcher, and what it has learned. Off in `game/data/hive.json` | `game/scripts/hive/`, `game/text/hive.csv` |
| Guard rigs, which fight for the player: their badges, the row of buttons for them, orders, buying and losing one. The code calls them fighters | `game/scripts/rigs/`, `game/text/rigs.csv` |
| Playing by keyboard, changing keys | `game/scenes/keys/`, `game/scripts/keys/` |
| Words | `game/text/` |
| Tests | `game/scripts/tests/` |

`game/scenes/main.tscn`, `game/scripts/main.gd` and `game/project.godot` are shared by every screen. Ask the interface lead before you change them, and keep the change small.

## Add a screen

1. Give it its own folder in `game/scenes/` and `game/scripts/`. Put its controls inside a `MarginContainer` with `safe_area.gd`.
2. Add one line to `SCREENS` in `main.gd`.
3. To open another screen, give the root a signal `screen_wanted(id: StringName)` and send it. If the other screen has to know something, such as which region to open, use `screen_wanted(id: StringName, details: Dictionary)`, and give the other screen a method `open_with(details: Dictionary)`. It is called once that screen is ready, and only when there are details.

## Add a panel to the region screen

1. Make one scene and one script for it. It shows what it is told, and sends a signal when something is pressed.
2. Place it in `hud.tscn`, and give `hud.gd` a variable for it. `hud.gd` decides which panels share the screen.
3. Connect its signals in `region_screen.gd`.

Only `sim_link.gd` talks to the Rust simulation. Game rules stay in Rust.

## Add a feature to the region screen

A feature is one kind of thing that a region can hold, such as buildings or scouting. It lives in its own folder in `game/scripts/`, with one script that extends `RegionFeature` (`game/scripts/region/region_feature.gd`). That file lists all it can do. Everything has a default, so write only what you need.

1. Add one line to `ALL` in `region_features.gd`. That is the only shared script you need to change.
2. `is_on` looks for the feature's own part of the snapshot. While the simulation leaves that out, the feature is not asked for anything.
3. `things` is what a tap and the list of the map can choose, with whole sentences for the list. `pick` does what choosing one means.
4. To let the player choose a place, call `orders.place_with(self, hint)`. The places come to `place`, from a tap as well as from the list, until you call `orders.clear()`. To choose a thing of your own, such as a building to remove, call `orders.choose_thing(self, id, hint)`. Cancel, Escape, choosing a crew and opening More end both by themselves, and `show_choice` tells you.
   For units that the player leads, call `orders.lead_with(self, hint)` instead, and let `leads_units` say true. Then a press on the badge of a crew, or on one that `unit_at_badge` finds, still means that one.
5. For a preview, read the mouse or a finger in your own `_unhandled_input` without marking the event as handled, and turn it into ground with `camera.ground_at`. Check that `show_choice` said the place is yours.
6. Ask the simulation for what is not in the snapshot with `sim.ask(&"method", [arguments])`. It must change nothing.
7. Give a button that starts to put something on the map from `offers`, with its price, instead of `buttons`. All of them stand behind one Build button. Give each a group in `GROUPS` in `build_menu.gd`: Supply, Fight, Defend or Power. A test fails without it. While more than six things can be built, the list shows one group at a time. Read its key with `is_order_key`, which also works while they are out of sight. Grey the button out while it cannot be paid.
8. Send orders with `order_given`, never past the region screen. An order also ends the wait at the start of a run.
9. Draw with `Ground.to_world`, `MapLabel` and `Palette`. Ask `FlashLimit.allow()` before anything that brightens and fades, and heed `Motion.reduced`. Do nothing in every frame while the run is paused. With `Looks.models`, show the finished model with a `FinishedModel`, and name what stands on the ground in `standing`, so that it throws a shadow. Many things that share one mesh go in `crowds`. A new kind of building needs a line in `BuildingShape.MODELS`; without one it stays a plain block. The ground gun is drawn by `GunShape`.
10. Put words in a CSV file of your own. It can also hold keys that the screen looks up by name: `screen.refused.<reason>`, `screen.crew.task.<task>`, `screen.crew.finished.<reason>`, `accessibility.crew.<task>`, and `screen.report.<outcome>` for the title when a run ends.
11. What the last fall cost goes in `report`, and its number in `losses`, or the title could say that nothing was lost.
12. `notice_wanted` shows a message at once, in the place of the last one. Send news that answers no order, such as what a crew does by itself, with `news_wanted`, so that it stands below the other messages of the same moment.
13. A few signs for a crew's badge and button, such as seconds left, come from `crew_notes`, with a shorter form in `short_notes` where large text may have no room, and whole sentences about it for the list of the map from `words_for_crew`. Only one note shows at a time, so the charge that a crew carries has a small mark of its own, in `charge_mark.gd`.
14. Every new event needs a sound in `game/audio/game_sound.gd`.

Whoever writes a feature writes its screens too, unless it says otherwise here. A feature may change how a crew or a shield looks, in `crew_shape.gd` and `shield_shape.gd`, in few lines. The interface lead writes the screens for the length of calms and for fetching hurt crews.

If a feature needs more from the screen than this, ask the interface lead, so that the next one can use it too.

## Add a setting

The settings screen lies on top of the open screen, which waits beneath it. A screen opens it by sending a signal `settings_wanted`. A screen that has something to stop meanwhile has a method `cover(on: bool)`, as `region_screen.gd` does.

1. Make one scene for your section, a `VBoxContainer`. It shows, saves and applies its own values. The screen adds the heading and the scrolling.
2. Add one line to `SECTIONS` in `settings_screen.gd`.
3. Save with `Settings.write` and read with `Settings.read`, under a section name of your own.
4. Give the script a static `apply_saved(tree)` that puts the saved values into effect, and call it at the top of `_ready` in `main.gd`.

Here, controls use the normal focus mode "All", so that arrow keys and Tab reach them.

## The menu

`Main.with_menu` decides whether the game starts on the menu, and whether More has buttons for the settings and the menu. It is on. Most tests start without it: see `starts_on_menu` in `screen_test.gd`. New run starts a run at once on a random map. If a saved run would be lost, the menu asks first.

A page that lies on top of a screen inherits `overlay_screen.tscn`, which has the title, the Back button, scrolling and Android's back button. Put its controls in `%Content`.

The credits read `game/CREDITS.csv` and ask Godot for its own parts, so a new asset needs nothing more. A new Rust library needs a line in `credits_screen.gd`, and a test fails without it.

## Several crews at once

While hiring is on, a player can choose several crews, with "More crews" or by holding Shift. `Orders.chosen_crew()` stays the one that was chosen first, and `chosen_crews()` gives all. A feature still sends one order for `chosen_crew()`. The region screen repeats it for the others if its type is in `Orders.FOR_SEVERAL`. Add a new order there only if it makes sense for every crew at once, and never one that is paid for each time.

An order lets go of its crew, so that the next tap does not send it off again by mistake. A refused order keeps it, so the player can correct it. So a feature that needs the crew after `order_given` must remember it from before, and `show_choice` comes with crew 0 in between. What concerns the whole run, like "Call last stand", stays in view while a crew is chosen.

## Add something to choose on the map

1. Add its kind to `Orders.pick`, which does what choosing it means. A tap works out what was touched and then calls `pick`, so there is one path for every order.
2. Add it to `map_targets.gd`, with whole sentences in `accessibility.csv`. That list is for players who cannot use the map.

## Hints for new players

`Hints.enabled` switches them on, and the settings for them. It is on. Tests start with a player who knows every lesson, except those in `test_hints.gd`. `game/scripts/hints/` has everything:

- `hint_rules.gd` decides which hint fits, from the snapshot alone. Hints say how to do something, and never what is wise.
- `hints.gd` waits, and shows it: a mark on the map or a frame on a button first, words only for a player who is stuck.
- `lessons.gd` remembers what a player has done once, on this device. That hint never comes back, unless the player asks for it in the settings.

A new hint needs a lesson, a rule, its patience in seconds, and at most eight words in `hints.csv`. The ones in `Lessons.TO_READ` may be longer. They say what is coming or what something is for and teach no gesture, so they stop once they have been in sight for `READ_TIME` seconds. Those in `Lessons.TO_REPEAT` stop the same way, but come back in up to three calms of each run until the player has done it. A hint may add sentences as `why`, which are left out from the end on a screen without room for them. Keep the words in `HintPanel`, not in `Hud.notice`, so that a message never wipes them.

## What Tally and the crews say

`comms.json` in `game/text/` holds the lines and which event each fits, `comms.csv` the words, and `comms_pacing.json` how often anybody speaks. So a new line needs no code.

- `comms_director.gd` hears the simulation's events, picks a line and sends `line_said`. It never gives an order, so it cannot change a run. Something more important goes first, and only an emergency (priority 0) breaks into the rest after a line.
- `story_reader.gd` keeps the fall reports, the cards and the words of a crew that is down. It asks the director what to leave out, so that only one of them speaks of a moment.
- `run_ledger.gd` counts events by their names in `comms.json`, in `SimLink.ledger`. The counts are kept in a file beside the save. `partial` is true if some of the run is missing.
- Most tests run without it. One that wants it sets `has_comms` before the game opens.

## Shaders

A phone takes most of a second to prepare a shader that the sun lights, and the game freezes for that long if the thing is already in view. `ShaderRehearsal` has everything that the map can show prepared while the menu is open. Give it one line for each new shader, and for each new combination of a shader and what the points of a mesh hold. `test_shader_rehearsal.gd` fails if something that a run shows at its start or in a warning is missing. Prefer a shader that is there already.

## Generated land

`Looks.land` makes runs play on land made from their seed. While it is off, the map is flat and `Ground.land` is null.

- Place everything with `Ground.to_world`, which gives the ground's height. The landing pad is at height 0.
- A flat shape disappears into a slope. Use `LandMarking.ring` for rings, and `Ground.land.patch` for anything that has its own shader.
- `ZonePointers` shows where landing zones outside the view are. It gives their rectangles to `RegionView`, so that words on the map keep clear of them.
- While the player places a shield, `ShieldReach` rings the ground from where it covers the outpost.
- A tap never pays for a shield. `NewShieldFeature` shows its place and what it covers, as every `PlacingFeature` does. Another tap moves it, however near, and only the button pays. A beacon is the same (`at_any_point`). With a mouse, one click is enough only if the preview was in sight and `_has_warning()` says nothing against the place.
- What is being placed stays chosen until it is built or the player presses Cancel. A refusal says why and keeps the place. For things that stand on tiles, a finger's second tap within `SAME_TAP` of the first counts as the same place, because from far away a tile is smaller than a fingertip. Build is grey meanwhile, so that it is not taken for "Build here".
- Danger must also show behind hills, as landing zones do with `zone_behind.gdshader`.

## Words

- No text is written into a script or scene. It has a key, such as `screen.pace.pause`, in a CSV file in `game/text/`. A new screen gets its own file, listed under `locale/translations` in `project.godot`.
- Use `tr("key").format({"crew": name})`, with a name for every blank. Never build a sentence from pieces, because other languages order them differently.
- For a number that changes the sentence, use `tr_n` and the `?plural` column, as `screen.report.loss` does.
- The `_notes` column is for translators.

The first import of a fresh copy prints "Cannot open file" for each translation, because Godot looks for them before it has made them. It then carries on.

## Sizes, keys and movement

- Text sizes are in `theme.tres`. Use a type such as `SmallLabel` or `TitleLabel` instead of a size of your own. `TextSize.apply` changes all of them at once.
- Panels and buttons are steel plates, drawn by the theme. Use `LowPanel` for a panel of one or two lines. Never give a control a flat box of its own.
- The bar at the bottom (`order_bar.gd`) never moves its buttons. Sideways it has the speeds and crews above, and pause, More and the orders below; upright each kind has its own rows. An order that is not possible stays in its place, greyed out. Say why with `RegionFeature.allow`, because a press on a grey button shows that reason. What is only for the chosen crew takes the places of the other orders while "Crew orders" is pressed, or opens as a list above the bar where that is too narrow. A large screen shows all orders at once, in the middle. On a computer everything grows with the window (`SafeArea.scale_on_computer`), so measure in layout units and not in pixels. "Repair outpost", "Repair shield" and "Treat" find a crew themselves when none is chosen. Lists above the bar may cover the map, never the clock. Its words are 16 at the normal size and grow less than other text (`TextSize.GROW_LESS`), so that large text fits; only the second line on a crew's button is smaller. Gather stands beside the repairs, or first among the orders for the chosen crew where that row is full. `GatherChoice` picks the slag and the crew for it.
- An order button gets its icon from its name, in `line_icons.gd`. In the bar it stands above words of one line, and elsewhere beside the words. Icons go away in large text, and beside the words also on narrow screens, where they would cost another row.
- Players can double the text size, so nothing may rely on text staying short. Put buttons in a `WrapRow`, which wraps when the screen is too narrow. Put panels that can grow in a `FitScroll`, which scrolls only when they do not fit. Use `TextSize.wrap` for a label that is one line at the normal size. `test_large_text.gd` checks the region screen at 130% and 200% on phone sizes.
- Everything that is read or pressed goes inside a `SafeArea`, which keeps it clear of cameras, notches and rounded corners. This holds for windows and lists that lie on top of a screen too. Backgrounds and the map fill the whole screen. `test_layout.gd` checks this with a pretend phone.
- Short messages go to `Hud.notice`. It lies over the map and lets touches through. Never put something that comes and goes by itself where it moves a panel, because the player may be about to tap there.
- Buttons are at least 48 by 48, and use the focus mode "Accessibility", so that a button that was pressed does not take keys such as Space.
- Keys are actions in the project settings, such as `pause` or `map_left`. Never read a key directly. For a new action, add it there and name it in `keys.csv` as `keys.action.<name>`. The key settings then list it by themselves. On the region screen, `region_keys.gd` answers it.
- Ask `Motion.reduced` before anything moves, spreads or flashes.
- Ask `FlashLimit.allow()` before anything brightens and fades. Say the same thing in words when it says no.
- Ask `Looks.models` before drawing a finished model or effect. While it is off, the map keeps its plain shapes.

## Tests

`run_tests.gd` runs every file named `test_*.gd` in its folder, each with a fresh game. For a new area, add a file that starts with `extends "screen_test.gd"`. Functions whose names start with `test_` are run from top to bottom. A file also fails if the game leaves nodes behind that are in no tree and were never freed, because an exported game then crashes as it closes. To run one area:

```
godot --headless --path game --script res://scripts/tests/run_tests.gd -- report
```
