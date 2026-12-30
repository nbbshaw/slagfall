extends "screen_test.gd"
## What the region screen says and draws about weather.

const FORECAST := {"kind": "acid_fog", "fall": 3, "is_here": false, "crew_damage_per_second": 3}


func _feature() -> WeatherFeature:
	return screen.get_node("Features").get_children().filter(
			func(feature: Node) -> bool: return feature is WeatherFeature)[0]


func _show(sim: FakeSim, weather: Dictionary) -> void:
	if weather.is_empty():
		sim.state.erase("weather")
	else:
		sim.state["weather"] = weather
	sim.steps += 1
	_sim.advanced.emit(sim.steps)


func _here() -> Dictionary:
	return FORECAST.merged({"is_here": true}, true)


func _hear(type: String, crew: int, more: Dictionary) -> void:
	_sim.event_received.emit({"type": type, "step": _sim.step(), "crew": crew, "x": 7000, "y": 9500}.merged(more))


func _times() -> Dictionary:
	var found := {}
	for crew: CrewInFog in _feature()._outside.values():
		found[crew.id] = crew.label.text
	return found


func test_nothing_shows_without_weather() -> void:
	var sim := _new_paused_run()
	_sim.advanced.emit(sim.steps)
	_check(not _control("WeatherPanel").visible, "no panel without weather")
	_check(_feature()._fog == null and not _feature().is_on(_sim.snapshot()), "and nothing is made for it")


func test_the_forecast_stands_beside_messages() -> void:
	var sim := _new_paused_run()
	_show(sim, FORECAST)
	_check(_control("WeatherPanel").is_visible_in_tree(), "the forecast shows")
	_check("fall 3" in _text("WeatherTitle") and "3 health" in _text("WeatherText"), "it says when and what: " + _text("WeatherText"))
	_hear("crew_awaits_treatment", 1, {"rare_metal_cost": 5})
	_check(_control("NoticePanel").visible and _control("WeatherPanel").visible, "a message does not replace it")
	_check(_feature()._fog.visible and _times().is_empty(), "the fog waits outside, and no crew has a time")


func test_fog_shows_how_long_each_crew_can_stay() -> void:
	var sim := _new_paused_run()
	sim.state.crews[0].health = 40
	sim.state.crews[1].merge({"task": "shelter", "x": 8192, "y": 8192, "target_x": 8192, "target_y": 8192}, true)
	_show(sim, _here())
	_check(_times() == {1: "1: 14 s", 3: "3: 34 s"}, "crews outside have a time, and sheltered ones none: %s" % [_times()])
	_check(_feature().labels()[0].text == "1: 14 s", "the shortest time keeps its place first")
	_check(_feature()._outside[1].label in view.feature_labels.call(), "other words keep clear of it")
	var crew: Dictionary = sim.state.crews[2]
	crew.merge({"x": 8192, "y": 6500}, true)
	_show(sim, _here())
	_check(_times().keys() == [1], "a working shield keeps the fog out")
	sim.state.shields[0].ready_at_step = sim.steps + 100
	_show(sim, _here())
	_check(_times().keys() == [1, 3], "one that is being set up does not")
	sim.state.crews[0].health = 0
	_show(sim, _here())
	_check(_times().keys() == [3], "a crew that is down has no time")
	_show(sim, {})
	_check(_times().is_empty() and not _control("WeatherPanel").visible, "all of it goes with the fog")


func test_clear_ground_is_where_the_rules_say() -> void:
	var sim := _new_paused_run()
	_show(sim, _here())
	_check(_feature()._fog._circles == [Vector3(128, 128, 10), Vector3(128, 93.75, 16)], "the shelter first, then the shield")
	sim.state.shields[0].health = 0
	_show(sim, _here())
	_check(_feature()._fog._circles.size() == 1, "a broken shield keeps nothing out")


