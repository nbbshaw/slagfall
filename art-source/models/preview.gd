extends SceneTree
## Photographs models as the region map shows them, on ASH ground in the map's light.
##
##     godot --path game --script ../art-source/models/preview.gd -- <list.json> <folder for pictures>
##
## The list has "models", each with "file" under res://art/ and, if needed, "x", "z", "y",
## "turn" in degrees and "scale", and "views", each with "name", "x", "z", "distance" and,
## if needed, "width" and "height" in pixels, and "pitch", "yaw" and "fov" in degrees.

const SCREEN := "res://scenes/region/region_screen.tscn"


func _initialize() -> void:
	var options := OS.get_cmdline_user_args()
	var list: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(options[0]))
	var stage := SubViewport.new()
	stage.own_world_3d = true
	stage.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	root.add_child(stage)
	_add_light(stage)
	for model: Dictionary in list.models:
		var thing: Node3D = (load("res://art/" + model.file) as PackedScene).instantiate()
		thing.position = Vector3(model.get("x", 0.0), model.get("y", 0.0), model.get("z", 0.0))
		thing.rotation_degrees.y = model.get("turn", 0.0)
		thing.scale = Vector3.ONE * float(model.get("scale", 1.0))
		stage.add_child(thing)
	var camera := Camera3D.new()
	stage.add_child(camera)
	for view: Dictionary in list.views:
		stage.size = Vector2i(view.get("width", 1280), view.get("height", 720))
		var pitch: float = view.get("pitch", rad_to_deg(MapCamera.PITCH))
		var turn := Basis.from_euler(Vector3(deg_to_rad(pitch), deg_to_rad(view.get("yaw", 0.0)), 0.0))
		camera.transform = Transform3D(turn, Vector3(view.x, 0.0, view.z) + turn.z * float(view.distance))
		camera.fov = view.get("fov", 75.0)
		# New things are drawn without the sun for the first few frames.
		for frame in 16 if view == list.views[0] else 4:
			await process_frame
		stage.get_texture().get_image().save_png(options[1].path_join(view.name + ".png"))
	quit()


## Copies the sun and the sky of the region screen, so that a change there shows here too.
func _add_light(stage: SubViewport) -> void:
	var screen := (load(SCREEN) as PackedScene).instantiate()
	for part: String in ["Sun", "Environment"]:
		stage.add_child(screen.get_node(part).duplicate())
	screen.free()
	var ground := MeshInstance3D.new()
	var plane := PlaneMesh.new()
	plane.size = Vector2(2000, 2000)
	var paint := StandardMaterial3D.new()
	paint.albedo_color = Palette.ASH
	paint.roughness = 1.0
	plane.material = paint
	ground.mesh = plane
	stage.add_child(ground)
