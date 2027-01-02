class_name ChainsFeature
extends PlacingFeature
## Deposits, belts and what drills and workshops are doing. A belt is laid by dragging from the
## building that makes something to where it should go, and bent by dragging its middle. Two
## taps do the same as a drag. One that lies there already moves in the same way, and where belts can
## split, a drag from it to another end lays a new one from there. The simulation finds the route and
## says what it costs.

const PANEL := preload("res://scenes/chains/belt_panel.tscn")
## How close a finger must be to a belt or the edge of a building to take hold, in layout units.
const GRIP := 32.0
## Deposits and belts share one list of things, so deposits count down from here.
const DEPOSITS := -1

enum Drag { NOTHING, END, MIDDLE, BELT }

var _panel: BeltPanel = PANEL.instantiate()
var _button := new_button("Belt", "chains.belt_button")

var _snapshot := {}
var _steps_per_second := 1
var _belts: Dictionary[int, BeltShape] = {}
var _deposits: Dictionary[int, DepositShape] = {}
## What is wrong at each drill or workshop, by the building's id.
var _troubles: Dictionary[int, MapLabel] = {}
## What lies at each drill or workshop, and whether a gun has powder, by the building's id.
var _marks: Dictionary[int, MapLabel] = {}
## Rings on what can be chosen next, while a belt is planned.
var _rings: Array[MeshInstance3D] = []
var _ringed := []

## The building that a new belt starts at, or 0.
var _from := 0
## The belt the player took hold of, or 0, and where. A drag can still move it or split it.
var _held := 0
## The same belt while the plan is to leave it there, or 0.
var _split := 0
var _split_at := Vector2i.ZERO
## `spot` is the planned route once it has an end, with its `to` and `bend`.
var _plan: BeltShape
var _dragging := Drag.NOTHING
## The belt that the plan would move, or 0.
var _old_way := 0

## The chosen belt, or 0.
var _chosen := 0
var _asks := false
var _asked_at := 0
## The belt that the next chosen crew mends, or 0.
var _to_mend := 0
## The belt the player took up, or 0. Others go with a building, which says so itself.
var _taken_up := 0

## The belts that the last fall cut.
var _cut := {}


func _ready() -> void:
	super()
	_button.toggle_mode = true
	_button.theme_type_variation = &"ChoiceButton"
	_button.pressed.connect(_press_belt)
	orders.belt_layer = self
	KeyBindings.add_hint(_button, &"belt")
	KeyBindings.add_hint(_panel.find_child("FirstBelt"), &"belt_first")
	_panel.lay_pressed.connect(_confirm)
	_panel.mend_pressed.connect(_press_mend)
	_panel.first_pressed.connect(_press_first)
	_panel.take_up_pressed.connect(_press_take_up)
	camera.drag_moved.connect(_on_drag_moved)
	camera.drag_ended.connect(_on_drag_ended)


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("chains")


func order_panel() -> Control:
	return _panel


func offers() -> Array[Button]:
	return [_button]


func labels() -> Array[MapLabel]:
	var found: Array[MapLabel] = []
	if _plan != null:
		found.append(_plan.label)
	for shape in _belts.values():
		found.append(shape.label)
	found.append_array(_troubles.values())
	for shape in _deposits.values():
		found.append(shape.label)
	# Last, because all else says what to do.
	found.append_array(_marks.values())
	return found


func clear() -> void:
	for drawn: Dictionary in [_belts, _deposits, _troubles, _marks]:
		for node: Node in drawn.values():
			node.queue_free()
		drawn.clear()
	_snapshot = {}
	_chosen = 0
	_to_mend = 0
	_taken_up = 0
	_cut.clear()
	stop_placing()
	_button.hide()
	_panel.hide()


func show_snapshot(snapshot: Dictionary, steps_per_second: int) -> void:
	_snapshot = snapshot
	_steps_per_second = steps_per_second
	_button.visible = snapshot.outcome == null
	grey_out(_button, why_not_paid(snapshot, 1) if _may_lay() else tr("screen.refused.not_now"))
	_show_belts()
	_show_deposits()
	_show_troubles()
	_show_marks()
	if is_placing() and (not _may_lay() or _from != 0 and _work(_from).is_empty() or _held != 0 and _belt(_held).is_empty()):
		orders.clear()
	ask_again()


