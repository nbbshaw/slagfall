class_name BeaconFeature
extends PlacingFeature
## The slag beacon on the region screen: placing and moving it, and seeing what it calls. The
## simulation says which slag it takes and how large that becomes.

const PANEL := preload("res://scenes/beacon/beacon_panel.tscn")
## There is never more than one, so any number will do.
const ID := 1
## Two places this close on the screen are the same one, in layout units.
const SAME_PLACE := 24.0
## And no further apart than this on the map, so that a step in its list is another place.
const SAME_GROUND := 2 * Ground.UNITS_PER_TILE
## How clearly the rings round nests show. They are for finding a place, not a warning.
const NEST_RING_ALPHA := 0.45

var _panel: BeaconPanel = PANEL.instantiate()
var _button := new_button("Beacon", "")

var _snapshot := {}
var _shape: BeaconShape
var _preview: BeaconShape
## Round every nest, while a place is chosen: inside, the beacon calls slag from further away.
var _nest_rings: Dictionary[Vector2i, MeshInstance3D] = {}
## Where each landing zone was in the forecast. A zone that was called is no longer there.
var _forecast: Dictionary[int, Vector2i] = {}
## What the report says about the last fall.
var _report := ""
## How many pieces of slag beacons called in this run.
var _called := 0
## Whether the panel shows the upgrade for every beacon instead of a place.
var _looks_at_magnet := false


func _ready() -> void:
	super()
	at_any_point = true
	_button.toggle_mode = true
	_button.theme_type_variation = &"ChoiceButton"
	_button.pressed.connect(_press_beacon)
	_button.tree_entered.connect(_grey_out)
	KeyBindings.add_hint(_button, &"beacon")
	_panel.place_pressed.connect(_confirm)
	_panel.magnet_pressed.connect(_press_magnet)
	_panel.fit_pressed.connect(_fit_magnet)


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("beacon")


func order_panel() -> Control:
	return _panel


func offers() -> Array[Button]:
	return [_button]


func standing() -> Dictionary[String, Node3D]:
	var found: Dictionary[String, Node3D] = {}
	if _shape != null:
		found["beacon"] = _shape.solid()
	return found


func labels() -> Array[MapLabel]:
	var found: Array[MapLabel] = []
	for shape: BeaconShape in [_preview, _shape]:
		if shape != null:
			found.append(shape.label)
	return found


## Until the fall, the beacon's own words say how large the slag it calls becomes.
func zones_it_names() -> Array:
	if _snapshot.is_empty() or not _is_known():
		return []
	if not spot.is_empty():
		return spot.takes if spot.refused == null else []
	return [] if _standing() == null else _standing().takes


func clear() -> void:
	_snapshot = {}
	_forecast.clear()
	_report = ""
	_called = 0
	stop_placing()
	_remove_shape()
	_show_nest_rings()
	_button.hide()
	_panel.hide()


func show_snapshot(snapshot: Dictionary, _steps_per_second: int) -> void:
	_snapshot = snapshot
	if snapshot.phase == "warning":
		for zone: Dictionary in snapshot.zones:
			_forecast[zone.zone] = Vector2i(zone.x, zone.y)
	var standing: Variant = snapshot.beacon.standing
	if _report.is_empty() and snapshot.phase == "fall" and standing != null and not standing.takes.is_empty():
		# The run was opened from a save after the beacon answered.
		_report = _answer(standing.takes.size(), standing.size)
		_called += standing.takes.size()
	_button.visible = snapshot.outcome == null
	_grey_out()
	_button.text = tr("beacon.move") if _standing() != null \
			else tr("beacon.buy").format({"metal": snapshot.beacon.metal_cost})
	if is_placing() and not _may_place():
		orders.clear()
	# Shields and the forecast change what it would do there.
	ask_again()
	_show_standing()


## Behind the Build button, it is also greyed out while it costs too much, like all that is there.
func _grey_out() -> void:
	if not _snapshot.is_empty():
		var is_bought := _button.get_parent() is BuildMenu and _standing() == null
		grey_out(_button, tr("beacon.not_now") if not _may_place()
				else why_not_paid(_snapshot, _snapshot.beacon.metal_cost) if is_bought else "")


## Comes with every change of choice, and after every snapshot.
func show_choice(_crew: int, _thing: int, placing: bool) -> void:
	if not placing and is_placing():
		stop_placing()
		_show_standing()
	_show_panel()


func things(snapshot: Dictionary) -> Array[Dictionary]:
	var standing: Variant = snapshot.beacon.standing
	if standing == null:
		return []
	var words := tr("beacon.called" if snapshot.phase == "fall" else "beacon.stands")
	if snapshot.phase != "fall":
		words += "\n" + BeaconWords.about(standing, snapshot)
	return [{"kind": "beacon", "id": ID, "x": standing.x, "y": standing.y,
			"width": 1.1, "height": BeaconShape.HEIGHT, "text": words}]


