extends "screen_test.gd"
## What is drawn on the map.


func test_smooth_movement() -> void:
	_new_paused_run()
	_sim.set_process(false)
	for speed: int in SimLink.SPEEDS:
		_sim.start(1)
		_sim.set_speed(speed)
		_sim.send({"type": "move_crew", "crew": 1, "x": 16000, "y": 8192})
		var places: Array[float] = []
		for frame in 40:
			_sim._process(1.0 / 32.0)
			places.append(view._crews[1].body.position.x)
		# 40 units a step at 20 steps a second.
		var expected := 40.0 / Ground.UNITS_PER_METRE * 20.0 * speed / 32.0
		var even := true
		for frame in range(10, 40):
			even = even and absf(places[frame] - places[frame - 1] - expected) < 0.01
		_check(even, "a crew moves evenly at %dx" % speed)
	_sim.set_speed(1)
	_sim.set_paused(true)
	_sim.set_process(true)


func test_fall() -> void:
	var sim := _new_paused_run()
	_check(_text("Phase") == "Fall 1 of 6: warning in 1:13", "the wait for the warning is shown, not " + _text("Phase"))
	sim.state.phase = "warning"
	sim.state.zones = [
		{"zone": 1, "x": 4096, "y": 4096, "radius": 768, "likely_size": 1, "blast_radius": 512},
		{"zone": 2, "x": 8192, "y": 4096, "radius": 768, "likely_size": 3, "blast_radius": 1536},
	]
	_sim.advanced.emit(sim.steps)
	_check("slag lands in" in _text("Phase"), "the warning says when slag lands")
	_check(view._zones.size() == 2, "each landing zone is drawn")
	_check(view._zones[1].position.distance_to(Vector3(64, 0, 64)) < 1.0, "a zone is drawn where it is")
	sim.state.zones.remove_at(0)
	_sim.event_received.emit({"type": "slag_landed", "step": sim.steps, "zone": 1, "x": 4000, "y": 4000, "size": 1})
	_sim.event_received.emit({"type": "something_new", "step": sim.steps})
	_sim.advanced.emit(sim.steps)
	_check(view._zones.keys() == [2], "a zone goes once its slag is down")
	_check(view._shields[1]._dome.visible, "a working shield has a dome")
	sim.state.shields[0].ready_at_step = sim.steps + 100
	sim.state.crews[0].merge({"task": "shelter", "health": 0}, true)
	sim.state.crews[1].task = "shelter"
	_sim.advanced.emit(sim.steps)
	_check(not view._shields[1]._dome.visible, "a shield being set up has none")
	_check("Down" in _text("Crew1") and "Safe" in _text("Crew2"), "buttons say how crews are")
	_check(view._craters.get_child_count() == 1, "slag leaves a mark")
	_sim.start(1)
	await tree.process_frame
	_check(view._zones.is_empty() and view._craters.get_child_count() == 0, "a new run starts on clean ground")


## Slag beside a shield did land, so it must not look like slag that a shield stopped.
func test_shield_that_takes_a_blast() -> void:
	_new_paused_run()
	FlashLimit.reset()
	var event := {"type": "shield_took_blast", "step": 1, "shield": 1, "zone": 1, "x": 8192, "y": 6000, "size": 2,
			"damage": 30, "health": 60}
	view.show_event(event)
	_check("Shield -30" in _words_on_map() and not "Stopped" in _words_on_map(), "it says what the shield lost, not %s" % [_words_on_map()])
	_check(view._flashes.get_child_count() == 0, "nothing burst at the shield")
	event.health = 0
	view.show_event(event)
	_check("Shield broke" in _words_on_map(), "it says that the shield broke")
	_check(view._flashes.get_child_count() == 1, "a broken shield is marked")


## The words that rise from the map and go away.
func _words_on_map() -> Array:
	return view.get_children().filter(func(part: Node) -> bool: return part is MapLabel).map(
			func(label: MapLabel) -> String: return label.text)


func test_flashes() -> void:
	_new_paused_run()
	FlashLimit.reset()
	var flashes: Node3D = view._flashes
	var before := flashes.get_child_count()
	_sim.event_received.emit({"type": "crew_hurt", "step": 1, "crew": 1, "x": 4000, "y": 4000, "size": 1,
			"cover": "none", "damage": 5, "health": 9})
	_sim.event_received.emit({"type": "shield_held", "step": 1, "shield": 1, "zone": 8, "x": 4000, "y": 4000, "size": 2,
			"health": 10})
	for slag in 6:
		_sim.event_received.emit({"type": "slag_landed", "step": 1, "zone": 9, "x": 4000, "y": 4000, "size": 3})
	_check(flashes.get_child_count() - before == 3, "balls and rings share a limit of three a second")
	_sim.event_received.emit({"type": "crew_ordered", "step": 1, "crew": 1, "x": 5000, "y": 4000, "task": "move"})
	_check(flashes.get_child_count() - before == 3, "a ring past the limit is not drawn")
	_check(view.get_children().any(func(node: Node) -> bool: return node is MapLabel and node.text == "On the way"),
			"an order past the limit is answered in words")
	for repair in 6:
		_sim.event_received.emit({"type": "pad_repaired", "step": 1, "crew": 1, "x": 4000, "y": 4000, "health": 9})
	_check(flashes.get_child_count() - before == 3 and view._glows.size() == 1, "repairs keep one steady ring")
	FlashLimit.reset()
	_sim.event_received.emit({"type": "slag_landed", "step": 1, "zone": 9, "x": 4000, "y": 4000, "size": 3})
	_check(flashes.get_child_count() - before == 4, "a later landing is bright again")


func test_labels_do_not_cover_each_other() -> void:
	var sim := _new_paused_run()
	sim.state.shields[0].y = 8192
	for id in [1, 2, 3]:
		sim.state.zones.append({"zone": id, "x": 8192, "y": 8300, "radius": 500, "likely_size": id, "blast_radius": 900})
	_sim.advanced.emit(sim.steps)
	await tree.process_frame
	await tree.process_frame
	var labels: Array = [view._pad_label, view._shields[1].label]
	labels += view._zones.values().map(func(zone: Node) -> Node: return zone.get_child(0))
	var places: Array[float] = []
	for label: MapLabel in labels:
		var units := label._screen_units(_camera)
		var at := _camera.unproject_position(label.global_position).y - label.offset.y * units
		_check(places.all(func(other: float) -> bool: return absf(other - at) >= label.font_size_on_map().y * units - 1.0),
				"%s has a line of its own" % label.text)
		places.append(at)
	_check(labels.size() == 5, "all five labels are there")