func draw(part_step: float) -> void:
	if Motion.reduced or _snapshot.is_empty():
		return
	for one: Dictionary in _snapshot.chains.belts:
		if one.goods_an_hour > 0:
			_belts[one.id].move_goods((_snapshot.step + part_step) / _steps_per_second)


## Comes with every change of choice, and after every snapshot.
func show_choice(crew: int, thing: int, placing: bool) -> void:
	if not placing and is_placing():
		stop_placing()
	if thing != _chosen:
		_asks = false
	_chosen = thing
	if _to_mend != 0 and thing != _to_mend:
		if crew != 0:
			# Later, because the crew is still being chosen.
			_send_to_mend.call_deferred(crew, _to_mend)
		_to_mend = 0
	for id in _belts:
		_belts[id].choose(id == thing)
	_show_panel()


func things(snapshot: Dictionary) -> Array[Dictionary]:
	var found: Array[Dictionary] = []
	for one: Dictionary in snapshot.chains.belts:
		if one.id in _belts:
			var at := Ground.to_units(_belts[one.id].middle)
			found.append({"kind": "belt", "id": one.id, "x": at.x, "y": at.y, "width": BeltShape.WIDTH,
					"height": BeltShape.HEIGHT, "text": _about(one)})
	for one: Dictionary in snapshot.chains.deposits:
		# One with a drill on it is out of sight, and the drill says how it gets on.
		if one.building == null:
			found.append({"kind": "deposit", "id": DEPOSITS - one.id, "x": one.x, "y": one.y, "width": 3.0,
					"height": 1.5, "text": ChainWords.deposit(one)})
	return found


func pick(target: Dictionary, crew: int) -> bool:
	if target.kind == "deposit":
		if crew == 0:
			notice_wanted.emit(target.text)
		return crew == 0
	var belt := _belt(target.id)
	if crew != 0:
		if belt.is_empty() or belt.cuts.is_empty():
			return false
		_send_to_mend(crew, target.id)
	elif target.id == orders.chosen_thing(self):
		orders.clear()
	else:
		orders.choose_thing(self, target.id, "")
		_say_if_covered(target.get("text", ""))
	return true


func words_at(kind: String, at: Vector2i) -> String:
	if _snapshot.is_empty():
		return ""
	if kind == "pad":
		return ChainWords.pad(_snapshot.chains)
	if is_placing() and not spot.is_empty():
		var bent := _route(spot.to, at)
		if bent.refused != null:
			return _why_not(bent)
		return tr("chains.bend_here").format({"metal": bent.metal})
	return ""


func show_event(event: Dictionary) -> void:
	match event.type:
		"phase_started":
			if event.phase == "warning":
				_cut.clear()
		"belt_cut":
			_cut[event.belt] = true
		"belt_laid":
			if is_placing() and not spot.is_empty() and event.from == _from and event.to == spot.to:
				# Later, because the snapshot does not have it yet.
				_go_on_from.call_deferred(event.to)
			notice_wanted.emit(tr("chains.laid_later" if _snapshot.phase == "salvage" else "chains.laid").format({"metal": event.metal}))
		"belt_first_set":
			var belt := _belt(event.belt)
			if not belt.is_empty():
				var key := "chains.now_shared" if not event.on else "chains.first_later" if belt.ready_at_step > event.step else "chains.now_first.pad" if belt.to == null else "chains.now_first"
				notice_wanted.emit(tr(key).format({"goods": ChainWords.goods(belt.goods),
						"name": "" if belt.to == null else _name_of(belt.to)}))
		"belt_moved":
			if is_placing() and not spot.is_empty() and spot.moves == event.belt:
				orders.clear.call_deferred()
			notice_wanted.emit(tr("chains.moved_later") if _snapshot.phase == "salvage" else tr("chains.moved_free" if event.metal == 0 else "chains.moved").format({"metal": event.metal}))
		"belt_removed":
			if event.belt == _taken_up:
				notice_wanted.emit(tr("chains.taken_up").format({"metal": event.metal}))
				_taken_up = 0
		"deposit_empty":
			notice_wanted.emit(tr("chains.deposit.empty").format({"goods": ChainWords.goods(event.goods)}))


