extends "screen_test.gd"
## The player sees a wave coming, every enemy with its health, and why the clock waits.

const ROUTE := [{"x": 128, "y": 8192}, {"x": 4096, "y": 8192}, {"x": 8192, "y": 8192}]


func test_nothing_shows_without_it() -> void:
	_new_paused_run()
	await _frames()
	_check(not _control("WavesPanel").visible, "a run without waves has no panel for them")
	_check(not _feature()._route_coming.visible, "and no route")


func test_a_wave_is_announced() -> void:
	var sim := _wave_run()
	sim.state.waves.coming = _wave(2, "in_calm", 4, 4)
	_show(sim)
	_check(_control("WavesPanel").visible and "4 machines come in the calm before fall 2" in _text("WavesWords"), "when and how many: " + _text("WavesWords"))
	var route := _feature()._route_coming
	_check(route.visible and route.places.size() > 10, "its way is drawn")
	_check(route.places[0].basis.z.normalized().is_equal_approx(Vector3.RIGHT), "and points to the pad")
	_check(route.places[-1].origin.distance_to(Ground.to_world(8192, 8192)) > 10.0, "but never lies on it")
	_check("west of the outpost" in _feature().words_at("pad", Vector2i.ZERO), "the list says where from")
	_check("past here" in _feature().words_at("place", Vector2i(3000, 8300)), "and which ground it passes")
	_check(_feature().words_at("place", Vector2i(3000, 12000)).is_empty(), "but nothing of the rest")
	sim.state.waves.coming = _wave(1, "through_the_fall", 9, 9, true)
	_show(sim)
	_check("Last stand, this fall: 9" in _text("WavesWords"), "the last stand has its name")
	_event({"type": "wave_forecast", "fall": 2, "timing": "through_the_fall", "kind": "marcher", "count": 6, "x": 128, "y": 8192})
	_check("6 machines come in fall 2" in _text("Notice"), "a message says it once, with the number of the fall")
	_event({"type": "wave_forecast", "fall": 2, "timing": "through_the_fall", "kind": "marcher", "count": 1, "x": 128, "y": 8192})
	_check("1 machine comes in fall 2" in _text("Notice"), "and it can be a single one: " + _text("Notice"))
	screen.get_node("Hud").notice.show_notice("You called it")
	_event({"type": "wave_forecast", "fall": 1, "last_stand": true, "timing": "through_the_fall", "kind": "marcher", "count": 8, "x": 128, "y": 8192})
	_check(_text("Notice") == "You called it", "but not in place of the answer to a call: " + _text("Notice"))


func test_it_says_why_fewer_come() -> void:
	var sim := _wave_run()
	sim.state.waves.coming = _wave(2, "in_calm", 2, 2)
	_show(sim)
	_event({"type": "wave_forecast", "fall": 2, "timing": "in_calm", "kind": "marcher", "count": 2, "x": 128, "y": 8192})
	_event({"type": "waves_weakened"})
	_check("stopped working" in _text("Notice"), "the reason is the message that stays: " + _text("Notice"))
	_check("stopped working" in _feature().report(false), "and it is in the report of the fall")


func test_enemies_are_drawn() -> void:
	var sim := _enemies_run()
	var shapes := _feature()._shapes
	_check(shapes._bodies["marcher"].multimesh.visible_instance_count == 3, "one shape for each")
	_check(is_equal_approx(shapes._enemies[2].health, 0.5), "with the health it has left")
	_check("Wave: 5 of 6" in _text("WavesWords"), "those to come or out of view count as left: " + _text("WavesWords"))
	sim.state.waves.enemies[0].x += 100
	sim.steps += 1
	_show(sim)
	shapes.draw(0.5, 0.0)
	_check(is_equal_approx(shapes.place_of(1).x, Ground.to_world(3050, 0).x), "they move smoothly between steps")
	sim.state.waves.enemies.remove_at(0)
	_show(sim)
	shapes.draw(1.0, 0.0)
	_check(shapes._bodies["marcher"].multimesh.visible_instance_count == 2, "one that is gone is not drawn")


