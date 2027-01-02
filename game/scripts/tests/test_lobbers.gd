extends "screen_test.gd"
## The player sees what lobbers throw and where it lands, and is told what to do about them.


func test_nothing_shows_without_them() -> void:
	_new_paused_run()
	await _frames()
	_check(_feature()._targets.is_empty() and _feature()._shells.multimesh.visible_instance_count == 0, "a run without them has no marks")


func test_a_shell_flies_to_its_mark() -> void:
	for land: bool in [false, true]:
		Looks.land = land
		var sim := _lobber_run()
		var feature := _feature()
		_throw(sim)
		_check(feature._targets.size() == 1 and feature._targets[0].visible, "a mark shows where it will land")
		_check(feature._targets[0].position.is_equal_approx(Ground.to_world(8192, 8192)), "at the right place")
		var heights: Array[float] = []
		var second := sim.steps_per_second()
		for steps: int in [1, second, 2 * second]:
			sim.steps = _thrown_at + steps
			_show(sim)
			feature.draw(1.0)
			var at: Vector3 = feature._shell_places[0].origin
			heights.append(at.y)
			if steps == 2 * second:
				_check(at.distance_to(Ground.to_world(8192, 8192)) < 0.1, "it comes down on its mark: %s" % at)
		_check(heights[1] > heights[0] and heights[1] > heights[2], "in an arc: %s" % [heights])
		sim.state.lobbers.shells = []
		_event({"type": "lobber_shell_landed", "enemy": 1, "x": 8192, "y": 8192, "hit": true})
		_show(sim)
		feature.draw(1.0)
		_check(not feature._targets[0].visible and feature._shells.multimesh.visible_instance_count == 0, "then both are gone")
		_check(feature._dust.multimesh.visible_instance_count == 1, "and there is dust")
		feature._process(1.0)
		_check(feature._dust.multimesh.visible_instance_count == 0 and not feature.is_processing(), "for a moment")
	Looks.land = false


func test_a_shell_in_a_saved_run() -> void:
	var sim := _lobber_run()
	sim.state.lobbers.shells = [_shell(sim, 1), _shell(sim, 99)]
	_show(sim)
	_feature().draw(1.0)
	_check(_feature()._targets.size() == 2, "both marks are there without the events")
	_check(_feature()._shells.multimesh.visible_instance_count == 1, "one from a lobber that nobody sees has only its mark")


func test_what_is_told() -> void:
	var sim := _lobber_run()
	_throw(sim)
	_check(_text("Notice") == "A Lobber throws shells from far away. Send a crew out to it.", "the first shell: " + _text("Notice"))
	hud.notice.show_notice("Something else")
	_throw(sim)
	_check(_text("Notice") == "Something else", "only once in a run")
	_event({"type": "lobber_turned", "enemy": 1, "x": 5000, "y": 8192})
	await _frames(1)
	_check("out of shells" in _text("Notice"), "and when it has none: " + _text("Notice"))
	_event({"type": "wave_left", "fall": 3, "left": 1})
	_check(_text("Notice") == "The wave is over. 1 machine went away.", "the end of a wave that was not beaten: " + _text("Notice"))
	sim = _lobber_run()
	sim.state.fighters = {"all": [{"id": 1}]}
	_sim.snapshot()
	_feature()._snapshot = sim.state
	_feature().show_event({"type": "lobber_threw", "enemy": 1, "x": 5000, "y": 8192, "target_x": 8192, "target_y": 8192, "lands_at_step": 20, "shells": 2, "step": 0})
	_check("Send a guard rig out to it." in _text("Notice"), "with a guard rig, that is what to send: " + _text("Notice"))


func test_marks_under_lobbers() -> void:
	var sim := _lobber_run()
	var shapes := _waves()._shapes
	shapes.draw(1.0, 0.0)
	_check(shapes._rings.multimesh.visible_instance_count == 2 and shapes._spent_rings.multimesh.visible_instance_count == 0, "one that throws has two rings")
	_throw(sim)
	_show(sim)
	shapes.draw(1.0, 10.0)
	_check(is_equal_approx(shapes._enemies[1].top, PI / 2.0), "its top turns to what it aims at: %s" % shapes._enemies[1].top)
	sim.state.lobbers.all[0].merge({"stands": false, "shells": 0}, true)
	_show(sim)
	shapes.draw(1.0, 0.0)
	_check(shapes._rings.multimesh.visible_instance_count == 0 and shapes._spent_rings.multimesh.visible_instance_count == 1, "one without shells has a dull one")


func test_no_line_to_what_a_shell_hits() -> void:
	var sim := _lobber_run()
	_event({"type": "enemy_hit_pad", "enemy": 1, "x": 8192, "y": 8192, "damage": 3, "health": 97})
	_check(_waves()._shapes._hits.is_empty(), "its shell was seen")
	sim.state.waves.enemies[0].kind = "marcher"
	sim.state.waves.enemies[0].id = 2
	_show(sim)
	_event({"type": "enemy_hit_pad", "enemy": 2, "x": 8192, "y": 8192, "damage": 1, "health": 96})
	_check(_waves()._shapes._hits.size() == 1, "others still have one")


func test_colours_for_the_colour_blind() -> void:
	var sim := _lobber_run()
	Palette.colour_blind_friendly = true
	_throw(sim)
	var mesh: PrimitiveMesh = _feature()._shells.multimesh.mesh
	_check((mesh.material as StandardMaterial3D).albedo_color == Palette.FRIENDLY[Palette.MACHINE], "shells have the colour of enemies")
	Palette.colour_blind_friendly = false
	_show(sim)


var _thrown_at := 0


func _lobber_run() -> FakeSim:
	var sim := _new_paused_run()
	sim.state["waves"] = {"coming": null, "here": null, "phase_waits_until_step": null, "reach": 384,
			"enemies": [{"id": 1, "kind": "lobber", "x": 5000, "y": 8192, "at_pad": false, "health": 80, "max_health": 80}]}
	sim.state["lobbers"] = {"stops_within": 2560, "throws_every_seconds": 4, "flight_seconds": 2, "damage": 8, "pad_damage": 3,
			"hits_within": 256, "all": [{"enemy": 1, "shells": 3, "stands": true, "throws_at_step": 20}], "shells": []}
	_show(sim)
	return sim


## It lands two seconds later, on the pad.
func _throw(sim: FakeSim) -> void:
	_thrown_at = sim.steps
	sim.state.lobbers.shells = [_shell(sim, 1)]
	_event({"type": "lobber_threw", "enemy": 1, "x": 5000, "y": 8192, "target_x": 8192, "target_y": 8192,
			"lands_at_step": sim.state.lobbers.shells[0].lands_at_step, "shells": 2})
	_show(sim)


func _shell(sim: FakeSim, enemy: int) -> Dictionary:
	return {"enemy": enemy, "x": 8192, "y": 8192, "lands_at_step": sim.steps + 2 * sim.steps_per_second()}


func _show(sim: FakeSim) -> void:
	_sim.advanced.emit(sim.steps)


func _event(event: Dictionary) -> void:
	event["step"] = _sim.step()
	_sim.event_received.emit(event)


func _feature() -> LobbersFeature:
	return screen.get_node("Features").get_children().filter(func(one: Node) -> bool: return one is LobbersFeature)[0]


func _waves() -> WavesFeature:
	return screen.get_node("Features").get_children().filter(func(one: Node) -> bool: return one is WavesFeature)[0]


func _frames(count := 3) -> void:
	for frame in count:
		await tree.process_frame
