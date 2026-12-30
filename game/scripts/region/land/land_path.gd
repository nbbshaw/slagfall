class_name LandPath
extends MeshInstance3D
## The straight way to where a crew was sent, laid over generated land.

const WIDTH := 0.6
const LIFT := 0.45
const SHADER := preload("res://scenes/region/land/path.gdshader")

var _from := Vector2.INF
var _to := Vector2.INF


func _init(colour: Color) -> void:
	top_level = true
	var material := ShaderMaterial.new()
	material.shader = SHADER
	material.set_shader_parameter("colour", colour)
	material_override = material


## Shows the way from one place to another. The whole way is laid once, and walking along it only
## hides what is behind the crew.
func lay(from: Vector3, to: Vector3) -> void:
	var start := Vector2(from.x, from.z)
	var end := Vector2(to.x, to.z)
	if end != _to or Geometry2D.get_closest_point_to_segment(start, _from, _to).distance_to(start) > 0.1:
		_from = start
		_to = end
		_lay_whole()
	(material_override as ShaderMaterial).set_shader_parameter("left", start.distance_to(end))


func _lay_whole() -> void:
	position = Vector3(_to.x, 0.0, _to.y)
	var land := Ground.land
	var length := _from.distance_to(_to)
	var side := (_to - _from).orthogonal() / length * WIDTH / 2.0
	var points := PackedVector3Array()
	var places := PackedVector2Array()
	for part in land.bends(_from, _to):
		var middle := _from.lerp(_to, part)
		var height := land.height_at(middle.x, middle.y)
		for at: Vector2 in [middle - side, middle + side]:
			points.append(Vector3(at.x, maxf(height, land.height_at(at.x, at.y)) + LIFT, at.y) - position)
			places.append(Vector2(length * (1.0 - part), 0.0))
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = points
	arrays[Mesh.ARRAY_TEX_UV] = places
	var strip := ArrayMesh.new()
	strip.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLE_STRIP, arrays)
	mesh = strip
