class_name ColdSnap
extends GroundWeather
## A cold snap: frost stars with six arms over all the ground.

## How large the stars on the ground are beside the one around cracked slag.
const SIZE := 0.7
## Metres between them. Few large stars read better from far away than many small ones.
const APART := 14.5


func _init(size: Vector2, height_at := Callable()) -> void:
	super(star(SIZE), Palette.FROST, size, height_at, 0.0, PI, APART)


## Also marks slag that the cold cracked. `size` makes it smaller.
static func star(size := 1.0) -> ArrayMesh:
	var strokes: Array[PackedVector2Array] = []
	for arm in 6:
		var way := Vector2.from_angle(TAU * arm / 6.0)
		strokes.append(_stroke(Vector2.ZERO, way * 3.0 * size, 0.5 * size))
		for side: float in [-1.0, 1.0]:
			strokes.append(_stroke(way * 1.7 * size, (way * 1.7 + way.rotated(side * PI / 3.0) * 1.1) * size, 0.45 * size))
	return _flat(strokes)