func losses() -> int:
	return _cut.size()


func report(whole_run: bool) -> String:
	if whole_run or _cut.is_empty():
		return ""
	return tr_n("chains.report.cut", "chains.report.cut.many", _cut.size()).format({"count": _cut.size()})


func start_placing() -> void:
	super()
	camera.takes_drag = _takes_drag


func stop_placing() -> void:
	_from = 0
	_held = 0
	_split = 0
	if _dragging != Drag.NOTHING:
		_dragging = Drag.NOTHING
		camera.drop_drag()
	if camera.takes_drag == _takes_drag:
		camera.takes_drag = Callable()
	super()


## Asks again about the same route, because metal and other buildings change what is allowed.
func ask_again() -> void:
	if not spot.is_empty():
		_plan_to(spot.to, spot.bend)


## A tap or an entry of the list: first the start, then the end, then the end again to lay it.
## Any other ground bends the belt.
func place(at: Vector2i, thing: Dictionary) -> void:
	var building: int = thing.id if thing.get("kind") == "building" else 0
	var on_pad: bool = Vector2(at.x - _snapshot.pad.x, at.y - _snapshot.pad.y).length() <= _snapshot.pad.radius
	var end: Variant = null if building == 0 else building
	var leaves := _belt_near(at, thing) if _from == 0 and building == 0 and _can_split() else 0
	if leaves != 0:
		_split_from(leaves, at)
	elif _from != 0 and (building != 0 or on_pad) and end in _targets():
		if not spot.is_empty() and spot.to == end:
			_confirm_if_meant()
		else:
			_plan_to(end, null)
	elif building != 0:
		_start_at(building)
	elif not spot.is_empty():
		if spot.bend != null and Vector2(spot.bend).distance_to(at) < Ground.UNITS_PER_TILE:
			_confirm_if_meant()
		else:
			_plan_to(spot.to, at)
	else:
		_say_if_covered(_how_to_go_on())
	_show_panel()


func _unhandled_key_input(event: InputEvent) -> void:
	if not is_order_key(event, _button):
		return
	if event.is_action_pressed(&"belt"):
		_press_belt()
	elif event.is_action_pressed(&"belt_first") and _chosen != 0:
		_press_first_by_key()
	elif event.is_action_pressed(&"remove_building") and _chosen != 0:
		_press_take_up()


## Belts do not follow a mouse that only hovers.
func _unhandled_input(_event: InputEvent) -> void:
	pass


func _process(_delta: float) -> void:
	pass


func _press_belt() -> void:
	if is_placing():
		orders.clear()
	elif not _may_lay():
		notice_wanted.emit(refusal("not_now"))
	else:
		start_placing()
		_show_panel()
		_say_if_covered(_how_to_go_on())
	_button.set_pressed_no_signal(is_placing())


## Whether a drag that begins here is for a belt and not for the map.
func _takes_drag(from: Vector2) -> bool:
	if _plan != null and not spot.is_empty() and _plan.distance_on_screen(from, camera) <= GRIP:
		# On its first building, the finger rather means to start anew.
		if _building_under(from) != _from:
			_dragging = Drag.MIDDLE
			return true
	if _takes_hold_of_belt(from):
		return true
	var building := _building_under(from)
	if building == 0 or not _start_at(building):
		return false
	_dragging = Drag.END
	return true


## A belt that lies there can be bent without choosing its ends again, or split. Beside a building the
## finger means whichever is nearer, or nobody could take hold of a short one.
func _takes_hold_of_belt(from: Vector2) -> bool:
	if not _can_wait_and_move() and not _can_split():
		return false
	var id := _nearest_belt(from, minf(GRIP, _nearest_building(from)[1]))
	var belt := _belt(id)
	if belt.is_empty() or not _can_split() and not _can_move(belt):
		return false
	var at := Ground.to_units(camera.ground_at(from))
	if not _split_from(id, at):
		return false
	_dragging = Drag.BELT
	_drag_belt(at, false, null)
	return true


