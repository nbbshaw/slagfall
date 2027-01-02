extends "screen_test.gd"
## A shader that is not prepared before it comes into view freezes a phone for most of a second.


func test_menu_prepares_them() -> void:
	Main.with_menu = true
	var other: Main = load("res://scenes/main.tscn").instantiate()
	tree.root.add_child(other)
	_check(other.get_children().any(func(part: Node) -> bool: return part is ShaderRehearsal), "the menu's wait is used to prepare the map")
	other.queue_free()
	Main.with_menu = false


func test_plain_look() -> void:
	Looks.land = false
	Looks.models = false
	await _check_look("plain look")


func test_new_look() -> void:
	Looks.land = true
	Looks.models = true
	await _check_look("new look")


## Everything that a run shows at its start, and in a warning, must have been prepared.
func _check_look(look: String) -> void:
	await close_game()
	var rehearsal := ShaderRehearsal.new()
	tree.root.add_child(rehearsal)
	var frames := 0
	while not rehearsal._waiting.is_empty() and frames < 200:
		await tree.process_frame
		frames += 1
	_check(frames > ShaderRehearsal.FRAMES_BETWEEN, "%s: one thing at a time, so that the menu keeps moving" % look)
	var prepared := {}
	for part: GeometryInstance3D in rehearsal.find_children("*", "GeometryInstance3D", true, false):
		_check(not part.visible, "%s: nothing prepared is drawn, or the game would wait for it" % look)
		for kind in _kinds(part):
			prepared[kind] = true
	if Looks.models:
		_check_models("res://art", prepared)

	await open_game()
	var sim := _new_paused_run()
	# What is still switched off must be prepared too, or it would freeze phones once it is on.
	sim.state["scouting"] = {"seen_tiles": 2048, "seen_percent": 34, "goal_percent": 60, "fall_slag": 14, "hidden_zones": 0, "view_number": 7}
	var wave := {"fall": 1, "last_stand": false, "timing": "in_calm", "kind": "marcher", "count": 2, "to_come": 1, "left": 2,
			"route": [{"x": 128, "y": 8192}, {"x": 8192, "y": 8192}]}
	sim.state["waves"] = {"coming": null, "here": wave, "if_called": null, "phase_waits_until_step": null, "reach": 384,
			"enemies": [{"id": 1, "kind": "marcher", "x": 3000, "y": 8192, "at_pad": false, "health": 60, "max_health": 100}]}
	sim.state.phase = "warning"
	sim.state.zones.append({"zone": 1, "x": 6400, "y": 12800, "radius": 640, "likely_size": 2, "blast_radius": 1280})
	for id in [2, 3]:
		sim.state.zones.append({"zone": id, "x": 9000 + 900 * id, "y": 12800, "radius": 1536, "likely_size": 2, "blast_radius": 1280, "rough": true})
	sim.steps += 1
	_sim.advanced.emit(sim.steps)
	await tree.process_frame
	_check(view._zones.size() == 2 and view._zones.values().any(func(zone: Node) -> bool: return zone is RoughArea),
			"%s: a landing zone and areas that overlap are on the map" % look)
	var seen := 0
	for part: GeometryInstance3D in screen.find_children("*", "GeometryInstance3D", true, false):
		if not part.is_visible_in_tree():
			continue
		for kind in _kinds(part):
			seen += 1
			_check(prepared.has(kind), "%s: %s has a shader that is not prepared: %s" % [look, part.get_path(), kind])
	_check(seen > 0, "%s: the map shows something" % look)
	for frame in ShaderRehearsal.FRAMES_IN_USE + 2:
		await tree.process_frame
	_check(not is_instance_valid(rehearsal), "%s: the rehearsal goes once the map is drawn" % look)


## Most models come into view later in a run, or belong to something that is still switched off.
func _check_models(folder: String, prepared: Dictionary) -> void:
	for inner in DirAccess.get_directories_at(folder):
		_check_models(folder.path_join(inner), prepared)
	for file in DirAccess.get_files_at(folder):
		if file.get_extension() != "glb":
			continue
		var model: Node = load(folder.path_join(file)).instantiate()
		for part: MeshInstance3D in model.find_children("*", "MeshInstance3D", true, false):
			if range(part.mesh.get_surface_count()).any(func(surface: int) -> bool:
					return part.get_active_material(surface).resource_path == ShaderRehearsal.MODEL):
				for kind in _kinds(part):
					_check(prepared.has(kind), "%s has a shader that is not prepared: %s" % [file, kind])
		model.free()


## What a driver tells apart: the shader, and what each point of the mesh holds.
func _kinds(part: GeometryInstance3D) -> Array[String]:
	if part is SpriteBase3D or part is Label3D:
		return ["%s %s %s %s" % [part.get_class(), part.get("billboard"), part.get("no_depth_test"), part.get("fixed_size")]]
	var mesh: Mesh
	if part is MeshInstance3D:
		mesh = (part as MeshInstance3D).mesh
	elif part is MultiMeshInstance3D:
		mesh = (part as MultiMeshInstance3D).multimesh.mesh if (part as MultiMeshInstance3D).multimesh != null else null
	if mesh == null:
		return []
	var kinds: Array[String] = []
	for surface in mesh.get_surface_count():
		var material := part.material_override
		if material == null and part is MeshInstance3D:
			material = (part as MeshInstance3D).get_active_material(surface)
		if material == null:
			material = mesh.surface_get_material(surface)
		var holds: int = RenderingServer.mesh_get_surface(mesh.get_rid(), surface).format
		while material != null:
			kinds.append("%s, points %x" % [_look_of(material), holds])
			material = material.next_pass
	return kinds


func _look_of(material: Material) -> String:
	if material is ShaderMaterial:
		return (material as ShaderMaterial).shader.resource_path
	var standard: BaseMaterial3D = material
	return "standard %s %s %s %s %s %s" % [standard.shading_mode, standard.transparency, standard.cull_mode,
			standard.emission_enabled, standard.vertex_color_use_as_albedo, standard.vertex_color_is_srgb]
