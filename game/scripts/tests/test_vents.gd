extends "screen_test.gd"
## Vents far from the outpost, and when a crew out there must set off.

const PLACES := [{"x": 3000, "y": 3000}, {"x": 13000, "y": 12000}]


func _feature() -> VentsFeature:
	return screen.find_children("*", "VentsFeature", true, false)[0]


func _vent_run(fall := 1) -> FakeSim:
	var sim := _new_paused_run()
	sim.state["vents"] = {"from_fall": 3, "rare_metal": 45, "places": PLACES, "pile": null, "closes_at_step": null}
	sim.state.fall = fall
	return sim


func _open(sim: FakeSim, rare := 45) -> void:
	sim.state.phase = "salvage"
	sim.state.piles = [{"id": 9, "x": PLACES[1].x, "y": PLACES[1].y, "size": 1, "metal": 0, "rare_metal": rare, "heat": 0,
			"heat_percent": 0, "cools_at_step": null, "rare_metal_after_cooling": rare, "vent": true}]
	sim.state.vents = sim.state.vents.merged({"pile": 9, "closes_at_step": sim.steps + 1 + 40 * sim.steps_per_second()}, true)


func _show(sim: FakeSim) -> void:
	sim.steps += 1
	_sim.advanced.emit(sim.steps)
	await tree.process_frame


func _words() -> Array:
	return _feature().labels().map(func(label: MapLabel) -> String: return label.text)


func test_both_are_there_from_the_start() -> void:
	var sim := _new_paused_run()
	_check(not _feature().is_on(_sim.snapshot()), "nothing changes without vents")
	sim = _vent_run()
	await _show(sim)
	_check(_words().size() == 2 and _words().all(func(words: String) -> bool: return "fall 3" in words), "both say when: %s" % [_words()])
	var vents := _feature().things(_sim.snapshot())
	_check(vents.size() == 2 and "45 rare" in vents[0].text and "Nobody knows which" in vents[0].text, "and the list says what they are")
	_check(_feature().pick(vents[0], 0) and "fall 3" in _text("Notice"), "a tap says so too: " + _text("Notice"))
	sim.state.fall = 3
	await _show(sim)
	_check(_words().all(func(words: String) -> bool: return "fall 3" in words), "also before that fall: %s" % [_words()])
	sim.state.fall = 4
	await _show(sim)
	_check(_words().all(func(words: String) -> bool: return "closed" in words), "later both are closed: %s" % [_words()])


func test_a_crew_may_wait_at_a_closed_one() -> void:
	var sim := _vent_run()
	await _show(sim)
	orders.toggle_crew(1)
	var vent := _feature().things(_sim.snapshot())[0]
	vent["feature"] = _feature()
	orders.pick(vent)
	_check(sim.command.get("type") == "move_crew" and sim.command.x == 3000 and sim.command.crew == 1, "it goes there: %s" % sim.command)


func test_one_opens() -> void:
	var sim := _vent_run(3)
	_open(sim)
	await _show(sim)
	_check("closed" in _words()[0] and "open: 40 s" in _words()[1], "the map says which, and for how long: %s" % [_words()])
	_check(_feature().things(_sim.snapshot()).size() == 1, "the open one is chosen as the pile it is")
	orders.pick({"kind": "pile", "id": 9, "x": PLACES[1].x, "y": PLACES[1].y})
	_check("45 rare" in _text("Notice") and "40 seconds" in _text("Notice"), "which says what it holds: " + _text("Notice"))
	var listed := MapTargets.new().list(_sim.snapshot(), sim.steps_per_second())
	_check(listed.any(func(one: Dictionary) -> bool: return one.kind == "pile" and "This vent is open" in one.text), "and so does the list")
	sim.state.piles = []
	sim.state.vents = sim.state.vents.merged({"pile": null, "closes_at_step": null}, true)
	await _show(sim)
	_check("closed" in _words()[1], "an empty one is closed: %s" % [_words()])


func test_news() -> void:
	var sim := _vent_run(3)
	await _show(sim)
	_sim.event_received.emit({"type": "vents_stir", "step": sim.steps, "rare_metal": 45})
	await tree.process_frame
	_check("45 rare" in _text("Notice") and "truck" not in _text("Notice"), "it says what comes: " + _text("Notice"))
	sim.state["trucks"] = {"truck_metal_cost": 50, "truck_rare_metal_cost": 30, "road_speed_percent": 300, "open_speed_percent": 150,
			"damage_per_size": 30, "placed": []}
	await _show(sim)
	_sim.event_received.emit({"type": "vents_stir", "step": sim.steps, "rare_metal": 45})
	await tree.process_frame
	_check("Only a truck" in _text("Notice"), "and what it takes: " + _text("Notice"))
	(_control("NewTruck") as Button).pressed.emit()
	_check("far vent" in TruckWords.about(_sim.snapshot()), "the offer of a truck says what it is for")
	_sim.event_received.emit({"type": "vent_opened", "step": sim.steps, "pile": 9, "x": PLACES[1].x, "y": PLACES[1].y, "rare_metal": 45,
			"closes_at_step": sim.steps + 60 * sim.steps_per_second()})
	await tree.process_frame
	_check("60 seconds" in _text("Notice") and "south-east" in _text("Notice"), "then where it is: " + _text("Notice"))


func test_a_crew_far_out_is_told_to_set_off() -> void:
	var sim := _vent_run()
	for crew: Dictionary in sim.state.crews:
		crew["load"] = {"metal": 0, "rare_metal": 0, "most": 20, "leave_by_step": null}
	var far: Dictionary = sim.state.crews[0]
	far.load.leave_by_step = sim.steps + 1 + 30 * sim.steps_per_second()
	await _show(sim)
	_check("must set off" not in _text("Notice"), "not while there is a lot of time")
	_check("30" in (_control("Crew1") as CrewButton).words, "though its button counts down: " + (_control("Crew1") as CrewButton).words)
	sim.steps += 16 * sim.steps_per_second()
	await _show(sim)
	_check(far.name + " must set off within 1" in _text("Notice"), "then a message says so: " + _text("Notice"))
	_sim.event_received.emit({"type": "vents_stir", "step": sim.steps, "rare_metal": 45})
	sim.state.crews[0].load.leave_by_step -= 1
	hud.notice.show_notice("other")
	await _show(sim)
	_check("must set off" not in _text("Notice"), "only once: " + _text("Notice"))


func test_the_map_says_once_what_is_in_it() -> void:
	var sim := _vent_run(3)
	_open(sim, 31)
	await _show(sim)
	orders.toggle_crew(1)
	await tree.process_frame
	await _show(sim)
	_check("◆31" in _words()[1], "the vent says it: %s" % [_words()])
	_check(not (view._piles[9].get_child(0) as MapLabel).visible, "and its pile does not, also while a crew waits for an order")
