class_name LossFeature
extends PlacingFeature
## People who died, the goodbye of their crews, and the memorials that the player may build. The
## words here are plain, because nobody should have to guess what happened.

const PANEL := preload("res://scenes/loss/memorial_panel.tscn")
## More names than this are shortened.
const MOST_NAMES := 4

var _panel: MemorialPanel = PANEL.instantiate()
var _offer := new_button("Memorial", "")
var _build := new_button("BuildMemorial", "loss.build")

var _snapshot := {}
var _shapes: Dictionary[int, MemorialShape] = {}
var _preview: MemorialShape
var _crew := 0
## The names of those who died in this run, by id. They are no longer in the snapshot.
var _names := {}
## Lines for the report about the last fall.
var _died: Array[String] = []


func _ready() -> void:
	super()
	_offer.toggle_mode = true
	_offer.theme_type_variation = &"ChoiceButton"
	_offer.pressed.connect(_press_offer)
	_build.pressed.connect(_press_build)
	_panel.place_pressed.connect(_confirm)
	KeyBindings.add_hint(_offer, &"memorial")
	KeyBindings.add_hint(_build, &"memorial")


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("memorials")


func order_panel() -> Control:
	return _panel


func offers() -> Array[Button]:
	return [_offer]


func buttons() -> Array[Button]:
	return [_build]


func labels() -> Array[MapLabel]:
	var found: Array[MapLabel] = []
	for shape in _shapes.values():
		found.append(shape.label)
	return found


func standing() -> Dictionary[String, Node3D]:
	var found: Dictionary[String, Node3D] = {}
	for memorial: Dictionary in _snapshot.get("memorials", []):
		if memorial.id in _shapes:
			found["memorial %d %s" % [memorial.id, memorial.built]] = _shapes[memorial.id].solid
	return found


func clear() -> void:
	_snapshot = {}
	_crew = 0
	_names.clear()
	_died.clear()
	stop_placing()
	for shape in _shapes.values():
		shape.queue_free()
	_shapes.clear()
	for part: Control in [_offer, _build, _panel]:
		part.hide()


func show_snapshot(snapshot: Dictionary, _steps_per_second: int) -> void:
	_snapshot = snapshot
	# A memorial never goes away in a run.
	for memorial: Dictionary in snapshot.memorials:
		if memorial.place == null:
			continue
		if memorial.id not in _shapes:
			_shapes[memorial.id] = MemorialShape.new(memorial.tiles)
			add_child(_shapes[memorial.id])
			_shapes[memorial.id].move_to(memorial.place)
		_shapes[memorial.id].show_built(memorial)
	var next := _without_place()
	_offer.visible = snapshot.outcome == null and not next.is_empty()
	if _offer.visible:
		_offer.text = tr("loss.memorial").format({"metal": next.metal_cost})
		grey_out(_offer, why_not_paid(snapshot, next.metal_cost))
	elif is_placing():
		orders.clear()
	# What else was built may stand in the way now.
	ask_again()


## Comes with every change of choice, and after every snapshot.
func show_choice(crew: int, _thing: int, placing: bool) -> void:
	_crew = crew
	if not placing and is_placing():
		stop_placing()
	if _snapshot.memorials.any(func(memorial: Dictionary) -> bool: return memorial.place != null):
		allow(_build, "" if _snapshot.outcome == null and _to_build() != 0 else tr("loss.nothing_to_build"))
	_show_panel()


func things(snapshot: Dictionary) -> Array[Dictionary]:
	var found: Array[Dictionary] = []
	for memorial: Dictionary in snapshot.memorials:
		if memorial.place != null:
			found.append({"kind": "memorial", "id": memorial.id, "x": memorial.place.x, "y": memorial.place.y,
					"width": memorial.tiles * Ground.TILE_METRES / 2.0, "height": MemorialShape.HEIGHT if memorial.built else 1.0,
					"text": _state(memorial)})
	return found


func pick(target: Dictionary, crew: int) -> bool:
	for memorial: Dictionary in _snapshot.memorials:
		if memorial.id == target.id:
			if crew == 0:
				notice_wanted.emit(_state(memorial))
				return true
			if not memorial.built:
				order_given.emit({"type": "build_memorial", "crew": crew, "memorial": memorial.id})
				return true
	return false


func words_at(kind: String, at: Vector2i) -> String:
	var here := _ask(at) if kind == "place" and is_placing() else {}
	return "" if here.is_empty() else _about(here)


func show_event(event: Dictionary) -> void:
	match event.type:
		"phase_started":
			if event.phase == "warning":
				_died.clear()
		"person_died":
			_names[event.person] = PeopleText.full_name(event)
			var words := {"name": _names[event.person], "crew": _crew_name(event.crew)}
			_died.append(tr("loss.report.died").format(words))
			notice_wanted.emit(tr("loss.died").format(words))
		"person_joined":
			# The snapshot does not have them yet.
			_say_joined.call_deferred(event)
		"crew_grieves":
			# The crew answers for itself when it is sent out all the same.
			if event.reason == "shelters":
				# Later, because the screen has words of its own for a warning.
				notice_wanted.emit.call_deferred(tr("loss.grieves" if event.person in _names else "loss.grieves.unnamed").format(
						{"crew": _crew_name(event.crew), "name": _names.get(event.person, "")}))
		"memorial_placed":
			notice_wanted.emit(tr("loss.placed"))
		"memorial_built":
			for memorial: Dictionary in _snapshot.memorials:
				if memorial.id == event.memorial:
					# After the line that the crew has finished.
					notice_wanted.emit.call_deferred(tr("loss.built").format({"names": _names_on(memorial)}))


