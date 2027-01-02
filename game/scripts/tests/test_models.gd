extends "screen_test.gd"
## The finished crew and pad models, which are off until after the first playtests.


var _usual_models := Looks.models


## Measures the plain look, whatever the game uses.
func open_game() -> void:
	Looks.models = false
	Looks.land = false
	await super()


func test_plain_shapes() -> void:
	_check(not Looks.models, "finished models are off")
	_new_paused_run()
	_check(view._crews[1]._model == null and view._crews[1]._figure != null, "a crew is a plain shape")
	_check(view._pad.get_child(0) is MeshInstance3D, "the pad is a plain shape")
	for path: String in [CrewModel.STANDING, CrewModel.DOWN, OutpostModel.WHOLE, ShieldShape.FOLDER + "shield.glb"]:
		_check(_usual_models or not ResourceLoader.has_cached(path), path + " takes no memory while it is not drawn")


func test_models() -> void:
	Looks.models = true
	Motion.reduced = true
	var sim := _new_paused_run()
	var crew: CrewShape = view._crews[1]
	var model: CrewModel = crew._model
	_check(crew._figure == null, "a crew has no plain shape under its model")
	_check(crew._parts.is_empty(), "and no upgrades that are never drawn")
	_check(model._standing.get_child_count() == 3, "a crew is three people")
	_check(absf(_height(model) - 2.2) < 0.1, "people are nearly life size")
	var group := _bounds(model._standing)
	_check(maxf(group.size.x, group.size.z) < Ground.TILE_METRES, "a crew fits on its own tile")
	_check(is_zero_approx(model.rotation.y), "a crew that stands still keeps its direction")

	_sim.send({"type": "move_crew", "crew": 1, "x": 16000, "y": 9500})
	_sim.advanced.emit(sim.steps)
	_check(absf(model.rotation.y - PI / 2.0) < 0.01, "a crew faces the way it goes")
	_check(is_zero_approx(crew.body.rotation.y), "its label does not turn with it")
	Motion.reduced = false
	_sim.send({"type": "move_crew", "crew": 1, "x": 0, "y": 9500})
	_sim.advanced.emit(sim.steps)
	_check(model.rotation.y > 0.0, "a crew does not jump round when movement is wanted")
	model._process(1.0)
	_check(absf(angle_difference(model.rotation.y, -PI / 2.0)) < 0.01, "it turns round in time")

	sim.state.crews[0].merge({"task": "shelter", "health": 0}, true)
	sim.state.crews[1].task = "shelter"
	_sim.advanced.emit(sim.steps)
	_check(model.visible and model._down.visible and not model._standing.visible, "a crew that is down lies flat")
	_check(not view._crews[2]._model.visible, "a sheltered crew is out of sight")

	var outpost: OutpostModel = view._pad_top
	var size := _bounds(outpost._whole).size
	_check(absf(size.x - 20.0) < 0.1 and absf(size.z - 20.0) < 0.1, "the outpost is as wide as the rules say, not %s" % size)
	Looks.models = false


func test_outpost() -> void:
	Looks.models = true
	var sim := _new_paused_run()
	var outpost: OutpostModel = view._pad_top
	var looks: Array[Node3D] = [outpost._whole, outpost._damaged, outpost._broken, outpost._crane]
	for step: Array in [[100, [true, false, false, true]], [51, [true, false, false, true]],
			[50, [false, true, false, true]], [1, [false, true, false, true]], [0, [false, false, true, false]]]:
		sim.state.pad.health = step[0]
		_sim.advanced.emit(sim.steps)
		_check(looks.map(func(part: Node3D) -> bool: return part.visible) == step[1], "how it looks at health %d" % step[0])
	sim.state.pad.health = 100
	_sim.advanced.emit(sim.steps)

	var saving := FrameSaver.saving
	FrameSaver.saving = false
	var gathered := {"type": "metal_gathered", "step": 1, "crew": 1, "metal": 2, "rare_metal": 0, "x": 0, "y": 0}
	var ordered := {"type": "crew_ordered", "step": 1, "crew": 1, "x": 0, "y": 0}
	view.show_event(ordered)
	_check(not outpost.is_processing(), "an order alone does not move the crane")
	view.show_event(gathered)
	_check(not outpost.is_processing(), "nor does each bit of metal")
	view.show_event(ordered)
	outpost._process(OutpostModel.SWING_SECONDS / 2.0)
	_check(is_equal_approx(outpost._crane.rotation.y, OutpostModel.SWING), "it swings once the crew stops gathering")
	FrameSaver.saving = true
	outpost._process(1.0)
	_check(is_equal_approx(outpost._crane.rotation.y, OutpostModel.SWING), "a pause stops it")
	FrameSaver.saving = false
	outpost._process(OutpostModel.SWING_SECONDS)
	_check(is_zero_approx(outpost._crane.rotation.y), "and it comes back")
	outpost.swing_crane()
	outpost._process(OutpostModel.SWING_SECONDS / 2.0)
	_check(is_zero_approx(outpost._crane.rotation.y), "it rests between two swings")
	outpost._process(OutpostModel.REST_SECONDS)
	_check(not outpost.is_processing(), "resting costs nothing")
	Motion.reduced = true
	outpost.swing_crane()
	_check(not outpost.is_processing(), "with less movement, it stands still")
	Motion.reduced = false
	FrameSaver.saving = saving
	Looks.models = false


func test_upgraded_models() -> void:
	Looks.models = true
	var sim := _new_paused_run()
	var crew: CrewModel = view._crews[1]._model
	var shield: ShieldShape = view._shields[1]
	for upgrade: String in ["padded_suit", "runner_frame", "plated_suit", "hot_cutter"]:
		_fit(sim, "crew", upgrade)
		var files := _files(crew._standing) + _files(crew._down)
		_check(files == [CrewModel.FOLDER + "crew_%s.glb" % upgrade, CrewModel.FOLDER + "crew_%s_down.glb" % upgrade], "a crew wears its " + upgrade)
		_check(crew._standing.get_child_count() == 3, "all three of them")
	_check(_files(view._crews[2]._model._standing) == [CrewModel.STANDING], "another crew stays as it was")
	sim.state.crews[0].health = 0
	_fit(sim, "crew", "runner_frame")
	_check(crew._down.visible and not crew._standing.visible, "a crew that is down stays down when its look changes")
	_fit(sim, "crew", "not_drawn_yet")
	_check(_files(crew._standing) == [CrewModel.STANDING], "an upgrade without a model keeps the usual one")
	_check(crew._standing.get_child(0).get_children().any(func(part: Node) -> bool: return part is UpgradeParts and part.fitted == "not_drawn_yet"), "and has its plain shape added")

	_check(_files(shield.stand) == [ShieldShape.FOLDER + "shield.glb"], "a shield has its model")
	for upgrade: String in ["tuned_dome", "wide_dome", "braced_dome"]:
		_fit(sim, "shield", upgrade)
		_check(_files(shield.stand) == [ShieldShape.FOLDER + "shield_%s.glb" % upgrade], "a shield shows its " + upgrade)
	_check(shield._parts.get_child_count() == 0, "without the plain shape")
	var before: int = sim.state.shields[0].health
	sim.state.shields[0].health = 0
	_fit(sim, "shield", "braced_dome")
	_check(_files(shield.stand) == [ShieldShape.FOLDER + "shield_broken.glb"], "a broken shield looks broken")
	sim.state.shields[0].health = before
	_fit(sim, "shield", "braced_dome")
	_check(_files(shield.stand) == [ShieldShape.FOLDER + "shield_braced_dome.glb"], "and has its upgrade again once it is repaired")
	Looks.models = false


func test_upgraded_buildings() -> void:
	Looks.models = true
	var fitted := {"drill_faster": ["sulphur_drill", "tuned_drill"], "drill_fastest": ["sulphur_drill", "rapid_drill"],
			"drill_armoured": ["sulphur_drill", "armored_drill"], "workshop_powder_faster": ["powder_workshop", "tuned_mill"],
			"workshop_powder_double": ["powder_workshop", "twin_mill"], "workshop_powder_sparing": ["powder_workshop", "sparing_mill"]}
	for model: String in fitted:
		var building := {"kind": fitted[model][0], "x": 8192, "y": 8192, "width": 3, "depth": 3, "health": 50, "max_health": 50, "ready_at_step": 10}
		var shape := BuildingShape.new(building)
		var upgrade: String = fitted[model][1]
		shape.update(building, 0, 10, upgrade)
		_check(shape._model.path.is_empty(), "a building is a low block while it is upgraded")
		shape.update(building, 10, 10, upgrade)
		_check(shape._model.path == "res://art/buildings/%s.glb" % model, "then it shows its " + upgrade)
		shape.update(building, 10, 10, "not_drawn_yet")
		_check(shape._model.path == BuildingShape.MODELS[building.kind] + ".glb", "an upgrade without a model keeps the usual one")
		building.health = 0
		shape.update(building, 10, 10, upgrade)
		_check(shape._model.path == BuildingShape.MODELS[building.kind] + "_broken.glb", "a broken one looks broken")
		shape.free()
	Looks.models = false


func test_upgraded_guns() -> void:
	var gun := {"kind": "ground_gun", "x": 8192, "y": 8192, "width": 1, "depth": 1, "health": 40, "max_health": 40, "ready_at_step": 0,
			"setup_steps_left": 0, "carried_by": null, "target": null, "reach": 2048}
	var looks := {"": ["top", "base"], "heavy_barrel": ["top_heavy", "base"], "long_barrel": ["top_long", "base"], "armored_mount": ["top_heavy", "base_armored"]}
	Looks.models = true
	var shape := GunShape.new(gun, 2048)
	for upgrade: String in looks:
		shape.update(gun, 0, 10, upgrade)
		_check(shape._finished_top.path == GunShape.MODEL + looks[upgrade][0] + ".glb" and shape._model.path == GunShape.MODEL + looks[upgrade][1] + ".glb",
				"a gun with '%s' shows %s on %s" % [upgrade, shape._finished_top.path, shape._model.path])
		shape.update(gun.merged({"setup_steps_left": 50}, true), 0, 10, upgrade)
		_check(shape._model.path == GunShape.MODEL + "packed.glb" and not shape._top.visible, "packed, it looks like any other")
		shape.update(gun.merged({"health": 0}, true), 0, 10, upgrade)
		_check(shape._model.path == GunShape.MODEL + "broken.glb", "and broken too")
	var ring := shape._reach_ring
	shape.update(gun, 0, 10)
	_check(shape._reach_ring == ring, "the ring stays while it shoots as far")
	shape.update(gun.merged({"reach": 2826}, true), 0, 10, "long_barrel")
	_check(shape._reach_ring != ring and shape._reach_ring.get_aabb().size.x > ring.get_aabb().size.x, "a long barrel gets a wider ring")
	shape.free()
	Looks.models = false
	var plain := GunShape.new(gun, 2048)
	var sizes := {}
	for upgrade: String in ["", "heavy_barrel", "long_barrel"]:
		plain.update(gun, 0, 10, upgrade)
		sizes[plain._barrel.scale] = true
	_check(sizes.size() == 3, "the plain barrel has a shape for each too")
	plain.free()


## Every part for a building or a gun that the game has comes with its own look.
func test_every_building_upgrade_has_a_model() -> void:
	var rules: Dictionary = JSON.parse_string(FileAccess.get_file_as_string("res://data/upgrades.json"))
	for part: Dictionary in rules.parts:
		if "building" in part.changes:
			_check(ResourceLoader.exists(BuildingShape.UPGRADED.get(part.name, "")), part.name + " has a model")
		elif "gun" in part.changes:
			_check(ResourceLoader.exists(GunShape.MODEL + GunShape.TOPS.get(part.name, "none") + ".glb"), part.name + " has a model")


func _fit(sim: FakeSim, on: String, upgrade: String) -> void:
	sim.state.upgrades = {"parts": [], "fitted": [{"on": on, "id": 1, "upgrade": upgrade}]}
	_sim.advanced.emit(sim.steps)


## The files that the models in a group come from, each once.
func _files(group: Node3D) -> Array[String]:
	var files: Array[String] = []
	for model in group.get_children():
		if model.scene_file_path not in files:
			files.append(model.scene_file_path)
	return files


func _height(model: CrewModel) -> float:
	return _bounds(model._standing).size.y


## The space a model takes up in the world.
func _bounds(model: Node3D) -> AABB:
	var found: Array[Node] = model.find_children("*", "MeshInstance3D", true, false)
	if model is MeshInstance3D:
		found.append(model)
	var whole := AABB()
	for index in found.size():
		var mesh: MeshInstance3D = found[index]
		var part := mesh.global_transform * mesh.get_aabb()
		whole = part if index == 0 else whole.merge(part)
	return whole
