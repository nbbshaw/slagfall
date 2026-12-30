extends SceneTree
## Load every script and scene in the project, so that a broken one fails the checks.
## Run: godot --headless --path game --script ../tools/check_scripts.gd


func _initialize() -> void:
	# Wait one frame so that autoloads exist before scripts that use them load.
	await process_frame
	var broken := _check("res://")
	print("Broken scripts or scenes: %d" % broken)
	quit(1 if broken else 0)


func _check(folder: String) -> int:
	var broken := 0
	for name in DirAccess.get_directories_at(folder):
		if not name.begins_with("."):
			broken += _check(folder.path_join(name))
	for name in DirAccess.get_files_at(folder):
		if name.get_extension() not in ["gd", "tscn"]:
			continue
		var path := folder.path_join(name)
		var resource := load(path)
		if resource == null or (resource is Script and not resource.can_instantiate() and not resource.is_abstract()):
			printerr("Cannot load " + path)
			broken += 1
	return broken
