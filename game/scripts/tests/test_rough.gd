extends "screen_test.gd"
## Landing zones that show as a rough area first, and exactly only seconds before their slag lands.

const AREA := {"zone": 1, "x": 9000, "y": 9000, "radius": 1536, "likely_size": 1, "blast_radius": 512, "rough": true}


func _feature() -> RoughFeature:
	return screen.find_children("*", "RoughFeature", true, false)[0]


func _show(sim: FakeSim) -> void:
	sim.steps += 1
	_sim.advanced.emit(sim.steps)
	await tree.process_frame


func _exact(sim: FakeSim, zone: int, seconds: int) -> Dictionary:
	var exact := {"zone": zone, "x": 9000, "y": 9000, "radius": 768, "likely_size": 1, "blast_radius": 512,
			"lands_at_step": sim.steps + 1 + seconds * sim.steps_per_second()}
	sim.state.zones = [exact]
	return exact


func test_an_area_looks_unlike_a_zone() -> void:
	var sim := _new_paused_run()
	_check(not _feature().is_on(_sim.snapshot()), "nothing changes without rough areas")
	sim.state.zones = [AREA]
	_sim.event_received.emit({"type": "phase_started", "step": sim.steps, "phase": "warning", "fall": 2, "ends_at_step": 999})
	_check(_text("Notice") == tr(RoughFeature.warning_words()), "the warning says what the dots mean: " + _text("Notice"))
	_check(RoughFeature.warning_words({"narrows": {"on": true}}) == "rough.warning.narrows" and RoughFeature.warning_words({"narrows": {"on": false}}) == "rough.warning", "also when they narrow down")
	await _show(sim)
	_check(view._zones[1] is RoughArea and view._zones[1].get_child_count() == 1, "dots, without a line for where it hurts")
	var area: Node3D = view._zones[1]
	_check((area.get_child(0) as MapLabel).text.begins_with("Area") and "small" in area.get_child(0).text, "and it says so: " + area.get_child(0).text)
	_exact(sim, 1, 10)
	await _show(sim)
	var zone: ZoneRing = view._zones[1]
	_check(zone.get_child(1) is ZoneRing, "then the usual ring takes its place")
	_check(zone.get_child(0).text.begins_with("10 s") and "Small" in zone.get_child(0).text, "with its seconds: " + zone.get_child(0).text)
	sim.steps += 4 * sim.steps_per_second()
	await _show(sim)
	_check(view._zones[1] == zone and zone.get_child(0).text.begins_with("6 s"), "which count down: " + zone.get_child(0).text)