func test_they_stand_side_by_side_at_the_pad() -> void:
	var sim := _wave_run()
	sim.state.waves.here = _wave(1, "in_calm", 40, 0)
	for id in range(1, 41):
		sim.state.waves.enemies.append(_enemy(id, 7552, true))
	_show(sim)
	var shapes := _feature()._shapes
	shapes.draw(1.0, 100.0)
	var least := INF
	for one in range(1, 41):
		for other in range(one + 1, 41):
			least = minf(least, shapes.place_of(one).distance_to(shapes.place_of(other)))
	_check(least > 3.5, "no two stand in each other: %s" % least)
	shapes.draw(1.0, 0.1)
	_check(not shapes._settling, "and then they stand still")
	var thing: Dictionary = _feature().things(sim.snapshot())[20]
	_check(Ground.to_world(thing.x, thing.y).distance_to(shapes.place_of(thing.id)) < 0.1, "they are touched where they are drawn")


func test_the_list_and_orders() -> void:
	var sim := _enemies_run()
	hud.targets.open()
	await _frames()
	var rows := hud.targets._things.get_children().map(func(row: Button) -> String: return row.text)
	var machines := rows.filter(func(row: String) -> bool: return "Machine" in row)
	_check(machines.size() == 3 and "50 of 100" in machines[1], "each has a row with its health")
	hud.targets.close()
	var things := _feature().things(sim.snapshot())
	things[0]["feature"] = _feature()
	orders.pick(things[0])
	_check("stands still near it" in _text("Notice"), "touching one says how to fight it")
	orders.toggle_crew(1)
	orders.pick(things[0])
	_check(sim.command.type == "move_crew" and sim.command.crew == 1, "a chosen crew goes to fight it")
	var way: float = sim.command.x - 3000
	var walk := Vector2(sim.command.x, sim.command.y).distance_to(Vector2(7000, 9500))
	_check(way > 0 and walk <= way and sim.command.y == 8192, "to a place on its way that the crew reaches first: %s, %s" % [way, walk])
	orders.clear()


func test_a_crew_too_far_away_goes_to_the_pad() -> void:
	var place := WaveRoute.ahead_of(ROUTE, Vector2(7000, 8192), Vector2(16000, 8192), 640)
	_check(place.is_equal_approx(Vector2(7552, 8192)), "the last place on the way is the edge of the pad")


func test_hits_and_wrecks() -> void:
	var sim := _enemies_run()
	var shapes := _feature()._shapes
	_event({"type": "enemy_hit_crew", "enemy": 1, "crew": 1, "x": 3100, "y": 8192, "damage": 5, "health": 95})
	_event({"type": "enemy_hurt", "enemy": 2, "crew": 2, "zone": null, "x": 2400, "y": 8192, "damage": 3, "health": 47})
	_event({"type": "enemy_hurt", "enemy": 2, "crew": null, "zone": 4, "x": 2400, "y": 8192, "damage": 50, "health": 0})
	_check(shapes._hits.size() == 2, "crews and enemies have a line to what they hit, and slag has none")
	_event({"type": "enemy_hit_crew", "enemy": 1, "crew": 1, "x": 3100, "y": 8192, "damage": 5, "health": 90})
	_check(shapes._hits.size() == 2, "there is never more than one for each")
	_event({"type": "wall_struck", "side": 4, "enemy": 3, "x": 7424, "y": 8192, "damage": 1, "health": 59})
	_check(shapes._hits.size() == 3, "one that a wall holds up has a line to it too")
	_event({"type": "gun_fired", "building": 1, "x": 5000, "y": 8192, "enemy": 2, "enemy_x": 2400, "enemy_y": 8192, "damage": 20})
	_check(shapes._hits.size() == 4, "and so has a gun that shoots")
	_event({"type": "gun_fired", "building": 2, "x": 5200, "y": 8192, "enemy": 2, "enemy_x": 2400, "enemy_y": 8192, "damage": 40, "loaded": true})
	_check(shapes._hits["gun 2"].strong and not shapes._hits["gun 1"].strong, "a loaded one has a stronger line")
	shapes._process(0.7)
	shapes._process(0.1)
	_event({"type": "enemy_wrecked", "enemy": 2, "kind": "marcher", "crew": null, "zone": 4, "x": 2400, "y": 8192})
	_check(shapes._wrecks["marcher"].multimesh.visible_instance_count == 1, "a wreck stays for a moment")
	shapes._process(1.1)
	_check(shapes._hits.is_empty(), "the lines go")
	shapes._process(4.0)
	_check(shapes._wrecks["marcher"].multimesh.visible_instance_count == 0 and not shapes.is_processing(), "then the wreck, and nothing runs on")
	_event({"type": "enemy_hit_crew", "enemy": 99, "crew": 1, "x": 3100, "y": 8192, "damage": 5, "health": 0})
	_check("knocked out Flint" in _text("Notice"), "a crew that goes down is told, also by an enemy that is not drawn")
	_show(sim)


