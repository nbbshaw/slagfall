class_name NewShieldFeature
extends PlacingFeature
## A place for a new shield: what it would cover there, before it is paid for. The button for it
## is one of the orders, so `orders` says when a place is wanted.

const PANEL := preload("res://scenes/shields/new_shield_panel.tscn")
## Two places this close are the same one: on the screen in layout units, and on the map.
const SAME_PLACE := 24.0
const SAME_GROUND := 2 * Ground.UNITS_PER_TILE

var _panel: NewShieldPanel = PANEL.instantiate()
var _preview: ShieldShape
var _snapshot := {}


func _ready() -> void:
	super()
	at_any_point = true
	orders.shield_placer = self
	_panel.build_pressed.connect(_confirm)


func is_on(_any: Dictionary) -> bool:
	return true


func order_panel() -> Control:
	return _panel


func labels() -> Array[MapLabel]:
	var found: Array[MapLabel] = []
	if _preview != null:
		found.append(_preview.label)
	return found


func clear() -> void:
	_snapshot = {}
	stop_placing()
	_panel.hide()


func show_snapshot(snapshot: Dictionary, _steps_per_second: int) -> void:
	_snapshot = snapshot
	# A building may have come or gone.
	ask_again()


## Comes with every change of choice, and after every snapshot.
func show_choice(_crew: int, _thing: int, _placing: bool) -> void:
	var wanted := orders.choice == Orders.Choice.NEW_SHIELD
	var begins := wanted and not is_placing()
	if begins:
		set_process(true)
	elif not wanted and is_placing():
		stop_placing()
	_show_panel()
	if begins and not _panel.is_visible_in_tree():
		notice_wanted.emit(_about())


func words_at(kind: String, at: Vector2i) -> String:
	if kind != "place" or not is_placing():
		return ""
	var lack := ShieldWords.lack(_snapshot, orders.shield_with_goods)
	return ShieldWords.about(_ask(at)) + "\n" + (tr("shields.press_twice") if lack.is_empty() else lack)


func _ask(at: Vector2i) -> Dictionary:
	if _snapshot.is_empty():
		return {}
	# Parts may have made some of them larger.
	var radii: Array = _snapshot.shields.map(func(shield: Dictionary) -> int: return shield.radius)
	if radii.is_empty():
		radii = [int(JSON.parse_string(FileAccess.get_file_as_string("res://data/shields.json")).radius)]
	var radius: int = radii.min()
	var covers := func(thing: Dictionary) -> bool: return Vector2(at).distance_to(Vector2(thing.x, thing.y)) <= radius
	return {"id": 0, "x": at.x, "y": at.y, "radius": radius, "covers_pad": covers.call(_snapshot.pad),
			"refused": ShieldWords.unpaid(_snapshot, orders.shield_with_goods),
			"buildings": _snapshot.get("buildings", {}).get("placed", []).filter(covers).size()}


func _is_same(one: Dictionary, other: Dictionary) -> bool:
	return is_close(one, other, SAME_GROUND, SAME_PLACE)


func _has_warning() -> bool:
	return not spot.covers_pad or not orders.new_shield_warning.is_empty()


func _draw_spot() -> void:
	if _preview != null and not is_equal_approx(_preview.radius, spot.radius / Ground.UNITS_PER_METRE):
		_remove_preview()
	if _preview == null:
		_preview = ShieldShape.new(spot)
		add_child(_preview)
	_preview.position = Ground.to_world(spot.x, spot.y)
	_preview.label.text = tr("shields.map.covers" if spot.covers_pad else "shields.map.misses")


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
	# `show_event` ends the choice. If the simulation refuses, the place stays for another try.
	order_given.emit({"type": "order_shield" if orders.shield_with_goods else "build_shield", "x": spot.x, "y": spot.y})


func show_event(event: Dictionary) -> void:
	if event.type == "shield_placed" and not spot.is_empty() and event.x == spot.x and event.y == spot.y:
		orders.clear()


func _show_panel() -> void:
	if _snapshot.is_empty() or not is_placing():
		_panel.hide()
	else:
		_panel.show_place(_about(), not spot.is_empty() and spot.refused == null, _build_text())


func _build_text() -> String:
	if orders.shield_with_goods:
		var order: Dictionary = _snapshot.supply_orders
		return tr("supply.build_here").format({"metal": order.shield.metal_cost, "price": SupplyWords.price(order.goods, order.count, _snapshot)})
	return tr("shields.build_here").format({"metal": _snapshot.shield_metal_cost, "rare": _snapshot.shield_rare_metal_cost})


## What speaks against it comes first, because large text can push the end out of view. Power only
## matters once the shield can be paid.
func _about() -> String:
	var lack := ShieldWords.lack(_snapshot, orders.shield_with_goods)
	return ((orders.new_shield_warning if lack.is_empty() else lack) + " " + (tr("screen.shield.tap_to_build") if spot.is_empty() else ShieldWords.about(spot))).strip_edges()
