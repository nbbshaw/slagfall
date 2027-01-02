extends "screen_test.gd"
## Bringing home crews that are down, and the warning about those that could lose somebody.

const SIZES: Array[Vector2i] = [Vector2i(360, 640), Vector2i(640, 360)]


func test_hidden_while_the_feature_is_off() -> void:
	var sim := _new_paused_run()
	sim.state.crews[1].health = 0
	_show(sim)
	orders.toggle_crew(1)
	_check(not _control("FetchCrew").visible, "no button without fetching")
	orders.pick({"kind": "crew", "id": 2, "x": 8500, "y": 9500})
	_check(orders.chosen_crew() == 2 and sim.command.get("type") != "fetch_crew", "and a tap chooses the crew that is down")


func test_fetch_by_tap_and_button() -> void:
	var sim := _fetching_run()
	_down(sim, 2)
	_down(sim, 3)
	_show(sim)
	orders.toggle_crew(1)
	orders.pick({"kind": "crew", "id": 3, "x": 10000, "y": 9500})
	_check(_was_sent(sim, {"type": "fetch_crew", "crew": 1, "other": 3}), "a tap on one that is down fetches it: %s" % sim.command)
	_check(orders.chosen_crew() == 0, "and lets go of the crew that goes")
	orders.toggle_crew(1)
	(_control("FetchCrew") as Button).pressed.emit()
	_check(_was_sent(sim, {"type": "fetch_crew", "crew": 1, "other": 2}), "the button takes the closest: %s" % sim.command)
	sim.command = {}
	orders.toggle_crew(1)
	await _press_key(KEY_APOSTROPHE)
	_check(_was_sent(sim, {"type": "fetch_crew", "crew": 1, "other": 2}), "and so does its key")
	orders.toggle_crew(1)
	sim.state.crews[0].merge({"task": "fetch", "target_x": sim.state.crews[1].x, "target_y": 9500}, true)
	_show(sim)
	(_control("FetchCrew") as Button).pressed.emit()
	_check(_was_sent(sim, {"other": 3}), "one that is being fetched is left out: %s" % sim.command)
	for crew: int in [1, 2]:
		sim.state.crews[crew].home = true
	_show(sim)
	_check((_control("FetchCrew") as Button).disabled, "nobody is fetched from the outpost")
	orders.pick({"kind": "crew", "id": 3, "x": 10000, "y": 9500})
	_check(orders.chosen_crew() == 3, "there a tap chooses it, to treat it")


func test_one_goes_when_several_are_chosen() -> void:
	var sim := _fetching_run()
	sim.state["hiring"] = {"metal_cost": 60, "rare_metal_cost": 30, "rations": 4, "ration_metal_cost": 10, "keeps_fed": true,
			"rations_per_crew": 1, "eaten_each_calm": 0, "calms_left": null, "calms_left_with_one_more": 4}
	_down(sim, 3)
	_show(sim)
	orders.toggle_crew(1)
	orders.adding = true
	orders.toggle_crew(2)
	orders.pick({"kind": "crew", "id": 3, "x": 10000, "y": 9500})
	_check("down" in _notice() and orders.chosen_crews() == [1, 2], "while adding, one that is down does not join: " + _notice())
	orders.adding = false
	orders.pick({"kind": "crew", "id": 3, "x": 10000, "y": 9500})
	_check(_was_sent(sim, {"type": "fetch_crew", "crew": 1}) and "Only Flint" in _notice(), "one of them goes: " + _notice())


func test_price_of_each_crew() -> void:
	var sim := _fetching_run()
	_down(sim, 1)
	_down(sim, 2)
	sim.state.crews[0].merge({"home": true, "treatment_cost": 20, "can_be_treated": true}, true)
	sim.state.crews[1].can_be_treated = true
	_show(sim)
	orders.toggle_crew(1)
	_check("20" in _text("Treat") and "20 rare" in _notice(), "one that was brought home costs less: " + _text("Treat"))
	orders.toggle_crew(2)
	_check("30" in _text("Treat"), "than one that was not: " + _text("Treat"))
	hud.targets.open()
	await tree.process_frame
	_check(_list_has("treated for 20 rare metal") and _list_has("It was brought home"), "the list says so")
	_check(_list_has("A crew can bring it home."), "and who can be fetched")
	hud.targets.close()