func test_a_crew_has_to_leave() -> void:
	var sim := _new_paused_run()
	sim.state.shields[0].health = 0
	sim.state.crews[0].merge({"x": 9100, "y": 9000, "task": "move"}, true)
	sim.state.crews[1].merge({"x": 9200, "y": 9000, "task": "move"}, true)
	sim.state.zones = [AREA]
	await _show(sim)
	var exact := _exact(sim, 1, 10)
	await _show(sim)
	for crew in [1, 2]:
		_sim.event_received.emit({"type": "crew_in_zone", "step": sim.steps, "crew": crew, "zone": 1, "x": 9100, "y": 9000, "lands_at_step": exact.lands_at_step})
	_check("Flint and " in _text("Notice"), "one message names all: " + _text("Notice"))
	AccessOptions.pause_to_leave = true
	_sim.event_received.emit({"type": "crew_in_zone", "step": sim.steps, "crew": 1, "zone": 1, "x": 9100, "y": 9000, "lands_at_step": exact.lands_at_step})
	await tree.process_frame
	AccessOptions.pause_to_leave = false
	_check(_text("Notice").begins_with("Paused.") and "Flint" in _text("Notice"), "a player who pauses for it reads that it is paused: " + _text("Notice"))
	await _show(sim)
	for crew in [1, 2]:
		_check("Run" in _text("Crew%d" % crew).get_slice("\n", 0) and "Run" in view._crews[crew].number.note, "its button and its badge say so: " + _text("Crew%d" % crew))
	_check("Run" not in _text("Crew3"), "another crew's do not")
	_check(hud.notice.is_visible_in_tree(), "the message stays for a player who does nothing")
	orders.toggle_crew(1)
	_check(not hud.notice.is_visible_in_tree() and orders.chosen_crew() == 1, "choosing one shows the map at once, without a hint")
	orders.clear()
	orders.toggle_crew(3)
	_check(hud.notice.is_visible_in_tree(), "one that is safe still gets its hint")
	orders.clear()
	hud.notice.hide()
	sim.state.crews[0].x = 9000 + 768 + 600
	sim.state.crews[1].merge({"x": 8192, "y": 8192, "target_x": 8192, "target_y": 8192, "task": "shelter"}, true)
	await _show(sim)
	_check("Run" not in _text("Crew1") and "Run" not in _text("Crew2"), "until it is out of reach or safe")
	sim.state.crews[0].x = 9100
	sim.state.shields[0].merge({"x": 9000, "y": 9000, "health": 50}, true)
	await _show(sim)
	_check("Run" not in _text("Crew1"), "a working shield is safe too")
	sim.state.shields[0].health = 0
	await _show(sim)
	_check("Run" in _text("Crew1"), "but not once it is broken")
	sim.state.crews[0].health = 0
	await _show(sim)
	_check("Down" in _text("Crew1") and "Run" not in _text("Crew1"), "nobody tells a crew that is down to run")
	sim.state.crews[0].health = 60
	await _show(sim)
	for spec: Array in [[Vector2i(640, 360), 2.0], [Vector2i(360, 640), 2.0], [Vector2i(360, 640), 1.0], [Vector2i(916, 411), 1.0]]:
		tree.root.size = spec[0]
		TextSize.apply(tree, spec[1])
		for frame in 8:
			await tree.process_frame
		var button: CrewButton = _control("Crew1")
		_check("Run" in button.words and button.width_for(button.words) <= button.size.x + 1.0, "it is whole at %s, %d%% text: %s, %s" % [spec[0], spec[1] * 100, button.words, button.size])
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)
	_feature().clear()
	await _show(sim)
	_check("Run" in _text("Crew1"), "a run that was saved then still says so once it goes on")
	sim.state.zones = []
	await _show(sim)
	_check("Run" not in _text("Crew1") and _feature()._told.is_empty(), "and nothing is left once the slag is down")
	_feature().clear()


func test_areas_that_overlap_are_one() -> void:
	var sim := _new_paused_run()
	var at := func(zone: int, x: int, more := {}) -> Dictionary: return AREA.merged({"zone": zone, "x": x}, true).merged(more, true)
	sim.state.zones = [at.call(1, 6000), at.call(2, 8000, {"likely_size": 3}), at.call(3, 10000), at.call(4, 14500)]
	await _show(sim)
	_check(view._zones.size() == 2 and -1 in view._zones and 4 in view._zones, "three in a row are one, and a lone one stays: %s" % [view._zones.keys()])
	var joined: RoughArea = view._zones[-1]
	_check(joined.get_child(0).text == "3 pieces,\nup to large", "one label tells of all: " + joined.get_child(0).text)
	_check((joined.material_override as ShaderMaterial).get_shader_parameter("parts") == 3, "the shape knows its parts")
	var ends := [1, 2, 3, 4].map(func(likely: int) -> String: return RoughArea.words(2, likely).get_slice("up to ", 1))
	_check(ends == ["medium", "large", "large", "huge"], "it names the largest that may come, as a lone area does: %s" % [ends])
	var was := joined
	await _show(sim)
	_check(view._zones[-1] == was, "it is not made again with every step")
	sim.state.zones[1].merge({"rough": false, "radius": 768, "lands_at_step": sim.steps + 90}, true)
	await _show(sim)
	_check(view._zones.size() == 4 and 2 in view._zones and view._zones[2].get_child(1) is ZoneRing, "an exact one leaves it: %s" % [view._zones.keys()])
	sim.state.zones = [at.call(1, 6000), at.call(2, 8000, {"likely_size": 0, "size_is_known": false})]
	sim.state.zones[0].drifts_to = {"x": 6400, "y": 9400}
	await _show(sim)
	_check(-1 in view._zones, "also in a gale: " + view._zones[-1].get_child(0).text)
	sim.state.zones = []
	await _show(sim)
	_check(view._zones.is_empty(), "and it goes when they do")


