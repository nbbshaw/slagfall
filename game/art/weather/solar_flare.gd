class_name SolarFlare
extends GroundWeather
## A solar flare: small suns over all the ground, each a disc with loose rays. It rolls in like
## other weather. The view never brightens, so it cannot flash.


func _init(size: Vector2, height_at := Callable()) -> void:
	super(_sun(), Palette.FLARE, size, height_at)


static func _sun() -> ArrayMesh:
	var disc := PackedVector2Array()
	for i in 10:
		disc.append(Vector2.from_angle(TAU * i / 10.0) * 1.2)
	var pieces: Array[PackedVector2Array] = [disc]
	for ray in 8:
		var way := Vector2.from_angle(TAU * ray / 8.0)
		pieces.append(_stroke(way * 1.9, way * 3.1, 0.5))
	return _flat(pieces)
