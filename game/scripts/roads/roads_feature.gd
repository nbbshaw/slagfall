class_name RoadsFeature
extends PlacingFeature
## Roads, on which crews are faster. One is laid by dragging from one place to another, and
## bent by dragging its middle. Two taps do the same as a drag. The simulation finds the way and
## says what it costs. Where slag has cut a road, a crew can mend the gap.

const PANEL := preload("res://scenes/roads/road_panel.tscn")
## How close a finger must be to an end of a planned road, or to the road, to take hold, in layout units.
const GRIP := 32.0

enum Drag { NOTHING, START, END, MIDDLE }

var _panel: RoadPanel = PANEL.instantiate()
var _button := new_button("Road", "roads.button")

var _snapshot := {}
var _roads := RoadShape.new()
## Cut tiles that touch, as one thing to mend, by the lowest tile in each and one more.
var _gaps: Dictionary[int, Array] = {}
var _gap_labels: Dictionary[int, MapLabel] = {}
var _known_cuts := []

## Where a new road starts, or null. `spot` is the plan once it has an end, with its `to` and `bend`.
var _from: Variant
var _plan: RoadShape
var _plan_label := MapLabel.new("", 0.0)
## Rings on both ends of the plan and where it bends, to take hold of.
var _rings: Array[MeshInstance3D] = []
var _dragging := Drag.NOTHING

## The chosen gap, or 0.
var _chosen := 0
## The gap that the next chosen crew mends, or 0.
var _to_mend := 0

## Cuts since the last warning.
var _cuts := 0


func _ready() -> void:
	super()
	_button.toggle_mode = true
	_button.theme_type_variation = &"ChoiceButton"
	_button.pressed.connect(_press_road)
	KeyBindings.add_hint(_button, &"road")
	_panel.lay_pressed.connect(_confirm)
	_panel.mend_pressed.connect(_ask_for_crew)
	camera.drag_moved.connect(_on_drag_moved)
	camera.drag_ended.connect(_on_drag_ended)
	_plan_label.hide()
	add_child(_roads)
	add_child(_plan_label)


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("roads")


func order_panel() -> Control:
	return _panel


func offers() -> Array[Button]:
	return [_button]


func labels() -> Array[MapLabel]:
	var found: Array[MapLabel] = [_plan_label]
	found.append_array(_gap_labels.values())
	return found


func clear() -> void:
	_snapshot = {}
	_roads.show_tiles([], [])
	_find_gaps([])
	_chosen = 0
	_to_mend = 0
	_cuts = 0
	stop_placing()
	_button.hide()
	_panel.hide()


func show_snapshot(snapshot: Dictionary, _steps_per_second: int) -> void:
	_snapshot = snapshot
	_button.visible = snapshot.outcome == null
	_button.disabled = snapshot.metal < snapshot.roads.metal_per_tile
	_roads.show_tiles(snapshot.roads.open, snapshot.roads.cut)
	_find_gaps(snapshot.roads.cut)
	if is_placing() and snapshot.outcome != null:
		orders.clear()
	ask_again()


## Comes with every change of choice, and after every snapshot.
func show_choice(crew: int, thing: int, placing: bool) -> void:
	if not placing and is_placing():
		stop_placing()
	_chosen = thing
	if _to_mend != 0 and thing != _to_mend:
		if crew != 0:
			# Later, because the crew is still being chosen.
			_send_to_mend.call_deferred(crew, _to_mend)
		_to_mend = 0
	_show_panel()


func things(_of: Dictionary) -> Array[Dictionary]:
	var found: Array[Dictionary] = []
	for id in _gaps:
		var at := _middle_of(_gaps[id])
		found.append({"kind": "road", "id": id, "x": at.x, "y": at.y, "width": RoadShape.WIDTH / 2.0, "height": 0.5,
				"text": _about(id)})
	return found


func pick(target: Dictionary, crew: int) -> bool:
	if crew != 0:
		_send_to_mend(crew, target.id)
	elif target.id == orders.chosen_thing(self):
		orders.clear()
	else:
		orders.choose_thing(self, target.id, "")
		_say_if_covered(target.get("text", ""))
	return true


