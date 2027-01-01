class_name HivePart
extends Node3D
## A nest of the hive, its pods or its watcher: a plain shape, or the finished model where there
## is one, with a ring on the ground and a few words.

const MODELS := "res://art/hive/%s.glb"

var label := MapLabel.new("", 0.0)
## What it looks like now, such as `first_nest_broken`. Its shadow goes by this name.
var look := ""

## The plain shape, or null while the finished model stands there.
var _shape: MeshInstance3D
## Pods are several of the same model.
var _models: Array[FinishedModel] = []
var _body := Node3D.new()
var _ring: MeshInstance3D


## `ring` is how far the ring is from the middle, in metres. Finished models stand at `places`.
func _init(ring: float, places: Array[Vector3] = [Vector3.ZERO]) -> void:
	_ring = LandMarking.ring(ring - 0.5, ring, Palette.shown(Palette.MACHINE))
	for place in places:
		var model := FinishedModel.new()
		model.position = place
		_models.append(model)
		_body.add_child(model)
	for part: Node3D in [_body, _ring, label]:
		add_child(part)


## `make_mesh` gives the plain shape. `words_at` is how high the words stand.
func show_look(wanted: String, make_mesh: Callable, words_at: float) -> void:
	if wanted == look:
		return
	look = wanted
	label.position.y = words_at
	var path := MODELS % wanted
	var has_model := Looks.models and ResourceLoader.exists(path)
	for model in _models:
		model.show_model(path if has_model else "")
	if _shape != null:
		_body.remove_child(_shape)
		_shape.queue_free()
		_shape = null
	if has_model and Palette.colour_blind_friendly:
		_repaint()
	if not has_model:
		_shape = MeshInstance3D.new()
		_shape.mesh = make_mesh.call()
		_body.add_child(_shape)


## The model's lights have the colour of enemies, which colour-blind friendly colours change.
func _repaint() -> void:
	for part: MeshInstance3D in _body.find_children("*", "MeshInstance3D", true, false):
		part.mesh = Repainted.copy(part.mesh, {Palette.MACHINE: Palette.shown(Palette.MACHINE)})


func show_ring(on: bool) -> void:
	_ring.visible = on


func body() -> Node3D:
	return _body
