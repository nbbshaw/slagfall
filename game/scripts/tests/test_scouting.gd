extends "screen_test.gd"
## What nobody has seen yet is covered, and the player is told what is hidden.


func test_nothing_shows_without_it() -> void:
	_new_paused_run()
	await _frames()
	_check(not _control("ScoutingPanel").visible, "a run without scouting has no panel for it")
	_check(not _unseen().visible, "and all its ground is in view")


func test_unseen_ground() -> void:
	_scouted_run()
	await _frames()
	_check(_unseen().visible, "unseen ground is covered")
	var words := _words()
	_check("34%" in words and "60%" in words, "the panel says how much has been seen, and the goal: " + words)
	_check("14 slag" in words, "and how much slag comes")
	_check(_unseen().is_seen(Vector2i(8191, 100)) and not _unseen().is_seen(Vector2i(8192, 100)),
			"it knows which tiles have been seen")
	var sim: FakeSim = _sim._sim
	sim.seen_columns = 40
	sim.state.scouting.seen_tiles = 40 * 64
	sim.state.scouting.seen_percent = 62
	_sim.advanced.emit(sim.steps)
	_check(_unseen().is_seen(Vector2i(9000, 100)), "crews uncover more")
	_check("reached" in _words(), "the panel says when the goal is reached")


func test_seen_ground_with_nobody_near_is_dim() -> void:
	var sim := _scouted_run()
	var west := Vector2i(1000, 100)
	_check(_unseen().is_in_view(west) and _feature().words_at("place", west).is_empty(), "a crew is near")
	sim.unwatched_columns = 10
	_sim.advanced.emit(sim.steps)
	_check(_unseen().is_in_view(west), "the same view number asks for nothing")
	sim.state.scouting.view_number = 8
	# Without a screen, Godot keeps only what a texture is made with.
	_unseen()._mask = null
	_sim.advanced.emit(sim.steps)
	_check(_unseen().is_seen(west) and not _unseen().is_in_view(west), "it stays known when the crew leaves")
	_check(_unseen().is_in_view(Vector2i(4000, 100)), "the rest is in view")
	_check("near enough" in _feature().words_at("place", west), "the list of the map says so")
	_check("Nobody has seen" in _feature().words_at("place", Vector2i(12000, 100)), "ground nobody saw is still that")
	var mask := (_unseen()._material.get_shader_parameter("known_and_in_view") as ImageTexture).get_image()
	_check(mask.get_pixel(3, 0).r > 0.9 and mask.get_pixel(3, 0).g < 0.1 and mask.get_pixel(20, 0).g > 0.9 and mask.get_pixel(50, 0).r < 0.1,
			"three kinds of ground are drawn")


func test_the_mask_is_read_only_when_it_changed() -> void:
	var sim := _scouted_run()
	sim.seen_columns = 50
	_sim.advanced.emit(sim.steps)
	_check(not _unseen().is_seen(Vector2i(11000, 100)), "the same count of tiles asks for nothing")


func test_forecast_out_of_sight() -> void:
	var sim := _scouted_run()
	sim.state.phase = "warning"
	sim.state.scouting.hidden_zones = 1
	_sim.advanced.emit(sim.steps)
	_check("1 landing zone is" in _words(), "one hidden zone")
	_check("slag" not in _words(), "the amount of slag is for the calm")
	sim.state.scouting.hidden_zones = 3
	_sim.advanced.emit(sim.steps)
	_check("3 landing zones are" in _words(), "three hidden zones")
	sim.state.phase = "calm"
	sim.state["next_fall"] = {"kind": "ordinary", "total_size": 14, "pieces": 6, "hidden_size": 0}
	_sim.advanced.emit(sim.steps)
	_check("slag" not in _words(), "what the forecast says is not said twice")
	sim.state.erase("next_fall")


