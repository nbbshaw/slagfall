class_name CrewModel
extends Node3D
## The finished look of one crew: three people who stand together and turn the way they walk,
## or lie flat on their backs.

## Loaded when first drawn, so that they take no memory while Looks.models is off.
const STANDING := "res://art/crews/crew.glb"
const DOWN := "res://art/crews/crew_down.glb"
## Slightly larger than life: 2.2 metres instead of 1.8.
const SCALE := 1.2
## Where each of them stands, in metres. Standing, all fit in a circle 4 metres wide, on the crew's own tile.
const PLACES: Array[Vector3] = [Vector3(0.1, 0, 0.95), Vector3(-1.0, 0, -0.45), Vector3(0.95, 0, -0.6)]
const PLACES_DOWN: Array[Vector3] = [Vector3(0.2, 0, 1.0), Vector3(-1.0, 0, -0.5), Vector3(1.0, 0, -0.7)]
## How far each looks away from the others, in degrees.
const TURNS: Array[float] = [0.0, 12.0, -10.0]
const TURNS_DOWN: Array[float] = [80.0, 15.0, -40.0]
## Radians a second.
const TURN_SPEED := 8.0

var _standing := _group(STANDING, PLACES, TURNS)
var _down := _group(DOWN, PLACES_DOWN, TURNS_DOWN)
var _heading := 0.0


func _init() -> void:
	add_child(_standing)
	add_child(_down)
	show_down(false)


func _process(delta: float) -> void:
	rotation.y = rotate_toward(rotation.y, _heading, TURN_SPEED * delta)


func show_down(down: bool) -> void:
	_standing.visible = not down
	_down.visible = down


## Turns towards a direction on the ground, at once if the player wants less movement.
func face(way: Vector3) -> void:
	_heading = atan2(way.x, way.z)
	if Motion.reduced:
		rotation.y = _heading


static func _group(path: String, places: Array[Vector3], turns: Array[float]) -> Node3D:
	var group := Node3D.new()
	for one in places.size():
		var figure: Node3D = (load(path) as PackedScene).instantiate()
		figure.scale = Vector3.ONE * SCALE
		figure.position = places[one]
		figure.rotation_degrees.y = turns[one]
		group.add_child(figure)
	return group
