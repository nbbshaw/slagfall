class_name TrucksFeature
extends RegionFeature
## Trucks: buying one, sending a crew to drive or repair one, and getting out. The simulation
## says what one costs, who drives it and how fast it is.

const PANEL := preload("res://scenes/trucks/truck_panel.tscn")
## Two presses closer together than this are one hasty press, in milliseconds.
const TOO_SOON := 500

var _panel: TruckPanel = PANEL.instantiate()
var _offer := new_button("NewTruck", "")
## Sends the chosen crew to the closest truck that is free, or lets it get out.
var _ride := new_button("RideTruck", "trucks.take")
var _repair := new_button("RepairTruck", "trucks.repair_truck")

var _snapshot := {}
var _shapes: Dictionary[int, TruckShape] = {}
var _crew := 0
## The chosen truck, or 0.
var _chosen := 0
var _buying := false
var _asked_at := 0
## The order that the next chosen crew gets, without the crew, or nothing.
var _waiting := {}

## What the last fall did to trucks: their names, by id.
var _broken := {}
var _damaged := {}
## The trucks that this warning has told about, by id.
var _warned := {}


func _ready() -> void:
	_offer.toggle_mode = true
	_offer.theme_type_variation = &"ChoiceButton"
	_offer.pressed.connect(_press_offer)
	_ride.pressed.connect(_press_ride)
	_repair.pressed.connect(_press_repair)
	KeyBindings.add_hint(_offer, &"truck")
	KeyBindings.add_hint(_ride, &"ride")
	KeyBindings.add_hint(_repair, &"repair_truck")
	_panel.buy_pressed.connect(_buy)
	_panel.drive_pressed.connect(_ask_for_crew.bind("take_truck"))
	_panel.repair_pressed.connect(_ask_for_crew.bind("repair_truck"))


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("trucks")


func order_panel() -> Control:
	return _panel


func offers() -> Array[Button]:
	return [_offer]


func buttons() -> Array[Button]:
	return [_ride, _repair]


func labels() -> Array[MapLabel]:
	var found: Array[MapLabel] = []
	for shape in _shapes.values():
		found.append(shape.label)
	return found


func standing() -> Dictionary[String, Node3D]:
	var found: Dictionary[String, Node3D] = {}
	for id in _shapes:
		found["truck %d %s" % [id, _shapes[id].look()]] = _shapes[id].body
	return found


func clear() -> void:
	for shape in _shapes.values():
		shape.queue_free()
	_shapes.clear()
	_snapshot = {}
	_crew = 0
	_chosen = 0
	_buying = false
	_waiting = {}
	_forget_fall()
	for part: Control in [_offer, _ride, _repair, _panel]:
		part.hide()


func show_snapshot(snapshot: Dictionary, _steps_per_second: int) -> void:
	_snapshot = snapshot
	var there := {}
	for index: int in snapshot.trucks.placed.size():
		var truck: Dictionary = snapshot.trucks.placed[index]
		there[truck.id] = true
		if truck.id not in _shapes:
			_shapes[truck.id] = TruckShape.new(truck)
			add_child(_shapes[truck.id])
		_shapes[truck.id].update(truck, _driver_of(truck), snapshot, index, _is_in_danger(truck))
	for id: int in _shapes.keys():
		if id not in there:
			_shapes[id].queue_free()
			_shapes.erase(id)
	_offer.visible = snapshot.outcome == null
	_offer.text = TruckWords.price("trucks.offer", snapshot)
	grey_out(_offer, why_not_paid(snapshot, snapshot.trucks.truck_metal_cost, snapshot.trucks.get("truck_rare_metal_cost", 0)))
	_warn_of_danger()


func draw(part_step: float) -> void:
	for shape in _shapes.values():
		shape.draw(part_step)


## Comes with every change of choice, and after every snapshot.
func show_choice(crew: int, thing: int, placing: bool) -> void:
	_buying = placing
	_crew = crew
	_chosen = thing
	if not _waiting.is_empty() and thing != _waiting.truck:
		if crew != 0:
			# Later, because the crew is still being chosen.
			order_given.emit.call_deferred(_waiting.merged({"crew": crew}))
		_waiting = {}
	for id in _shapes:
		_shapes[id].show_ring(id == thing)
	_show_buttons()
	_show_panel()


## Those that nobody drives. A tap on another one means its driver.
func things(snapshot: Dictionary) -> Array[Dictionary]:
	var found: Array[Dictionary] = []
	for truck: Dictionary in snapshot.trucks.placed:
		if truck.driver == null:
			var at := Vector2i(truck.x, truck.y) if truck.id not in _shapes else _shapes[truck.id].seen_at()
			found.append({"kind": "truck", "id": truck.id, "x": at.x, "y": at.y, "width": TruckShape.SIZE.x,
					"height": TruckShape.SIZE.y, "text": TruckWords.state(truck) + ("\n" + tr("trucks.danger") if _is_in_danger(truck) else "")})
	return found


