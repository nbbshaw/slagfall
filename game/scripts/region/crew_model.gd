class_name CrewModel
extends Node3D
## The finished look of one crew: standing and turned the way it walks, or flat on its back.

## Loaded when first drawn, so that they take no memory while Looks.models is off.
const STANDING := "res://art/crews/crew.glb"
const DOWN := "res://art/crews/crew_down.glb"
## Larger than life, to be as tall as the plain shape: 6 metres instead of 1.8.
const SCALE := 6.0 / 1.8
## Radians a second.
const TURN_SPEED := 8.0

var _standing: Node3D = (load(STANDING) as PackedScene).instantiate()
var _down: Node3D = (load(DOWN) as PackedScene).instantiate()
var _heading := 0.0


func _init() -> void:
	scale = Vector3.ONE * SCALE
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