## Or 0.
func _nearest_belt(place: Vector2, least: float) -> int:
	var nearest := 0
	for id in _belts:
		var distance := _belts[id].distance_on_screen(place, camera)
		if distance < least:
			least = distance
			nearest = id
	return nearest


## The belt that a tap or an entry of the list means, or 0.
func _belt_near(at: Vector2i, thing: Dictionary) -> int:
	if thing.get("kind") == "belt":
		return thing.id
	return _nearest_belt(camera.unproject_position(Ground.to_world(at.x, at.y)), GRIP)


## Comes for the drags of roads too.
func _on_drag_moved(to: Vector2) -> void:
	if _dragging == Drag.NOTHING:
		return
	var at := Ground.to_units(camera.ground_at(to))
	var building := _building_under(to)
	var end: Variant = null if building == 0 else building
	var on_pad: bool = Vector2(at.x - _snapshot.pad.x, at.y - _snapshot.pad.y).length() <= _snapshot.pad.radius
	var is_end: bool = (building != 0 or on_pad) and end in _targets()
	match _dragging:
		Drag.MIDDLE:
			_plan_to(spot.to, at)
		Drag.BELT:
			_drag_belt(at, is_end, end)
		Drag.END:
			if not is_end:
				var start := _building(_from)
				_follow_finger(Vector2i(start.x, start.y), at)
			elif spot.is_empty() or spot.to != end:
				_plan_to(end, null)
	_show_panel()


## Over another end, the belt splits. Anywhere else it moves, if it can.
func _drag_belt(at: Vector2i, is_end: bool, end: Variant) -> void:
	var belt := _belt(_held)
	if is_end and _can_split():
		_split = _held
		if spot.is_empty() or spot.get("leaves", 0) == 0 or spot.to != end:
			_plan_to(end, null)
	elif _can_move(belt):
		_split = 0
		_plan_to(belt.to, at)
	else:
		_follow_finger(_split_at, at)


## Not a route yet, only a line to the finger.
func _follow_finger(start: Vector2i, at: Vector2i) -> void:
	spot = {}
	_draw_line([{"x": start.x, "y": start.y}, {"x": at.x, "y": at.y}], "")


func _on_drag_ended(_to: Vector2, _canceled: bool) -> void:
	if _dragging in [Drag.END, Drag.BELT] and spot.is_empty():
		_remove_preview()
		_say_if_covered(_how_to_go_on())
	_dragging = Drag.NOTHING
	_show_panel()


## Begins at a building, if it makes something. Says why not otherwise.
func _start_at(building: int) -> bool:
	if _work(building).is_empty():
		notice_wanted.emit(tr("chains.makes_nothing").format({"name": _name_of(building)}))
		return false
	_from = building
	_split = 0
	_held = 0
	spot = {}
	_remove_preview()
	if _ends(building).is_empty():
		notice_wanted.emit(tr("chains.nobody_takes").format({"goods": ChainWords.goods(_work(building).makes)}))
	return true


## Begins on a belt, which can go to another end from there.
func _split_from(belt: int, at: Vector2i) -> bool:
	if not _start_at(_belt(belt).from):
		return false
	_held = belt
	_split = belt if _can_split() else 0
	_split_at = at
	return true


func _plan_to(to: Variant, bend: Variant) -> void:
	var next := _route(to, bend)
	if next.is_empty():
		return
	if spot.is_empty() or not _is_same(spot, next):
		_shown_at = Time.get_ticks_msec()
	spot = next
	_draw_spot()


func _route(to: Variant, bend: Variant) -> Dictionary:
	var answer: Variant = sim.ask(&"belt_route", [_from, to, bend]) if _split == 0 \
			else sim.ask(&"split_route", [_split, _split_at, to, bend])
	return {} if answer == null or answer.is_empty() else answer.merged({"to": to, "bend": bend, "leaves": _split})