func test_the_clock_waits() -> void:
	var sim := _enemies_run()
	sim.phase_ends = sim.steps + 1
	sim.state.waves.phase_waits_until_step = sim.steps + 45 * sim.steps_per_second()
	_show(sim)
	_check("Waiting for the wave: 0:45" in hud.status.phase_text(), "it says why, and for how long: " + hud.status.phase_text())
	sim.phase_ends = sim.steps + 100
	_show(sim)
	_check("warning in 0:05" in hud.status.phase_text(), "before that, the clock runs as usual")
	sim.phase_ends = sim.steps + 1
	sim.state.phase = "salvage"
	_show(sim)
	_check("Run ends after the wave" in hud.status.phase_text(), "the end of the run waits too")


func test_the_list_says_that_a_flare_stopped_a_machine() -> void:
	var walking := _enemy(1, 3000)
	_check("stopped" not in WaveWords.enemy(walking), "it walks")
	var words := WaveWords.enemy(walking.merged({"stopped": true}))
	_check("solar flare" in words and "100 of 100" in words, "it stands: " + words)


func test_what_crews_can_do_about_machines_at_the_pad() -> void:
	var sim := _enemies_run()
	var crew: Dictionary = sim.state.crews[0]
	sim.state.waves.enemies = [_enemy(1, 7552, true)]
	const SEND := "Send a crew to them."
	const HIDING := "Crews in the shelter don't fight."
	# Each is the phase, a crew's place, task and health, and what the message ends with.
	for case: Array in [
		["calm", 8192, "idle", 100, SEND], ["calm", 7800, "idle", 100, ""], ["calm", 7800, "idle", 0, SEND],
		["salvage", 8192, "shelter", 100, SEND], ["warning", 7800, "idle", 100, ""], ["warning", 8192, "idle", 100, ""],
		["warning", 8192, "shelter", 100, HIDING], ["fall", 8192, "shelter", 100, HIDING],
	]:
		sim.state.phase = case[0]
		crew.merge({"x": case[1], "y": 8192, "task": case[2], "health": case[3], "target_x": case[1], "target_y": 8192}, true)
		_show(sim)
		_event({"type": "wave_started", "fall": 3, "count": 6, "timing": "through_fall"})
		_event({"type": "enemy_reached_pad", "enemy": 1, "x": 7552, "y": 8192})
		_check(_text("Notice") == ("The machines are at the outpost and take it apart. " + case[4]).strip_edges(), "%s: %s" % [case, _text("Notice")])
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		tree.root.size = size
		TextSize.apply(tree, 2.0)
		await _frames()
		_check(hud.safe_part().encloses(hud.notice.get_global_rect()) and not hud.notice.get_global_rect().intersects(hud.get_node("%TopScroll").get_global_rect()),
				"with large text it fits under the clock at %s" % size)
	TextSize.apply(tree, 1.0)


