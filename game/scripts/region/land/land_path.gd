class_name LandPath
extends MeshInstance3D
## The way to where a crew was sent, laid over generated land.

const WIDTH := 0.6
const LIFT := 0.45
## How far a crew may be from what is laid, in metres. Between two steps it is drawn cutting
## corners, by less than the 0.6 metres of a step.
const BESIDE := 0.7
const SHADER := preload("res://scenes/region/land/path.gdshader")

## The way that is laid now, corner by corner, with where the crew was when it was laid.
var _way := PackedVector2Array()


func _init(colour: Color) -> void:
	top_level = true
	var material := ShaderMaterial.new()
	material.shader = SHADER
	material.set_shader_parameter("colour", colour)
	material_override = material


## Shows the way from a place through each of these corners. The whole way is laid once, and
## walking along it only hides what is behind the crew.
func lay(from: Vector3, corners: Array[Vector3]) -> void:
	var ahead := PackedVector2Array([Vector2(from.x, from.z)])
	for corner in corners:
		ahead.append(Vector2(corner.x, corner.z))
	if not _is_on_the_way(ahead):
		_way = ahead
		_lay_whole()
	(material_override as ShaderMaterial).set_shader_parameter("left", _length(ahead))


## Whether this is the last part of what is laid already.
func _is_on_the_way(ahead: PackedVector2Array) -> bool:
	var passed := _way.size() - ahead.size()
	if passed < 0 or ahead.slice(1) != _way.slice(passed + 1):
		return false
	return Geometry2D.get_closest_point_to_segment(ahead[0], _way[passed], _way[passed + 1]).distance_to(ahead[0]) <= BESIDE


func _length(way: PackedVector2Array) -> float:
	var length := 0.0
	for index in way.size() - 1:
		length += way[index].distance_to(way[index + 1])
	return length


func _lay_whole() -> void:
	var end := _way[-1]
	position = Vector3(end.x, 0.0, end.y)
	var land := Ground.land
	var left := _length(_way)
	var points := PackedVector3Array()
	var places := PackedVector2Array()
	for index in _way.size() - 1:
		var from := _way[index]
		var to := _way[index + 1]
		var length := from.distance_to(to)
		if length < 0.01:
			continue
		var side := (to - from).orthogonal() / length * WIDTH / 2.0
		for part in land.bends(from, to):
			var middle := from.lerp(to, part)
			var height := land.height_at(middle.x, middle.y)
			for at: Vector2 in [middle - side, middle + side]:
				points.append(Vector3(at.x, maxf(height, land.height_at(at.x, at.y)) + LIFT, at.y) - position)
				places.append(Vector2(left - length * part, 0.0))
		left -= length
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = points
	arrays[Mesh.ARRAY_TEX_UV] = places
	var strip := ArrayMesh.new()
	strip.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLE_STRIP, arrays)
	mesh = strip