func _is_same(one: Dictionary, other: Dictionary) -> bool:
	return one.to == other.to and one.bend == other.bend and one.leaves == other.leaves


func _draw_spot() -> void:
	var words := tr("chains.price").format({"metal": spot.metal})
	if spot.refused != null:
		words = tr("chains.map.not_possible")
	elif spot.refund > 0:
		words = tr("chains.gives_back").format({"metal": spot.refund})
	elif spot.metal == 0 and spot.moves != null:
		words = tr("chains.free")
	_draw_line(spot.route, words)


## Why the planned belt can't be laid. For one that would move, the usual reason tells too little.
func _why_not(route: Dictionary) -> String:
	if route.refused == "not_now" and route.moves != null and _may_lay():
		return tr("chains.moves_in_calm")
	if route.refused == "same_belt" and route.moves == null:
		return tr("chains.joined_already")
	# It was told to drag the middle, and that is what it does.
	if route.refused == "same_belt" and route.bend != null:
		return tr("chains.same_way")
	return refusal(route.refused)


func _draw_line(route: Array, words: String) -> void:
	if _plan == null:
		_plan = BeltShape.new(true)
		add_child(_plan)
	_plan.show_route(route)
	_plan.label.text = words
	_mark_old_way()


func _remove_preview() -> void:
	if _plan != null:
		_plan.queue_free()
		_plan = null
	_mark_old_way()


## So that the plan stands out from the belt that it would move.
func _mark_old_way() -> void:
	var moves: Variant = spot.get("moves") if _plan != null else null
	var old_way: int = 0 if moves == null else moves
	if old_way != _old_way:
		_old_way = old_way
		if not _snapshot.is_empty():
			_show_belts()


func _confirm_if_meant() -> void:
	if Time.get_ticks_msec() - _shown_at >= TOO_SOON:
		_confirm()


func _confirm() -> void:
	if spot.is_empty():
		return
	if spot.refused != null:
		notice_wanted.emit(_why_not(spot))
		return
	var order := {"type": "lay_belt", "from": _from, "to": spot.to} if _split == 0 \
			else {"type": "split_belt", "belt": _split, "x": _split_at.x, "y": _split_at.y, "to": spot.to}
	if spot.bend != null:
		order["bend_x"] = spot.bend.x
		order["bend_y"] = spot.bend.y
	# `show_event` goes on from there. If the simulation refuses, the plan stays.
	order_given.emit(order)


## Lays the next stretch of the chain at once: from the workshop that the last one went to, if
## nothing takes its goods away yet. Otherwise the chain is whole, and this ends.
func _go_on_from(building: Variant) -> void:
	if not is_placing():
		return
	var is_next: bool = building != null and _may_lay() and has_goods(building) \
			and not _snapshot.chains.belts.any(func(belt: Dictionary) -> bool: return belt.from == building)
	if is_next:
		_start_at(building)
		_show_panel()
	else:
		orders.clear()


## Whether a building makes something that another place takes.
func has_goods(building: int) -> bool:
	return not _work(building).is_empty() and not _ends(building).is_empty()


## Whether a new belt is possible now, wherever it goes.
func may_start() -> bool:
	return not _button.disabled


## Plans a belt from a building, as if the player had chosen it after the Belt button.
func start_from(building: int) -> void:
	start_placing()
	_start_at(building)
	_show_panel()
	_say_if_covered(_how_to_go_on())


## Sends the nearest crew that has nothing to do. If there is none, the player chooses one.
func _press_mend() -> void:
	var belt := _belt(_chosen)
	if belt.is_empty():
		var cut := _cut_belts()
		if cut.is_empty():
			return
		belt = cut[0]
	var mender := _mender(belt.id)
	if not mender.is_empty():
		notice_wanted.emit(tr("chains.on_its_way").format({"crew": mender.name}))
		return
	var crew := _nearest_free_crew(belt.cuts[0])
	if crew != 0:
		_send_to_mend(crew, belt.id)
		return
	_to_mend = belt.id
	# Choosing the belt keeps the question until the player does something else. On a phone, the crews
	# come back.
	orders.choose_thing(self, belt.id, "")
	_show_panel()
	notice_wanted.emit(tr("chains.choose_crew"))


