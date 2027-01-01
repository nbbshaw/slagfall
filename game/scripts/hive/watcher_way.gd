class_name WatcherWay
extends Node3D
## The way that the watcher flies home: two lines along the ground, as far apart as the strip in
## which a crew stops it, with open arrowheads between them. They are neither dashed like a
## landing zone nor filled like the way of a wave. Where no crew can stop it, there is one line.

const APART := 6.0
const LINE := 0.5
const LIFT := 0.3
## How far to draw it while nobody knows where it ends, in metres.
const ONLY_A_DIRECTION := 20.0

## Where each arrowhead lies.
var places: Array[Transform3D] = []

var _lines: Array[MeshInstance3D] = []
var _arrows := MultiMeshInstance3D.new()
var _drawn := []


func _init() -> void:
	var colour := Palette.shown(Palette.MACHINE)
	for side in 2:
		_lines.append(new_line(colour))
		add_child(_lines[side])
	_arrows.multimesh = MultiMesh.new()
	_arrows.multimesh.transform_format = MultiMesh.TRANSFORM_3D
	_arrows.multimesh.mesh = _arrowhead(colour)
	_arrows.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(_arrows)


## `from` and `to` are in the simulation's units, and `near` is how close a crew has to be.
func lay(from: Vector2, to: Vector2, near: float) -> void:
	if _drawn == [from, to, near]:
		return
	_drawn = [from, to, near]
	var length := from.distance_to(to)
	visible = length > 1.0
	if not visible:
		return
	var ahead := (to - from) / length
	for side in 2:
		var aside := ahead.orthogonal() * near * (1.0 if side == 0 else -1.0)
		lay_line(_lines[side], from + aside, to + aside)
	_lines[1].visible = near > 0.0
	# Counted from the end, so that they stay in their places while the watcher flies.
	places.clear()
	var way := length - APART * Ground.UNITS_PER_METRE / 2.0
	while way > 0.0:
		places.append(WaveRoute.place_on_way(from + ahead * way, to + ahead))
		way -= APART * Ground.UNITS_PER_METRE
	_arrows.multimesh.instance_count = places.size()
	for index in places.size():
		_arrows.multimesh.set_instance_transform(index, places[index])


## A thin line for the ground, which bends with generated land.
static func new_line(colour: Color) -> MeshInstance3D:
	if Ground.land != null:
		return LandPath.new(colour)
	var box := BoxMesh.new()
	box.size = Vector3(LINE, 0.05, 1.0)
	return Shapes.shape(box, colour)


## Both places are in the simulation's units.
static func lay_line(line: MeshInstance3D, from: Vector2, to: Vector2) -> void:
	var start := Ground.to_world(roundi(from.x), roundi(from.y))
	var end := Ground.to_world(roundi(to.x), roundi(to.y))
	if line is LandPath:
		var corners: Array[Vector3] = [end]
		(line as LandPath).lay(start, corners)
		return
	line.transform = Transform3D(Basis.looking_at(end - start, Vector3.UP).scaled_local(Vector3(1.0, 1.0, start.distance_to(end))),
			(start + end) / 2.0 + Vector3.UP * LIFT)


## Two thin strokes that meet in a point. Points to +Z.
static func _arrowhead(colour: Color) -> ArrayMesh:
	var made := SurfaceTool.new()
	made.begin(Mesh.PRIMITIVE_TRIANGLES)
	made.set_color(colour)
	for side: float in [-1.0, 1.0]:
		var outer := Vector3(side * 1.5, 0.0, -1.2)
		var tip := Vector3(0.0, 0.0, 0.6)
		var thick := Vector3(0.0, 0.0, LINE * 1.3)
		for corner: Vector3 in [outer, tip, outer + thick, tip, tip + thick, outer + thick]:
			made.add_vertex(corner)
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.vertex_color_use_as_albedo = true
	material.vertex_color_is_srgb = true
	material.cull_mode = BaseMaterial3D.CULL_DISABLED
	made.set_material(material)
	return made.commit()