func test_a_small_screen_says_less() -> void:
	var sim := _scouted_run()
	var said := func() -> int: return _control("ScoutingWords").get_children().filter(
			func(line: Label) -> bool: return line.visible).size()
	_check(said.call() == 3, "there is room for three lines")
	tree.root.size = Vector2i(640, 360)
	await _frames()
	_check(said.call() == 2 and "Goal" in _words(), "a small phone on its side has room for less")
	sim.state.scouting.hidden_zones = 2
	_sim.advanced.emit(sim.steps)
	_check(said.call() == 1 and "out of sight" in _words(), "and hidden slag matters most")
	_check("Region seen" in _feature().words_at("pad", Vector2i.ZERO), "the list still says everything")
	tree.root.size = Vector2i(1280, 720)
	await _frames()
	_check(said.call() == 4, "a larger screen shows it again")


func test_messages() -> void:
	_scouted_run()
	_send_event({"type": "phase_started", "step": 100, "phase": "warning", "fall": 1, "ends_at_step": 900})
	var zone := {"type": "zone_forecast", "step": 100, "zone": 1, "x": 6000, "y": 6000, "radius": 500,
			"blast_radius": 300, "likely_size": 1, "lands_at_step": 1000}
	_send_event(zone)
	_check("in view" not in _text("Notice"), "a zone that comes with the warning needs no message of its own")
	_send_event(zone.merged({"step": 140, "zone": 2}, true))
	_check("in view" in _text("Notice"), "a zone that comes into view later has one")
	hud.notice.hide()
	_send_event({"type": "slag_landed_unseen", "step": 1000, "zone": 3})
	_check("out of sight" in _text("Notice") and hud.notice.visible, "slag out of sight is told")
	hud.notice.hide()
	_send_event({"type": "slag_landed_unseen", "step": 1010, "zone": 4})
	_check(not hud.notice.visible, "but only once in each fall")
	_check("2 pieces" in _feature().report(false), "the report counts them")
	_send_event({"type": "phase_started", "step": 1100, "phase": "salvage", "fall": 1, "ends_at_step": 1900})
	_check("2 pieces" in _text("ReportText"), "and the player reads it")
	_check("34%" in _feature().report(true), "the end of the run says how much was seen")
	_send_event({"type": "phase_started", "step": 2100, "phase": "warning", "fall": 2, "ends_at_step": 2900})
	_check(_feature().report(false).is_empty(), "the next fall starts from nothing")
	_send_event({"type": "order_refused", "step": 2100, "reason": "not_seen"})
	_check("Send a crew" in _text("Notice"), "a refusal says what to do")


func test_metal_that_is_found() -> void:
	_scouted_run()
	hud.notice.hide()
	var pile := {"type": "pile_found", "step": 5, "pile": 4, "x": 6000, "y": 6000, "size": 0, "metal": 40,
			"rare_metal": 0, "heat": 0}
	_send_event(pile)
	_check(_feature().labels().size() == 1 and not hud.notice.visible, "metal gets a mark")
	_send_event(pile.merged({"pile": 5, "x": 6100}, true))
	_check(_feature().labels().size() == 1, "metal beside it does not say the same again")
	_send_event(pile.merged({"pile": 6, "x": 12000, "size": 2, "rare_metal": 11, "heat": 2}, true))
	_check(_feature().labels().size() == 2 and "11" in _text("Notice"), "hot slag also gets a message")
	_new_paused_run()
	_check(_feature().labels().is_empty(), "a new run has no marks")


func test_the_list_of_the_map() -> void:
	_scouted_run()
	var words := func(x: int) -> String: return screen.get_node("Features").words_at("place", Vector2i(x, 5000))
	_check("Nobody" in words.call(12000) and words.call(4000).is_empty(), "open ground says when nobody has seen it")
	hud.targets.open()
	_check("Region seen: 34%" in (_control("Things").get_child(0) as Button).text, "the pad says how much has been seen")
	hud.targets.close()


