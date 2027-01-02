class_name WallsFeature
extends PlacingFeature
## Slag walls on the region screen: choosing a side of the pad, reading what a wall there would
## do, and sending a crew to raise it. The simulation says what stands, stops and traps slag.

const PANEL := preload("res://scenes/walls/wall_panel.tscn")

var _panel: WallPanel = PANEL.instantiate()
var _button := new_button("Walls", "")

var _snapshot := {}
var _shapes: Array[WallShape] = []
## The crew that was chosen when the walls were opened, or 0.
var _crew := 0
## The side that the next chosen crew raises, or -1.
var _waits := -1
## Whether the button said that this side goes on past its limit.
var _waits_agreed := false
## The side whose trap a crew was just warned of, or -1. The same tap again goes on.
var _warned := -1
var _warned_at := 0
## The side of the order that is just being given, if the player agreed to a trap there, or -1.
var _agreeing := -1
## The sides where the player agreed to a trap, by the crew that was sent. The simulation stops
## a crew at the limit once in every calm and salvage, and wants the order again.
var _agreed: Dictionary[int, int] = {}

## What the last fall did: pieces stopped, sides that fell, and the largest trapped blast.
var _stopped := 0
var _fell: Array[int] = []
var _trapped := 0


func _ready() -> void:
	super()
	_button.toggle_mode = true
	_button.theme_type_variation = &"ChoiceButton"
	_button.pressed.connect(_press_walls)
	KeyBindings.add_hint(_button, &"walls")
	_panel.raise_pressed.connect(_confirm)


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("walls")


func order_panel() -> Control:
	return _panel


func offers() -> Array[Button]:
	return [_button]


func labels() -> Array[MapLabel]:
	var found: Array[MapLabel] = []
	for shape in _shapes:
		found.append(shape.label)
	return found


func standing() -> Dictionary[String, Node3D]:
	var found: Dictionary[String, Node3D] = {}
	for side in _shapes.size():
		found["wall %d %s" % [side, _shapes[side].look()]] = _shapes[side].solid()
	return found


func clear() -> void:
	for shape in _shapes:
		shape.queue_free()
	_shapes.clear()
	_snapshot = {}
	_crew = 0
	_waits = -1
	_warned = -1
	_agreed.clear()
	stop_placing()
	_forget_fall()
	_button.hide()
	_panel.hide()


func show_snapshot(snapshot: Dictionary, _steps_per_second: int) -> void:
	_snapshot = snapshot
	_button.visible = snapshot.outcome == null
	_button.text = tr("walls.wall").format({"metal": WallWords.most(snapshot.walls)})
	# Slag beside the pad costs nothing.
	var is_free: bool = snapshot.walls.sides.any(func(side: Dictionary) -> bool: return side.slag != null)
	grey_out(_button, tr("walls.not_now") if not _may_raise() else "" if is_free else why_not_paid(snapshot, 1))
	if _shapes.is_empty():
		for side: Dictionary in snapshot.walls.sides:
			var shape := WallShape.new(side, snapshot.pad)
			_shapes.append(shape)
			add_child(shape)
	if not _may_raise():
		_waits = -1
		if is_placing():
			orders.clear()
	# A crew at work, or slag that cools, changes what there is to say.
	ask_again()
	_show_walls()


## Comes with every change of choice, and after every snapshot.
func show_choice(crew: int, _thing: int, placing: bool) -> void:
	if not placing and is_placing():
		stop_placing()
		_show_walls()
	if crew == 0:
		_warned = -1
	if _waits >= 0 and orders.choice != Orders.Choice.NOTHING:
		if crew != 0:
			# Later, because the crew is still being chosen.
			_send.call_deferred(crew, _waits, _waits_agreed)
		_waits = -1
	_show_panel()


## Every side while one is being chosen, and otherwise only the walls that stand.
func things(snapshot: Dictionary) -> Array[Dictionary]:
	var found: Array[Dictionary] = []
	for side: Dictionary in snapshot.walls.sides:
		if side.health == 0 and not is_placing():
			continue
		found.append({"kind": "wall", "id": side.side + 1, "x": side.x, "y": side.y, "width": 2.0,
				"height": WallShape.HEIGHT, "text": WallWords.with_price(side, snapshot.walls)})
	return found


func pick(target: Dictionary, crew: int) -> bool:
	var side := _side(target.id - 1)
	if crew == 0:
		if _may_raise():
			_press_walls()
			place(Vector2i(target.x, target.y), target)
		else:
			notice_wanted.emit(target.text)
		return true
	# At a wall that needs nothing, a crew is sent to the ground beside it, as anywhere else.
	if side.is_empty() or WallWords.lasting(side) >= _snapshot.walls.max_health or not _may_raise():
		return false
	var traps := WallWords.next_order_traps(side, _snapshot.walls)
	if traps and _warned != side.side:
		_warned = side.side
		_warned_at = Time.get_ticks_msec()
		notice_wanted.emit(WallWords.trap(_snapshot.walls) + " " + tr("walls.again_to_go_on"))
	elif not traps or Time.get_ticks_msec() - _warned_at >= TOO_SOON:
		_warned = -1
		_send(crew, side.side, traps)
	return true


func words_at(kind: String, at: Vector2i) -> String:
	if _snapshot.is_empty():
		return ""
	if kind == "pad":
		return WallWords.lean(_snapshot.walls)
	if not is_placing():
		return ""
	return WallWords.with_price(_ask(at), _snapshot.walls) + "\n" + tr("walls.press_twice")


