class_name BuildingsFeature
extends PlacingFeature
## Buildings on the region screen: choosing, placing, repairing and removing them. The
## simulation says where one may stand and what it costs.

const PANEL := preload("res://scenes/buildings/build_panel.tscn")

var _panel: BuildPanel = PANEL.instantiate()
## A button for each kind, in the order of the snapshot.
var _offers: Array[Button] = []

var _snapshot := {}
var _steps_per_second := 1
var _shapes: Dictionary[int, BuildingShape] = {}

## The kind that waits for a place, as in the snapshot, or nothing.
var _kind := {}
var _preview: BuildingShape

## The chosen building, or 0.
var _chosen := 0
## Whether Remove was pressed once, and when.
var _asks := false
var _asked_at := 0
## The building that the next chosen crew repairs, or 0.
var _to_repair := 0

## What the last fall did to buildings: their names, by id.
var _broken := {}
var _damaged := {}
var _saved := {}


func _ready() -> void:
	super()
	_panel.build_pressed.connect(_confirm)
	_panel.repair_pressed.connect(_ask_for_crew)
	_panel.remove_pressed.connect(_press_remove)


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("buildings")


func order_panel() -> Control:
	return _panel


func offers() -> Array[Button]:
	return _offers


func labels() -> Array[MapLabel]:
	var found: Array[MapLabel] = []
	for shape in _shapes.values():
		found.append(shape.label)
	return found


func standing() -> Dictionary[String, Node3D]:
	var found: Dictionary[String, Node3D] = {}
	for id in _shapes:
		found["building %d %s" % [id, _shapes[id].look()]] = _shapes[id].solid()
	return found


func clear() -> void:
	for shape in _shapes.values():
		shape.queue_free()
	_shapes.clear()
	_snapshot = {}
	_chosen = 0
	_to_repair = 0
	stop_placing()
	_forget_fall()
	for button in _offers:
		button.hide()
	_panel.hide()


func show_snapshot(snapshot: Dictionary, steps_per_second: int) -> void:
	_snapshot = snapshot
	_steps_per_second = steps_per_second
	_show_offers()
	var standing := {}
	for building: Dictionary in snapshot.buildings.placed:
		standing[building.id] = true
		if building.id not in _shapes:
			_shapes[building.id] = BuildingShape.new(building)
			add_child(_shapes[building.id])
		_shapes[building.id].update(building, snapshot.step, steps_per_second)
	for id: int in _shapes.keys():
		if id not in standing:
			_shapes[id].queue_free()
			_shapes.erase(id)
	# Metal, slag and other buildings change what is allowed.
	ask_again()


## Comes with every change of choice, and after every snapshot.
func show_choice(crew: int, thing: int, placing: bool) -> void:
	if not placing:
		stop_placing()
	if thing != _chosen:
		_asks = false
	_chosen = thing
	if _to_repair != 0 and thing != _to_repair:
		if crew != 0:
			# Later, because the crew is still being chosen.
			_send_to_repair.call_deferred(crew, _to_repair)
		_to_repair = 0
	for id in _shapes:
		_shapes[id].ring.visible = id == thing
	_show_panel()


func things(snapshot: Dictionary) -> Array[Dictionary]:
	var found: Array[Dictionary] = []
	for building: Dictionary in snapshot.buildings.placed:
		var words := _state(building, snapshot)
		if _is_in_danger(building):
			words += "\n" + tr("buildings.danger")
		found.append({"kind": "building", "id": building.id, "x": building.x, "y": building.y,
				"width": mini(building.width, building.depth) * Ground.TILE_METRES / 2.0,
				"height": _height_of(building.id), "text": words})
	return found


func pick(target: Dictionary, crew: int) -> bool:
	if crew != 0:
		# On a building that is whole, a crew is sent to the ground beside it, as anywhere else.
		var building := _find(target.id)
		if building.is_empty() or building.health >= building.max_health:
			return false
		order_given.emit({"type": "repair_building", "crew": crew, "building": target.id})
	elif target.id == orders.chosen_thing(self):
		orders.clear()
	else:
		orders.choose_thing(self, target.id, "")
		if _snapshot.outcome != null:
			notice_wanted.emit(refusal("run_over"))
		else:
			_say_if_covered(tr("buildings.chosen").format({"name": _name_of(target.id)}))
	return true


