extends "screen_test.gd"
## What the region screen says and draws about weather.

const FORECAST := {"kind": "acid_fog", "fall": 3, "is_here": false, "crew_damage_per_second": 3}
const COLD := {"kind": "cold_snap", "fall": 3, "is_here": false, "cools_times_faster": 2, "gathered_times_faster": 2}
const GALE := {"kind": "gale", "fall": 3, "is_here": false, "blows_to": "south_east", "most_drift": 1536}
const FLARE := {"kind": "solar_flare", "fall": 3, "is_here": false, "outpost_power_percent": 50, "zone_radius_percent": 50}
const DUST := {"kind": "dust_storm", "fall": 3, "is_here": false, "cooling_percent": 115}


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


## The seconds on the badges that have any.
func _times() -> Dictionary:
	var found := {}
	for id: int in view._crews:
		if not view._crews[id].number.note.is_empty():
			found[id] = view._crews[id].number.note
	return found


func test_nothing_shows_without_weather() -> void:
	var sim := _new_paused_run()
	_sim.advanced.emit(sim.steps)
	_check(not _control("WeatherPanel").visible, "no panel without weather")
	_check(_feature()._ground == null and not _feature().is_on(_sim.snapshot()), "and nothing is made for it")


func test_the_forecast_stands_beside_messages() -> void:
	var sim := _new_paused_run()
	_show(sim, FORECAST)
	_check(_control("WeatherPanel").is_visible_in_tree(), "the forecast shows")
	_check("fall 3" in _text("WeatherTitle") and "3 health" in _text("WeatherText"), "it says when and what: " + _text("WeatherText"))
	_hear("crew_awaits_treatment", 1, {"rare_metal_cost": 5})
	_check(_control("NoticePanel").visible and _control("WeatherPanel").visible, "a message does not replace it")
	_check(_feature()._ground.visible and _times().is_empty(), "the fog waits outside, and no crew has a time")


func test_a_small_screen_hides_later_weather_while_slag_comes() -> void:
	var sim := _new_paused_run()
	for size: Vector2i in [Vector2i(916, 411), Vector2i(411, 916), Vector2i(1280, 720)]:
		tree.root.size = size
		for phase: String in ["calm", "warning", "fall", "salvage"]:
			sim.state.phase = phase
			_show(sim, FORECAST)
			_check(_control("WeatherPanel").visible == (size.y == 720 or phase in ["calm", "salvage"]), "the forecast in the %s at %s" % [phase, size])
		sim.state.phase = "warning"
		_show(sim, _here())
		_check(_control("WeatherPanel").visible, "weather that is here shows at %s" % size)
	tree.root.size = Vector2i(411, 916)
	TextSize.apply(tree, 2.0)
	_show(sim, _here())
	_check(not _control("WeatherPanel").visible, "but large text needs the room for the map")
	sim.state.phase = "calm"
	_show(sim, _here())
	_check(_control("WeatherPanel").visible, "until the slag is down")
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)


func test_fog_shows_how_long_each_crew_can_stay() -> void:
	var sim := _new_paused_run()
	sim.state.crews[0].health = 40
	sim.state.crews[1].merge({"task": "shelter", "x": 8192, "y": 8192, "target_x": 8192, "target_y": 8192}, true)
	_show(sim, _here())
	_check(_times() == {1: "14 s", 3: "34 s"}, "crews outside have a time, and sheltered ones none: %s" % [_times()])
	_check(view._crews[1].number.text.ends_with("1\u200214 s"), "after the crew's number")
	_check(view._crews[1].number.font_size_on_map().x > view._crews[2].number.font_size_on_map().x, "in a wider badge")
	_check("\n14 s, " in _text("Crew1") and "Safe" in _text("Crew2") and " s, " not in _text("Crew2"),
			"on the buttons before the task: " + _text("Crew1"))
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
	_check(_feature()._ground._circles == [Vector3(128, 128, 10), Vector3(128, 93.75, 16)], "the shelter first, then the shield")
	sim.state.shields[0].health = 0
	_show(sim, _here())
	_check(_feature()._ground._circles.size() == 1, "a broken shield keeps nothing out")


func test_blast_outlines_stay_free_of_marks() -> void:
	var sim := _new_paused_run()
	sim.state.zones.append({"zone": 1, "x": 6400, "y": 12800, "radius": 640, "likely_size": 2, "blast_radius": 1280})
	for weather: Dictionary in [_here(), COLD]:
		_show(sim, weather)
		var material: ShaderMaterial = _feature()._ground._material
		_check(material.get_shader_parameter("outline_count") == 1, "one outline in " + weather.kind)
		_check(material.get_shader_parameter("outline_circles")[0] == Vector4(100, 200, 30, 0), "it is the dashed one")


