class_name Gale
extends GroundWeather
## A gale: arrows over all the ground that point where the wind blows.


## `wind` is the way it blows, as an x and a z.
func _init(size: Vector2, wind: Vector2, height_at := Callable()) -> void:
	super(_arrow(), Palette.WIND, size, height_at, -wind.angle(), 0.0)
	if not Motion.reduced:
		_material.set_shader_parameter("travel", 12.0)
		_material.set_shader_parameter("speed", 5.0)


## In short pieces, so that an arrow follows the hills it lies on.
static func _arrow() -> ArrayMesh:
	var pieces: Array[PackedVector2Array] = []
	for x: float in [-4.0, -2.8, -1.6, -0.4, 0.8]:
		pieces.append(_stroke(Vector2(x, 0.0), Vector2(x + 1.2, 0.0), 0.75))
	for side: float in [-1.0, 1.0]:
		pieces.append([Vector2(1.6, 0.0), Vector2(1.6, side), Vector2(2.9, side), Vector2(4.2, 0.0)])
		pieces.append([Vector2(1.6, side), Vector2(1.6, side * 2.0), Vector2(2.9, side)])
	return _flat(pieces)