func test_warnings_name_crews_together() -> void:
	var sim := _new_paused_run()
	_show(sim, _here())
	_hear("fog_endangers_crew", 1, {"seconds_left": 15})
	_hear("fog_endangers_crew", 2, {"seconds_left": 14})
	_check(_text("Notice") == "Anvil and Bellows can last 14 more seconds in the fog.", "one message for both: " + _text("Notice"))
	sim.steps += 1000
	_hear("fog_endangers_crew", 3, {"seconds_left": 15})
	_check(_text("Notice").begins_with("Crucible can"), "a later one has a message of its own")
	hud.notice.hide()
	_hear("fog_hurt_crew", 1, {"damage": 3, "health": 50})
	_check(not _control("NoticePanel").visible, "being hurt every second is not a message")
	_hear("fog_hurt_crew", 1, {"damage": 3, "health": 0})
	_check(_text("Notice") == "The fog brought Anvil down.", "going down is")


func test_the_report_says_what_fog_did() -> void:
	var sim := _new_paused_run()
	_show(sim, _here())
	_sim.event_received.emit({"type": "phase_started", "phase": "warning", "fall": 3, "step": 1, "ends_at_step": 900})
	_check(_feature().report(false).is_empty(), "nothing to tell yet")
	_hear("fog_hurt_crew", 1, {"damage": 3, "health": 3})
	_hear("fog_hurt_crew", 2, {"damage": 3, "health": 90})
	_hear("fog_hurt_crew", 1, {"damage": 3, "health": 0})
	_sim.event_received.emit({"type": "phase_started", "phase": "salvage", "fall": 3, "step": 1, "ends_at_step": 900})
	_check("Acid fog brought Anvil down.\nAcid fog hurt Bellows." in _text("ReportText"), "each crew once: " + _text("ReportText"))
	_sim.event_received.emit({"type": "phase_started", "phase": "warning", "fall": 4, "step": 1, "ends_at_step": 900})
	_check(_feature().report(false).is_empty(), "the next fall starts anew")


func test_the_map_list_tells_of_fog() -> void:
	var sim := _new_paused_run()
	_show(sim, FORECAST)
	var feature := _feature()
	_check("Acid fog comes" in feature.words_at("pad", Vector2i(8192, 8192)), "the pad says what comes")
	_check(feature.words_at("place", Vector2i(1000, 1000)).is_empty(), "no place is dangerous yet")
	sim.state.crews[0].health = 40
	_show(sim, _here())
	_check("Anvil can last about 10 more" in feature.words_at("pad", Vector2i(8192, 8192)), "times are rounded to 5 seconds")
	_check("hurts" in feature.words_at("place", Vector2i(1000, 1000)), "fog hurts in the open")
	_check("shield" in feature.words_at("place", Vector2i(8192, 6000)), "and not under a shield")


func test_a_new_run_forgets_the_weather() -> void:
	var sim := _new_paused_run()
	_show(sim, _here())
	_new_paused_run()
	_check(_feature()._fog == null and _times().is_empty() and not _control("WeatherPanel").visible, "nothing is left")
	# A run that is opened from a save in the middle of fog has no event for it.
	sim = _sim._sim
	_show(sim, _here())
	_check(_feature()._fog.visible and not _times().is_empty(), "fog shows without its event")


func test_it_fits_on_a_phone() -> void:
	var sim := _new_paused_run()
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		for factor: float in [1.0, 2.0]:
			TextSize.apply(tree, factor)
			tree.root.size = size
			var orders_at: Array[Rect2] = []
			for weather: Dictionary in [{}, _here()]:
				_show(sim, weather)
				for frame in 6:
					await tree.process_frame
				orders_at.append(_control("OrderScroll").get_global_rect())
			var width := _control("WeatherPanel").get_global_rect().size.x
			_check(width <= hud.safe_part().size.x, "the panel is no wider than %s at %sx" % [size, factor])
			_check(orders_at[0] == orders_at[1], "the orders stay where they are on %s at %sx" % [size, factor])
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)
