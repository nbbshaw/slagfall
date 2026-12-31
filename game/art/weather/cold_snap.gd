class_name ColdSnap
extends GroundWeather
## A cold snap: frost stars with six arms over all the ground.


func _init(size: Vector2, height_at := Callable()) -> void:
	super(star(), Palette.FROST, size, height_at)


## Also marks slag that the cold cracked.
static func star() -> ArrayMesh:
	var strokes: Array[PackedVector2Array] = []
	for arm in 6:
		var way := Vector2.from_angle(TAU * arm / 6.0)
		strokes.append(_stroke(Vector2.ZERO, way * 3.0, 0.5))
		for side: float in [-1.0, 1.0]:
			strokes.append(_stroke(way * 1.7, way * 1.7 + way.rotated(side * PI / 3.0) * 1.1, 0.45))
	return _flat(strokes)
