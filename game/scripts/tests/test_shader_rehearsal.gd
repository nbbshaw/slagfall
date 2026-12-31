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
	await _check_look("plain look")


func test_new_look() -> void:
	Looks.land = true
	Looks.models = true
	await _check_look("new look")
	Looks.land = false
	Looks.models = false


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

	await open_game()
	var sim := _new_paused_run()
	sim.state.phase = "warning"
	sim.state.zones.append({"zone": 1, "x": 6400, "y": 12800, "radius": 640, "likely_size": 2, "blast_radius": 1280})
	sim.steps += 1
	_sim.advanced.emit(sim.steps)
	await tree.process_frame
	_check(not view._zones.is_empty(), "%s: a landing zone is on the map" % look)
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