func _send_to_mend(crew: int, belt: int) -> void:
	order_given.emit({"type": "repair_belt", "crew": crew, "belt": belt})


## Those with a cut that no crew is on its way to.
func _cut_belts() -> Array:
	return _snapshot.chains.belts.filter(func(belt: Dictionary) -> bool:
		return not belt.cuts.is_empty() and _mender(belt.id).is_empty())


## The crew that is on its way to mend a belt, or nothing. Each crew goes to one belt, the one with a
## cut nearest to its target.
func _mender(id: int) -> Dictionary:
	for crew: Dictionary in _snapshot.crews:
		if crew.task != "repair_belt":
			continue
		var nearest := 0
		var least := 2.0 * Ground.UNITS_PER_TILE
		for belt: Dictionary in _snapshot.chains.belts:
			for cut: Dictionary in belt.cuts:
				var distance := Vector2(crew.target_x - cut.x, crew.target_y - cut.y).length()
				if distance < least:
					least = distance
					nearest = belt.id
		if nearest == id:
			return crew
	return {}


## Or 0. One in the shelter is free only when no slag comes down.
func _nearest_free_crew(place: Dictionary) -> int:
	var nearest := 0
	var least := INF
	for crew: Dictionary in _snapshot.crews:
		var is_free: bool = crew.task == "idle" or crew.task == "shelter" and _snapshot.phase in ["calm", "salvage"]
		var distance := Vector2(crew.x - place.x, crew.y - place.y).length()
		if crew.health > 0 and crew.get("food", "") != "resting" and is_free and distance < least:
			least = distance
			nearest = crew.id
	return nearest


func _press_take_up() -> void:
	if not _asks:
		_asks = true
		_asked_at = Time.get_ticks_msec()
		_show_panel()
	elif Time.get_ticks_msec() - _asked_at >= TOO_SOON:
		_taken_up = _chosen
		orders.clear()
		order_given.emit({"type": "remove_belt", "belt": _taken_up})


## One belt can come before the others from the same building, while the run has that rule.
func _can_be_first(belt: Dictionary) -> bool:
	return _snapshot.chains.has("split_metal") and _snapshot.chains.belts.any(
			func(other: Dictionary) -> bool: return other.from == belt.from and other.id != belt.id)


## The key also works where the button has no place, so it says why if it does nothing.
func _press_first_by_key() -> void:
	var belt := _belt(_chosen)
	if belt.is_empty() or not _snapshot.chains.has("split_metal"):
		return
	if not belt.cuts.is_empty():
		notice_wanted.emit(tr("chains.mend_first"))
	elif not _can_be_first(belt):
		notice_wanted.emit(tr("chains.only_belt"))
	else:
		_press_first()


func _press_first() -> void:
	order_given.emit({"type": "set_belt_first", "belt": _chosen, "on": not _belt(_chosen).get("first", false)})


func _show_panel() -> void:
	_button.set_pressed_no_signal(is_placing())
	_show_rings()
	var belt := _belt(_chosen)
	if _snapshot.is_empty() or _snapshot.outcome != null:
		_panel.hide()
	elif is_placing():
		var words := _how_to_go_on()
		if not spot.is_empty():
			words = tr("chains.planned" if _split == 0 else "chains.split_planned").format({"goods": ChainWords.goods(_work(_from).makes),
					"to": ChainWords.end(spot.to, _name_of)}) if spot.refused == null else _why_not(spot)
		_panel.show_plan(words, spot.get("metal", 0), not spot.is_empty() and spot.refused == null,
				"chains.split" if _split != 0 else "chains.move" if spot.get("moves") != null else "chains.lay")
	elif not belt.is_empty() and _to_mend == 0:
		_panel.show_belt(belt, tr("chains.belt.short").format({"goods": ChainWords.goods(belt.goods)}) + " "
				+ ChainWords.belt_state(belt, _snapshot.step, _steps_per_second), _asks, _can_be_first(belt))
	else:
		_call_for_mending()