func _setting(zone: int, setting: String) -> Variant:
	return ((view._zones[zone] as RoughArea).material_override as ShaderMaterial).get_shader_parameter(setting)


## The area that is drawn for a zone, in units of the map.
func _drawn(zone: int) -> Dictionary:
	return view._areas_shown[zone].now


func test_an_area_fades_in_and_narrows_down() -> void:
	var sim := _new_paused_run()
	var second := sim.steps_per_second()
	sim.state.zones = [AREA.duplicate()]
	await _show(sim)
	var area: RoughArea = view._zones[1]
	_check(_setting(1, "shown") < 0.5, "it starts out faint: %s" % [_setting(1, "shown")])
	await tree.create_timer(RoughArea.FADE_TIME + 0.2).timeout
	_check(_setting(1, "shown") == 1.0, "and shows fully soon, also in a pause")
	sim.state.zones = [AREA.merged({"x": 9300, "y": 8900, "radius": 1152}, true)]
	await _show(sim)
	_check(_drawn(1).radius == 1536, "nothing jumps: %s" % [_drawn(1)])
	sim.steps += int(RoughArea.GLIDE_TIME * second / 2.0)
	await _show(sim)
	var now := _drawn(1)
	_check(now.radius > 1152 and now.radius < 1536 and now.x > 9000 and now.x < 9300, "it is on its way: %s" % [now])
	_check(Vector2(now.x, now.y).distance_to(Vector2(9300, 8900)) + 1152 <= now.radius + 2.0, "and holds all of the new one")
	sim.steps += int(RoughArea.GLIDE_TIME * second)
	await _show(sim)
	_check(_drawn(1).radius == 1152 and _drawn(1).x == 9300, "it gets there: %s" % [_drawn(1)])
	_check(view._zones[1] == area, "without being made anew")
	var words: Node3D = area.get_child(0)
	_check(words.global_position.distance_to(Ground.to_world(9300, 8900)) < 1.5, "its words come along: %s" % [words.global_position])
	Motion.reduced = true
	sim.state.zones = [AREA.merged({"x": 9400, "y": 8900, "radius": 900}, true)]
	await _show(sim)
	Motion.reduced = false
	_check(_drawn(1).radius == 900, "with less motion it jumps")
	sim.state.zones = [AREA.merged({"x": 3000, "y": 3000}, true)]
	await _show(sim)
	_check(_drawn(1).x == 3000 and view._zones[1] != area, "so does one that is somewhere else")


func test_areas_part_as_they_narrow_down() -> void:
	var sim := _new_paused_run()
	var far: Dictionary = AREA.merged({"zone": 2, "x": 11000}, true)
	sim.state.zones = [AREA, far]
	await _show(sim)
	_check(view._zones.keys() == [-1], "one shape: %s" % [view._zones.keys()])
	await tree.create_timer(RoughArea.FADE_TIME + 0.2).timeout
	sim.state.zones = [AREA.merged({"x": 8700, "radius": 900}, true), far.merged({"x": 11300, "radius": 900}, true)]
	await _show(sim)
	await _show(sim)
	_check(view._zones.keys() == [-1], "still one while what is drawn overlaps: %s" % [view._zones.keys()])
	sim.steps += 3 * sim.steps_per_second()
	await _show(sim)
	await _show(sim)
	_check(view._zones.size() == 2 and -1 not in view._zones, "then two: %s" % [view._zones.keys()])
	_check(_drawn(1).radius > 900, "which go on from where they were: %s" % [_drawn(1)])
	_check(_setting(1, "shown") == 1.0, "and do not fade in again")