func test_crews_that_go_to_fight_by_themselves_are_named() -> void:
	var sim := _enemies_run()
	sim.state.phase = "calm"
	_show(sim)
	var names: Array = sim.state.crews.map(func(crew: Dictionary) -> String: return crew.name)
	var go := func(crews: Array, reached: bool) -> void:
		if reached:
			_event({"type": "wave_started", "fall": 3, "count": 6, "timing": "through_fall"})
			_event({"type": "enemy_reached_pad", "enemy": 1, "x": 7552, "y": 8192})
		for crew: int in crews:
			_event({"type": "crew_defends", "crew": crew, "enemy": 1, "x": 7552, "y": 8192})
		_show(sim)
	const AT_PAD := "The machines are at the outpost and take it apart. "
	go.call([1], true)
	_check(_text("Notice") == AT_PAD + "%s goes to fight them." % names[0], "one crew: " + _text("Notice"))
	go.call([2], false)
	_check(_text("Notice") == "%s goes to fight the machines at the outpost." % names[1], "one that goes later: " + _text("Notice"))
	go.call([1, 3], false)
	_check(_text("Notice") == "%s and %s go to fight the machines at the outpost." % [names[0], names[2]], "two in one message: " + _text("Notice"))
	go.call([1, 2, 3], true)
	_check(_text("Notice") == AT_PAD + "%s, %s and %s go to fight them." % names, "all of them: " + _text("Notice"))
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		tree.root.size = size
		TextSize.apply(tree, 2.0)
		await _frames()
		_check(hud.safe_part().encloses(hud.notice.get_global_rect()) and not hud.notice.get_global_rect().intersects(hud.get_node("%TopScroll").get_global_rect()),
				"with large text it fits under the clock at %s: %s" % [size, hud.notice.get_global_rect()])
	TextSize.apply(tree, 1.0)
	sim.state.crews[2].task = "defend"
	_show(sim)
	go.call([], true)
	_check(_text("Notice") == AT_PAD.strip_edges(), "nobody has to be sent while one is on its way: " + _text("Notice"))
	for key: String in ["screen.crew.task.defend", "screen.crew.short.defend", "accessibility.crew.defend"]:
		_check(tree.root.tr(key) != key, "there are words for " + key)


func test_the_report_says_what_they_did() -> void:
	_enemies_run()
	_event({"type": "phase_started", "phase": "warning", "fall": 3})
	_event({"type": "enemy_reached_pad", "enemy": 1, "x": 7552, "y": 8192})
	_check("at the outpost" in _text("Notice"), "the first at the pad is told")
	for left: int in [99, 98]:
		_event({"type": "enemy_hit_pad", "enemy": 1, "x": 7552, "y": 8192, "damage": 1, "health": left})
	_event({"type": "enemy_hit_crew", "enemy": 1, "crew": 2, "x": 3100, "y": 8192, "damage": 5, "health": 0})
	_event({"type": "wave_beaten", "fall": 3, "count": 6, "wrecked_by_slag": 2})
	_check("2 of them by slag" in _text("Notice"), "a beaten wave is told")
	_event({"type": "phase_started", "phase": "salvage", "fall": 3})
	_check("2 losses" in _text("ReportTitle"), "what they did are losses: " + _text("ReportTitle"))
	var words := _text("ReportText")
	_check("took 2 health" in words and "knocked out Ember" in words and "wave is beaten" in words, "the report says which: " + words)
	_check("Nothing was hurt" not in words, "and not that nothing happened")
	_event({"type": "run_ended", "outcome": "pad_lost", "fall": 3, "rare_metal": 0, "rare_metal_gathered": 0})
	_check("in this run" in _text("ReportText") and "never hurt" not in _text("ReportText"), "so does the last one")


func test_small_screens_leave_out_a_wave_that_is_far() -> void:
	var sim := _enemies_run()
	sim.state.waves.coming = _wave(2, "in_calm", 8, 8)
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360), Vector2i(1280, 720)]:
		tree.root.size = size
		await _frames()
		sim.state.phase = "calm"
		_show(sim)
		var words := _text("WavesWords")
		_check("Wave: " in words, "the wave that is here is always told: " + words)
		_check(("in the calm before fall" in words) == (size.x == 1280), "the one after the fall only with room: %s: %s" % [size, words])
		_check("in the calm before fall" in _feature().words_at("pad", Vector2i.ZERO), "the list of the map always has it")
		sim.state.phase = "fall"
		_show(sim)
		_check("in the calm before fall" in _text("WavesWords"), "once slag comes down, it is the next thing to come")
	sim.state.waves.here = null
	sim.state.phase = "calm"
	_show(sim)
	_check(_control("WavesPanel").visible, "a large screen shows it alone")
	tree.root.size = Vector2i(360, 640)
	await _frames()
	_check(not _control("WavesPanel").visible, "a small one shows no panel, also when it turns small while paused")
	tree.root.size = Vector2i(1280, 720)
	await _frames()


## Danger stays in view, before what can wait.
func test_wave_stays_beside_the_clock() -> void:
	_enemies_run()
	tree.root.size = Vector2i(640, 360)
	hud.report.show_report("Fall 1: 2 losses", "The outpost lost 30 health to medium slag.\n".repeat(4), false)
	hud.report.open(true)
	for n in 12:
		await tree.process_frame
	var pinned := hud._top._pinned_words
	_check(pinned.is_visible_in_tree() and hud.status.phase_text() in pinned.text and _text("WavesWords") in pinned.text,
			"both show over a report on a phone on its side: " + pinned.text)
	hud.report.hide()
	tree.root.size = Vector2i(1280, 720)
	await _frames()


