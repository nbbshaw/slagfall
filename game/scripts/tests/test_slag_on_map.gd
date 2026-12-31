extends "screen_test.gd"
## The map with finished models and effects switched on.


func open_game() -> void:
	Looks.models = true
	# Its heights are counted from flat ground.
	Looks.land = false
	await super()


func test_landing() -> void:
	var sim := _new_paused_run()
	FlashLimit.reset()
	sim.state.zones = [{"zone": 1, "x": 4096, "y": 4096, "radius": 768, "likely_size": 1, "blast_radius": 512}]
	_sim.advanced.emit(sim.steps)
	_sim.event_received.emit({"type": "slag_landed", "step": sim.steps, "zone": 1, "pile": 1, "x": 4000, "y": 4000, "size": 2})
	var slag := view._slag
	_check(slag._crater_count == 1 and view._craters.get_child_count() == 0, "only the new crater is drawn")
	_check(view._flashes.get_child_count() == 0, "the plain burst is not drawn as well")
	_check(FlashLimit._times.size() == 1, "a landing counts as one flash, not %d" % FlashLimit._times.size())
	var ring: MeshInstance3D
	for drawn: MeshInstance3D in slag.find_children("*", "MeshInstance3D", true, false):
		if drawn.mesh == SlagEffects._shape(&"ring"):
			ring = drawn
	for tween in tree.get_processed_tweens():
		tween.custom_step(0.5)
	_check(is_equal_approx(ring.scale.x, 16.0), "slag one size larger than forecast reaches 16 metres")
	_sim.start(1)
	_check(slag._crater_count == 0, "a new run starts on clean ground")


func test_piles() -> void:
	var sim := _new_paused_run()
	var words: MapLabel = view._piles[4].get_child(0)
	_check(view._slag._lumps[3].multimesh.visible_instance_count == 1, "a hot pile is drawn")
	_check(view._piles[4].mesh == null and "17" in words.text, "the plain pile leaves only its words")
	sim.state.piles.clear()
	_sim.advanced.emit(sim.steps)
	_check(view._slag._lumps[3].multimesh.visible_instance_count == 0, "a pile goes when it is empty")


func test_shield() -> void:
	_new_paused_run()
	FlashLimit.reset()
	# The shield stands at 8192, 6000 and is 16 metres high.
	_sim.event_received.emit({"type": "shield_held", "step": 1, "shield": 1, "zone": 8, "x": 8192, "y": 6000, "size": 2,
			"health": 10})
	var impact: Node3D = view._slag._impacts.get_child(-1)
	_check(is_equal_approx(impact.position.y, 16.0), "slag bursts on top of the dome, not at %f" % impact.position.y)
	_check(view._flashes.get_child_count() == 0, "and the plain burst is not drawn as well")