func words_at(kind: String, at: Vector2i) -> String:
	if _snapshot.is_empty() or kind != "place":
		return ""
	var lines: Array[String] = []
	var tile := RoadShape.tile_at(at)
	if tile in _snapshot.roads.open:
		lines.append(tr("roads.here").format({"times": _times()}))
	elif tile in _snapshot.roads.cut:
		lines.append(tr("roads.cut_here"))
	if is_placing() and _from != null:
		var bends := _can_bend()
		var way := _way(_from, spot.to, at) if bends else _way(_from, at, null)
		if way.get("refused") != null:
			lines.append(refusal(way.refused))
		elif not way.is_empty():
			lines.append(tr("roads.bend_here" if bends else "roads.end_here").format({"metal": way.metal}))
	return " ".join(lines)


func show_event(event: Dictionary) -> void:
	match event.type:
		"phase_started":
			if event.phase == "warning":
				_cuts = 0
		"road_cut":
			_cuts += 1
		"road_laid":
			notice_wanted.emit(tr("roads.laid").format({"metal": event.metal}))


## The number of places that the report names.
func losses() -> int:
	return _cuts


func report(whole_run: bool) -> String:
	if whole_run or _cuts == 0:
		return ""
	return tr_n("roads.report.cut", "roads.report.cut.many", _cuts).format({"count": _cuts})


func start_placing() -> void:
	super()
	camera.takes_drag = _takes_drag


func stop_placing() -> void:
	_from = null
	if _dragging != Drag.NOTHING:
		_dragging = Drag.NOTHING
		camera.drop_drag()
	if camera.takes_drag == _takes_drag:
		camera.takes_drag = Callable()
	super()


## Asks again about the same way, because metal and other roads change what is allowed.
func ask_again() -> void:
	if not spot.is_empty():
		_plan_way(_from, spot.to, spot.bend)


## A tap or an entry of the list: first the start, then the end, then the end again to lay it.
## Any other place bends the road, or is a new end if there is no way to the first.
func place(at: Vector2i, _thing: Dictionary) -> void:
	if _from == null:
		_start_at(at)
		_say_if_covered(_how_to_go_on())
	elif spot.is_empty():
		if not _is_same_tile(at, _from):
			_plan_way(_from, at, null)
	elif _is_same_tile(at, spot.to) or _is_same_tile(at, spot.bend):
		if Time.get_ticks_msec() - _shown_at >= TOO_SOON:
			_confirm()
	elif _can_bend():
		_plan_way(_from, spot.to, at)
	else:
		_plan_way(_from, at, null)
	_show_panel()


func _unhandled_key_input(event: InputEvent) -> void:
	if is_order_key(event, _button) and event.is_action_pressed(&"road"):
		_press_road()


## Roads do not follow a mouse that only hovers.
func _unhandled_input(_event: InputEvent) -> void:
	pass


func _process(_delta: float) -> void:
	pass


func _press_road() -> void:
	if is_placing():
		orders.clear()
	elif _button.disabled:
		notice_wanted.emit(refusal("not_enough_metal"))
	else:
		start_placing()
		_show_panel()
		_say_if_covered(_how_to_go_on())
	_button.set_pressed_no_signal(is_placing())


## Whether a drag that begins here is for a road and not for the map. The first one always is,
## and two fingers move the map at any time.
func _takes_drag(from: Vector2) -> bool:
	if _from == null:
		_start_at(Ground.to_units(camera.ground_at(from)))
		_dragging = Drag.END
		return true
	var nearest := GRIP
	var hold := Drag.NOTHING
	var holds := {Drag.END: _from} if spot.is_empty() else {Drag.END: spot.to, Drag.START: _from}
	for which: Drag in holds:
		var distance := _distance_on_screen(holds[which], from)
		if distance < nearest:
			nearest = distance
			hold = which
	if _can_bend():
		if _distance_on_screen(_handle(), from) < nearest:
			hold = Drag.MIDDLE
		elif hold == Drag.NOTHING and spot.tiles.any(
				func(tile: int) -> bool: return _distance_on_screen(RoadShape.middle_of(tile), from) <= GRIP):
			hold = Drag.MIDDLE
	_dragging = hold
	return hold != Drag.NOTHING


