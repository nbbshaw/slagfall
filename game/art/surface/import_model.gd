@tool
extends EditorScenePostImport
## Gives a model from Blender the material that all of them share. Named in the model's .import file.

const MATERIAL := "res://art/surface/model.tres"


func _post_import(scene: Node) -> Object:
	for part: Node in scene.find_children("*", "MeshInstance3D", true, false) + [scene]:
		if part is MeshInstance3D:
			for surface in part.mesh.get_surface_count():
				part.mesh.surface_set_material(surface, load(MATERIAL))
	return scene