func test_a_wave_in_the_calm_is_in_the_next_report() -> void:
	_enemies_run()
	_event({"type": "phase_started", "phase": "warning", "fall": 2})
	_event({"type": "phase_started", "phase": "salvage", "fall": 2})
	_check("no losses" in _text("ReportTitle"), "nothing happened in fall 2")
	_event({"type": "enemy_hit_pad", "enemy": 1, "x": 7552, "y": 8192, "damage": 7, "health": 93})
	_event({"type": "phase_started", "phase": "calm", "fall": 3})
	_event({"type": "enemy_hit_pad", "enemy": 1, "x": 7552, "y": 8192, "damage": 3, "health": 90})
	_event({"type": "enemy_hit_crew", "enemy": 1, "crew": 2, "x": 3100, "y": 8192, "damage": 5, "health": 0})
	_event({"type": "wave_beaten", "fall": 3, "count": 6, "wrecked_by_slag": 0})
	_event({"type": "phase_started", "phase": "warning", "fall": 3})
	_event({"type": "enemy_hit_pad", "enemy": 1, "x": 7552, "y": 8192, "damage": 1, "health": 89})
	_event({"type": "phase_started", "phase": "salvage", "fall": 3})
	_check("Fall 3: 2 losses" in _text("ReportTitle"), "they count for fall 3: " + _text("ReportTitle"))
	var words := _text("ReportText")
	_check("took 11 health" in words and "knocked out Ember" in words and "wave is beaten" in words,
			"its report has the salvage, the calm and the fall: " + words)
	_event({"type": "phase_started", "phase": "warning", "fall": 4})
	_event({"type": "phase_started", "phase": "salvage", "fall": 4})
	words = _text("ReportText")
	_check("no losses" in _text("ReportTitle") and "wave is beaten" not in words, "and nothing is told twice: " + words)
	_event({"type": "enemy_hit_crew", "enemy": 1, "crew": 2, "x": 3100, "y": 8192, "damage": 5, "health": 0})
	_event({"type": "run_ended", "outcome": "survived", "fall": 4, "rare_metal": 0, "rare_metal_gathered": 0})
	_check("knocked out Ember" in _text("ReportText"), "the end of the run tells what no fall's report did")


func test_a_report_after_continuing_in_the_calm() -> void:
	for phase: String in ["salvage", "calm", "warning"]:
		var report := FallReport.new()
		report.continue_run(3, phase, true)
		if phase != "warning":
			report.start_fall(4 if phase == "salvage" else 3)
		_check("no losses" not in report.title(), "a wave may have come before the game was opened in the " + phase)
		report.end_fall()
		report.start_fall(5)
		_check("no losses" in report.title(), "the next fall is whole")
	var first := FallReport.new()
	first.continue_run(1, "calm", true)
	first.start_fall(1)
	_check("no losses" in first.title(), "nothing comes before the first fall")


func test_colours_for_the_colour_blind() -> void:
	var sim := _enemies_run()
	Palette.colour_blind_friendly = true
	_show(sim)
	var bar: ShaderMaterial = (_feature()._shapes._bars.multimesh.mesh as QuadMesh).material
	_check(bar.get_shader_parameter("colour") == Palette.FRIENDLY[Palette.MACHINE], "they change at once")
	Palette.colour_blind_friendly = false
	_show(sim)


func test_finished_models() -> void:
	Looks.models = true
	var sim := _enemies_run()
	var mesh := _feature()._shapes._bodies["marcher"].multimesh.mesh
	_check(mesh.get_surface_count() == 1 and mesh.get_aabb().size.y > 1.5, "one mesh with one material")
	Palette.colour_blind_friendly = true
	_show(sim)
	var friendly := _feature()._shapes._bodies["marcher"].multimesh.mesh
	_check(_palette_has(friendly, Palette.FRIENDLY[Palette.MACHINE]) and not _palette_has(friendly, Palette.MACHINE), "its lights change with the setting")
	Palette.colour_blind_friendly = false
	_show(sim)
	_check(_feature()._shapes._bodies["marcher"].multimesh.mesh == mesh, "and back")
	Looks.models = false
	_show(sim)


