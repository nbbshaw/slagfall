class_name Ground
extends MeshInstance3D
## The map's ground with a tile grid, and a marker on the chosen tile. Flat, unless a run gives
## it generated land.

const TILE_METRES := 4.0
## The simulation counts positions in whole units, this many to a tile.
const UNITS_PER_TILE := 256
const UNITS_PER_METRE := UNITS_PER_TILE / TILE_METRES
const MARKER_HEIGHT := 0.35

## The generated land of this run, or null while the map is flat.
static var land: RegionLand

@onready var _marker: MeshInstance3D = $Marker
@onready var _flat_marker := _marker
@onready var _plane: PlaneMesh = mesh

var _pulse: Tween


## Turns a simulation position into a place on the ground. Its y is the world's z.
static func to_world(x: float, y: float) -> Vector3:
	var at := Vector3(x, 0.0, y) / UNITS_PER_METRE
	if land != null:
		at.y = land.height_at(at.x, at.z)
	return at


static func to_units(point: Vector3) -> Vector2i:
	return Vector2i(floori(point.x * UNITS_PER_METRE), floori(point.z * UNITS_PER_METRE))


static func tile_at(point: Vector3) -> Vector2i:
	return Vector2i(floori(point.x / TILE_METRES), floori(point.z / TILE_METRES))


func _ready() -> void:
	var material := _plane.material as ShaderMaterial
	material.set_shader_parameter("ground_colour", Palette.ASH)
	material.set_shader_parameter("line_colour", Palette.ASH_LIGHT)
	material.set_shader_parameter("tile_metres", TILE_METRES)


func _exit_tree() -> void:
	land = null


## Sets the map's width and depth, given in the simulation's units, and makes it flat.
func resize(map_size: int) -> void:
	var metres := map_size / UNITS_PER_METRE
	_plane.size = Vector2(metres, metres)
	position = Vector3(metres, 0.0, metres) / 2.0
	if land != null:
		land = null
		mesh = _plane
		material_override = null
		_use_marker(_flat_marker)


## Draws generated land in place of the flat map. Comes after `resize`.
func show_land(new_land: RegionLand) -> void:
	land = new_land
	mesh = land.mesh
	material_override = LandMaterial.new(land.ground, land.tiles_per_side, land.fall_risk)
	position = Vector3.ZERO
	var ring: TorusMesh = _flat_marker.mesh
	_use_marker(LandMarking.ring(ring.inner_radius, ring.outer_radius, Palette.HULL_LIGHT))


func size_in_metres() -> Vector2:
	return _plane.size


func has_point(point: Vector3) -> bool:
	return Rect2(Vector2.ZERO, size_in_metres()).has_point(Vector2(point.x, point.z))


func unmark() -> void:
	_marker.hide()


func mark(tile: Vector2i) -> void:
	var middle := (Vector2(tile) + Vector2(0.5, 0.5)) * UNITS_PER_TILE
	_marker.position = to_world(middle.x, middle.y) - position + Vector3.UP * MARKER_HEIGHT
	_marker.visible = true
	if _pulse:
		_pulse.kill()
		_marker.scale = Vector3.ONE
	if Motion.reduced:
		return
	_marker.scale = Vector3.ONE * 1.8
	_pulse = create_tween()
	_pulse.tween_property(_marker, "scale", Vector3.ONE, 0.2).set_ease(Tween.EASE_OUT)


func _use_marker(marker: MeshInstance3D) -> void:
	_marker.hide()
	if _marker != _flat_marker:
		_marker.queue_free()
	_marker = marker
	if marker.get_parent() == null:
		marker.hide()
		add_child(marker)
