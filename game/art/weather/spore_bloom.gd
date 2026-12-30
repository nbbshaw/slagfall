class_name SporeBloom
extends GroundWeather
## A spore bloom: clusters of hollow bubbles over all the ground.

## The middle of each bubble and its radius, in metres.
const BUBBLES: Array[Vector3] = [Vector3(-1.1, 0.2, 1.6), Vector3(1.6, -0.9, 1.1), Vector3(1.0, 1.8, 0.8)]
const THICK := 0.45
const CORNERS := 9


func _init(size: Vector2, height_at := Callable()) -> void:
	super(_cluster(), Palette.SPORES, size, height_at)


static func _cluster() -> ArrayMesh:
	var pieces: Array[PackedVector2Array] = []
	for bubble in BUBBLES:
		var middle := Vector2(bubble.x, bubble.y)
		for i in CORNERS:
			var from := Vector2.from_angle(TAU * i / CORNERS)
			var to := Vector2.from_angle(TAU * (i + 1) / CORNERS)
			var inner := bubble.z - THICK
			pieces.append([middle + from * bubble.z, middle + to * bubble.z, middle + to * inner, middle + from * inner])
	return _flat(pieces)