## Choosing the beacon is for moving it. A waiting crew goes to the ground beside it.
func pick(_target: Dictionary, crew: int) -> bool:
	if crew != 0:
		return false
	_press_beacon()
	return true


func words_at(kind: String, at: Vector2i) -> String:
	var here := _ask(at) if kind == "place" and is_placing() else {}
	if here.is_empty():
		return ""
	var words := BeaconWords.about(here, _snapshot)
	return words if here.refused != null else words + "\n" + tr("beacon.press_twice")


func show_event(event: Dictionary) -> void:
	match event.type:
		"phase_started":
			if event.phase == "warning":
				_forecast.clear()
				_report = ""
				# Later, when the forecast is here and the screen has said its own words.
				_remind.call_deferred()
		"beacon_placed":
			notice_wanted.emit(tr("beacon.placed" if event.metal_paid > 0 else "beacon.moved"))
		"beacon_answered":
			_called += event.zones.size()
			_report = _answer(event.zones.size(), event.size)
			notice_wanted.emit(_report)
		"beacon_unanswered":
			_report = tr("beacon.unanswered").format({"reason": _why_nothing()})
			notice_wanted.emit(_report)


## Placed in calm, a beacon stands in the right place only by luck.
func _remind() -> void:
	if not _snapshot.is_empty() and _is_known() and _standing() != null and not BeaconWords.calls_any(_standing()):
		notice_wanted.emit(BeaconWords.reminder(_standing(), _snapshot))


## As the fall begins. The last snapshot is still the one from before it, with the forecast.
func _why_nothing() -> String:
	if _snapshot.is_empty() or not _is_known() or _standing() == null:
		return tr("beacon.takes_nothing")
	return BeaconWords.why_nothing(_standing(), _snapshot)


func report(whole_run: bool) -> String:
	if not whole_run:
		return _report
	return "" if _called == 0 else tr_n("beacon.run", "beacon.run.many", _called).format({"count": _called})


func _answer(count: int, size: int) -> String:
	return tr_n("beacon.answered", "beacon.answered.many", count).format({"count": count, "size": size})


func _unhandled_key_input(event: InputEvent) -> void:
	if is_order_key(event, _button) and event.is_action_pressed(&"beacon"):
		_press_beacon()
	elif is_placing() and is_order_key(event, _button):
		if event.is_action_pressed(&"upgrade"):
			_press_magnet()
		elif event.is_action_pressed(&"fit_upgrade") and _looks_at_magnet:
			_fit_magnet()


func start_placing() -> void:
	super()
	_looks_at_magnet = false


## A place on the map leads back from the upgrade. Until then the words were not about a place, so
## this only marks it, also with a mouse.
func place(at: Vector2i, thing: Dictionary) -> void:
	if _looks_at_magnet:
		_looks_at_magnet = false
		_mouse = Vector2.INF
		_marked = {}
	super(at, thing)


func _press_magnet() -> void:
	_looks_at_magnet = not _looks_at_magnet and not _magnet().is_empty()
	# So that it opens in view again, with other words.
	_panel.hide()
	_show_panel()


func _fit_magnet() -> void:
	var part := _magnet()
	if part.is_empty():
		return
	var refused := _why_no_magnet(part)
	if not refused.is_empty():
		notice_wanted.emit(refused)
		return
	_looks_at_magnet = false
	_show_panel()
	order_given.emit({"type": "fit_upgrade", "upgrade": part.upgrade, "id": 0})


## The upgrade for every beacon that can be bought at the outpost, or nothing once it is fitted.
func _magnet() -> Dictionary:
	if not _snapshot.has("upgrades") or not UpgradeParts.on(_snapshot, "beacon", 0).is_empty():
		return {}
	for part: Dictionary in _snapshot.upgrades.parts:
		if part.on == "beacon" and part.get("kind") == null:
			return part
	return {}


func _why_no_magnet(part: Dictionary) -> String:
	if _snapshot.phase != "calm":
		return tr("upgrades.only_in_calm")
	if _snapshot.metal < part.metal:
		return refusal("not_enough_metal")
	return refusal("not_enough_rare_metal") if _snapshot.rare_metal < part.rare_metal else ""


## Starts to choose a place for it, or stops.
func _press_beacon() -> void:
	if is_placing():
		orders.clear()
	elif _may_place():
		start_placing()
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
	var order := {"type": "place_beacon", "x": spot.x, "y": spot.y}
	orders.clear()
	order_given.emit(order)