func pick(target: Dictionary, crew: int) -> bool:
	var truck := _find(target.id)
	if truck.is_empty():
		return false
	if crew != 0:
		order_given.emit({"type": "repair_truck" if truck.health == 0 else "take_truck", "crew": crew, "truck": truck.id})
	elif truck.id == orders.chosen_thing(self):
		orders.clear()
	else:
		orders.choose_thing(self, truck.id, "")
		if _snapshot.outcome != null:
			notice_wanted.emit(tr("screen.refused.run_over"))
		elif not _panel.is_visible_in_tree():
			# On a small screen the open list of the map takes the panel's place.
			notice_wanted.emit(tr("trucks.chosen").format({"truck": TruckWords.title(truck.id)}))
	return true


## The offer to buy is open and needs no place, so a tap on the map puts it away.
func place(_at: Vector2i, _thing: Dictionary) -> void:
	orders.clear()


func words_for_crew(crew: int) -> String:
	var truck := _driven_by(crew)
	return "" if truck.is_empty() else tr("trucks.driven").format(
			{"truck": TruckWords.title(truck.id), "health": truck.health, "max_health": truck.max_health})


func show_event(event: Dictionary) -> void:
	match event.type:
		"phase_started":
			if event.phase == "warning":
				_forget_fall()
		"truck_built":
			# The snapshot does not have it yet.
			_offer_to_drive.call_deferred(event.truck)
		"truck_taken":
			# What the crew does now is only in the snapshot that follows.
			_say_who_drives.call_deferred(event)
		"truck_damaged":
			var called := TruckWords.title(event.truck)
			(_broken if event.health == 0 else _damaged)[event.truck] = called
			if event.health == 0:
				notice_wanted.emit(tr("trucks.broke").format({"truck": called}))


func losses() -> int:
	return _broken.size() + _damaged.keys().filter(func(id: int) -> bool: return id not in _broken).size()


func report(whole_run: bool) -> String:
	if whole_run:
		return ""
	var lines: Array[String] = []
	for id: int in _broken:
		_damaged.erase(id)
	if not _broken.is_empty():
		lines.append(tr("trucks.report.broken").format({"trucks": tr("screen.list.names").join(_broken.values())}))
	if not _damaged.is_empty():
		lines.append(tr("trucks.report.damaged").format({"trucks": tr("screen.list.names").join(_damaged.values())}))
	return "\n".join(lines)


func _unhandled_key_input(event: InputEvent) -> void:
	if event.is_action_pressed(&"truck") and is_order_key(event, _offer):
		if _buying:
			_buy()
		else:
			_press_offer()
	elif event.is_action_pressed(&"ride") and is_order_key(event, _ride):
		_press_ride()
	elif event.is_action_pressed(&"repair_truck") and is_order_key(event, _repair):
		_press_repair()


func _press_offer() -> void:
	_asked_at = Time.get_ticks_msec()
	# Again, it closes.
	orders.place_with(self, "")


func _buy() -> void:
	if Time.get_ticks_msec() - _asked_at < TOO_SOON:
		return
	orders.clear()
	order_given.emit({"type": "build_truck"})


func _press_ride() -> void:
	if is_refused(_ride):
		return
	if not _driven_by(_crew).is_empty():
		order_given.emit({"type": "leave_truck", "crew": _crew})
	else:
		order_given.emit({"type": "take_truck", "crew": _crew, "truck": _closest(_can_be_driven)})


func _press_repair() -> void:
	if is_refused(_repair):
		return
	order_given.emit({"type": "repair_truck", "crew": _crew, "truck": _truck_to_repair()})


## A new truck does nothing without a driver, so this asks for one at once.
func _offer_to_drive(id: int) -> void:
	if not _find(id).is_empty() and orders.choice == Orders.Choice.NOTHING:
		orders.choose_thing(self, id, "")
		_ask_for_crew("take_truck")


func _ask_for_crew(order: String) -> void:
	_waiting = {"type": order, "truck": _chosen}
	# On a phone, this brings back the crews.
	_show_panel()
	notice_wanted.emit(tr("trucks.choose_driver" if order == "take_truck" else "trucks.choose_crew"))


func _show_buttons() -> void:
	var crew := _find_crew(_crew)
	var can_work: bool = not crew.is_empty() and crew.health > 0 and _snapshot.outcome == null
	var drives := not _driven_by(_crew).is_empty()
	allow(_ride, "" if can_work and (drives or _closest(_can_be_driven) != 0) else tr("trucks.none_free"))
	_ride.text = "trucks.leave" if drives else "trucks.take"
	var damaged := _find(_truck_to_repair())
	var is_on_it: bool = can_work and crew.task == "repair_truck" and not damaged.is_empty() \
			and crew.target_x == damaged.x and crew.target_y == damaged.y
	allow(_repair, "" if can_work and not damaged.is_empty() and not is_on_it else tr("trucks.nothing_to_repair"))