func losses() -> int:
	return _died.size()


func report(whole_run: bool) -> String:
	if not whole_run:
		return "\n".join(_died)
	var all: Array[String] = []
	for memorial: Dictionary in _snapshot.get("memorials", []):
		for person: Dictionary in memorial.people:
			all.append(PeopleText.full_name(person))
	return "" if all.is_empty() else tr("loss.report.run").format({"names": _list(all)})


func _unhandled_key_input(event: InputEvent) -> void:
	if not event.is_action_pressed(&"memorial"):
		return
	if is_order_key(event, _build):
		_press_build()
	elif is_order_key(event, _offer) and not _offer.disabled:
		_press_offer()


func _press_offer() -> void:
	if is_placing():
		orders.clear()
	else:
		start_placing()
		_show_panel()
		if not _panel.is_visible_in_tree():
			notice_wanted.emit(_how_to_choose())


func _press_build() -> void:
	if is_refused(_build):
		return
	order_given.emit({"type": "build_memorial", "crew": _crew, "memorial": _to_build()})


func _ask(at: Vector2i) -> Dictionary:
	var answer: Variant = sim.ask(&"memorial_spot", [at.x, at.y])
	return answer if answer != null else {}


func _is_same(one: Dictionary, other: Dictionary) -> bool:
	return one.tile_x == other.tile_x and one.tile_y == other.tile_y


func _draw_spot() -> void:
	if _preview == null:
		_preview = MemorialShape.new(spot.width, true)
		add_child(_preview)
	_preview.move_to(spot)
	_preview.show_allowed(spot.refused == null)


func _remove_preview() -> void:
	if _preview != null:
		_preview.queue_free()
		_preview = null


func _confirm() -> void:
	if spot.is_empty():
		return
	if spot.refused != null:
		notice_wanted.emit(refusal(spot.refused))
		return
	var order := {"type": "place_memorial", "memorial": _without_place().id, "x": spot.x, "y": spot.y}
	orders.clear()
	order_given.emit(order)


func _show_panel() -> void:
	_offer.set_pressed_no_signal(is_placing())
	if _snapshot.is_empty() or not is_placing() or _without_place().is_empty():
		_panel.hide()
	else:
		_panel.show_place(_how_to_choose() if spot.is_empty() else _about(spot), not spot.is_empty() and spot.refused == null)


func _how_to_choose() -> String:
	return tr("loss.choose_place").format({"names": _names_on(_without_place())})


func _about(place: Dictionary) -> String:
	return tr("loss.fits") if place.refused == null else refusal(place.refused)


func _state(memorial: Dictionary) -> String:
	return tr("loss.state.built" if memorial.built else "loss.state.planned").format(
			{"names": _names_on(memorial), "fall": memorial.fall, "percent": memorial.built_percent})


func _names_on(memorial: Dictionary) -> String:
	return _list(memorial.people.map(PeopleText.full_name))


## People are never only counted, so a long list still begins with names.
func _list(names: Array) -> String:
	if names.size() <= MOST_NAMES:
		return Orders.names_of(names)
	return tr("loss.people.more").format({"names": tr("screen.list.comma").format({"names": names[0], "name": names[1]}),
			"count": names.size() - 2})


## The first memorial that waits for a place, or nothing.
func _without_place() -> Dictionary:
	for memorial: Dictionary in _snapshot.get("memorials", []):
		if memorial.place == null:
			return memorial
	return {}


## The memorial closest to the chosen crew that is not finished, or 0. One that it works on
## already needs no button.
func _to_build() -> int:
	var closest := 0
	var least := INF
	for crew: Dictionary in _snapshot.get("crews", []):
		if crew.id != _crew or crew.health == 0 or crew.task == "build_memorial":
			continue
		for memorial: Dictionary in _snapshot.memorials:
			if memorial.place != null and not memorial.built:
				var distance := Vector2(memorial.place.x - crew.x, memorial.place.y - crew.y).length()
				if distance < least:
					least = distance
					closest = memorial.id
	return closest


func _say_joined(event: Dictionary) -> void:
	for person: Dictionary in _snapshot.get("people", []):
		if person.id == event.person:
			notice_wanted.emit(tr("loss.joined").format({"name": PeopleText.full_name(person), "crew": _crew_name(event.crew)}))


func _crew_name(id: int) -> String:
	for crew: Dictionary in _snapshot.get("crews", []):
		if crew.id == id:
			return crew.name
	return tr("screen.crew.unknown")
