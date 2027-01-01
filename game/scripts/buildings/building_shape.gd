class_name BuildingShape
extends Node3D
## A plain block on the tiles of a building, or of one that is only planned. Its shape says how
## it is: low until it is finished, flat and leaning once it is broken. With Looks.models, a
## kind that has a finished model shows that instead, once it is finished.

const HEIGHT := 3.5
const LOW := 0.8
## Leaves a gap between neighbours.
const EDGE := 0.3
## Keeps it clear of the flat ground and of landing zones, in metres.
const BASE := 0.45
## The finished model of each kind. The broken one has the same name and `_broken`.
const MODELS: Dictionary[String, String] = {
	"power_generator": "res://art/buildings/generator",
	"sulphur_drill": "res://art/buildings/drill",
	"powder_workshop": "res://art/buildings/workshop_powder",
}

## The finished model of a building with each upgrade. A broken one looks the same with any.
const UPGRADED: Dictionary[String, String] = {
	"tuned_drill": "res://art/buildings/drill_faster.glb",
	"rapid_drill": "res://art/buildings/drill_fastest.glb",
	"armored_drill": "res://art/buildings/drill_armoured.glb",
	"tuned_mill": "res://art/buildings/workshop_powder_faster.glb",
	"twin_mill": "res://art/buildings/workshop_powder_double.glb",
	"sparing_mill": "res://art/buildings/workshop_powder_sparing.glb",
}

## How much of the width of its tiles a footing under a finished model takes. Narrower than the
## foundation of any model, so that it stays hidden where the model reaches the ground.
const FOOTING := 0.82

## How far it reaches from its middle, in metres.
var reach := 0.0
var ring: MeshInstance3D
var label := MapLabel.new("", HEIGHT + 2.0)
## How high it reaches above the ground now, in metres.
var height := HEIGHT

var _model := FinishedModel.new()
var _size := Vector2.ZERO
## How far the land falls away under it, in metres.
var _drop := 0.0
var _block: MeshInstance3D
var _base: MeshInstance3D
## Only a planned one has it.
var _cross: Node3D


## Takes a building from the snapshot, or the answer to `building_spot`.
func _init(building: Dictionary, planned := false) -> void:
	_size = Vector2(building.width, building.depth) * Ground.TILE_METRES
	reach = maxf(_size.x, _size.y) / 2.0
	ring = LandMarking.ring(_size.length() / 2.0 + 0.4, _size.length() / 2.0 + 1.2, Palette.LAMP)
	ring.position.y = BASE
	ring.hide()
	_base = Shapes.shape(_box(BASE, 0.0), Palette.LAMP if planned else Palette.HULL_DARK, not planned)
	_block = Shapes.shape(_box(1.0, EDGE), Color(Palette.HULL_LIGHT, 0.55) if planned else Palette.HULL, not planned)
	for part: Node3D in [_base, _block, _model, ring, label]:
		add_child(part)
	if planned:
		_add_cross()
	move_to(building)


## Stands on the highest ground under it, on a base that fills the gap where the land falls away.
func move_to(building: Dictionary) -> void:
	var middle := Ground.to_world(building.x, building.y)
	var high := middle.y
	var low := middle.y
	if Ground.land != null:
		for across: float in [-0.5, 0.0, 0.5]:
			for down: float in [-0.5, 0.0, 0.5]:
				var height := Ground.land.height_at(middle.x + across * _size.x, middle.z + down * _size.y)
				high = maxf(high, height)
				low = minf(low, height)
	position = Vector3(middle.x, high, middle.z)
	_drop = high - low
	var deep := _drop + BASE
	_base.scale.y = deep / BASE
	_base.position.y = BASE - deep / 2.0
	_stand(HEIGHT)


func update(building: Dictionary, step: int, steps_per_second: int, upgrade := "") -> void:
	var steps_left: int = building.ready_at_step - step
	_block.rotation.z = 0.0
	if building.health == 0:
		_stand(LOW)
		# Leans, so that nobody needs the colour or the word to tell.
		_block.rotation.z = 0.12
		label.text = tr("screen.map.broken")
	elif steps_left > 0:
		_stand(LOW)
		label.text = tr("screen.map.ready_in").format({"seconds": ceili(float(steps_left) / steps_per_second)})
	else:
		_stand(HEIGHT)
		# One that is whole needs no words, or a base full of buildings could not be read.
		label.text = "" if building.health >= building.max_health else "%d/%d" % [building.health, building.max_health]
	var material: StandardMaterial3D = (_block.mesh as BoxMesh).material
	material.albedo_color = Palette.OLD_RUST if building.health == 0 else Palette.HULL
	if Looks.models:
		if building.health > 0:
			material.albedo_color = Palette.HULL_DARK
		# Until it is finished, the plain block is its foundation.
		_show_model("" if steps_left > 0 and building.health > 0 else _model_for(building, upgrade))


## What stands on the ground and throws a shadow, by a name that changes with the model.
func solids() -> Dictionary[String, Node3D]:
	return {_model.path: _block if _model.path.is_empty() else _model}


## The finished model of a building as it is now, or empty for a plain block.
func _model_for(building: Dictionary, upgrade: String) -> String:
	if upgrade in UPGRADED and building.health > 0:
		return UPGRADED[upgrade]
	if building.kind not in MODELS:
		return ""
	return MODELS[building.kind] + ("_broken.glb" if building.health == 0 else ".glb")


## Marks the one that is chosen.
func show_ring(on: bool) -> void:
	ring.visible = on


## Whether a planned building may stand here. A cross over the tiles says that it may not.
func show_allowed(allowed: bool) -> void:
	_block.visible = allowed
	_cross.visible = not allowed


func _stand(tall: float) -> void:
	height = tall
	_block.scale.y = tall
	_block.position.y = BASE + tall / 2.0


## A finished model has a foundation of its own. On very steep ground a footing carries it on down.
func _show_model(path: String) -> void:
	if path != _model.path:
		_model.show_model(path)
		if not path.is_empty() and _drop > _model.depth():
			_model.add_child(_footing(_model.depth()))
	var has_model := not _model.path.is_empty()
	_base.visible = not has_model
	_block.visible = not has_model
	if has_model:
		height = _model.height()
	label.position.y = height + 2.0


## Goes from just inside the foundation to just below the lowest ground.
func _footing(from: float) -> MeshInstance3D:
	var column := CylinderMesh.new()
	column.top_radius = FOOTING / 2.0
	column.bottom_radius = FOOTING / 2.0
	column.height = _drop - from + 2.0 * BASE
	column.radial_segments = 8
	column.rings = 1
	var drawn := Shapes.shape(column, Palette.ASH, true)
	drawn.scale = Vector3(_size.x, 1.0, _size.y)
	drawn.position.y = column.height / 2.0 - _drop - BASE
	return drawn


func _box(height: float, gap: float) -> BoxMesh:
	var box := BoxMesh.new()
	box.size = Vector3(_size.x - 2.0 * gap, height, _size.y - 2.0 * gap)
	return box


func _add_cross() -> void:
	_cross = Node3D.new()
	for side: float in [-1.0, 1.0]:
		var bar := BoxMesh.new()
		bar.size = Vector3(_size.length() * 0.9, 0.3, 0.8)
		var drawn := Shapes.shape(bar, Palette.ASH_DARK)
		drawn.rotation.y = side * atan2(_size.y, _size.x)
		drawn.position.y = BASE + 0.3
		_cross.add_child(drawn)
	add_child(_cross)
	_cross.hide()
