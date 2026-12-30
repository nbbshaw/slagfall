class_name Ground
extends MeshInstance3D
## A flat grey map with a tile grid, and a marker on the chosen tile.
## Placeholder until the planet generator's region data is merged.

const MARKER_HEIGHT := 0.05

@onready var _marker: MeshInstance3D = $Marker

var _pulse: Tween


func size_in_tiles() -> Vector2i:
	return Vector2i((mesh as PlaneMesh).size)


func has_tile(tile: Vector2i) -> bool:
	return Rect2i(Vector2i.ZERO, size_in_tiles()).has_point(tile)


## One tile is one metre, and tile 0, 0 starts at the world origin.
func tile_at(point: Vector3) -> Vector2i:
	return Vector2i(floori(point.x), floori(point.z))


func mark(tile: Vector2i) -> void:
	_marker.position = Vector3(tile.x + 0.5, MARKER_HEIGHT, tile.y + 0.5) - position
	_marker.visible = true
	if _pulse:
		_pulse.kill()
	_marker.scale = Vector3.ONE * 1.8
	_pulse = create_tween()
	_pulse.tween_property(_marker, "scale", Vector3.ONE, 0.2).set_ease(Tween.EASE_OUT)
