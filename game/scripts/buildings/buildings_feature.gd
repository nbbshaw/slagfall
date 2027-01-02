class_name BuildingsFeature
extends PlacingFeature
## Buildings on the region screen: choosing, placing, repairing and removing them. The
## simulation says where one may stand and what it costs.

const PANEL := preload("res://scenes/buildings/build_panel.tscn")

## Up to this size of text, the panel of a workshop also says what its goods are for. In larger text
## the words would push its buttons out of sight on a phone.
const MOST_FOR_WHY := 1.0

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
## The order that the next chosen crew gets, without the crew, or nothing.
var _waiting := {}
## The gun that waits for its new place, or 0.
var _moving := 0

## What the last fall did to buildings: their names, by id.
var _broken := {}
var _damaged := {}
var _saved := {}
## How many guns found too little powder for the wave, and the step that the last phase began on.
var _not_loaded := 0
var _phase_step := -1


func _ready() -> void:
	super()
	_panel.build_pressed.connect(_confirm)
	_panel.repair_pressed.connect(_ask_for_crew.bind("repair_building"))
	_panel.set_up_pressed.connect(_ask_for_crew.bind("set_up_building"))
	_panel.move_pressed.connect(_press_move)
	_panel.remove_pressed.connect(_press_remove)
	_panel.powder_toggled.connect(_let_load)
	_panel.refused.connect(notice_wanted.emit)
	_panel.belt_pressed.connect(func() -> void: orders.belt_layer.start_from(_chosen))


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
		var solids := _shapes[id].solids()
		for part in solids:
			found["building %d %s" % [id, part]] = solids[part]
	return found


func clear() -> void:
	for shape in _shapes.values():
		shape.queue_free()
	_shapes.clear()
	_snapshot = {}
	_chosen = 0
	_waiting = {}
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
			_shapes[building.id] = _new_shape(building, building.kind)
			add_child(_shapes[building.id])
		elif GunWords.is_gun(building):
			_shapes[building.id].move_to(building)
		if GunWords.is_gun(building):
			_shapes[building.id].is_run_over = snapshot.outcome != null
		_shapes[building.id].update(building, snapshot.step, steps_per_second,
				UpgradeParts.on(snapshot, "building", building.id))
		if building.get("target") != null:
			_aim(_shapes[building.id], building.target, _snapshot.waves.enemies)
		elif building.has("nest"):
			_aim(_shapes[building.id], building.nest, _snapshot.hive.nests)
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
	if not _waiting.is_empty() and thing != _waiting.building:
		if crew != 0:
			# Later, because the crew is still being chosen.
			order_given.emit.call_deferred(_waiting.merged({"crew": crew}))
		_waiting = {}
	for id in _shapes:
		_shapes[id].show_ring(id == thing)
	_show_panel()


func things(snapshot: Dictionary) -> Array[Dictionary]:
	var found: Array[Dictionary] = []
	for building: Dictionary in snapshot.buildings.placed:
		var words := _state(building, snapshot) + UpgradeWords.fitted(snapshot, "building", building.id)
		if snapshot.has("chains"):
			for more: String in [ChainWords.stocks(building.id, snapshot.chains), GunWords.load_mark(building, snapshot)]:
				words += "" if more.is_empty() else "\n" + more
			if snapshot.chains.works.any(func(one: Dictionary) -> bool: return one.building == building.id and one.get("slowest", false)):
				words += "\n" + tr("chains.map.slowest")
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
		if building.is_empty():
			return false
		if GunWords.wants_set_up(building):
			order_given.emit({"type": "set_up_building", "crew": crew, "building": target.id})
		elif building.health < building.max_health:
			order_given.emit({"type": "repair_building", "crew": crew, "building": target.id})
		else:
			return false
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
	return BuildingWords.not_needed(_kind, _snapshot) + GunWords.out_of_reach(_kind, here, _snapshot) + tr("buildings.room_here").format({"name": BuildingWords.title(_kind.kind)})