func _palette_has(mesh: Mesh, colour: Color) -> bool:
	var image: Image = mesh.surface_get_material(0).get_shader_parameter("palette").get_image()
	for y in image.get_height():
		for x in image.get_width():
			if image.get_pixel(x, y).is_equal_approx(colour):
				return true
	return false


func test_an_arrow_leads_to_where_they_come_from() -> void:
	tree.root.size = Vector2i(640, 360)
	var sim := _wave_run()
	sim.state.waves.here = _wave(1, "in_calm", 6, 6)
	sim.state.zones = []
	_show(sim)
	_camera.go_to(Ground.to_world(8192, 8192))
	_camera.zoom_at(Vector2(tree.root.size) / 2.0, 0.4)
	_camera.look_at_ground(Ground.to_world(8192, 8192))
	await _frames()
	var arrows := hud.pointers._arrows.filter(func(arrow: Control) -> bool: return arrow.is_visible_in_tree())
	_check(arrows.size() == 1, "one arrow: %d" % arrows.size())
	if arrows.size() == 1:
		_check(arrows[0]._enemies and "Machines are coming" in arrows[0].tooltip_text, "it is for the wave")
		arrows[0].pressed.emit()
		await _frames()
		_check(hud.pointers.covers().is_empty(), "pressing it shows the place, and then it goes")
		var under := hud.orders.get_global_rect().get_center()
		_camera.look_at_ground(Ground.to_world(8192, 8192) + _feature().ways_in()[0] - _camera.ground_at(under))
		await _frames()
		_check(hud.pointers.covers().size() == 1, "it comes back when a panel hides the place")
		_camera.look_at_ground(Ground.to_world(8192, 8192))
		sim.state.waves.enemies = [_enemy(1, 7500, true)]
		_show(sim)
		await _frames()
		_check(hud.pointers.covers().is_empty(), "with one at the outpost, that is where to look")


func test_kinds_of_machines_have_names() -> void:
	tree.root.size = Vector2i(1280, 720)
	var sim := _wave_run()
	var kinds := [{"kind": "marcher", "count": 4}, {"kind": "climber", "count": 2}, {"kind": "lobber", "count": 1}]
	sim.state.waves.coming = _wave(2, "in_calm", 7, 7).merged({"kinds": kinds})
	_show(sim)
	_check(_text("WavesWords") == "7 machines come in the calm before fall 2, with 1 Lobber", "the panel names the most dangerous: " + _text("WavesWords"))
	_check("with 1 Lobber and 2 Climbers" in _feature().words_at("pad", Vector2i.ZERO), "the list names them all")
	var forecast := {"type": "wave_forecast", "fall": 3, "timing": "through_the_fall", "kind": "marcher", "count": 7, "kinds": kinds, "x": 128, "y": 8192}
	_event(forecast)
	_check(_text("Notice") == "7 machines come in fall 3, with 1 Lobber and 2 Climbers", "so does the message: " + _text("Notice"))
	_event({"type": "wave_started", "fall": 2, "count": 7, "kinds": kinds, "timing": "in_calm"})
	await _frames()
	_check(_text("Notice").ends_with("on their way to the outpost. Among them: 1 Lobber and 2 Climbers."), "and the one as they set off: " + _text("Notice"))
	sim.state.waves.coming.kinds = [{"kind": "marcher", "count": 5}, {"kind": "roofback", "count": 2}]
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		tree.root.size = size
		TextSize.apply(tree, 2.0)
		sim.state.phase = "fall"
		_show(sim)
		for kind in WaveWords.KINDS:
			var enemy := _enemy(1, 3000).merged({"kind": kind, "covered": true}, true)
			hud.notice.show_notice(WaveWords.enemy(enemy) + " " + WaveWords.how_to_fight(kind))
			await _frames()
			_check(hud.safe_part().encloses(hud.notice.get_global_rect()), "with large text, what a %s is fits at %s: %s" % [kind, size, hud.notice.get_global_rect()])
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)
	await _frames()