## While nothing is chosen and no slag comes down, a cut line says so, with a button that sends a crew.
func _call_for_mending() -> void:
	var cut := _cut_belts()
	if cut.is_empty() or orders.choice != Orders.Choice.NOTHING or _to_mend != 0 or _snapshot.phase not in ["calm", "salvage"]:
		_panel.hide()
	else:
		_panel.show_cut(tr_n("chains.cut", "chains.cut.many", cut.size()).format(
				{"count": cut.size(), "goods": ChainWords.goods(cut[0].goods)}))


func _how_to_go_on() -> String:
	if _from == 0:
		return tr("chains.choose_start_or_belt" if _can_split() and not _snapshot.chains.belts.is_empty() else "chains.choose_start")
	return tr("chains.choose_end" if _split == 0 else "chains.choose_split_end").format({"goods": ChainWords.goods(_work(_from).makes)})


## While the open list covers the panel, messages take its place.
func _say_if_covered(words: String) -> void:
	if not _panel.is_visible_in_tree() and not words.is_empty():
		notice_wanted.emit(words)


func _show_belts() -> void:
	var laid := {}
	for one: Dictionary in _snapshot.chains.belts:
		laid[one.id] = true
		if one.id not in _belts:
			_belts[one.id] = BeltShape.new()
			add_child(_belts[one.id])
		var shape := _belts[one.id]
		shape.show_route(one.route)
		shape.show_cuts(one.cuts)
		shape.show_waiting(one.waits, one.id == _old_way)
		var steps_left: int = one.ready_at_step - _snapshot.step
		shape.label.text = ChainWords.brings(one)
		if one.get("slowest", false):
			shape.label.text += ("" if shape.label.text.is_empty() else "\n") + tr("chains.map.slowest")
		# What only says how it gets on makes way for what is wrong.
		shape.label.gives_way = one.cuts.is_empty() and steps_left <= 0
		if not one.cuts.is_empty():
			shape.label.text = tr("chains.map.cut")
		elif one.waits:
			shape.label.text = tr("chains.map.waits")
		elif steps_left > 0:
			shape.label.text = tr("screen.map.ready_in").format({"seconds": ceili(float(steps_left) / _steps_per_second)})
		if one.id == _old_way:
			shape.label.text = ""
	for id: int in _belts.keys():
		if id not in laid:
			_belts[id].queue_free()
			_belts.erase(id)


func _show_deposits() -> void:
	for one: Dictionary in _snapshot.chains.deposits:
		if one.id not in _deposits:
			_deposits[one.id] = DepositShape.new(one)
			add_child(_deposits[one.id])
		_deposits[one.id].update(one)


func _show_troubles() -> void:
	var words: Dictionary[int, String] = {}
	for one: Dictionary in _snapshot.chains.works:
		words[one.building] = ChainWords.trouble(one)
	_match_labels(_troubles, words)


## They go out of sight where there is no room beside the building, because further off nobody could tell
## whose they are.
func _show_marks() -> void:
	var words: Dictionary[int, String] = {}
	if _snapshot.outcome == null:
		for one: Dictionary in _snapshot.chains.works:
			# The slowest one hands on all it makes, so what it holds says little. One line finds room more often than two.
			words[one.building] = tr("chains.map.slowest") if one.get("slowest", false) else ChainWords.made(one)
		for one: Dictionary in _snapshot.get("buildings", {}).get("placed", []):
			if one.has("powder"):
				words[one.id] = GunWords.load_mark(one, _snapshot)
	_match_labels(_marks, words)
	for label in _marks.values():
		label.gives_way = true


## Keeps one label over each building that has words, by its id.
func _match_labels(labels: Dictionary[int, MapLabel], words: Dictionary[int, String]) -> void:
	for id in words:
		var building := _building(id)
		if building.is_empty():
			continue
		if id not in labels:
			labels[id] = MapLabel.new("", 0.0)
			add_child(labels[id])
		labels[id].position = Ground.to_world(building.x, building.y) + Vector3.UP * (BuildingShape.HEIGHT + 2.0)
		labels[id].text = words[id]
	for id: int in labels.keys():
		if id not in words or _building(id).is_empty():
			labels[id].queue_free()
			labels.erase(id)