func _on_drag_moved(to: Vector2) -> void:
	var at := Ground.to_units(camera.ground_at(to))
	match _dragging:
		Drag.NOTHING:
			return
		Drag.MIDDLE:
			if not _is_same_tile(at, spot.bend):
				_plan_way(_from, spot.to, at)
		Drag.START:
			if not _is_same_tile(at, _from) and not _is_same_tile(at, spot.to):
				_plan_way(at, spot.to, spot.bend)
		Drag.END:
			if _is_same_tile(at, _from):
				if not spot.is_empty():
					_start_at(_from)
			elif spot.is_empty() or not _is_same_tile(at, spot.to):
				_plan_way(_from, at, spot.get("bend"))
	_show_panel()


func _on_drag_ended(_to: Vector2, _canceled: bool) -> void:
	if _dragging == Drag.NOTHING:
		return
	_dragging = Drag.NOTHING
	if spot.is_empty():
		_say_if_covered(_how_to_go_on())
	_show_panel()


func _start_at(at: Vector2i) -> void:
	_from = at
	spot = {}
	_draw_spot()


func _plan_way(from: Vector2i, to: Vector2i, bend: Variant) -> void:
	var next := _way(from, to, bend)
	if next.is_empty():
		return
	if spot.is_empty() or from != _from or to != spot.to or bend != spot.bend:
		_shown_at = Time.get_ticks_msec()
	_from = from
	spot = next
	_draw_spot()


func _way(from: Vector2i, to: Vector2i, bend: Variant) -> Dictionary:
	var answer: Variant = sim.ask(&"road_plan", [from.x, from.y, to.x, to.y, bend])
	return {} if answer == null or answer.is_empty() else answer.merged({"to": to, "bend": bend})


## A bend only makes a road longer, so it cannot help one that is not possible.
func _can_bend() -> bool:
	return not spot.is_empty() and spot.refused == null


## Where to take hold of a planned road to bend it.
func _handle() -> Vector2i:
	return spot.bend if spot.bend != null else RoadShape.middle_of(spot.tiles[spot.tiles.size() / 2])


func _draw_spot() -> void:
	if _plan == null:
		_plan = RoadShape.new(true)
		_plan.position.y = RoadShape.THICK
		add_child(_plan)
	_plan.show_tiles(spot.get("tiles", []), [])
	var held: Array[Vector2i] = [_from]
	if not spot.is_empty():
		held.append(spot.to)
		if _can_bend():
			held.append(_handle())
	while _rings.size() > held.size():
		_rings.pop_back().queue_free()
	while _rings.size() < held.size():
		_rings.append(LandMarking.ring(2.2, 3.2, Palette.LAMP))
		add_child(_rings[-1])
	for index in held.size():
		_rings[index].position = Ground.to_world(held[index].x, held[index].y) + Vector3.UP * 0.8
	_plan_label.visible = not spot.is_empty()
	if not spot.is_empty():
		_plan_label.text = tr("roads.price").format({"metal": spot.metal}) if spot.refused == null else tr("roads.map.not_possible")
		_plan_label.position = _rings[-1].position + Vector3.UP * 3.0


func _remove_preview() -> void:
	if _plan != null:
		_plan.queue_free()
		_plan = null
	for ring in _rings:
		ring.queue_free()
	_rings.clear()
	_plan_label.hide()


func _confirm() -> void:
	if spot.is_empty():
		return
	if spot.refused != null:
		notice_wanted.emit(refusal(spot.refused))
		return
	var order := {"type": "lay_road", "x": _from.x, "y": _from.y, "to_x": spot.to.x, "to_y": spot.to.y}
	if spot.bend != null:
		order["bend_x"] = spot.bend.x
		order["bend_y"] = spot.bend.y
	orders.clear()
	order_given.emit(order)


