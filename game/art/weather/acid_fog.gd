class_name AcidFog
extends GroundWeather
## Acid fog: pale wisps over all the ground outside a shelter or a working shield. Clear ground
## has no wisps at all, and a broken line of them runs around it.

## The most clear circles at once. Keep it the same as in the shader.
const MOST_CLEAR := 16

## Half the thickness of a bar, in metres, and how many pieces it is made of.
const THICK := 0.45
const STEPS := 10

## Where the bars around the clear circles lie.
var edge_bars: Array[Transform3D] = []

var _edge_material: ShaderMaterial
var _edges := MultiMeshInstance3D.new()
var _circles: Array[Vector3] = []


func _init(size: Vector2, height_at := Callable()) -> void:
	super(_bars([[-3.2, 4.6, -1.7], [-5.0, 2.6, 0.0], [-1.6, 5.0, 1.7]]), Palette.FOG, size, height_at, 0.0, 0.08)
	_edge_material = _material.duplicate()
	_edge_material.set_shader_parameter("reach", _full)
	if not Motion.reduced:
		_material.set_shader_parameter("drift", 1.5)
	_edges.material_override = _edge_material
	_edges.hide()
	add_child(_edges)


## The places without fog. Each is an x, a z and a radius in metres.
func set_clear(circles: Array[Vector3]) -> void:
	if circles == _circles:
		return
	_circles = circles.duplicate()
	_set_circles("clear", circles, MOST_CLEAR)
	_draw_edges()


func _roll_to(reach: float) -> void:
	super(reach)
	_edges.visible = reach == _full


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
	return _mesh(points)