func show_event(event: Dictionary) -> void:
	match event.type:
		"phase_started":
			_phase_step = event.step
			if event.phase == "warning":
				_forget_fall()
		"building_placed":
			# The snapshot does not have it yet.
			_offer_to_set_up.call_deferred(event.building)
		"enemy_hit_building":
			if event.health == 0:
				notice_wanted.emit(tr("guns.broken_by_enemy").format({"name": _name_of(event.building)}))
		"wave_started":
			_not_loaded = 0
		"gun_powder_set":
			if not _panel.shows_switch():
				notice_wanted.emit(GunWords.switch(_powder_of(_find(event.building)), event.on).replace("\n", " "))
		"gun_not_loaded":
			_not_loaded += 1
			# As the warning begins, the message about slag matters more. The report tells of the guns.
			if event.step != _phase_step:
				notice_wanted.emit(_about_not_loaded())
		"building_damaged":
			(_broken if event.health == 0 else _damaged)[event.building] = _name_of(event.building)
		"building_saved":
			_saved[event.building] = _name_of(event.building)
		"building_removed":
			notice_wanted.emit(tr("buildings.removed").format(
					{"name": _name_of(event.building), "metal": event.metal + ChainWords.refund(event.building, _snapshot)}))


func losses() -> int:
	return _broken.size() + _damaged.keys().filter(func(id: int) -> bool: return id not in _broken).size()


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
	if _not_loaded > 0:
		lines.append(_about_not_loaded())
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
	elif event.is_action_pressed(&"move_gun"):
		if GunWords.is_gun(_find(_chosen)):
			_press_move()
		else:
			notice_wanted.emit(tr("guns.choose_first"))
	elif event.is_action_pressed(&"load_gun") and _kinds().any(func(kind: Dictionary) -> bool: return kind.has("powder")):
		var gun := _find(_chosen)
		if gun.has("powder"):
			_let_load(not gun.powder.on)
		else:
			notice_wanted.emit(tr("guns.choose_first"))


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
			grey_out(button, why_not_paid(_snapshot, kind.price.metal, kind.price.rare_metal))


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
	if _moving != 0:
		var order_to_move := {"type": "move_building", "building": _moving, "x": spot.x, "y": spot.y}
		orders.choose_thing(self, _moving, "")
		_wait_for_crew(order_to_move)
		return
	var order := {"type": "place_building", "kind": _kind.kind, "x": spot.x, "y": spot.y}
	orders.clear()
	order_given.emit(order)


func _ask_for_crew(order: String) -> void:
	_wait_for_crew({"type": order, "building": _chosen})


func _wait_for_crew(order: Dictionary) -> void:
	_waiting = order
	# On a phone, this brings back the crews.
	_show_panel()
	notice_wanted.emit(tr({"repair_building": "buildings.choose_crew", "set_up_building": "guns.choose_crew",
			"move_building": "guns.choose_crew_to_move"}[order.type]))


## A new gun does nothing without a crew, so this asks for one at once.
func _offer_to_set_up(id: int) -> void:
	if GunWords.is_gun(_find(id)) and orders.choice == Orders.Choice.NOTHING:
		orders.choose_thing(self, id, "")
		_ask_for_crew("set_up_building")


func _press_move() -> void:
	var gun := _find(_chosen)
	start_placing()
	_moving = gun.id
	# An upgrade may let it shoot further than others.
	_kind = _kind_of(gun.kind).merged({"reach": gun.get("reach", _kind_of(gun.kind).reach)}, true)
	_show_panel()
	_say_if_covered(tr("guns.choose_place"))


func _let_load(on: bool) -> void:
	order_given.emit({"type": "set_gun_powder", "building": _chosen, "on": on})


func _press_remove() -> void:
	# The question is asked on the panel.
	orders.look_closer(false)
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
	var answer: Variant = sim.ask(&"building_spot", [_kind.kind, at.x, at.y]) if _moving == 0 \
			else sim.ask(&"move_spot", [_moving, at.x, at.y])
	return answer if answer != null else {}


func _is_same(one: Dictionary, other: Dictionary) -> bool:
	return one.tile_x == other.tile_x and one.tile_y == other.tile_y


func _has_warning() -> bool:
	return not (BuildingWords.not_needed(_kind, _snapshot) + GunWords.out_of_reach(_kind, spot, _snapshot)).is_empty()


func _draw_spot() -> void:
	if _preview == null:
		_preview = _new_shape(spot, _kind.kind, true)
		add_child(_preview)
	_preview.move_to(spot)
	_preview.show_allowed(spot.refused == null)


func _remove_preview() -> void:
	_kind = {}
	_moving = 0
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
		button.set_pressed_no_signal(_moving == 0 and button.get_meta(&"kind", "") == _kind.get("kind"))
	var building := _find(_chosen)
	if _snapshot.is_empty() or _snapshot.outcome != null:
		_panel.hide()
	elif not _kind.is_empty():
		var moves := _moving != 0
		var warning := BuildingWords.not_needed(_kind, _snapshot)
		_panel.show_place(warning + tr("guns.choose_place" if moves else "buildings.choose_place") if spot.is_empty()
				else BuildingWords.about(_kind, spot, moves, _snapshot.has("hive"), warning + GunWords.out_of_reach(_kind, spot, _snapshot)) + (_what_for(_kind) if spot.get("refused") == null else ""), not spot.is_empty() and spot.refused == null, moves)
	elif not building.is_empty() and _waiting.is_empty() and not orders.looks_closer:
		var words := _state(building, _snapshot) + UpgradeWords.fitted(_snapshot, "building", _chosen).replace("\n", " ")
		words += GunWords.loading(building, _kind_of(building.kind))
		_panel.show_building(building, words, _asks, ChainWords.refund(_chosen, _snapshot), _powder_of(building),
				orders.belt_layer.has_goods(_chosen), orders.belt_layer.may_start(), _what_for(_kind_of(building.kind)))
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
	words += GunWords.state(building, snapshot.crews, _steps_per_second, _kind_of(building.kind))
	return words if work.is_empty() else words + " " + work


## What the goods of a workshop are for, or nothing for any other building. Large text has no room
## for it beside the buttons, so there only the hints and the stores say it.
func _what_for(kind: Dictionary) -> String:
	if TextSize.factor > MOST_FOR_WHY:
		return ""
	var gun := ChargeWords.gun_with_powder(_snapshot)
	var goods: Array = [gun.get("powder", {}).get("goods"), _snapshot.get("charges", {}).get("goods")]
	return " " + ChargeWords.what_for(_snapshot) if kind.get("makes") != null and kind.makes in goods else ""


func _kind_of(called: String) -> Dictionary:
	for kind: Dictionary in _kinds():
		if kind.kind == called:
			return kind
	return {}


## The name of what a building can load with, or nothing.
func _powder_of(building: Dictionary) -> String:
	return ChainWords.goods(_kind_of(building.kind).powder.goods) if building.has("powder") else ""


func _new_shape(place: Dictionary, kind: String, planned := false) -> BuildingShape:
	var far: int = (_kind if planned else _kind_of(kind)).get("reach", 0)
	return BuildingShape.new(place, planned) if far == 0 else GunShape.new(place, far, planned)


func _aim(gun: GunShape, target: int, among: Array) -> void:
	for one: Dictionary in among:
		if one.id == target:
			gun.aim_at(one.x, one.y)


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
	_not_loaded = 0


func _about_not_loaded() -> String:
	return tr_n("guns.not_loaded", "guns.not_loaded.many", _not_loaded).format({"count": _not_loaded})


func _list(names: Dictionary) -> String:
	return tr("screen.list.names").join(names.values())