func test_a_cold_snap_shows_what_it_does() -> void:
	var sim := _new_paused_run()
	_show(sim, COLD)
	_check(_feature()._ground is ColdSnap, "it has a look of its own")
	_check("fall 3" in _text("WeatherTitle") and "2 times" in _text("WeatherText"), "it says when and what: " + _text("WeatherText"))
	_check("{" not in _feature().words_at("pad", Vector2i(8192, 8192)), "the list says it too")
	_show(sim, COLD.merged({"is_here": true}, true))
	_check(_times().is_empty(), "cold does not hurt crews")
	var material: ShaderMaterial = _feature()._ground._material
	_check(material.get_shader_parameter("clear_count") == sim.state.piles.size(), "no star lies on slag")
	sim.state["chains"] = {"pad": [], "works": [], "belts": [], "deposits": [{"id": 1, "goods": "sulphur", "left": 120, "radius": 300, "building": null, "x": 9000, "y": 9000}]}
	_show(sim, COLD.merged({"is_here": true}, true))
	_check(material.get_shader_parameter("clear_count") == sim.state.piles.size() + 1, "nor on a deposit")
	_check(_feature().words_at("place", Vector2i(1000, 1000)).is_empty(), "so no place is dangerous")
	_show(sim, _here())
	_check(_feature()._ground is AcidFog, "a later fall can bring another kind")


func test_cracked_slag_is_marked_until_it_is_gone() -> void:
	var sim := _new_paused_run()
	var pile: Dictionary = sim.state.piles[0]
	_show(sim, COLD.merged({"is_here": true}, true))
	_check(_feature()._cracked.is_empty(), "slag from before the cold is as ever")
	pile["cracked"] = true
	_show(sim, {})
	_check(_feature()._cracked.keys() == [pile.id], "the mark outlasts the cold")
	_check("Cracked" in orders._describe(pile), "a tap says so")
	_check("Cracked" in MapTargets.new()._pile(pile, _sim.snapshot(), 10), "and so does the list")
	sim.state.piles.erase(pile)
	_show(sim, {})
	_check(_feature()._cracked.is_empty(), "the mark goes with the slag")


func test_dust_hides_the_size_of_slag() -> void:
	var sim := _new_paused_run()
	var zone := {"zone": 1, "x": 6400, "y": 12800, "radius": 640, "likely_size": 3, "blast_radius": 1920}
	sim.state.zones.append(zone)
	_show(sim, DUST)
	_check(_feature()._ground is DustStorm and _control("WeatherPanel").visible, "it has a look and words of its own")
	_check("{" not in _feature().words_at("pad", Vector2i(8192, 8192)), "with nothing left to fill in")
	_check("arge" in view._zones[1].get_child(0).text, "before it comes, sizes are known")
	zone["size_unknown"] = true
	_show(sim, DUST.merged({"is_here": true}, true))
	_check(view._zones[1].get_child(0).text == "Size\nunknown", "the map names no size: " + view._zones[1].get_child(0).text)
	var words := MapTargets.new()._zone(zone, _sim.snapshot())
	_check("40 metres" in words and "is likely" not in words, "nor does the list: " + words)
	var pile: Dictionary = sim.state.piles[0]
	pile["dusted"] = true
	_check("dust" in orders._describe(pile) and "dust" in MapTargets.new()._pile(pile, _sim.snapshot(), 10), "slag says that dust covers it")


func test_a_gale_shows_which_way_slag_drifts() -> void:
	var sim := _new_paused_run()
	_show(sim, GALE)
	_check("fall 3" in _text("WeatherTitle") and "south-east" in _text("WeatherText") and "24 metres" in _text("WeatherText"),
			"it says when, which way and how far: " + _text("WeatherText"))
	var icon: Control = _control("WeatherPanel")._icon
	_check(is_equal_approx(icon.rotation, PI / 4.0), "the arrow in the panel points the same way")
	_check(_feature()._ground is Gale and "{" not in _feature().words_at("pad", Vector2i(8192, 8192)), "it has a look of its own")
	var arrow: Vector3 = _feature()._ground.marks[0].basis.x.normalized()
	_check(arrow.is_equal_approx(Vector3(1, 0, 1).normalized()), "and so do the arrows on the ground: %s" % arrow)
	_show(sim, GALE.merged({"blows_to": "west", "fall": 6}, true))
	_check(_feature()._ground.marks[0].basis.x.normalized().is_equal_approx(Vector3.LEFT), "a later gale can blow another way")


