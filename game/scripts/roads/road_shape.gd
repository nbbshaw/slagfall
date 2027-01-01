class_name RoadShape
extends Node3D
## Roads on the ground, or one that is only planned. A cross lies on every tile that slag has
## cut. The simulation says which tiles have a road. Tiles that touch are drawn joined.

## Along each side of the map.
const TILES := 64
const WIDTH := 3.0
const THICK := 0.3
## Clear of the ground, and below belts and landing zones.
const LIFT := 0.1
## Crews cannot step between tiles that differ more than this in height, in metres.
const CLIFF := 192.0 / Ground.UNITS_PER_METRE

var _joints := MultiMeshInstance3D.new()
var _halves := MultiMeshInstance3D.new()
## Dark dashes along the middle, which tell a road from a belt and from bare ground.
var _lines := MultiMeshInstance3D.new()
var _crosses := MultiMeshInstance3D.new()
var _shown := []


func _init(planned := false) -> void:
	var colour := Palette.LAMP if planned else Palette.HULL
	var joint := CylinderMesh.new()
	joint.top_radius = WIDTH / 2.0
	joint.bottom_radius = WIDTH / 2.0
	joint.height = THICK
	joint.radial_segments = 12
	joint.rings = 1
	_joints.multimesh = _many(joint, colour)
	_halves.multimesh = _many(_box(Vector3(WIDTH, THICK, 1.0)), colour)
	_lines.multimesh = _many(_box(Vector3(0.4, THICK + 0.1, 0.6)), Palette.ASH_DARK)
	_crosses.multimesh = _many(_box(Vector3(3.8, 0.4, 0.8)), Palette.shown(Palette.DANGER))
	for part: MultiMeshInstance3D in [_joints, _halves, _lines, _crosses]:
		part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(part)


## The middle of a tile, in the simulation's units.
static func middle_of(tile: int) -> Vector2i:
	@warning_ignore("integer_division")
	return (Vector2i(tile % TILES, tile / TILES) * 2 + Vector2i.ONE) * Ground.UNITS_PER_TILE / 2


## The number of the tile at a place in the simulation's units.
static func tile_at(at: Vector2i) -> int:
	return floori(float(at.y) / Ground.UNITS_PER_TILE) * TILES + floori(float(at.x) / Ground.UNITS_PER_TILE)


## The tiles of `among` that touch this one, also at a corner.
static func beside(tile: int, among: Dictionary) -> Array[int]:
	var found: Array[int] = []
	for down: int in [-1, 0, 1]:
		for across: int in [-1, 0, 1]:
			var column := tile % TILES + across
			var next := tile + down * TILES + across
			if next != tile and column >= 0 and column < TILES and next in among:
				found.append(next)
	return found


## All the tiles of `cut` that hang together with this one, which is one gap.
static func gap_at(tile: int, cut: Array) -> Array[int]:
	var left := {}
	for other: int in cut:
		left[other] = true
	var gap: Array[int] = []
	if left.erase(tile):
		gap.append(tile)
	var index := 0
	while index < gap.size():
		for next in beside(gap[index], left):
			gap.append(next)
			left.erase(next)
		index += 1
	return gap


func show_tiles(open: Array, cut: Array) -> void:
	var now := [open, cut, Ground.land, Palette.colour_blind_friendly]
	if now == _shown:
		return
	_shown = [open.duplicate(), cut.duplicate(), Ground.land, Palette.colour_blind_friendly]
	(_crosses.multimesh.mesh.surface_get_material(0) as StandardMaterial3D).albedo_color = Palette.shown(Palette.DANGER)
	var laid := {}
	for tile: int in open:
		laid[tile] = true
	var joints: Array[Transform3D] = []
	var halves: Array[Transform3D] = []
	var lines: Array[Transform3D] = []
	for tile: int in open:
		var here := _on_ground(Vector2(middle_of(tile)))
		joints.append(Transform3D(_lying(here, Vector3.BACK), here))
		for next in beside(tile, laid):
			var there := _on_ground(Vector2(middle_of(next)))
			if absf(there.y - here.y) > CLIFF:
				continue
			# Half of the way each, because the ground can bend where two tiles meet.
			var edge := _on_ground((Vector2(middle_of(tile)) + Vector2(middle_of(next))) / 2.0)
			var lying := _lying(here.lerp(edge, 0.5), edge - here)
			halves.append(Transform3D(lying.scaled_local(Vector3(1.0, 1.0, here.distance_to(edge))), here.lerp(edge, 0.5)))
			lines.append(Transform3D(lying, here.lerp(edge, 0.6)))
	var crosses: Array[Transform3D] = []
	for tile: int in cut:
		var here := _on_ground(Vector2(middle_of(tile))) + Vector3.UP * 0.5
		for side: float in [-1.0, 1.0]:
			crosses.append(Transform3D(Basis(Vector3.UP, side * PI / 4.0), here))
	_place(_joints, joints)
	_place(_halves, halves)
	_place(_lines, lines)
	_place(_crosses, crosses)


static func _on_ground(at: Vector2) -> Vector3:
	return Ground.to_world(at.x, at.y) + Vector3.UP * (LIFT + THICK / 2.0)


## Flat on the slope at a place, with its z along `way`.
static func _lying(at: Vector3, way: Vector3) -> Basis:
	var up := Vector3.UP
	if Ground.land != null:
		var land := Ground.land
		up = Vector3(land.height_at(at.x - 1.0, at.z) - land.height_at(at.x + 1.0, at.z), 2.0,
				land.height_at(at.x, at.z - 1.0) - land.height_at(at.x, at.z + 1.0)).normalized()
	return Basis.looking_at(way.normalized(), up, true)


static func _place(drawn: MultiMeshInstance3D, places: Array[Transform3D]) -> void:
	drawn.multimesh.instance_count = places.size()
	for index in places.size():
		drawn.multimesh.set_instance_transform(index, places[index])


static func _box(size: Vector3) -> BoxMesh:
	var box := BoxMesh.new()
	box.size = size
	return box


static func _many(mesh: PrimitiveMesh, colour: Color) -> MultiMesh:
	var many := MultiMesh.new()
	many.transform_format = MultiMesh.TRANSFORM_3D
	var drawn := Shapes.shape(mesh, colour)
	many.mesh = drawn.mesh
	drawn.free()
	return many
