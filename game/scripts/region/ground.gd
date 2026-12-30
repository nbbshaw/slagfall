class_name Ground
extends MeshInstance3D
## A flat map with a tile grid, and a marker on the chosen tile.
## Flat until the planet generator's region data reaches Godot.

const TILE_METRES := 4.0
## The simulation counts positions in whole units, this many to a tile.
const UNITS_PER_TILE := 256
const UNITS_PER_METRE := UNITS_PER_TILE / TILE_METRES
const MARKER_HEIGHT := 0.35

@onready var _marker: MeshInstance3D = $Marker

var _pulse: Tween


## Turns a simulation position into a place in the world. Its y is the world's z.
static func to_world(x: float, y: float) -> Vector3:
	return Vector3(x, 0.0, y) / UNITS_PER_METRE


static func to_units(point: Vector3) -> Vector2i:
	return Vector2i(floori(point.x * UNITS_PER_METRE), floori(point.z * UNITS_PER_METRE))


static func tile_at(point: Vector3) -> Vector2i:
	return Vector2i(floori(point.x / TILE_METRES), floori(point.z / TILE_METRES))


func _ready() -> void:
	var material := (mesh as PlaneMesh).material as ShaderMaterial
	material.set_shader_parameter("ground_colour", Palette.ASH)
	material.set_shader_parameter("line_colour", Palette.ASH_LIGHT)
	material.set_shader_parameter("tile_metres", TILE_METRES)


## Sets the map's width and depth, given in the simulation's units.
func resize(map_size: int) -> void:
	var metres := map_size / UNITS_PER_METRE
	(mesh as PlaneMesh).size = Vector2(metres, metres)
	position = Vector3(metres, 0.0, metres) / 2.0


func size_in_metres() -> Vector2:
	return (mesh as PlaneMesh).size


func has_point(point: Vector3) -> bool:
	return Rect2(Vector2.ZERO, size_in_metres()).has_point(Vector2(point.x, point.z))


func unmark() -> void:
	_marker.hide()


func mark(tile: Vector2i) -> void:
	_marker.position = Vector3(tile.x + 0.5, 0.0, tile.y + 0.5) * TILE_METRES - position
	_marker.position.y = MARKER_HEIGHT
	_marker.visible = true
	if _pulse:
		_pulse.kill()
		_marker.scale = Vector3.ONE
	if Motion.reduced:
		return
	_marker.scale = Vector3.ONE * 1.8
	_pulse = create_tween()
	_pulse.tween_property(_marker, "scale", Vector3.ONE, 0.2).set_ease(Tween.EASE_OUT)