func test_a_gale_draws_out_landing_zones() -> void:
	var sim := _new_paused_run()
	var zone := {"zone": 1, "x": 3200, "y": 3200, "radius": 640, "likely_size": 2, "blast_radius": 1280, "drifts_to": {"x": 4480, "y": 3200}}
	sim.state.zones.append(zone)
	_show(sim, GALE.merged({"is_here": true, "blows_to": "east"}, true))
	var ring: ZoneRing = view._zones[1]
	_check(is_equal_approx(ring.position.x, 60.0) and is_equal_approx(ring.position.z, 50.0), "it lies halfway: %s" % ring.position)
	var material: ShaderMaterial = ring.material_override if ring.material_override != null else ring.mesh.material
	_check(material.get_shader_parameter("stretch") == Vector2(1, 0) and material.get_shader_parameter("drawn_to") == 2.0,
			"and reaches from one end to the other")
	var outline: ShaderMaterial = _feature()._ground._material
	_check(outline.get_shader_parameter("outline_ways")[0] == Vector4(20, 0, 0, 0), "arrows keep off the whole outline")
	var targets := MapTargets.new()
	var words := targets._zone(zone, _sim.snapshot())
	_check("20 metres east" in words, "the list says how far it may go: " + words)
	# The harm reaches 1920 from the line between 3200 and 4480.
	for at: Array in [[3200, true], [6300, true], [6500, false], [1200, false]]:
		var danger: String = targets._danger(_sim.snapshot(), "place", {"x": at[0], "y": 3200}, 0)
		_check(danger.is_empty() != at[1], "danger at %s is %s" % at)
	zone.radius = 0
	_show(sim, GALE.merged({"is_here": true, "blows_to": "east"}, true))
	words = targets._zone(zone, _sim.snapshot())
	_check("exactly" not in words and "20 metres east" in words, "the wind carries on what a beacon called: " + words)
	_check(view._zones[1] is not ZoneRing and view._zones[1].get_child(1) is ZoneRing, "only the outline of its blast is left")


func test_a_flare_says_how_long_it_weakens_the_outpost() -> void:
	var sim := _new_paused_run()
	sim.state["power"] = {"supply": 2, "needed": 2, "is_short": false, "short_damage_percent": 200}
	_show(sim, FLARE)
	_check(_feature()._ground is SolarFlare and "fall 3" in _text("WeatherTitle"), "it has a look and words of its own")
	_check("50% of its power" in _text("WeatherText") and "{" not in _text("WeatherText"), "it says what comes: " + _text("WeatherText"))
	sim.state.power.merge({"supply": 1, "is_short": true, "weakened_by_flare": true}, true)
	_show(sim, FLARE.merged({"is_here": true}, true))
	_check("50% of its power" in _text("WeatherText"), "and what it does once it is here: " + _text("WeatherText"))
	_check("achines" not in _text("WeatherText"), "without waves there are no machines to stop")
	sim.state["waves"] = {"here": null, "coming": null, "enemies": []}
	for is_here: bool in [false, true]:
		_show(sim, FLARE.merged({"is_here": is_here}, true))
		_check("Machines" in _text("WeatherText") and "Machines" in _feature().words_at("pad", Vector2i(8192, 8192)),
				"with waves it says that machines stop: " + _text("WeatherText"))
	_show(sim, COLD)
	_check("achines" not in _text("WeatherText"), "no other weather stops them")
	_show(sim, FLARE.merged({"is_here": true}, true))
	sim.state.erase("waves")
	var shortage := PowerPanel.new()
	_check("solar flare" in shortage.effect_of_another(sim.state.power) and "{" not in shortage.effect_of_another(sim.state.power),
			"also while the player places another shield: " + shortage.effect_of_another(sim.state.power))
	_check("1 of 2 shields" in shortage.effect(sim.state.power) and "solar flare" in shortage.effect(sim.state.power),
			"the panel for power gives the cause: " + shortage.effect(sim.state.power))
	_show(sim, {})
	_check(_control("WeatherPanel").visible and "over" in _text("WeatherTitle") and "next warning" in _text("WeatherText"),
			"the harm still shows in the calm after it: " + _text("WeatherText"))
	_check("next warning" in _feature().words_at("pad", Vector2i(8192, 8192)), "also in the list")
	var opened := WeatherFeature.new()
	_check(opened.is_on(_sim.snapshot()), "even in a run that is opened from a save only then")
	opened._panel.free()
	opened.free()
	sim.state.power.erase("weakened_by_flare")
	_check("Generators" in shortage.effect(sim.state.power), "without a flare, generators are the way out")
	shortage.free()
	_show(sim, {})
	_check(not _control("WeatherPanel").visible and _feature().words_at("pad", Vector2i(8192, 8192)).is_empty(), "then it is all over")


