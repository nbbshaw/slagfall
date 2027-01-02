class_name BeltShape
extends Node3D
## A belt on the ground, or one that is only planned, with goods that show which way it runs.
## A cross lies wherever slag has cut it. The simulation says where it goes.

const WIDTH := 1.8
const HEIGHT := 0.5
## Between two goods on the belt, in metres.
const GOODS_APART := 8.0
const GOODS_SPEED := 4.0

var label := MapLabel.new("", 3.0)
## Where its middle is, along the way it runs.
var middle := Vector3.ZERO

var _strip := MultiMeshInstance3D.new()
var _edge := MultiMeshInstance3D.new()
var _goods := MultiMeshInstance3D.new()
var _crosses := Node3D.new()
## Every tile it crosses, in order, and which way it runs there.
var _tiles: Array[Vector3] = []
var _turns: Array[float] = []
var _route := []
var _cuts := []
var _moved := -1.0


func _init(planned := false) -> void:
	_strip.multimesh = _many(Vector3(Ground.TILE_METRES + 0.1, HEIGHT, WIDTH), Palette.LAMP if planned else Palette.HULL)
	_edge.multimesh = _many(Vector3(Ground.TILE_METRES + 1.2, 0.2, WIDTH + 1.4), Palette.LAMP)
	_goods.multimesh = _many(Vector3(1.4, 0.9, 1.0), Palette.ASH_DARK)
	_edge.hide()
	for part: Node3D in [_strip, _edge, _goods, _crosses, label]:
		add_child(part)


func show_route(route: Array) -> void:
	if route == _route:
		return
	_route = route.duplicate(true)
	_tiles.clear()
	_turns.clear()
	for index in range(1, route.size()):
		var from := Vector2(route[index - 1].x, route[index - 1].y)
		var to := Vector2(route[index].x, route[index].y)
		var count := roundi(from.distance_to(to) / Ground.UNITS_PER_TILE)
		for tile in count + (1 if index == route.size() - 1 else 0):
			var at := from.lerp(to, float(tile) / count) if count > 0 else from
			_tiles.append(Ground.to_world(at.x, at.y))
			_turns.append(-(to - from).angle())
	for drawn: MultiMeshInstance3D in [_strip, _edge]:
		drawn.multimesh.instance_count = _tiles.size()
		for index in _tiles.size():
			drawn.multimesh.set_instance_transform(index, _at_tile(index, HEIGHT / 2.0))
	middle = _tiles[_tiles.size() / 2] if not _tiles.is_empty() else Vector3.ZERO
	label.position = middle + Vector3.UP * 3.0
	_goods.multimesh.instance_count = ceili(_length() / GOODS_APART)
	_moved = -1.0
	move_goods(0.0)


func show_cuts(cuts: Array) -> void:
	if cuts == _cuts:
		return
	_cuts = cuts.duplicate(true)
	for cross in _crosses.get_children():
		cross.queue_free()
	for cut: Dictionary in cuts:
		for side: float in [-1.0, 1.0]:
			var bar := BoxMesh.new()
			bar.size = Vector3(5.0, 0.4, 0.9)
			var drawn := Shapes.shape(bar, Palette.shown(Palette.DANGER))
			drawn.position = Ground.to_world(cut.x, cut.y) + Vector3.UP * (HEIGHT + 0.6)
			drawn.rotation.y = side * PI / 4.0
			_crosses.add_child(drawn)


## One that is ordered but not there yet looks like a plan. The old way of one that is being moved is
## dark and empty.
func show_waiting(waits: bool, is_old_way := false) -> void:
	_strip.multimesh.mesh.material.albedo_color = Palette.ASH_DARK if is_old_way else Palette.LAMP if waits else Palette.HULL
	_goods.visible = not waits and not is_old_way


func choose(chosen: bool) -> void:
	_edge.visible = chosen


## Moves the goods along, by seconds of the run. They are only for show.
func move_goods(seconds: float) -> void:
	var moved := fmod(seconds * GOODS_SPEED, GOODS_APART)
	if moved == _moved or _tiles.is_empty():
		return
	_moved = moved
	for index in _goods.multimesh.instance_count:
		var along := minf(index * GOODS_APART + moved, _length())
		var tile := mini(int(along / Ground.TILE_METRES), _tiles.size() - 1)
		var next := mini(tile + 1, _tiles.size() - 1)
		var at := _at_tile(tile, HEIGHT + 0.45)
		at.origin = at.origin.lerp(_tiles[next] + Vector3.UP * (HEIGHT + 0.45), along / Ground.TILE_METRES - tile)
		_goods.multimesh.set_instance_transform(index, at)


## How far a place on the screen is from the belt as it is drawn, in layout units.
func distance_on_screen(place: Vector2, camera: Camera3D) -> float:
	var least := INF
	for tile in _tiles:
		least = minf(least, camera.unproject_position(tile).distance_to(place))
	return least


func _length() -> float:
	return maxf(_tiles.size() - 1, 0) * Ground.TILE_METRES


func _at_tile(index: int, height: float) -> Transform3D:
	return Transform3D(Basis(Vector3.UP, _turns[index]), _tiles[index] + Vector3.UP * height)


func _many(size: Vector3, colour: Color) -> MultiMesh:
	var box := BoxMesh.new()
	box.size = size
	var many := MultiMesh.new()
	many.transform_format = MultiMesh.TRANSFORM_3D
	var drawn := Shapes.shape(box, colour)
	many.mesh = drawn.mesh
	drawn.free()
	return many
