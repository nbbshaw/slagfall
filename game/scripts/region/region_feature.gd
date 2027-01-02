class_name RegionFeature
extends Node3D
## One kind of thing that a region can hold, such as buildings, in a folder of its own. Draws
## it, and says what can be chosen, ordered and read about it, so that the region screen need
## not know it. docs/interface.md says how to add one. Decides no rules.

## Send this instead of talking to the simulation. The answer comes as events.
signal order_given(command: Dictionary)
signal notice_wanted(text: String)
## For news that answers no order. It waits for the other messages of the same moment and stands
## below them, so that none of them is lost.
signal news_wanted(text: String)

## For starting and ending a choice: `place_with`, `choose_thing` and `clear`.
var orders: Orders
## For questions that change nothing: `sim.ask`.
var sim: SimLink
## For a preview: `camera.ground_at` gives the ground under a mouse or a finger.
var camera: MapCamera


## Whether this run has the feature. Without it, nothing below is called except `clear`.
func is_on(_snapshot: Dictionary) -> bool:
	return false


## Forgets everything drawn and hides every button, for a new run.
func clear() -> void:
	pass


## Comes after every step, and again after an order in a pause.
func show_snapshot(_snapshot: Dictionary, _steps_per_second: int) -> void:
	pass


## Comes with every frame. `part_step` is how far time is towards the next step, from 0 to 1.
func draw(_part_step: float) -> void:
	pass


## Answers an event with something to see. Comes before the snapshot that follows from it.
func show_event(_event: Dictionary) -> void:
	pass


## The crew that waits for an order and the chosen thing of this feature, or 0, and whether
## the next place goes to `place`. Comes with every change, and after every snapshot.
func show_choice(_crew: int, _thing: int, _placing: bool) -> void:
	pass


## Everything that can be touched, and chosen from the list of the map. Each has `kind`, `id`,
## `x` and `y`, its size as drawn as `width` (from its middle) and `height` in metres, and
## `text`, which says what it is and how it is in whole sentences. With `hidden`, only the list
## has it.
func things(_snapshot: Dictionary) -> Array[Dictionary]:
	return []


## One of the things was chosen, with a crew waiting or with 0. Returns false when that means
## nothing. A waiting crew is then sent there.
func pick(_target: Dictionary, _crew: int) -> bool:
	return false


## A place was chosen after `orders.place_with`, and the thing there or beside it, if any.
## Goes on until `orders.clear()`.
func place(_at: Vector2i, _thing: Dictionary) -> void:
	pass


## Whether the places that come to `place` are where its chosen units go. Then a press on the
## badge of a crew or of a unit still means that one.
func leads_units() -> bool:
	return false


## The unit whose badge is at a place on the screen, as a thing with its `feature` and with
## `badge`, or nothing. A press may miss the badge by `reach`.
func unit_at_badge(_at: Vector2, _reach: float) -> Dictionary:
	return {}


## What the list says about the pad or about open ground at this place, besides the rest.
## `kind` is pad or place.
func words_at(_kind: String, _at: Vector2i) -> String:
	return ""


## What the list of the map says about a crew, besides the rest, in whole sentences.
func words_for_crew(_crew: int) -> String:
	return ""


## A panel for the row at the top, beside what the phase and the stores are, made once.
## Hides itself until it is of use, and is a PanelContainer like the others there.
func top_panel() -> Control:
	return null


## A panel above the row of orders, such as for choosing what to build. The same holds.
func order_panel() -> Control:
	return null


## Buttons for the row of orders, made once. Each hides itself until it is of use.
func buttons() -> Array[Button]:
	return []


## Buttons that start to put something on the map, each with its price. They stand
## behind one Build button, each in its group in `BuildMenu.GROUPS`. Asked after every snapshot.
func offers() -> Array[Button]:
	return []


## Whether a tap on the outpost opens something of this feature, while nothing is chosen.
func opens_at_outpost() -> bool:
	return false


func open_at_outpost() -> void:
	pass


## What stands on the ground and throws a shadow there, by a name for each. Comes with every frame.
## A thing that gets another model needs another name.
func standing() -> Dictionary[String, Node3D]:
	return {}


## The same for many things that share a mesh: where each one stands, by that mesh and its name.
## No two have the same name.
func crowds() -> Dictionary[Mesh, Dictionary]:
	return {}


## Words on the map that must not cover others, the most important first.
func labels() -> Array[MapLabel]:
	return []


## Landing zones, by number, whose size this feature says itself. The map then leaves out their
## own words, so that the two do not cover each other.
func zones_it_names() -> Array:
	return []


## Where enemies come from now. An arrow points to each place that is outside the view.
func ways_in() -> Array[Vector3]:
	return []


## How far something that crews work on reaches from its middle, in metres, so that they are drawn
## in front of it. 0 if this feature has nothing at that place.
func width_at(_place: Vector2i, _snapshot: Dictionary) -> float:
	return 0.0


## A few signs for the badge and the button of a crew, by its id, such as "27 s".
func crew_notes() -> Dictionary[int, String]:
	return {}


## The crews whose note tells them to leave at once. It is in the larger line on their buttons.
func crews_to_move() -> Array[int]:
	return []


## Shorter ones, for a button that has no room for the usual note, such as in large text.
func short_notes() -> Dictionary[int, String]:
	return {}


## What the report after a fall, or at the end of a run, says about this. Nothing if empty.
func report(_whole_run: bool) -> String:
	return ""


## Why the run ended as it did, if this decided it. It comes first in the report at its end.
func reason() -> String:
	return ""


## The key of a title for the report at the end of a run, if this knows a better one. Nothing if empty.
func end_title(_outcome: String) -> String:
	return ""


## How many losses of the last fall that report tells. They count in its title.
func losses() -> int:
	return 0


## A button that fits the row of orders. `text` is a key.
func new_button(called: String, text: String) -> Button:
	var button := Button.new()
	button.name = called
	button.text = text
	button.focus_mode = Control.FOCUS_ACCESSIBILITY
	button.hide()
	return button


## Greys a button out and remembers why, for when it is pressed, or makes it possible if that is empty.
func allow(button: Button, why_not := "") -> void:
	grey_out(button, why_not)
	button.show()


## The same for a button that may be hidden.
static func grey_out(button: Button, why_not := "") -> void:
	button.disabled = not why_not.is_empty()
	button.set_meta(&"why", why_not)


## Why the stores cannot pay a price, or nothing if they can.
static func why_not_paid(snapshot: Dictionary, metal: int, rare_metal := 0) -> String:
	if metal > snapshot.metal:
		return TranslationServer.translate("screen.refused.not_enough_metal")
	return TranslationServer.translate("screen.refused.not_enough_rare_metal") if rare_metal > snapshot.rare_metal else ""


## Whether a button is greyed out. Then this says why, for a key that stands in for it.
func is_refused(button: Button) -> bool:
	if button.disabled:
		notice_wanted.emit(button.get_meta(&"why"))
	return button.disabled


## Whether a key press is for the map: not a repeat, not a shortcut, and with this in reach.
func is_order_key(event: InputEvent, button: Button) -> bool:
	return (BuildMenu.has_in_reach(button) and event.is_pressed() and not event.is_echo()
			and not event.ctrl_pressed and not event.meta_pressed and not event.alt_pressed)