func show_event(event: Dictionary) -> void:
	match event.type:
		"phase_started":
			# A fall may have changed the walls, so nothing said before it counts.
			_agreed.clear()
			_waits_agreed = false
			_warned = -1
			if event.phase == "warning":
				_forget_fall()
		"crew_ordered":
			_agreed.erase(event.crew)
			if _agreeing >= 0:
				_agreed[event.crew] = _agreeing
		"crew_finished":
			if event.reason == "would_trap" and _agreed.has(event.crew):
				# Later, so that its words replace those about the stop.
				_go_on.call_deferred(event.crew, _agreed[event.crew])
			_agreed.erase(event.crew)
		"wall_held":
			_stopped += 1
		"wall_fell":
			_fell.append(event.side)
			if event.passed_percent == 0:
				_stopped += 1
		"blast_trapped":
			_trapped = maxi(_trapped, event.hits_as_size)
			notice_wanted.emit(tr("walls.trapped").format({"size": event.hits_as_size}))


func losses() -> int:
	return _fell.size()


func report(whole_run: bool) -> String:
	if whole_run:
		return ""
	var lines: Array[String] = []
	if _trapped > 0:
		lines.append(tr("walls.trapped").format({"size": _trapped}))
	if _stopped > 0:
		lines.append(tr_n("walls.report.stopped", "walls.report.stopped.many", _stopped).format({"count": _stopped}))
	if not _fell.is_empty():
		lines.append(tr_n("walls.report.fell", "walls.report.fell.many", _fell.size()).format({"count": _fell.size()}))
	return "\n".join(lines)


func _unhandled_key_input(event: InputEvent) -> void:
	if is_order_key(event, _button) and event.is_action_pressed(&"walls"):
		_press_walls()


## Starts to choose a side, or stops. The chosen crew is kept for it.
func _press_walls() -> void:
	if is_placing():
		orders.clear()
	elif _may_raise():
		var crew := 0 if orders.chosen_crew_is_down() else orders.chosen_crew()
		start_placing()
		_crew = crew
		_show_walls()
		_show_panel()
		if not _panel.is_visible_in_tree():
			notice_wanted.emit(_how_to_choose())
	else:
		notice_wanted.emit(refusal("too_late"))
	_button.set_pressed_no_signal(is_placing())


func _confirm() -> void:
	if spot.is_empty():
		return
	if spot.refused != null:
		notice_wanted.emit(refusal(spot.refused))
		return
	var crew := _crew
	var side: int = spot.side
	# What the button says now, because the walls can change before a crew is chosen.
	var agreed := WallWords.next_order_traps(spot, _snapshot.walls)
	orders.clear()
	if crew != 0:
		_send(crew, side, agreed)
	else:
		_waits = side
		_waits_agreed = agreed
		notice_wanted.emit(tr("walls.choose_crew"))


func _send(crew: int, side: int, agreed: bool) -> void:
	_agreeing = side if agreed else -1
	order_given.emit({"type": "raise_wall", "crew": crew, "side": side})
	_agreeing = -1


## Gives the order again that the player has already agreed to.
func _go_on(crew: int, side: int) -> void:
	if not _snapshot.is_empty() and _may_raise():
		order_given.emit({"type": "raise_wall", "crew": crew, "side": side})
		notice_wanted.emit(tr("walls.goes_on"))


## Any place means the side of the pad that it lies on, so that a finger cannot miss.
func _ask(at: Vector2i) -> Dictionary:
	var way := Vector2(at.x - _snapshot.pad.x, at.y - _snapshot.pad.y)
	var count: int = _snapshot.walls.sides.size()
	var side := _side(posmod(roundi(way.angle() / (TAU / count)), count))
	return side.merged({"refused": "nothing_to_repair" if WallWords.lasting(side) >= _snapshot.walls.max_health else null})


func _is_same(one: Dictionary, other: Dictionary) -> bool:
	return one.side == other.side


func _draw_spot() -> void:
	_show_walls()


func _remove_preview() -> void:
	if not _snapshot.is_empty():
		_show_walls()


func _show_walls() -> void:
	for index in _shapes.size():
		var side: Dictionary = _snapshot.walls.sides[index]
		_shapes[index].show_wall(side, _snapshot.walls, is_placing(), spot.get("side", -1) == side.side)


func _show_panel() -> void:
	_button.set_pressed_no_signal(is_placing())
	if _snapshot.is_empty() or not is_placing():
		_panel.hide()
	elif spot.is_empty():
		_panel.show_side(_how_to_choose())
	else:
		_panel.show_side(WallWords.about(spot, _snapshot.walls),
				WallWords.price(spot, _snapshot.walls) if spot.refused == null else "",
				WallWords.next_order_traps(spot, _snapshot.walls))


func _how_to_choose() -> String:
	return " ".join([tr("walls.choose_side"), WallWords.lean(_snapshot.walls),
			tr("walls.crumble").format({"health": _snapshot.walls.crumbles})].filter(
			func(part: String) -> bool: return not part.is_empty()))


func _may_raise() -> bool:
	return _snapshot.outcome == null and _snapshot.phase in ["calm", "salvage"]


func _side(index: int) -> Dictionary:
	for side: Dictionary in _snapshot.walls.sides:
		if side.side == index:
			return side
	return {}


func _forget_fall() -> void:
	_stopped = 0
	_fell.clear()
	_trapped = 0