func test_danger_is_told() -> void:
	var sim := _fetching_run()
	_down(sim, 2)
	sim.state.crews[1]["in_danger"] = true
	sim.state.phase = "warning"
	_show(sim)
	_event({"type": "phase_started", "phase": "warning", "fall": 2, "ends_at_step": 999})
	await tree.process_frame
	_check("Ember is down in the open" in _notice(), "a warning names who could lose somebody: " + _notice())
	_check("Danger" in _text("Crew2") and view._crews[2].number.note == "Danger", "its button and badge say so: " + _text("Crew2"))
	sim.state.shields[0].merge({"x": sim.state.crews[1].x, "y": 9500}, true)
	_show(sim)
	_check("Danger" not in _text("Crew2"), "under a working shield nobody is in danger")
	sim.state.shields[0].health = 0
	sim.state.crews[1].in_danger = false
	_show(sim)
	_event({"type": "phase_started", "phase": "warning", "fall": 2, "ends_at_step": 999})
	await tree.process_frame
	_check("Ember" not in _notice(), "without danger the usual words stay: " + _notice())


func test_events_are_told() -> void:
	var sim := _fetching_run()
	_down(sim, 2)
	_show(sim)
	_event({"type": "crew_lifted", "crew": 1, "other": 2, "x": 8500, "y": 9500})
	_event({"type": "crew_put_down", "crew": 1, "other": 2, "x": 8300, "y": 9000})
	var said := view._rising.filter(func(words: Variant) -> bool: return is_instance_valid(words)).map(
			func(words: MapLabel) -> String: return words.text)
	_check("Carried home" in said and "Set down here" in said, "the map shows it: %s" % [said])
	_event({"type": "crew_brought_home", "crew": 1, "other": 2, "x": 8192, "y": 8192, "treatment_cost": 20})
	_event({"type": "crew_finished", "crew": 1, "x": 8192, "y": 8192, "reason": "brought_home"})
	await tree.process_frame
	_check("Ember is at the outpost" in _notice() and "20" in _notice(), "then what treating it costs: " + _notice())


func test_words_for_every_reason() -> void:
	for key: String in ["screen.refused.already_fetched", "screen.refused.already_home", "screen.crew.finished.brought_home",
			"screen.crew.finished.nobody_to_fetch", "screen.crew.task.fetch", "screen.crew.task.carry",
			"accessibility.crew.fetch", "accessibility.crew.carry"]:
		_check(tr(key) != key, key + " has words")


func test_fits_on_phones() -> void:
	var sim := _fetching_run()
	_down(sim, 2)
	for factor: float in [1.0, 2.0]:
		TextSize.apply(tree, factor)
		for size in SIZES:
			tree.root.size = size
			_show(sim)
			orders.clear()
			orders.toggle_crew(1)
			for frame in 4:
				await tree.process_frame
			var rect := _control("FetchCrew").get_global_rect()
			_check(rect.size.x >= 48 and rect.size.y >= 48 and rect.position.x >= 0
					and rect.end.x <= tree.root.get_visible_rect().size.x, "the button at %s, %s" % [size, factor])
	TextSize.apply(tree, 1.0)


func _fetching_run() -> FakeSim:
	var sim := _new_paused_run()
	sim.state.treatment_cost = 30
	for crew: Dictionary in sim.state.crews:
		crew.merge({"home": false, "treatment_cost": 30})
	_show(sim)
	return sim


func _down(sim: FakeSim, crew: int) -> void:
	sim.state.crews[crew - 1].health = 0


func _show(sim: FakeSim) -> void:
	sim.steps += 1
	_sim.advanced.emit(sim.steps)


func _event(event: Dictionary) -> void:
	_sim.event_received.emit(event.merged({"step": 1}))


func _was_sent(sim: FakeSim, order: Dictionary) -> bool:
	return sim.command.merged(order, true) == sim.command


func _notice() -> String:
	return hud.notice.find_children("*", "Label", true, false).reduce(
			func(all: String, label: Label) -> String: return all + label.text, "")


func _list_has(words: String) -> bool:
	return hud.targets.find_children("*", "Button", true, false).any(
			func(row: Button) -> bool: return words in row.text)
