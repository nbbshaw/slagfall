class_name CrewShape
extends Node3D
## One crew, its number, and the way to where it was sent.

## Keeps the path clear of the ground and anything flat on it.
const HEIGHT := 0.35
## How tall a person is with a helmet on, in metres. As in life, so that buildings look large.
const PERSON := 2.2
## Where the three people of a crew stand, in metres from its middle.
const STANDS: Array[Vector3] = [Vector3(0.0, 0.0, -1.2), Vector3(-1.1, 0.0, 0.7), Vector3(1.1, 0.0, 0.7)]
## How high above the ground the number is.
const NUMBER_HEIGHT := 4.0
## How much higher it is on the screen, in its own pixels, so that small people stay in sight.
const ABOVE := Vector2(0.0, 32.0)
## How many crews stand side by side before the next row.
const ABREAST := 3
## How far apart they stand, in metres.
const APART := Vector2(4.0, 3.5)
## No crew walks this far in one step, in metres.
const JUMP := 4.0

var ring := LandMarking.ring(3.0, 3.8, Palette.LAMP)
## The part that moves.
var body := Node3D.new()

var number: CrewBadge
var sheltered := false
## Set before `update`. The people sit in their truck while they are on their way.
var drives := false
## Whether it is where it was sent, or has no order.
var standing := false

var _from := Vector3.ZERO
var _to := Vector3.ZERO
var _target := Vector3.ZERO
## Where it turns on the way, and where it stops.
var _corners: Array[Vector3] = []
## The plain shape or the finished model, by Looks.models. The other is null.
var _figure: Node3D
var _model: CrewModel
## One for each person of the plain shape. Empty with the finished model.
var _parts: Array[UpgradeParts] = []
var _path := Shapes.shape(BoxMesh.new(), Palette.HULL_LIGHT)
var _goal := LandMarking.ring(1.6, 2.4, Palette.HULL_LIGHT)
## Takes the place of the path on generated land. Null while the map is flat.
var _land_path: LandPath = LandPath.new(Palette.HULL_LIGHT) if Ground.land != null else null


func _init(crew: Dictionary) -> void:
	_to = Ground.to_world(crew.x, crew.y)
	_from = _to
	if Looks.models:
		_model = CrewModel.new()
		body.add_child(_model)
	else:
		_figure = _plain_figure()
		for person in _figure.get_children():
			var parts := UpgradeParts.new()
			parts.scale = Vector3.ONE * PERSON / UpgradeParts.PERSON
			person.add_child(parts)
			_parts.append(parts)
		body.add_child(_figure)
	number = CrewBadge.new(crew.id, NUMBER_HEIGHT)
	body.add_child(number)
	body.add_child(ring)
	add_child(body)
	add_child(_path)
	add_child(_goal)
	if _land_path != null:
		add_child(_land_path)


## The people without their badge and way, for their shadows.
func figure() -> Node3D:
	return _model if _model != null else _figure


## Which finished model is drawn. Empty for the usual one and for the plain shape.
func look() -> String:
	return _model.fitted if _model != null else ""


static func is_sheltered(crew: Dictionary) -> bool:
	return crew.task == "shelter" and crew.health > 0 and crew.x == crew.target_x and crew.y == crew.target_y


## Takes in a new snapshot. `moved` is false when it is for the same step as the last.
func update(crew: Dictionary, moved: bool) -> void:
	var place := Ground.to_world(crew.x, crew.y)
	if place.distance_to(_to) > JUMP or (place != _to and not moved):
		# It was brought back to the pad, and did not walk.
		_from = place
	elif moved:
		_from = _to
	_to = place
	_target = Ground.to_world(crew.target_x, crew.target_y)
	number.job = crew.get("specialist", "")
	_corners.assign(crew.get("route", []).map(
			func(corner: Dictionary) -> Vector3: return Ground.to_world(corner.x, corner.y)))
	if _corners.is_empty():
		_corners.append(_target)
	var down: bool = crew.health == 0
	# Out of sight under the pad while sheltered, and flat on the ground when down.
	# Sheltered crews are all in one place, so their numbers stand side by side above it.
	sheltered = is_sheltered(crew)
	standing = _to == _target and _from == _to
	if not standing:
		number.offset = ABOVE
	number.home = _place_in_row(crew.id) * (CrewBadge.SIZE + Vector2(4.0, 4.0)) + Vector2(0.0, 48.0) if sheltered else ABOVE
	var shown := down or not (sheltered or (drives and not standing))
	if _model != null:
		_model.visible = shown
		_model.show_down(down)
		return
	_figure.visible = shown
	for person: Node3D in _figure.get_children():
		person.rotation.z = PI / 2.0 if down else 0.0
		person.position.y = PERSON / 4.0 if down else PERSON / 2.0


## Shows whether this crew waits for an order.
func choose(on: bool) -> void:
	ring.visible = on
	number.choose(on)


## Draws the people beside something that is this wide from its middle, or in their own place
## for 0. Otherwise a pile would hide who works on it. Several crews stand side by side, also on
## open ground that they `share`.
func stand_beside(radius: float, id: int, share := false) -> void:
	var people: Node3D = _model if _model != null else _figure
	var aside := Vector3.ZERO
	if radius > 0.0 or share:
		var place := _place_in_row(id) * APART
		aside = Vector3(place.x, 0.0, place.y + (radius + 2.0 if radius > 0.0 else 0.0))
	if people.position != aside:
		people.position = aside


## Columns from the middle one, and rows from the first.
static func _place_in_row(id: int) -> Vector2:
	return Vector2((id - 1) % ABREAST - 1, (id - 1) / ABREAST)


## Shows an upgrade, or none if it is empty.
func fit(upgrade: String) -> void:
	if _model != null:
		_model.fit(upgrade)
	for parts in _parts:
		parts.fit(upgrade)


func draw(part_step: float) -> void:
	body.position = _from.lerp(_to, part_step)
	var way := _target - body.position
	var travelling := way.length() > 0.1
	_path.visible = travelling and _land_path == null
	_goal.visible = travelling
	if travelling:
		if _model != null:
			var next := _corners[0] - body.position
			_model.face(next if next.length() > 0.1 else way)
		_path.position = body.position + way / 2.0 + Vector3.UP * HEIGHT
		_path.rotation.y = atan2(way.x, way.z)
		_path.scale = Vector3(0.5, 0.05, way.length())
		_goal.position = _target + Vector3.UP * HEIGHT
	if _land_path != null:
		_land_path.visible = travelling
		if travelling:
			_land_path.lay(body.position, _corners)


func _plain_figure() -> Node3D:
	var people := Node3D.new()
	var capsule := CapsuleMesh.new()
	capsule.radius = PERSON / 4.0
	capsule.height = PERSON
	# Few triangles, because phones draw many of these.
	capsule.radial_segments = 8
	capsule.rings = 2
	for place in STANDS:
		var person := Shapes.shape(capsule, Palette.HULL_LIGHT, true)
		person.position = place
		people.add_child(person)
	return people
