class_name GroundWeather
extends Node3D
## Weather as flat marks that lie on the ground all over the map. It waits beyond the map's edge
## while it is only forecast. Each kind has marks of its own shape, so that it reads without
## colour. The marks lie under the landing zones, and nothing covers the slag or the crews.

const SHADER := preload("res://art/weather/ground_weather.gdshader")
## How far the marks reach beyond the map's edge, in metres.
const BEYOND := 40.0
## One mark to each square of this many metres, unless a kind says otherwise.
const SPACING := 13.0
## Above craters at 0.05 metres and below landing zones at 0.25.
const HEIGHT := 0.17
## How long the weather takes to roll in or away.
const SECONDS := 4.0
## The most outlines that marks keep off at once. Keep it the same as in the shader.
const MOST_OUTLINES := 16
## The most clear circles at once. Keep it the same as in the shader.
const MOST_CLEAR := 16

## Where every mark lies, drawn or not.
var marks: Array[Transform3D] = []

var _material := ShaderMaterial.new()
var _full := 0.0
var _tween: Tween
var _circles: Array[Vector3] = []


## `size` is the map's width and depth in metres. On land that is not flat, `height_at` gives its
## height at an x and a z. `turn` is where the marks' x points, in radians, give or take `spread`.
func _init(mark: Mesh, colour: Color, size: Vector2, height_at := Callable(), turn := 0.0, spread := PI, spacing := SPACING) -> void:
	_full = maxf(size.x, size.y) / 2.0 + 12.0
	_material.shader = SHADER
	_material.set_shader_parameter("colour", colour)
	_material.set_shader_parameter("map_edges", Vector4(0.0, 0.0, size.x, size.y))
	_material.set_shader_parameter("reach", -BEYOND)
	_material.set_shader_parameter("drift", 0.0)
	if height_at.is_valid():
		_material.set_shader_parameter("heights", _heights(size, height_at))
		_material.set_shader_parameter("on_land", true)
		_material.set_shader_parameter("tile_metres", Ground.TILE_METRES)

	# The same marks in every run, so that nothing here can give away what is random in the game.
	var random := RandomNumberGenerator.new()
	random.seed = 1
	var x := -BEYOND
	while x < size.x + BEYOND:
		var z := -BEYOND
		while z < size.y + BEYOND:
			var at := Vector2(x + random.randf() * spacing, z + random.randf() * spacing * 0.6)
			marks.append(_place(at, turn + random.randf_range(-spread, spread), random.randf_range(0.8, 1.2)))
			z += spacing
		x += spacing
	var drawn := MultiMeshInstance3D.new()
	drawn.multimesh = _many(marks, mark, random)
	drawn.material_override = _material
	add_child(drawn)
	hide()


## It comes with the next fall: a bank just outside the map.
func forecast() -> void:
	_roll_to(0.0)


## It is here.
func arrive() -> void:
	_roll_to(_full)


func leave() -> void:
	_roll_to(-BEYOND)


## Outlines that no mark may lie across, such as those of blasts. Each is an x, a z and a radius
## in metres. In a gale, `ways` says how far and which way each is drawn out.
func keep_off(outlines: Array[Vector3], ways: Array[Vector2] = []) -> void:
	_set_circles("outline", outlines, MOST_OUTLINES)
	var values: Array[Vector4] = []
	for way in ways.slice(0, MOST_OUTLINES):
		values.append(Vector4(way.x, way.y, 0.0, 0.0))
	values.resize(MOST_OUTLINES)
	_material.set_shader_parameter("outline_ways", values)


## Places without marks. Each is an x, a z and a radius in metres. Returns whether they changed.
func set_clear(circles: Array[Vector3]) -> bool:
	if circles == _circles:
		return false
	_circles = circles.duplicate()
	_set_circles("clear", circles, MOST_CLEAR)
	return true


func _set_circles(what: String, circles: Array[Vector3], most: int) -> void:
	var values: Array[Vector4] = []
	for circle in circles.slice(0, most):
		values.append(Vector4(circle.x, circle.y, circle.z, 0.0))
	_material.set_shader_parameter(what + "_count", values.size())
	values.resize(most)
	_material.set_shader_parameter(what + "_circles", values)


func _roll_to(reach: float) -> void:
	if _tween:
		_tween.kill()
	show()
	var done := func() -> void: visible = reach > -BEYOND
	if Motion.reduced:
		_material.set_shader_parameter("reach", reach)
		done.call()
		return
	_tween = create_tween()
	_tween.tween_property(_material, "shader_parameter/reach", reach, SECONDS)
	_tween.tween_callback(done)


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


## A mark made of flat shapes, each a list of corners in metres. A shape must have no dents.
static func _flat(shapes: Array[PackedVector2Array]) -> ArrayMesh:
	var points := PackedVector3Array()
	for shape in shapes:
		for i in range(1, shape.size() - 1):
			for corner: Vector2 in [shape[0], shape[i], shape[i + 1]]:
				points.append(Vector3(corner.x, 0.0, corner.y))
	return _mesh(points)


## A straight stroke from one place to another, for `_flat`.
static func _stroke(from: Vector2, to: Vector2, thick: float) -> PackedVector2Array:
	var side := (to - from).orthogonal().normalized() * thick / 2.0
	return [from + side, to + side, to - side, from - side]


static func _mesh(points: PackedVector3Array) -> ArrayMesh:
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = points
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh
