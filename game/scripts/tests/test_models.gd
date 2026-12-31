extends "screen_test.gd"
## The finished crew and pad models, which are off until after the first playtests.


func test_plain_shapes() -> void:
	_check(not Looks.models, "finished models are off")
	_new_paused_run()
	_check(view._crews[1]._model == null and view._crews[1]._figure != null, "a crew is a plain shape")
	_check(view._pad.get_child(0) is MeshInstance3D, "the pad is a plain shape")
	for path: String in [CrewModel.STANDING, CrewModel.DOWN, OutpostModel.WHOLE]:
		_check(not ResourceLoader.has_cached(path), path + " takes no memory while it is not drawn")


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