func _ask_for_crew() -> void:
	_to_mend = _chosen
	# On a phone, this brings back the crews.
	_show_panel()
	notice_wanted.emit(tr("roads.choose_crew"))


## Starts at the end of the gap that is closest to the crew, and the crew goes on by itself.
func _send_to_mend(crew: int, gap: int) -> void:
	if gap not in _gaps:
		return
	var from := Vector2.ZERO
	for one: Dictionary in _snapshot.crews:
		if one.id == crew:
			from = Vector2(one.x, one.y)
	var closest := Vector2i.ZERO
	var least := INF
	for tile: int in _gaps[gap]:
		var at := RoadShape.middle_of(tile)
		if from.distance_to(at) < least:
			least = from.distance_to(at)
			closest = at
	order_given.emit({"type": "repair_road", "crew": crew, "x": closest.x, "y": closest.y})


func _show_panel() -> void:
	_button.set_pressed_no_signal(is_placing())
	if _snapshot.is_empty() or _snapshot.outcome != null:
		_panel.hide()
	elif is_placing():
		var words := _how_to_go_on()
		if not spot.is_empty():
			words = tr("roads.planned").format({"times": _times()}) if spot.refused == null else refusal(spot.refused)
		_panel.show_plan(words, spot.get("metal", 0), _can_bend())
	elif _chosen in _gaps and _to_mend == 0:
		_panel.show_gap(_about(_chosen))
	else:
		_panel.hide()


func _how_to_go_on() -> String:
	if _from != null:
		return tr("roads.choose_end")
	return tr("roads.choose_start" if DisplayServer.is_touchscreen_available() else "roads.choose_start_mouse")


## While the open list covers the panel, messages take its place.
func _say_if_covered(words: String) -> void:
	if not _panel.is_visible_in_tree() and not words.is_empty():
		notice_wanted.emit(words)


func _find_gaps(cut: Array) -> void:
	if cut == _known_cuts:
		return
	_known_cuts = cut.duplicate()
	_gaps.clear()
	var left := {}
	for tile: int in cut:
		left[tile] = true
	while not left.is_empty():
		var gap: Array[int] = [left.keys().min()]
		left.erase(gap[0])
		var index := 0
		while index < gap.size():
			for next in RoadShape.beside(gap[index], left):
				gap.append(next)
				left.erase(next)
			index += 1
		_gaps[gap[0] + 1] = gap
	for id: int in _gap_labels.keys():
		if id not in _gaps:
			_gap_labels[id].queue_free()
			_gap_labels.erase(id)
	for id in _gaps:
		if id not in _gap_labels:
			_gap_labels[id] = MapLabel.new(tr("roads.map.cut"), 0.0)
			add_child(_gap_labels[id])
		var at := _middle_of(_gaps[id])
		_gap_labels[id].position = Ground.to_world(at.x, at.y) + Vector3.UP * 3.0


func _about(gap: int) -> String:
	var count := _gaps[gap].size()
	return tr_n("roads.gap", "roads.gap.many", count).format(
			{"count": count, "metal": count * _snapshot.roads.repair_metal_per_tile})


## The tile of a gap that is closest to the middle of them all.
func _middle_of(gap: Array) -> Vector2i:
	var sum := Vector2.ZERO
	for tile: int in gap:
		sum += Vector2(RoadShape.middle_of(tile))
	var best := RoadShape.middle_of(gap[0])
	for tile: int in gap:
		var at := RoadShape.middle_of(tile)
		if Vector2(at).distance_to(sum / gap.size()) < Vector2(best).distance_to(sum / gap.size()):
			best = at
	return best


## How many times as fast crews are on a road, such as 2 or 1.5.
func _times() -> String:
	return str(snappedf(_snapshot.roads.speed_percent / 100.0, 0.1)).trim_suffix(".0")


func _distance_on_screen(at: Vector2i, place: Vector2) -> float:
	return camera.unproject_position(Ground.to_world(at.x, at.y)).distance_to(place)


func _is_same_tile(one: Vector2i, other: Variant) -> bool:
	return other != null and RoadShape.tile_at(one) == RoadShape.tile_at(other)
