class_name DustStorm
extends GroundWeather
## A dust storm: swarms of pointed grains over all the ground.

## The middle of each grain and its length, in metres.
const GRAINS: Array[Vector3] = [Vector3(-4.2, -0.6, 2.0), Vector3(-2.4, 1.5, 2.8), Vector3(-1.5, -1.7, 2.4),
		Vector3(-0.2, 0.1, 3.0), Vector3(1.6, 1.9, 2.0), Vector3(1.9, -1.4, 2.8), Vector3(3.8, 0.4, 2.4)]


func _init(size: Vector2, height_at := Callable()) -> void:
	super(_swarm(), Palette.GRIT, size, height_at, 0.35, 0.12)
	if not Motion.reduced:
		_material.set_shader_parameter("travel", 12.0)


static func _swarm() -> ArrayMesh:
	var grains: Array[PackedVector2Array] = []
	for grain in GRAINS:
		var middle := Vector2(grain.x, grain.y)
		var long := Vector2(grain.z / 2.0, 0.0)
		var wide := Vector2(0.0, 0.65)
		grains.append([middle - long, middle + wide, middle + long, middle - wide])
	return _flat(grains)