func test_the_list_says_what_each_kind_does() -> void:
	# Each is what the snapshot adds, what it says of a lobber, and some of the words.
	for case: Array in [
		[{}, {}, "Machine on its way to the outpost: 100 of 100 health."],
		[{"covered": true}, {}, "Machine on its way to the outpost: 100 of 100 health. It is under a Roofback's roof, so ground guns can't hit it."],
		[{"kind": "climber"}, {}, "Climber on its way to the outpost: 100 of 100 health."],
		[{"kind": "climber", "on_wall": 2}, {}, "Climber on top of a wall: 100 of 100 health."],
		[{"kind": "roofback", "at_pad": true}, {}, "Roofback at the outpost: 100 of 100 health."],
		[{"kind": "lobber"}, {}, "Lobber on its way to the outpost: 100 of 100 health."],
		[{"kind": "lobber"}, {"stands": false, "shells": 5}, "Lobber on its way to the outpost: 100 of 100 health."],
		[{"kind": "lobber"}, {"stands": true, "shells": 12}, "Lobber standing still to throw, 12 shells left: 100 of 100 health."],
		[{"kind": "lobber"}, {"stands": true, "shells": 1}, "Lobber standing still to throw, 1 shell left: 100 of 100 health."],
		[{"kind": "lobber"}, {"stands": false, "shells": 0}, "Lobber without shells, walking away: 100 of 100 health."],
	]:
		var words := WaveWords.enemy(_enemy(1, 3000).merged(case[0], true), case[1])
		_check(words == case[2], "%s: %s" % [case[0], words])


func test_each_kind_has_its_own_shape() -> void:
	for models: bool in [false, true]:
		Looks.models = models
		var sim := _wave_run()
		# As in a run with these kinds on, from its beginning.
		sim.state.waves["kinds"] = WaveWords.KINDS.map(func(kind: String) -> Dictionary: return {"kind": kind, "max_health": 60})
		sim.state.walls = {"max_health": 60, "most_without_trap": 20, "sides": [{"side": 2, "x": 7424, "y": 8192, "health": 60, "traps_with": null, "would_trap_with": null, "slag": null}],
				"trapped_sizes": 2, "damage_per_size": 10, "crumbles": 40, "metal_per_second": 2, "health_per_metal": 1, "health_per_slag_metal": 2, "leans_to": null}
		_show(sim)
		var shapes := _feature()._shapes
		_check(shapes._bodies.size() == 4, "every kind is ready before its first wave")
		sim.state.waves.enemies = [_enemy(1, 3000), _enemy(2, 2000).merged({"kind": "climber"}, true),
				_enemy(3, 1000).merged({"kind": "roofback"}, true), _enemy(4, 500).merged({"kind": "lobber"}, true)]
		_show(sim)
		shapes.draw(1.0, 0.0)
		var meshes := {}
		for kind in shapes._bodies:
			_check(shapes._bodies[kind].multimesh.visible_instance_count == 1, "one %s is drawn" % kind)
			meshes[shapes._bodies[kind].multimesh.mesh] = true
		_check(meshes.size() == 4, "no two kinds look the same")
		_check(shapes._tops["lobber"].multimesh.visible_instance_count == 1, "a lobber has a part that turns")
		var shadows := []
		for mesh: Mesh in shapes.places:
			shadows.append_array(shapes.places[mesh].keys())
		_check(shadows.size() == 5 and "enemy 4 top" in shadows, "all throw a shadow: %s" % [shadows])
		var place := func(kind: String, id: int) -> Transform3D: return shapes.places[shapes._bodies[kind].multimesh.mesh]["enemy %d" % id]
		var low: float = place.call("climber", 2).origin.y
		sim.state.waves.enemies[1]["on_wall"] = 2
		_show(sim)
		shapes.draw(1.0, 10.0)
		var high: float = place.call("climber", 2).origin.y
		_check(high - low > 2.9, "one on a wall stands on top of it: %s" % (high - low))
		sim.state.waves.enemies[1].erase("on_wall")
		_show(sim)
		shapes.draw(1.0, 10.0)
		_check(is_equal_approx(place.call("climber", 2).origin.y, low) and not shapes._settling, "and is down again behind it")
		_event({"type": "enemy_wrecked", "enemy": 3, "kind": "roofback", "crew": null, "zone": null, "x": 1000, "y": 8192})
		_check(shapes._wrecks["roofback"].multimesh.visible_instance_count == 1, "each leaves a wreck of its own")
	Looks.models = false


