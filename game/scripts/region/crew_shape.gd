class_name CrewShape
extends Node3D
## One crew, its number, and the way to where it was sent.

## Keeps the path clear of the ground and anything flat on it.
const HEIGHT := 0.35
## No crew walks this far in one step, in metres.
const JUMP := 4.0

var ring := LandMarking.ring(3.0, 3.8, Palette.LAMP)
## The part that moves.
var body := Node3D.new()

var number: MapLabel
var sheltered := false
## Whether it is where it was sent, or has no order.
var standing := false

var _from := Vector3.ZERO
var _to := Vector3.ZERO
var _target := Vector3.ZERO
## The plain shape or the finished model, by Looks.models. The other is null.
var _figure: MeshInstance3D
var _model: CrewModel
## Beside the plain shape only.
var _parts: UpgradeParts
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
		_parts = UpgradeParts.new()
		_figure.add_child(_parts)
		body.add_child(_figure)
	number = MapLabel.new(str(crew.id), 9.0)
	body.add_child(number)
	body.add_child(ring)
	add_child(body)
	add_child(_path)
	add_child(_goal)
	if _land_path != null:
		add_child(_land_path)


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
	var down: bool = crew.health == 0
	# Out of sight under the pad while sheltered, and flat on the ground when down.
	# Sheltered crews are all in one place, so their numbers stand side by side above it.
	sheltered = is_sheltered(crew)
	standing = _to == _target and _from == _to
	if not standing:
		number.offset = Vector2.ZERO
	number.home = Vector2((crew.id - 2) * 36.0, 48.0) if sheltered else Vector2.ZERO
	var shown := down or not is_sheltered(crew)
	if _model != null:
		_model.visible = shown
		_model.show_down(down)
		return
	_figure.visible = shown
	_figure.rotation.z = PI / 2.0 if down else 0.0
	_figure.position.y = 1.8 if down else 3.0


## Shows an upgrade, or none if it is empty. The finished models have none yet.
func fit(upgrade: String) -> void:
	if _parts != null:
		_parts.fit(upgrade)


func draw(part_step: float) -> void:
	body.position = _from.lerp(_to, part_step)
	var way := _target - body.position
	var travelling := way.length() > 0.1
	_path.visible = travelling and _land_path == null
	_goal.visible = travelling
	if travelling:
		if _model != null:
			_model.face(way)
		_path.position = body.position + way / 2.0 + Vector3.UP * HEIGHT
		_path.rotation.y = atan2(way.x, way.z)
		_path.scale = Vector3(0.5, 0.05, way.length())
		_goal.position = _target + Vector3.UP * HEIGHT
	if _land_path != null:
		_land_path.visible = travelling
		if travelling:
			_land_path.lay(body.position, _target)


func _plain_figure() -> MeshInstance3D:
	var capsule := CapsuleMesh.new()
	# Larger than life, to be seen from far away on a phone.
	capsule.radius = 1.8
	capsule.height = 6.0
	# Few triangles, because phones draw many of these.
	capsule.radial_segments = 12
	capsule.rings = 3
	return Shapes.shape(capsule, Palette.HULL_LIGHT, true)