func words_at(kind: String, at: Vector2i) -> String:
	var here := _ask(at) if kind == "place" and is_placing() else {}
	if here.is_empty():
		return ""
	if here.refused != null:
		return refusal(here.refused)
	return tr("buildings.room_here").format({"name": BuildingWords.title(_kind.kind)})


func show_event(event: Dictionary) -> void:
	match event.type:
		"phase_started":
			if event.phase == "warning":
				_forget_fall()
		"building_damaged":
			(_broken if event.health == 0 else _damaged)[event.building] = _name_of(event.building)
		"building_saved":
			_saved[event.building] = _name_of(event.building)
		"building_removed":
			notice_wanted.emit(tr("buildings.removed").format(
					{"name": _name_of(event.building), "metal": event.metal + ChainWords.refund(event.building, _snapshot)}))


func report(whole_run: bool) -> String:
	# The report of a run is about the pad. Buildings are gone with it.
	if whole_run:
		return ""
	var lines: Array[String] = []
	if not _broken.is_empty():
		lines.append(tr("buildings.report.broken").format({"names": _list(_broken)}))
	for id: int in _broken:
		_damaged.erase(id)
	if not _damaged.is_empty():
		lines.append(tr("buildings.report.damaged").format({"names": _list(_damaged)}))
	if not _saved.is_empty():
		lines.append(tr("buildings.report.saved").format({"names": _list(_saved)}))
	return "\n".join(lines)


## Waits for a place for this kind.
func choose_kind(kind: String) -> void:
	for one: Dictionary in _kinds():
		if one.kind != kind:
			continue
		start_placing()
		_kind = one
		_show_panel()
		_say_if_covered(tr("buildings.choose_place"))


func _unhandled_key_input(event: InputEvent) -> void:
	if _offers.is_empty() or not is_order_key(event, _offers[0]):
		return
	if event.is_action_pressed(&"build"):
		_choose_next_kind()
	elif event.is_action_pressed(&"remove_building"):
		if _chosen == 0 and orders.choice != Orders.Choice.THING:
			notice_wanted.emit(tr("buildings.choose_first"))
		elif _chosen != 0:
			_press_remove()


func _show_offers() -> void:
	var kinds := _kinds()
	while _offers.size() < kinds.size():
		var button := new_button("Kind", "")
		button.toggle_mode = true
		button.theme_type_variation = &"ChoiceButton"
		button.pressed.connect(func() -> void: choose_kind(button.get_meta(&"kind")))
		KeyBindings.add_hint(button, &"build")
		_offers.append(button)
	for index in _offers.size():
		var button := _offers[index]
		button.visible = index < kinds.size() and _snapshot.outcome == null
		if button.visible:
			var kind: Dictionary = kinds[index]
			button.name = "Kind_" + kind.kind
			button.set_meta(&"kind", kind.kind)
			button.text = BuildingWords.offer(kind)
			button.disabled = kind.price.metal > _snapshot.metal or kind.price.rare_metal > _snapshot.rare_metal


## With keys, each press goes on to the next kind.
func _choose_next_kind() -> void:
	var names := _kinds().map(func(kind: Dictionary) -> String: return kind.kind)
	choose_kind(names[(names.find(_kind.get("kind", "")) + 1) % names.size()])


func _confirm() -> void:
	if spot.is_empty():
		return
	if spot.refused != null:
		notice_wanted.emit(refusal(spot.refused))
		return
	var order := {"type": "place_building", "kind": _kind.kind, "x": spot.x, "y": spot.y}
	orders.clear()
	order_given.emit(order)


func _ask_for_crew() -> void:
	_to_repair = _chosen
	# On a phone, this brings back the crews.
	_show_panel()
	notice_wanted.emit(tr("buildings.choose_crew"))