## Rings show what can be chosen next: where a belt can start, or where it can go.
func _show_rings() -> void:
	var wanted := []
	if is_placing() and _from == 0:
		wanted = _snapshot.chains.works.map(func(one: Dictionary) -> int: return one.building)
	elif is_placing():
		wanted = _targets()
	if wanted == _ringed:
		return
	_ringed = wanted
	for ring in _rings:
		ring.queue_free()
	_rings.clear()
	for id: Variant in wanted:
		var place: Dictionary = _snapshot.pad if id == null else _building(id)
		if place.is_empty():
			continue
		var reach: float = place.radius / Ground.UNITS_PER_METRE if id == null \
				else Vector2(place.width, place.depth).length() * Ground.TILE_METRES / 2.0
		var ring := LandMarking.ring(reach + 0.8, reach + 1.8, Palette.LAMP)
		ring.position = Ground.to_world(place.x, place.y) + Vector3.UP * BuildingShape.BASE
		add_child(ring)
		_rings.append(ring)


## The building at a place on the screen, or 0.
func _building_under(place: Vector2) -> int:
	return _nearest_building(place)[0]


## Its id and how far its edge is, less than 0 on the building itself. With none in reach, 0 and `GRIP`.
func _nearest_building(place: Vector2) -> Array:
	var nearest := 0
	var least := GRIP
	for one: Dictionary in _snapshot.buildings.placed:
		var foot := Ground.to_world(one.x, one.y)
		var half: float = maxf(one.width, one.depth) * Ground.TILE_METRES / 2.0
		var middle := camera.unproject_position(foot + Vector3.UP * BuildingShape.HEIGHT / 2.0)
		var edge := camera.unproject_position(foot + Vector3(half, BuildingShape.HEIGHT / 2.0, 0.0))
		var distance := place.distance_to(middle) - middle.distance_to(edge)
		if distance < least:
			least = distance
			nearest = one.id
	return [nearest, least]


func _ends(building: int) -> Array:
	var ends: Variant = sim.ask(&"belt_ends", [building])
	return ends if ends != null else []


## Where the new belt may go. One that leaves another belt goes somewhere else than that one.
func _targets() -> Array:
	var ends := _ends(_from)
	if _split != 0 or _dragging == Drag.BELT:
		ends.erase(_belt(_held).get("to"))
	return ends


func _may_lay() -> bool:
	return _snapshot.outcome == null and (_snapshot.phase in ["calm", "warning"]
			or _can_wait_and_move() and _snapshot.phase == "salvage" and _snapshot.fall < _snapshot.last_fall)


func _can_wait_and_move() -> bool:
	return _snapshot.chains.get("wait_and_move", false)


## One that left another belt has no start of its own to move.
func _can_move(belt: Dictionary) -> bool:
	return _can_wait_and_move() and not belt.has("split")


## Nothing splits in the salvage, because a belt that waits may still move.
func _can_split() -> bool:
	return _snapshot.chains.has("split_metal") and _snapshot.phase != "salvage"


func _about(belt: Dictionary) -> String:
	return ChainWords.belt(belt, _name_of, _snapshot.step, _steps_per_second)


func _name_of(building: int) -> String:
	var one := _building(building)
	return tr("buildings.unknown") if one.is_empty() else BuildingWords.title(one.kind)


func _belt(id: int) -> Dictionary:
	return _first(_snapshot.get("chains", {}).get("belts", []), "id", id)


func _work(building: int) -> Dictionary:
	return _first(_snapshot.get("chains", {}).get("works", []), "building", building)


func _building(id: int) -> Dictionary:
	return _first(_snapshot.get("buildings", {}).get("placed", []), "id", id)


func _first(from: Array, field: String, id: int) -> Dictionary:
	for one: Dictionary in from:
		if one[field] == id:
			return one
	return {}