func test_an_arrow_counts_every_piece() -> void:
	tree.root.size = Vector2i(640, 360)
	var sim := _new_paused_run()
	sim.state.zones = [1, 2, 3].map(func(zone: int) -> Dictionary: return AREA.merged({"zone": zone, "x": 14000 + 300 * zone, "y": 8192}, true))
	_camera.go_to(Ground.to_world(8192, 8192))
	_camera.zoom_at(Vector2(tree.root.size) / 2.0, 0.4)
	_camera.look_at_ground(Ground.to_world(8192, 8192))
	await _show(sim)
	(_main.frame_saver as FrameSaver).wake()
	await tree.process_frame
	await tree.process_frame
	var arrows := hud.pointers._arrows.filter(func(arrow: Control) -> bool: return arrow.visible)
	_check(arrows.size() == 1 and "3 pieces" in arrows[0].tooltip_text, "areas out of view that are drawn as one: %s" % [arrows.map(func(arrow: Control) -> String: return arrow.tooltip_text)])
	tree.root.size = Vector2i(1280, 720)


func test_sizes_can_be_read_in_large_text() -> void:
	var sim := _new_paused_run()
	sim.state.phase = "warning"
	sim.state.zones = range(3).map(func(index: int) -> Dictionary: return {"zone": index + 1, "x": 7000 + index * 1300, "y": 7600 + index * 500,
			"radius": 768, "likely_size": index + 1, "blast_radius": 512})
	for spec: Array in [[Vector2i(640, 360), 2.0], [Vector2i(360, 640), 2.0]]:
		tree.root.size = spec[0]
		TextSize.apply(tree, spec[1])
		await _show(sim)
		for frame in 6:
			await tree.process_frame
		sim.steps += 1
		_sim.advanced.emit(sim.steps)
		# A message leaves no room at all for a few seconds.
		hud.notice.hide()
		# Otherwise nothing moves while the run is paused.
		FrameSaver.saving = false
		view._spread_labels()
		var covers := hud.covers()
		for zone: int in view._zones:
			var label: MapLabel = view._zones[zone].get_child(0)
			var rect := label._rect_on_screen(_camera)
			_check("?" in label.text and not "\n" in label.text, "short words: " + label.text)
			if tree.root.get_visible_rect().has_point(_camera.unproject_position(label.global_position)):
				_check(not covers.any(func(part: Rect2) -> bool: return part.grow(-1.0).intersects(rect)), "zone %d shows at %s: %s" % [zone, spec[0], rect])
	TextSize.apply(tree, 1.0)


func test_words_of_an_area_take_no_tap() -> void:
	var sim := _new_paused_run()
	sim.state.zones = [AREA.merged({"zone": 1, "x": 6000, "y": 6000}, true), AREA.merged({"zone": 2, "x": 7000, "y": 6000}, true)]
	await _show(sim)
	await _tap(_centre("Crew1"))
	await _tap(_on_screen(6000, 6000))
	_check(sim.command.type == "gather", "a pile under a joined area can be tapped: %s" % [sim.command])


func test_both_metals_rise_together() -> void:
	_new_paused_run()
	for second in 2:
		_sim.event_received.emit({"type": "metal_gathered", "step": 1, "crew": 1, "pile": 1, "x": 9000, "y": 9000, "metal": 2, "rare_metal": 3})
	var words: Array = view._rising.filter(func(label: Variant) -> bool: return is_instance_valid(label)).map(func(label: MapLabel) -> String: return label.text)
	_check(words == ["+4, +◆6 rare"], "one line tells of both: %s" % [words])