func test_wide_ones_have_room_at_the_pad() -> void:
	var sim := _wave_run()
	for id in range(1, 13):
		sim.state.waves.enemies.append(_enemy(id, 7552, true).merged({"kind": "roofback" if id % 3 == 0 else "marcher"}, true))
	_show(sim)
	var shapes := _feature()._shapes
	shapes.draw(1.0, 100.0)
	for one in range(1, 13):
		for other in range(one + 1, 13):
			var room: float = EnemyKinds.of(shapes.kind_of(one)).room + EnemyKinds.of(shapes.kind_of(other)).room
			var apart: float = shapes.place_of(one).distance_to(shapes.place_of(other))
			_check(apart >= room, "%s and %s do not stand in each other: %s" % [one, other, apart])


func test_a_roof_is_shown() -> void:
	var sim := _enemies_run()
	var shapes := _feature()._shapes
	sim.state.waves.enemies[0].merge({"id": 11, "kind": "roofback"}, true)
	sim.state.waves.enemies[1]["covered"] = true
	sim.state.buildings = {"kinds": [], "placed": [{"id": 8, "kind": "ground_gun", "x": 5000, "y": 8192, "width": 2, "depth": 2, "health": 40, "max_health": 40, "ready_at_step": 0}]}
	_show(sim)
	shapes.draw(1.0, 0.0)
	_check(shapes._signs.multimesh.visible_instance_count == 1, "one that guns can't hit has a sign")
	_event({"type": "shot_bounced", "enemy": 11, "building": 8, "x": 3000, "y": 8192})
	await _frames(1)
	_check(shapes._signs.multimesh.visible_instance_count == 2, "so has a gun that hits a roof")
	_check("Roofback's roof stops most" in _text("Notice"), "the first time, a message says why: " + _text("Notice"))
	shapes._process(2.0)
	_check(shapes._signs.multimesh.visible_instance_count == 1 and not shapes.is_processing(), "its sign goes once it stops")
	sim.state.waves.enemies[1].erase("covered")
	sim.state.waves.enemies[0]["roof_dropped"] = true
	_show(sim)
	shapes.draw(1.0, 0.0)
	_check(shapes._signs.multimesh.visible_instance_count == 0, "nobody is under a roof that is down")
	var place: Transform3D = shapes.places[shapes._bodies["roofback"].multimesh.mesh]["enemy 11"]
	_check(place.basis.y.angle_to(Vector3.UP) > 0.1, "and it stands bent")


func _wave_run() -> FakeSim:
	var sim := _new_paused_run()
	sim.state["waves"] = {"coming": null, "here": null, "phase_waits_until_step": null, "enemies": [], "reach": 384,
			"pad_damage_per_second": 1, "crew_damage_per_second": 5, "damage_per_size": 50, "crew_hits_for_per_second": 3}
	_show(sim)
	return sim


func _enemies_run() -> FakeSim:
	var sim := _wave_run()
	# Three are in view, one is out of view, one is still to come and one is wrecked.
	sim.state.waves.here = _wave(1, "in_calm", 6, 1)
	sim.state.waves.here.left = 5
	sim.state.waves.enemies = [_enemy(1, 3000), _enemy(2, 2400), _enemy(3, 1800)]
	sim.state.waves.enemies[1].health = 50
	_show(sim)
	_feature()._shapes.draw(1.0, 0.0)
	return sim


func _wave(fall: int, timing: String, count: int, to_come: int, last_stand := false) -> Dictionary:
	return {"fall": fall, "last_stand": last_stand, "timing": timing, "kind": "marcher", "count": count,
			"to_come": to_come, "left": count, "route": ROUTE}


func _enemy(id: int, x: int, at_pad := false) -> Dictionary:
	return {"id": id, "kind": "marcher", "x": x, "y": 8192, "at_pad": at_pad, "health": 100, "max_health": 100}


func _show(sim: FakeSim) -> void:
	_sim.advanced.emit(sim.steps)


func _event(event: Dictionary) -> void:
	event["step"] = _sim.step()
	_sim.event_received.emit(event)


func _feature() -> WavesFeature:
	for feature in screen.get_node("Features").get_children():
		if feature is WavesFeature:
			return feature
	return null


func _frames(count := 3) -> void:
	for frame in count:
		await tree.process_frame
