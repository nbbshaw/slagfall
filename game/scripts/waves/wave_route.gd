class_name WaveRoute
extends MultiMeshInstance3D
## The way that a wave walks, as a row of chevrons that point towards the pad. They have a dark
## edge and never move, so that nobody takes them for a landing zone.

## Between the middles of two chevrons, in metres.
const APART := 7.0
const HALF_WIDTH := 1.7
## Below landing zones, which matter more.
const LIFT := 0.2

## How large the wave is, at the place where it comes from.
var label := MapLabel.new("", 3.0)

## Where each chevron lies.
var places: Array[Transform3D] = []

var _drawn := []


func _init() -> void:
	multimesh = MultiMesh.new()
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	label.hides_others = true
	add_child(label)


## `route` is in the simulation's units, as in the snapshot. Stops at the edge of the pad.
func lay(route: Array, pad_radius: int, words: String) -> void:
	label.text = words
	var now := [route, Palette.colour_blind_friendly, Ground.land]
	if now == _drawn:
		return
	_drawn = now
	multimesh.mesh = _chevron(Palette.shown(Palette.MACHINE))
	places.clear()
	var length := length_of(route) - pad_radius
	var step := APART * Ground.UNITS_PER_METRE
	var way := step / 2.0
	while way < length:
		places.append(place_on_way(at(route, way), at(route, way + 1.0)))
		way += step
	multimesh.instance_count = places.size()
	for index in places.size():
		multimesh.set_instance_transform(index, places[index])
	var start := at(route, 0.0)
	label.position = Ground.to_world(start.x, start.y) + Vector3.UP * 3.0


static func length_of(route: Array) -> float:
	var length := 0.0
	for index in route.size() - 1:
		length += _point(route[index]).distance_to(_point(route[index + 1]))
	return length


## How near a route comes to a place before it ends at the edge of the pad.
static func distance_to(route: Array, place: Vector2, pad_radius: int) -> float:
	var left := length_of(route) - pad_radius
	var least := INF
	for index in route.size() - 1:
		var from := _point(route[index])
		var to := _point(route[index + 1])
		var length := from.distance_to(to)
		if left <= 0.0:
			break
		if length > left:
			to = from.lerp(to, left / length)
		left -= length
		least = minf(least, place.distance_to(Geometry2D.get_closest_point_to_segment(place, from, to)))
	return least


## The place this far along a route, in the simulation's units.
static func at(route: Array, way: float) -> Vector2:
	for index in route.size() - 1:
		var from := _point(route[index])
		var to := _point(route[index + 1])
		var length := from.distance_to(to)
		if way < length:
			return from.lerp(to, way / length)
		way -= length
	return _point(route[-1])


## How far along a route something is that walks on it.
static func way_to(route: Array, place: Vector2) -> float:
	var best := INF
	var found := 0.0
	var passed := 0.0
	for index in route.size() - 1:
		var from := _point(route[index])
		var to := _point(route[index + 1])
		var near := Geometry2D.get_closest_point_to_segment(place, from, to)
		if near.distance_to(place) < best:
			best = near.distance_to(place)
			found = passed + from.distance_to(near)
		passed += from.distance_to(to)
	return found


## Where to send a crew that is to fight an enemy: the first place on its way that the crew is
## no further from than the enemy is, or the edge of the pad if there is none.
static func ahead_of(route: Array, enemy: Vector2, crew: Vector2, pad_radius: int) -> Vector2:
	var from := way_to(route, enemy)
	var last := maxf(length_of(route) - pad_radius, from)
	var way := from
	while way < last:
		var place := at(route, way)
		if crew.distance_to(place) <= way - from:
			return place
		way += Ground.UNITS_PER_TILE / 2.0
	return at(route, last)


static func _point(corner: Dictionary) -> Vector2:
	return Vector2(corner.x, corner.y)


## Lies on the ground there, and points the way the wave walks.
static func place_on_way(here: Vector2, next: Vector2) -> Transform3D:
	var middle := Ground.to_world(here.x, here.y)
	var forward := Vector3(next.x - here.x, 0.0, next.y - here.y).normalized()
	var up := Vector3.UP
	if Ground.land != null:
		var side := forward.cross(Vector3.UP) * HALF_WIDTH
		var ahead := _on_land(middle + forward * HALF_WIDTH) - _on_land(middle - forward * HALF_WIDTH)
		up = (_on_land(middle + side) - _on_land(middle - side)).cross(ahead).normalized()
	return Transform3D(Basis.looking_at(forward, up, true), middle + up * LIFT)


static func _on_land(point: Vector3) -> Vector3:
	return Vector3(point.x, Ground.land.height_at(point.x, point.z), point.z)


## One coloured strip between two dark ones, bent in the middle. Points to +Z.
static func _chevron(colour: Color) -> ArrayMesh:
	var made := SurfaceTool.new()
	made.begin(Mesh.PRIMITIVE_TRIANGLES)
	var dark := Palette.ASH_DARK
	for strip: Array in [[-0.9, -0.5, dark], [-0.5, 0.7, colour], [0.7, 1.1, dark]]:
		made.set_color(strip[2])
		for side: float in [-1.0, 1.0]:
			var outer := Vector3(side * HALF_WIDTH, 0.0, -HALF_WIDTH * 0.8)
			var back: Vector3 = Vector3.BACK * strip[0]
			var front: Vector3 = Vector3.BACK * strip[1]
			for corner: Vector3 in [back, front, outer + back, front, outer + front, outer + back]:
				made.add_vertex(corner)
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.vertex_color_use_as_albedo = true
	material.vertex_color_is_srgb = true
	material.cull_mode = BaseMaterial3D.CULL_DISABLED
	made.set_material(material)
	return made.commit()
