class_name TruckShape
extends Node3D
## One truck. It is where its driver is, but drawn beside what the driver works on, and beside
## the outpost while it stands there, so that it hides neither.

const FOLDER := "res://art/vehicles/"
## Its width from the middle, its height and its length, in metres.
const SIZE := Vector3(1.4, 3.0, 5.3)
## No truck drives this far in one step, in metres.
const JUMP := 4.0
## How far beside the edge of the outpost it stands, in metres.
const BESIDE_PAD := 4.0
## Where the first one stands at the outpost, and how far on the next, in degrees.
const FIRST_PLACE := 35.0
const NEXT_PLACE := 30.0
## How fast it goes to its place beside something, in metres a second, and turns, in radians.
const TO_SIDE := 14.0
const TURN_SPEED := 5.0

## What stands on the ground and throws a shadow.
var body := Node3D.new()
var label := MapLabel.new("", SIZE.y + 2.0)

## The finished model or the plain shape, by Looks.models. The other is null.
var _model: FinishedModel
var _plain: Node3D
var _ring := LandMarking.ring(3.0, 3.8, Palette.LAMP)
## Around one that slag could hit. Wider than the other, so that both can be seen.
var _danger := LandMarking.ring(4.2, 4.8, Palette.shown(Palette.DANGER))
var _from := Vector3.ZERO
var _to := Vector3.ZERO
var _step := -1
var _aside := Vector3.ZERO
var _aside_wanted := Vector3.ZERO
var _heading := 0.0


func _init(truck: Dictionary) -> void:
	_to = Ground.to_world(truck.x, truck.y)
	_from = _to
	_ring.hide()
	if Looks.models:
		_model = FinishedModel.new()
		body.add_child(_model)
	else:
		_plain = _plain_truck()
		body.add_child(_plain)
	add_child(body)
	_danger.hide()
	for part: Node3D in [_ring, _danger, label]:
		body.add_child(part)


## Which model is drawn. Empty for the plain shape.
func look() -> String:
	return _model.path if _model != null else ""


## `driver` is its crew, or nothing. `place` counts the trucks, so that several stand side by side.
func update(truck: Dictionary, driver: Dictionary, snapshot: Dictionary, place: int, in_danger := false) -> void:
	var is_new := _step < 0
	var moved: bool = snapshot.step != _step
	_step = snapshot.step
	var at := Ground.to_world(truck.x, truck.y)
	if at.distance_to(_to) > JUMP or (at != _to and not moved):
		_from = at
	elif moved:
		_from = _to
	_to = at
	_aside_wanted = _place_beside(truck, driver, snapshot, place)
	if is_new:
		_aside = _aside_wanted
		_heading = deg_to_rad(FIRST_PLACE + 90.0)
		body.rotation.y = _heading
		_settle(1.0)
	_show_state(truck, driver, in_danger)


func show_ring(on: bool) -> void:
	_ring.visible = on


## Where it is drawn, in the simulation's units, for taps.
func seen_at() -> Vector2i:
	return Ground.to_units(_to + _aside_wanted)


func draw(part_step: float) -> void:
	var seconds := get_process_delta_time()
	var before := body.position
	_aside = _aside_wanted if Motion.reduced else _aside.move_toward(_aside_wanted, TO_SIDE * seconds)
	_settle(part_step)
	var way := body.position - before
	if Vector2(way.x, way.z).length() > 0.005:
		_heading = atan2(way.x, way.z)
	body.rotation.y = _heading if Motion.reduced else rotate_toward(body.rotation.y, _heading, TURN_SPEED * seconds)


func _settle(part_step: float) -> void:
	var at := _from.lerp(_to, part_step) + _aside
	if Ground.land != null and _aside != Vector3.ZERO:
		at.y = Ground.land.height_at(at.x, at.z)
	body.position = at


## How far from its true place it is drawn.
func _place_beside(truck: Dictionary, driver: Dictionary, snapshot: Dictionary, place: int) -> Vector3:
	var pad: Dictionary = snapshot.pad
	if Vector2(truck.x - pad.x, truck.y - pad.y).length() <= pad.radius:
		var turn := deg_to_rad(FIRST_PLACE + NEXT_PLACE * place)
		var out: float = pad.radius / Ground.UNITS_PER_METRE + BESIDE_PAD
		return Ground.to_world(pad.x, pad.y) + Vector3(cos(turn), 0.0, sin(turn)) * out - _to
	if not driver.is_empty() and (driver.x != driver.target_x or driver.y != driver.target_y):
		return Vector3.ZERO
	# The driver works here. Its people stand in front of what they work on, so it stands to one side.
	# It stays there without a driver, or the pile here, such as its own load, would take every tap.
	return Vector3((SIZE.z + 1.0) * (1.0 if truck.id % 2 == 0 else -1.0), 0.0, 0.0)


func _show_state(truck: Dictionary, driver: Dictionary, in_danger: bool) -> void:
	var broken: bool = truck.health == 0
	_danger.visible = in_danger
	if broken:
		label.text = tr("screen.map.broken")
	else:
		# One that is whole needs no words.
		label.text = "" if truck.health >= truck.max_health else tr("trucks.map.health").format(
				{"health": truck.health, "max_health": truck.max_health})
		if in_danger:
			label.text = (label.text + "\n" + tr("trucks.map.in_danger")).strip_edges()
	label.modulate = Palette.shown(Palette.DANGER if in_danger else Palette.HULL_LIGHT)
	if _plain != null:
		# Leans, so that nobody needs the colour or the word to tell.
		_plain.rotation.z = 0.25 if broken else 0.0
		for part: MeshInstance3D in _plain.get_children():
			((part.mesh as BoxMesh).material as StandardMaterial3D).albedo_color = Palette.OLD_RUST if broken else part.get_meta(&"colour")
		return
	var load_: Dictionary = driver.get("load", {})
	var is_loaded: bool = not load_.is_empty() and load_.metal + load_.rare_metal > 0
	_model.show_model(FOLDER + ("truck_broken.glb" if broken else "truck.glb" if is_loaded else "truck_empty.glb"))


## A bed with a cab in front.
func _plain_truck() -> Node3D:
	var truck := Node3D.new()
	for part: Array in [[Vector3(2.6, 1.4, 5.2), Vector3(0.0, 1.0, 0.0), Palette.HULL],
			[Vector3(2.4, 1.3, 1.5), Vector3(0.0, 2.35, 1.7), Palette.HULL_LIGHT]]:
		var box := BoxMesh.new()
		box.size = part[0]
		var drawn := Shapes.shape(box, part[2], true)
		drawn.position = part[1]
		drawn.set_meta(&"colour", part[2])
		truck.add_child(drawn)
	return truck