func test_nobody_calls_a_forecast_wrong_that_dust_hid() -> void:
	var moments := StoryMoments.new()
	moments.start_run(10)
	var zone := {"type": "zone_forecast", "zone": 1, "x": 1, "y": 1, "radius": 640, "likely_size": 3, "blast_radius": 1920}
	moments.for_tally(zone.merged({"size_unknown": true}), "")
	_check(moments._forecast.is_empty(), "dust gives no forecast")
	moments.for_tally(zone, "")
	_check(moments._forecast == {1: 3}, "a clear sky does")


func test_warnings_name_crews_together() -> void:
	var sim := _new_paused_run()
	_show(sim, _here())
	_hear("fog_endangers_crew", 1, {"seconds_left": 15})
	_hear("fog_endangers_crew", 2, {"seconds_left": 14})
	_check(_text("Notice") == "Flint and Ember can last 14 more seconds in the fog.", "one message for both: " + _text("Notice"))
	sim.steps += 1000
	_hear("fog_endangers_crew", 3, {"seconds_left": 15})
	_check(_text("Notice").begins_with("Rook can"), "a later one has a message of its own")
	hud.notice.hide()
	_hear("fog_hurt_crew", 1, {"damage": 3, "health": 50})
	_check(not _control("NoticePanel").visible, "being hurt every second is not a message")
	_hear("fog_hurt_crew", 1, {"damage": 3, "health": 0})
	_check(_text("Notice") == "The fog brought Flint down.", "going down is")


func test_the_report_says_what_fog_did() -> void:
	var sim := _new_paused_run()
	_show(sim, _here())
	_sim.event_received.emit({"type": "phase_started", "phase": "warning", "fall": 3, "step": 1, "ends_at_step": 900})
	_check(_feature().report(false).is_empty(), "nothing to tell yet")
	_hear("fog_hurt_crew", 1, {"damage": 3, "health": 3})
	_hear("fog_hurt_crew", 2, {"damage": 3, "health": 90})
	_hear("fog_hurt_crew", 1, {"damage": 3, "health": 0})
	_sim.event_received.emit({"type": "phase_started", "phase": "salvage", "fall": 3, "step": 1, "ends_at_step": 900})
	_check("Acid fog brought Flint down.\nAcid fog hurt Ember." in _text("ReportText"), "each crew once: " + _text("ReportText"))
	_check("2 losses" in _text("ReportTitle"), "the title counts both: " + _text("ReportTitle"))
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
	_check("Flint can last about 10 more" in feature.words_at("pad", Vector2i(8192, 8192)), "times are rounded to 5 seconds")
	_check("hurts" in feature.words_at("place", Vector2i(1000, 1000)), "fog hurts in the open")
	_check("shield" in feature.words_at("place", Vector2i(8192, 6000)), "and not under a shield")


func test_a_new_run_forgets_the_weather() -> void:
	var sim := _new_paused_run()
	_show(sim, _here())
	_new_paused_run()
	_check(_feature()._ground == null and _times().is_empty() and not _control("WeatherPanel").visible, "nothing is left")
	# A run that is opened from a save in the middle of fog has no event for it.
	sim = _sim._sim
	_show(sim, _here())
	_check(_feature()._ground.visible and not _times().is_empty(), "fog shows without its event")


func test_it_fits_on_a_phone() -> void:
	var sim := _new_paused_run()
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		for factor: float in [1.0, 2.0]:
			TextSize.apply(tree, factor)
			tree.root.size = size
			var orders_at: Array[Rect2] = []
			for weather: Dictionary in [{}, _here(), GALE, FLARE]:
				_show(sim, weather)
				for frame in 6:
					await tree.process_frame
				orders_at.append(_control("OrderScroll").get_global_rect())
			var width := _control("WeatherPanel").get_global_rect().size.x
			_check(width <= hud.safe_part().size.x, "the panel is no wider than %s at %sx" % [size, factor])
			_check(orders_at[0] == orders_at[1] and orders_at[0] == orders_at[2] and orders_at[0] == orders_at[3], "the orders stay where they are on %s at %sx" % [size, factor])
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)