func _send_to_repair(crew: int, building: int) -> void:
	order_given.emit({"type": "repair_building", "crew": crew, "building": building})


func _press_remove() -> void:
	if not _asks:
		_asks = true
		_asked_at = Time.get_ticks_msec()
		_show_panel()
	elif Time.get_ticks_msec() - _asked_at >= TOO_SOON:
		var building := _chosen
		orders.clear()
		order_given.emit({"type": "remove_building", "building": building})


func _height_of(id: int) -> float:
	return maxf(_shapes[id].height, BuildingShape.HEIGHT) if id in _shapes else BuildingShape.HEIGHT


func _ask(at: Vector2i) -> Dictionary:
	var answer: Variant = sim.ask(&"building_spot", [_kind.kind, at.x, at.y])
	return answer if answer != null else {}


func _is_same(one: Dictionary, other: Dictionary) -> bool:
	return one.tile_x == other.tile_x and one.tile_y == other.tile_y


func _draw_spot() -> void:
	if _preview == null:
		_preview = BuildingShape.new(spot, true)
		add_child(_preview)
	_preview.move_to(spot)
	_preview.show_allowed(spot.refused == null)


func _remove_preview() -> void:
	_kind = {}
	if _preview != null:
		_preview.queue_free()
		_preview = null


## The panel says what to do. On a small screen the open list of the map takes its place, and
## shows messages instead.
func _say_if_covered(words: String) -> void:
	if not _panel.is_visible_in_tree():
		notice_wanted.emit(words)


func _show_panel() -> void:
	for button in _offers:
		button.set_pressed_no_signal(button.get_meta(&"kind", "") == _kind.get("kind"))
	var building := _find(_chosen)
	if _snapshot.is_empty() or _snapshot.outcome != null:
		_panel.hide()
	elif not _kind.is_empty():
		_panel.show_place(tr("buildings.choose_place") if spot.is_empty() else BuildingWords.about(_kind, spot),
				not spot.is_empty() and spot.refused == null)
	elif not building.is_empty() and _to_repair == 0:
		_panel.show_building(building, _state(building, _snapshot), _asks, ChainWords.refund(_chosen, _snapshot))
	else:
		_panel.hide()


## Whether forecast slag could reach any part of a building that no working shield covers.
func _is_in_danger(building: Dictionary) -> bool:
	var middle := Vector2(building.x, building.y)
	for shield: Dictionary in _snapshot.shields:
		if shield.health > 0 and shield.ready_at_step <= _snapshot.step \
				and middle.distance_to(Vector2(shield.x, shield.y)) <= shield.radius:
			return false
	var half := Vector2(building.width, building.depth) * Ground.UNITS_PER_TILE / 2.0
	return _snapshot.zones.any(func(zone: Dictionary) -> bool:
		var centre := FallForecast.nearest(zone, middle)
		for closer in 4:
			# In a gale, the nearest place to the building's middle may not be the nearest to its walls.
			centre = FallForecast.nearest(zone, centre.clamp(middle - half, middle + half))
		return centre.distance_to(centre.clamp(middle - half, middle + half)) <= zone.radius + zone.blast_radius)


## How a building is, and how its work gets on if it has any.
func _state(building: Dictionary, snapshot: Dictionary) -> String:
	var words := BuildingWords.state(building, snapshot.step, _steps_per_second)
	var work := ChainWords.work(building.id, snapshot.chains) if snapshot.has("chains") else ""
	return words if work.is_empty() else words + " " + work


func _kinds() -> Array:
	return _snapshot.buildings.kinds if _snapshot.has("buildings") else []


func _find(id: int) -> Dictionary:
	if _snapshot.has("buildings"):
		for building: Dictionary in _snapshot.buildings.placed:
			if building.id == id:
				return building
	return {}


func _name_of(id: int) -> String:
	var building := _find(id)
	return tr("buildings.unknown") if building.is_empty() else BuildingWords.title(building.kind)


func _forget_fall() -> void:
	_broken.clear()
	_damaged.clear()
	_saved.clear()


func _list(names: Dictionary) -> String:
	return tr("screen.list.names").join(names.values())
