class_name MemorialShape
extends Node3D
## A plain upright stone on a base, for those who died in one fall. Only the base until it is
## built.

const HEIGHT := 5.0
## Keeps the base clear of the flat ground and of landing zones, in metres.
const BASE := 0.45
## Leaves a gap between neighbours, in metres.
const EDGE := 0.3

var label := MapLabel.new("", HEIGHT + 2.0)
## What throws a shadow.
var solid := Node3D.new()
## From its middle, in metres.
var reach := 0.0

var _stone: MeshInstance3D
var _cross := Node3D.new()


## `tiles` is how long each side is.
func _init(tiles: int, planned := false) -> void:
	var side := tiles * Ground.TILE_METRES - 2.0 * EDGE
	reach = side / 2.0
	var base := BoxMesh.new()
	base.size = Vector3(side, BASE, side)
	var stone := BoxMesh.new()
	stone.size = Vector3(side * 0.45, HEIGHT, side * 0.16)
	var ground := Shapes.shape(base, Palette.LAMP if planned else Palette.HULL_DARK, not planned)
	ground.position.y = BASE / 2.0
	_stone = Shapes.shape(stone, Color(Palette.HULL_LIGHT, 0.55) if planned else Palette.HULL_LIGHT, not planned)
	_stone.position.y = BASE + HEIGHT / 2.0
	solid.add_child(ground)
	solid.add_child(_stone)
	for turn: float in [-1.0, 1.0]:
		var bar := BoxMesh.new()
		bar.size = Vector3(side * 1.3, 0.3, 0.8)
		var drawn := Shapes.shape(bar, Palette.ASH_DARK)
		drawn.rotation.y = turn * PI / 4.0
		drawn.position.y = BASE + 0.3
		_cross.add_child(drawn)
	_cross.hide()
	for part: Node3D in [solid, _cross, label]:
		add_child(part)


func move_to(place: Dictionary) -> void:
	position = Ground.to_world(place.x, place.y)


func show_built(memorial: Dictionary) -> void:
	_stone.visible = memorial.built
	label.text = "" if memorial.built else tr("loss.map.percent").format({"percent": memorial.built_percent})


## A cross says that it may not stand here.
func show_allowed(allowed: bool) -> void:
	_stone.visible = allowed
	_cross.visible = not allowed