## Upright, sideways and with double-sized text, on a phone with a camera and rounded corners.
func test_fits_on_phones() -> void:
	var sim := _scouted_run()
	sim.state.phase = "warning"
	sim.state.scouting.hidden_zones = 3
	_sim.advanced.emit(sim.steps)
	# What it says while the run goes on. In a pause it is longer, and the smallest phones scroll.
	hud.status.show_status(tr("screen.step.running").format({"step": 2451, "checksum": "b14065cfc18be8d2"}))
	# The greeting at the start of a run makes the panel above taller for a while.
	hud.status.story_opening.hide()
	var area: SafeArea = hud.get_node("SafeArea")
	var was_clear := area.clear_part
	area.on_phone = true
	for factor: float in [1.0, 2.0]:
		TextSize.apply(tree, factor)
		for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360), Vector2i(400, 890), Vector2i(890, 400)]:
			var strip := Vector2i(0, 45) if size.y > size.x else Vector2i(45, 0)
			area.clear_part = func() -> Rect2i: return Rect2i(strip, size - strip)
			tree.root.size = size
			area._fit_screen()
			_camera.go_to(Ground.to_world(8192, 8192))
			orders.clear()
			orders.toggle_crew(1)
			hud.notice.show_notice(tr("screen.warning"))
			await _frames(12)
			var when := "at %s with text at %s" % [size, factor]
			var row: Control = hud.get_node("SafeArea/Rows/TopScroll")
			var panel := _control("ScoutingPanel").get_global_rect()
			var shown := panel.intersection(row.get_global_rect())
			_check(not shown.has_area() or Rect2(strip, size - strip).encloses(shown), "the panel is clear of the camera " + when)
			_check(panel.position.x >= row.global_position.x and panel.end.x <= row.get_global_rect().end.x + 1.0,
					"no words are cut off at the side " + when)
			var straight := Rect2(Vector2.ZERO, size).grow(-SafeArea.CORNER)
			for corner: Vector2 in [shown.position, shown.end, Vector2(shown.position.x, shown.end.y), Vector2(shown.end.x, shown.position.y)]:
				_check((corner - corner.clamp(straight.position, straight.end)).length() <= SafeArea.CORNER or not shown.has_area(),
						"and of the rounded corners " + when)
			if factor == 1.0:
				var message := _control("NoticePanel").get_global_rect()
				_check(row.get_global_rect().encloses(panel), "it is whole %s: %s in %s" % [when, panel, row.get_global_rect()])
				# Beside the panel or above the buttons, as in a run without scouting.
				_feature().top_panel().hide()
				await _frames(12)
				var usual := _control("NoticePanel").get_global_rect()
				_feature().top_panel().show()
				_check(not message.has_point(_on_screen(8192, 8192)) or usual.has_point(_on_screen(8192, 8192)),
						"messages leave the pad in sight %s: %s, not %s" % [when, message, usual])
	TextSize.apply(tree, 1.0)
	area.on_phone = false
	area.clear_part = was_clear
	area._fit_screen()
	tree.root.size = Vector2i(1280, 720)


func _scouted_run() -> FakeSim:
	var sim := _new_paused_run()
	sim.state["scouting"] = {"seen_tiles": 2048, "seen_percent": 34, "goal_percent": 60, "fall_slag": 14, "hidden_zones": 0, "view_number": 7}
	_sim.advanced.emit(sim.steps)
	return sim


func _words() -> String:
	return "\n".join(_control("ScoutingWords").get_children().map(func(line: Label) -> String: return line.text))


func _send_event(event: Dictionary) -> void:
	_sim.event_received.emit(event)


func _feature() -> ScoutingFeature:
	for feature in screen.get_node("Features").get_children():
		if feature is ScoutingFeature:
			return feature
	return null


func _unseen() -> UnseenGround:
	return _feature().get_node("Unseen")


func _frames(count := 3) -> void:
	for frame in count:
		await tree.process_frame
