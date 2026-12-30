class_name AcidFog
extends Node3D
## Acid fog: pale wisps over all the ground outside a shelter or a working shield. It waits
## beyond the map's edge while it is only forecast.
##
## Clear ground has no wisps at all, and a broken line of them runs around it, so the fog reads
## without colour. The wisps are thin and lie under the landing zones, and nothing covers the
## slag or the crews.

const SHADER := preload("res://art/weather/fog.gdshader")
## How far the fog reaches beyond the map's edge, in metres.
const BEYOND := 40.0
## One wisp to each square of this many metres.
const SPACING := 13.0
## Above craters at 0.05 metres and below landing zones at 0.25.
const HEIGHT := 0.17
## How long the fog takes to roll in or away.
const SECONDS := 4.0
## The most clear circles at once. Keep it the same as MOST_CLEAR in the shader.
const MOST_CLEAR := 16

## Half the thickness of a bar, in metres, and how many pieces it is made of.
const THICK := 0.45
const STEPS := 10

## Where every bar lies, drawn or not: over the map, and around the clear circles.
var bars: Array[Transform3D] = []
var edge_bars: Array[Transform3D] = []

var _material := ShaderMaterial.new()
var _edge_material: ShaderMaterial
var _edges := MultiMeshInstance3D.new()
var _circles: Array[Vector3] = []
var _full := 0.0
var _tween: Tween


## `size` is the map's width and depth in metres. On land that is not flat, `height_at` gives its
## height at an x and a z.
func _init(size: Vector2, height_at := Callable()) -> void:
	_full = maxf(size.x, size.y) / 2.0 + 12.0
	_material.shader = SHADER
	_material.set_shader_parameter("fog_colour", Palette.FOG)
	_material.set_shader_parameter("map_edges", Vector4(0.0, 0.0, size.x, size.y))
	_material.set_shader_parameter("reach", -BEYOND)
	_material.set_shader_parameter("drift", 0.0 if Motion.reduced else 1.5)
	if height_at.is_valid():
		_material.set_shader_parameter("heights", _heights(size, height_at))
		_material.set_shader_parameter("on_land", true)
		_material.set_shader_parameter("tile_metres", Ground.TILE_METRES)
	_edge_material = _material.duplicate()
	_edge_material.set_shader_parameter("reach", _full)
	_edge_material.set_shader_parameter("drift", 0.0)

	# The same wisps in every run, so that nothing here can give away what is random in the game.
	var random := RandomNumberGenerator.new()
	random.seed = 1
	var x := -BEYOND
	while x < size.x + BEYOND:
		var z := -BEYOND
		while z < size.y + BEYOND:
			var at := Vector2(x + random.randf() * SPACING, z + random.randf() * SPACING * 0.6)
			bars.append(_place(at, random.randf_range(-0.08, 0.08), random.randf_range(0.8, 1.2)))
			z += SPACING
		x += SPACING
	var wisps := MultiMeshInstance3D.new()
	wisps.multimesh = _many(bars, _bars([[-3.2, 4.6, -1.7], [-5.0, 2.6, 0.0], [-1.6, 5.0, 1.7]]), random)
	wisps.material_override = _material
	add_child(wisps)
	_edges.material_override = _edge_material
	_edges.hide()
	add_child(_edges)
	hide()


## It comes with the next fall: a bank just outside the map.
func forecast() -> void:
	_roll_to(0.0)


## It is here, and hurts everyone outside the clear circles.
func arrive() -> void:
	_roll_to(_full)


func leave() -> void:
	_roll_to(-BEYOND)


## The places without fog. Each is an x, a z and a radius in metres.
func set_clear(circles: Array[Vector3]) -> void:
	if circles == _circles:
		return
	_circles = circles.duplicate()
	var values: Array[Vector4] = []
	for circle in circles.slice(0, MOST_CLEAR):
		values.append(Vector4(circle.x, circle.y, circle.z, 0.0))
	_material.set_shader_parameter("clear_count", values.size())
	values.resize(MOST_CLEAR)
	_material.set_shader_parameter("clear_circles", values)
	_draw_edges()


func _roll_to(reach: float) -> void:
	if _tween:
		_tween.kill()
	show()
	_edges.visible = reach == _full
	var done := func() -> void: visible = reach > -BEYOND
	if Motion.reduced:
		_material.set_shader_parameter("reach", reach)
		done.call()
		return
	_tween = create_tween()
	_tween.tween_property(_material, "shader_parameter/reach", reach, SECONDS)
	_tween.tween_callback(done)


## Wisps that follow the edge of each clear circle.
func _draw_edges() -> void:
	edge_bars.clear()
	for circle in _circles:
		var count := maxi(6, roundi(TAU * circle.z / 9.0))
		for i in count:
			var angle := TAU * i / count
			var at := Vector2(circle.x, circle.y) + Vector2.from_angle(angle) * (circle.z + 1.2)
			if not _circles.any(func(other: Vector3) -> bool:
				return other != circle and at.distance_to(Vector2(other.x, other.y)) < other.z):
				edge_bars.append(_place(at, -angle - PI / 2.0, 1.0))
	_edges.multimesh = _many(edge_bars, _bars([[-3.0, 3.0, 0.0]]))


static func _place(at: Vector2, turn: float, scale_by: float) -> Transform3D:
	return Transform3D(Basis(Vector3.UP, turn).scaled(Vector3.ONE * scale_by), Vector3(at.x, HEIGHT, at.y))


## One pixel for each tile, holding the height of its middle.
static func _heights(size: Vector2, height_at: Callable) -> ImageTexture:
	var tiles := Vector2i((size / Ground.TILE_METRES).round())
	var image := Image.create_empty(tiles.x, tiles.y, false, Image.FORMAT_RF)
	for y in tiles.y:
		for x in tiles.x:
			var height: float = height_at.call((x + 0.5) * Ground.TILE_METRES, (y + 0.5) * Ground.TILE_METRES)
			image.set_pixel(x, y, Color(height, 0.0, 0.0))
	return ImageTexture.create_from_image(image)


static func _many(places: Array[Transform3D], mesh: Mesh, random := RandomNumberGenerator.new()) -> MultiMesh:
	var many := MultiMesh.new()
	many.transform_format = MultiMesh.TRANSFORM_3D
	many.use_custom_data = true
	many.mesh = mesh
	many.instance_count = places.size()
	for i in places.size():
		many.set_instance_transform(i, places[i])
		many.set_instance_custom_data(i, Color(random.randf(), 0.0, 0.0))
	return many


## Flat, wavy bars with round ends, one behind the other, like the usual sign for fog. Each bar
## has a first and a last x, and a z.
static func _bars(bars: Array) -> ArrayMesh:
	var points := PackedVector3Array()
	for bar: Array in bars:
		var last: Array[Vector3] = []
		for step in STEPS + 1:
			# Closer together at the ends, where the bar is round.
			var x := lerpf(bar[0], bar[1], 0.5 - 0.5 * cos(PI * step / STEPS))
			var to_end := minf(x - bar[0], bar[1] - x)
			var half := THICK if to_end >= THICK else sqrt(maxf(0.0, THICK * THICK - (THICK - to_end) ** 2))
			var z: float = bar[2] + 0.35 * sin(x * 0.9)
			var pair: Array[Vector3] = [Vector3(x, 0.0, z - half), Vector3(x, 0.0, z + half)]
			if step > 0:
				points.append_array([last[0], pair[0], pair[1], last[0], pair[1], last[1]])
			last = pair
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = points
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh
