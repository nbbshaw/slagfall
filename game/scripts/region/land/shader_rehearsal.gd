class_name ShaderRehearsal
extends SubViewport
## Lets the graphics driver prepare the map's shaders while the menu shows. A phone takes about a
## second for each, and the game freezes for that long if something with a new shader comes into
## view. If it is hidden, Godot prepares it in the background. Add later shaders to `_ready`.
##
## Main adds this. It frees itself once a map has been drawn, and the prepared shaders stay.

const FRAMES_IN_USE := 10

var _frames := 0


func _ready() -> void:
	# Godot looks at hidden things only when it draws a 3D world. The menu has none, so this
	# draws an empty one, once.
	size = Vector2i(2, 2)
	own_world_3d = true
	msaa_3d = get_tree().root.msaa_3d
	render_target_update_mode = UPDATE_ONCE
	add_child(Camera3D.new())

	var land := []
	land.resize(Mesh.ARRAY_MAX)
	land[Mesh.ARRAY_VERTEX] = PackedVector3Array([Vector3.ZERO, Vector3.ZERO, Vector3.ZERO])
	land[Mesh.ARRAY_NORMAL] = PackedVector3Array([Vector3.UP, Vector3.UP, Vector3.UP])
	land[Mesh.ARRAY_INDEX] = PackedInt32Array([0, 1, 2])
	_rehearse(land, LandMaterial.new(PackedByteArray([0]), 1))


func _process(_seconds: float) -> void:
	if get_tree().root.get_camera_3d() == null:
		return
	_frames += 1
	if _frames > FRAMES_IN_USE:
		queue_free()


## `arrays` must hold the same things as the real mesh, or the real one needs other preparations.
func _rehearse(arrays: Array, material: Material) -> void:
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	var part := MeshInstance3D.new()
	part.mesh = mesh
	part.material_override = material
	part.hide()
	add_child(part)
