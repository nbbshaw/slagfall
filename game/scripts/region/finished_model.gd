class_name FinishedModel
extends Node3D
## Holds one finished model at a time. Each is loaded when it is first drawn, so that none takes
## memory while Looks.models is off.

## The path of the model that is drawn, or empty for none.
var path := ""


func show_model(wanted: String) -> void:
	if wanted == path:
		return
	path = wanted
	for old in get_children():
		remove_child(old)
		old.queue_free()
	if not path.is_empty():
		add_child((load(path) as PackedScene).instantiate())


## How far the model reaches above its own foot, in metres. 0 for none.
func height() -> float:
	var top := 0.0
	for part: MeshInstance3D in find_children("*", "MeshInstance3D", true, false):
		top = maxf(top, (part.transform * part.get_aabb()).end.y)
	return top


## How far its foundation reaches below its own foot, in metres.
func depth() -> float:
	var low := 0.0
	for part: MeshInstance3D in find_children("*", "MeshInstance3D", true, false):
		low = minf(low, (part.transform * part.get_aabb()).position.y)
	return -low