func _ask(at: Vector2i) -> Dictionary:
	var answer: Variant = sim.ask(&"beacon_spot", [at.x, at.y])
	return answer if answer != null else {}


func _is_same(one: Dictionary, other: Dictionary) -> bool:
	return is_close(one, other, SAME_GROUND, SAME_PLACE)


func _has_warning() -> bool:
	return spot.refused == null and (spot.would_hurt_pad or _is_known() and not BeaconWords.calls_any(spot))


func _draw_spot() -> void:
	if _preview != null and _preview.reach != spot.reach:
		_remove_preview()
	if _preview == null:
		_preview = BeaconShape.new(spot.reach)
		add_child(_preview)
	var allowed: bool = spot.refused == null
	_preview.show_call(spot, _places_of(spot.takes) if allowed else ([] as Array[Vector2i]),
			_blast_of(spot) if allowed else 0, BeaconWords.on_map(spot))
	_preview.show_allowed(allowed)
	_show_standing()


func _remove_preview() -> void:
	if _preview != null:
		_preview.queue_free()
		_preview = null


## While a new place shows, the old one is only a mast, or its slag would seem to go to both.
func _show_standing() -> void:
	var standing: Variant = _standing()
	if standing == null:
		_remove_shape()
		return
	if _shape == null:
		_shape = BeaconShape.new()
		add_child(_shape)
	if not spot.is_empty():
		_shape.show_call(standing, [], 0, "")
	elif _snapshot.phase == "fall":
		# The one landing zone that is left shows how far it does harm.
		_shape.show_call(standing, _places_of(standing.takes), 0, "")
	else:
		_shape.show_call(standing, _places_of(standing.takes), _blast_of(standing), BeaconWords.on_map(standing))


func _remove_shape() -> void:
	if _shape != null:
		_shape.queue_free()
		_shape = null


func _show_nest_rings() -> void:
	var wanted: Array[Vector2i] = []
	if not _snapshot.is_empty() and is_placing() and _snapshot.has("hive"):
		for nest: Dictionary in _snapshot.hive.nests:
			if nest.health > 0:
				wanted.append(Vector2i(nest.x, nest.y))
	for at: Vector2i in _nest_rings.keys():
		if at not in wanted:
			_nest_rings[at].queue_free()
			_nest_rings.erase(at)
	for at in wanted:
		if at not in _nest_rings:
			var far: float = _snapshot.hive.beacon_within / Ground.UNITS_PER_METRE
			var ring := LandMarking.ring(far - 0.5, far, Color(Palette.LAMP, NEST_RING_ALPHA))
			ring.position = Ground.to_world(at.x, at.y) + Vector3.UP * BeaconShape.BASE
			add_child(ring)
			_nest_rings[at] = ring


func _show_panel() -> void:
	_button.set_pressed_no_signal(is_placing())
	_show_nest_rings()
	if _snapshot.is_empty() or not is_placing():
		_panel.hide()
		return
	var magnet := _magnet()
	_looks_at_magnet = _looks_at_magnet and not magnet.is_empty()
	# Words about a place need the room on a phone.
	_panel.offer_magnet(magnet if not _looks_at_magnet and _marked.is_empty() else {})
	if _looks_at_magnet:
		var refused := _why_no_magnet(magnet)
		var words := BeaconWords.magnet(magnet, _snapshot)
		_panel.show_magnet(magnet, words if refused.is_empty() else refused + "\n" + words, refused.is_empty())
	else:
		_panel.show_place(_how_to_choose() if spot.is_empty() else BeaconWords.about(spot, _snapshot),
				not spot.is_empty() and spot.refused == null, _standing() != null)


func _how_to_choose() -> String:
	return tr("beacon.choose_place").format({"size": _snapshot.beacon.hold,
			"metres": roundi(_snapshot.beacon.reach / Ground.UNITS_PER_METRE)})


func _standing() -> Variant:
	return _snapshot.beacon.standing if _snapshot.has("beacon") else null


func _may_place() -> bool:
	return _snapshot.outcome == null and _snapshot.phase in ["calm", "warning"]


func _is_known() -> bool:
	return _snapshot.phase == "warning"


## The most harm it can do, or 0 when it calls nothing.
func _blast_of(beacon: Dictionary) -> int:
	return beacon.largest_blast_radius if BeaconWords.calls_any(beacon) else 0


## Those of a run that was opened from a save in the middle of a fall are not known any more.
func _places_of(zones: Array) -> Array[Vector2i]:
	var found: Array[Vector2i] = []
	for zone: int in zones:
		if zone in _forecast:
			found.append(_forecast[zone])
	return found
