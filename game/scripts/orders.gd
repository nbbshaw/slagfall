class_name Orders
extends Node
## Turns choices and taps into commands. Whether an order is allowed is for the
## simulation to say: it answers every command, and refuses with a reason.

signal command_given(command: Dictionary)
signal choice_changed
signal notice_wanted(text: String)

enum Choice { NOTHING, CREW, SHIELD, NEW_SHIELD }

## How close a tap must be to something to mean it, in layout units.
const REACH := 32.0
## The same while a crew waits for its order, so that short trips can be ordered.
const ORDER_REACH := 16.0

var choice := Choice.NOTHING
## The chosen crew or shield, or 0.
var chosen := 0

var _snapshot := {}


## Takes in what there is to choose from. Drops a choice that is gone.
func update(snapshot: Dictionary) -> void:
	_snapshot = snapshot
	if choice == Choice.CREW and _find(snapshot.crews, chosen).is_empty():
		clear()
	elif choice == Choice.SHIELD and _find(snapshot.shields, chosen).is_empty():
		clear()


func clear() -> void:
	_choose(Choice.NOTHING, 0)


func chosen_crew() -> int:
	return chosen if choice == Choice.CREW else 0


func chosen_shield() -> int:
	return chosen if choice == Choice.SHIELD else 0


## Chooses a crew, or lets it go if it was already chosen.
func toggle_crew(id: int) -> void:
	if chosen_crew() == id:
		clear()
		return
	_choose(Choice.CREW, id)
	notice_wanted.emit("%s: tap ground, metal, a shield or the pad."
			% _find(_snapshot.crews, id).name)


## Waits for a tap on the ground to build a shield, or stops waiting.
func toggle_new_shield() -> void:
	if choice == Choice.NEW_SHIELD:
		clear()
		return
	_choose(Choice.NEW_SHIELD, 0)
	notice_wanted.emit("Tap where to build the shield.")


func shelter() -> void:
	_order_crew({"type": "shelter_crew"})


func repair_pad() -> void:
	_order_crew({"type": "repair_pad"})


## Repairs the damaged shield closest to the chosen crew. A tap picks another one.
func repair_shield() -> void:
	var crew := _find(_snapshot.get("crews", []), chosen_crew())
	if crew.is_empty():
		notice_wanted.emit("Choose a crew first.")
		return
	var closest := 0
	var least := INF
	for shield: Dictionary in _snapshot.shields:
		var distance := Vector2(shield.x - crew.x, shield.y - crew.y).length()
		if shield.health < shield.max_health and distance < least:
			least = distance
			closest = shield.id
	if closest == 0:
		notice_wanted.emit("No shield is damaged.")
	else:
		_order_crew({"type": "repair_shield", "shield": closest})


## Works out what a tap on the map means. `to_screen` turns a place in the world into a
## place on the screen. Returns false when the tap chose or ordered nothing.
func tap(point: Vector3, to_screen: Callable) -> bool:
	if _snapshot.is_empty():
		return false
	var at := Ground.to_units(point)
	match choice:
		Choice.NEW_SHIELD:
			clear()
			_give({"type": "build_shield", "x": at.x, "y": at.y})
			return true
		Choice.SHIELD:
			var shield := chosen
			clear()
			_give({"type": "move_shield", "shield": shield, "x": at.x, "y": at.y})
			return true
		Choice.CREW:
			_tap_with_crew(at, to_screen.call(point), to_screen)
			return true
	return _tap_with_nothing(to_screen.call(point), to_screen)


func _tap_with_crew(at: Vector2i, tapped: Vector2, to_screen: Callable) -> void:
	var others: Array = _snapshot.crews.filter(func(crew: Dictionary) -> bool: return crew.id != chosen)
	var found := _nearest({
		"crew": others,
		"pile": _snapshot.piles,
		# Before shields, so that a tap where both stand brings the crew to safety.
		"pad": [_snapshot.pad],
		"shield": _snapshot.shields,
	}, tapped, to_screen, ORDER_REACH)
	match found.get("kind"):
		"crew":
			toggle_crew(found.thing.id)
		"pile":
			_order_crew({"type": "gather", "pile": found.thing.id})
		"shield":
			_order_crew({"type": "repair_shield", "shield": found.thing.id})
		"pad":
			shelter()
		_:
			_order_crew({"type": "move_crew", "x": at.x, "y": at.y})


func _tap_with_nothing(tapped: Vector2, to_screen: Callable) -> bool:
	var found := _nearest({
		"crew": _snapshot.crews,
		"shield": _snapshot.shields,
		"pile": _snapshot.piles,
	}, tapped, to_screen, REACH)
	match found.get("kind"):
		"crew":
			toggle_crew(found.thing.id)
		"shield":
			_choose(Choice.SHIELD, found.thing.id)
			notice_wanted.emit("Tap where to move it. It must set up again before it works.")
		"pile":
			notice_wanted.emit("%d metal and %d rare metal. Choose a crew to gather it."
					% [found.thing.metal, found.thing.rare_metal])
		_:
			return false
	return true


func _nearest(kinds: Dictionary, tapped: Vector2, to_screen: Callable, reach: float) -> Dictionary:
	var nearest := {}
	for kind: String in kinds:
		for thing: Dictionary in kinds[kind]:
			var distance := tapped.distance_to(to_screen.call(Ground.to_world(thing.x, thing.y)))
			if distance < reach:
				reach = distance
				nearest = {"kind": kind, "thing": thing}
	return nearest


func _order_crew(command: Dictionary) -> void:
	if choice != Choice.CREW:
		notice_wanted.emit("Choose a crew first.")
		return
	command["crew"] = chosen
	_give(command)


func _give(command: Dictionary) -> void:
	command_given.emit(command)


func _choose(what: Choice, id: int) -> void:
	choice = what
	chosen = id
	choice_changed.emit()


func _find(things: Array, id: int) -> Dictionary:
	for thing: Dictionary in things:
		if thing.id == id:
			return thing
	return {}
