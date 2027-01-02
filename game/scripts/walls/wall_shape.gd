class_name WallShape
extends Node3D
## One side of the ring around the pad: a plain wall as tall as it is strong. While a side is
## being chosen, also a plate where a wall can go, and a mark on the side most slag comes from.
## With Looks.models, the finished models say in three steps how strong it is.

const HEIGHT := 3.5
## The lowest that a wall is drawn, so that a weak one can still be seen.
const LEAST := 0.6
const THICK := 1.4
## Leaves a gap between neighbours.
const LENGTH := 8.6
## Keeps the plate clear of the flat ground, in metres.
const BASE := 0.45
## One that is too low to trap slag, one that has a hole, and one that is whole.
const LOW := "res://art/defences/slag_wall_low.glb"
const CRACKED := "res://art/defences/slag_wall_cracked.glb"
const WHOLE := "res://art/defences/slag_wall.glb"
## How high the models are, in metres.
const LOW_TOP := 1.1
const MODEL_TOP := 3.2
## A higher wall looks whole from this share of its full health.
const WHOLE_FROM := 0.5

var label := MapLabel.new("", HEIGHT + 1.5)

var _wall: MeshInstance3D
var _model := FinishedModel.new()
var _plate: MeshInstance3D
var _chosen: MeshInstance3D
var _pointer := Node3D.new()


func _init(side: Dictionary, pad: Dictionary) -> void:
	position = Ground.to_world(side.x, side.y)
	_wall = _box(Vector3(THICK, 1.0, LENGTH), Palette.HULL, true)
	_plate = _box(Vector3(THICK + 0.8, 0.2, LENGTH), Color(Palette.HULL_LIGHT, 0.45))
	_chosen = _box(Vector3(THICK + 1.8, 0.3, LENGTH + 0.6), Palette.LAMP)
	_plate.position.y = BASE
	_chosen.position.y = BASE
	# A bar along the outside with three blocks behind it, like slag that heaps up there. Without
	# an arrow head, because the way of a wave is a row of arrow heads.
	_mark(Vector3(0.9, 0.3, LENGTH), 3.0)
	for along: float in [-1.0, 0.0, 1.0]:
		_mark(Vector3(1.7, 0.9, 1.7), 5.4, along * LENGTH * 0.36)
	var turned := Node3D.new()
	# Its own x is the way out from the pad.
	turned.rotation.y = -Vector2(side.x - pad.x, side.y - pad.y).angle()
	# The model's own z is the way out.
	_model.rotation.y = PI / 2.0
	for part: Node3D in [_wall, _model, _plate, _chosen, _pointer]:
		turned.add_child(part)
	add_child(turned)
	add_child(label)


func show_wall(side: Dictionary, walls: Dictionary, choosing: bool, chosen: bool) -> void:
	_wall.visible = side.health > 0 and not Looks.models
	if Looks.models:
		_model.show_model(_model_for(side.health, walls))
	var height := top(side.health, walls)
	_wall.scale.y = height
	_wall.position.y = height / 2.0
	_plate.visible = choosing and not chosen
	_chosen.visible = chosen
	_pointer.visible = walls.leans_to == side.side
	# Many sides lie close together on a phone, and only a trap is worth covering others for.
	label.gives_way = side.traps_with == null
	label.text = _words(side, walls, choosing)


## How high the top of a wall is above the ground, for what stands on it.
static func top(health: int, walls: Dictionary) -> float:
	if Looks.models:
		return LOW_TOP if health <= walls.most_without_trap else MODEL_TOP
	return maxf(HEIGHT * health / walls.max_health, LEAST)


## What stands on the ground and throws a shadow, if anything does.
func solid() -> Node3D:
	return _model if Looks.models else _wall


## Which finished model is drawn. Empty for none.
func look() -> String:
	return _model.path


func _model_for(health: int, walls: Dictionary) -> String:
	if health <= 0:
		return ""
	if health <= walls.most_without_trap:
		return LOW
	return WHOLE if health >= walls.max_health * WHOLE_FROM else CRACKED


## A trap shows at all times, and the rest only while a side is being chosen.
func _words(side: Dictionary, walls: Dictionary, choosing: bool) -> String:
	var lines: Array[String] = []
	if choosing and side.health > 0:
		lines.append("%d/%d" % [side.health, walls.max_health])
	if side.traps_with != null:
		lines.append(tr("walls.map.traps"))
	if choosing and side.slag != null:
		lines.append(tr("walls.map.slag"))
	return "\n".join(lines)


func _box(size: Vector3, colour: Color, lit := false) -> MeshInstance3D:
	var box := BoxMesh.new()
	box.size = size
	return Shapes.shape(box, colour, lit)


## A part of the mark for the side that most slag comes from, this far out from the wall.
func _mark(size: Vector3, out: float, along := 0.0) -> void:
	var edge := _box(Vector3(size.x + 0.6, 0.1, size.z + 0.6), Palette.ASH_DARK)
	edge.position = Vector3(out, BASE, along)
	var part := _box(size, Palette.LAMP)
	part.position = Vector3(out, BASE + size.y / 2.0, along)
	_pointer.add_child(edge)
	_pointer.add_child(part)