func _show_panel() -> void:
	_offer.set_pressed_no_signal(_buying)
	var truck := _find(_chosen)
	if _snapshot.is_empty() or _snapshot.outcome != null:
		_panel.hide()
	elif _buying:
		_panel.show_offer(TruckWords.about(_snapshot), TruckWords.price("trucks.buy", _snapshot), not _offer.disabled)
	elif not truck.is_empty() and _waiting.is_empty():
		_panel.show_truck(truck, TruckWords.state(truck))
	else:
		_panel.hide()


func _can_be_driven(truck: Dictionary) -> bool:
	return truck.driver == null and truck.health > 0


## The driver repairs its own truck, and only the driver can. Others go to one that stands still.
func _truck_to_repair() -> int:
	var own := _driven_by(_crew)
	if not own.is_empty():
		return own.id if own.health < own.max_health else 0
	return _closest(func(truck: Dictionary) -> bool: return truck.driver == null and truck.health < truck.max_health)


## The truck closest to the chosen crew of those that fit, or 0.
func _closest(fits: Callable) -> int:
	var crew := _find_crew(_crew)
	var closest := 0
	var least := INF
	if crew.is_empty():
		return closest
	for truck: Dictionary in _snapshot.trucks.placed:
		var distance := Vector2(truck.x - crew.x, truck.y - crew.y).length()
		if fits.call(truck) and distance < least:
			least = distance
			closest = truck.id
	return closest


func _driven_by(crew: int) -> Dictionary:
	if crew != 0 and _snapshot.has("trucks"):
		for truck: Dictionary in _snapshot.trucks.placed:
			if truck.driver == crew:
				return truck
	return {}


func _driver_of(truck: Dictionary) -> Dictionary:
	return {} if truck.driver == null else _find_crew(truck.driver)


func _find(id: int) -> Dictionary:
	if _snapshot.has("trucks"):
		for truck: Dictionary in _snapshot.trucks.placed:
			if truck.id == id:
				return truck
	return {}


func _find_crew(id: int) -> Dictionary:
	for crew: Dictionary in _snapshot.get("crews", []):
		if crew.id == id:
			return crew
	return {}


func _say_who_drives(event: Dictionary) -> void:
	var crew := _find_crew(event.crew)
	if crew.is_empty():
		return
	var key := "trucks.taken"
	if event.back_to_pile != null:
		key = "trucks.taken.goes_back"
	elif crew.task != "idle":
		key = "trucks.taken.only"
	news_wanted.emit(tr(key).format({"crew": crew.name, "truck": TruckWords.title(event.truck)}))


## Whether slag could hit a truck that stands where no shield will cover it in time. One that is on its
## way is not told of, because its driver may be taking it home.
func _is_in_danger(truck: Dictionary) -> bool:
	var driver := _driver_of(truck)
	if _snapshot.phase not in ["warning", "fall"] or _snapshot.outcome != null or truck.health == 0:
		return false
	if not driver.is_empty() and (driver.x != driver.target_x or driver.y != driver.target_y):
		return false
	var at := Vector2(truck.x, truck.y)
	# No slag lands before the warning ends.
	var needed_by: int = _snapshot.phase_ends_at_step if _snapshot.phase == "warning" else _snapshot.step
	for shield: Dictionary in _snapshot.shields:
		if shield.health > 0 and shield.ready_at_step <= needed_by and at.distance_to(Vector2(shield.x, shield.y)) <= shield.radius:
			return false
	return _snapshot.zones.any(func(zone: Dictionary) -> bool:
		return at.distance_to(FallForecast.nearest(zone, at)) <= zone.radius + FallForecast.worst_blast(zone, _snapshot))


## Once for each truck, while there is still time to move it or the shield.
func _warn_of_danger() -> void:
	if _snapshot.phase != "warning":
		return
	var names: Array[String] = []
	for truck: Dictionary in _snapshot.trucks.placed:
		if truck.id not in _warned and _is_in_danger(truck):
			_warned[truck.id] = true
			names.append(TruckWords.title(truck.id))
	if names.size() == 1:
		news_wanted.emit(tr("trucks.in_danger").format({"truck": names[0]}))
	elif not names.is_empty():
		news_wanted.emit(tr("trucks.in_danger.many").format({"trucks": tr("screen.list.names").join(names)}))


func _forget_fall() -> void:
	_warned.clear()
	_broken.clear()
	_damaged.clear()
