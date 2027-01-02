extends "screen_test.gd"
## The stages of taking a region, and calling the proving fall.


func test_nothing_shows_without_them() -> void:
	_new_paused_run()
	await _frames()
	_check(not _control("StagesPanel").visible and not _control("CallProvingFall").visible,
			"a run without stages shows nothing of them")


func test_each_stage_says_its_goal() -> void:
	var sim := _staged_run()
	await _frames()
	_check("1 of 4: scout" in _words() and "31%" in _words() and "60%" in _words(), "scouting: " + _words())
	_check("14 slag" in _words() and not _control("ScoutingPanel").visible, "it takes the place of the panel for scouting")
	_check("lost" not in _words(), "there is time enough")
	sim.state.fall = 10
	sim.state.last_fall = 12
	_show(sim)
	_check("fall 12" in _words() and "lost" in _words(), "late in the run it says what will happen")
	sim.state.outcome = "not_secured"
	_show(sim)
	_check("lost" not in _words(), "but not once the run is over")
	sim.state.outcome = null
	sim.state.fall = 4
	sim.state.stages.stage = "clear"
	_show(sim)
	_check("2 of 4: clear" in _words(), "clearing")
	sim.state.stages.merge({"stage": "secure", "prove_by": 6}, true)
	sim.state.last_fall = 6
	_show(sim)
	_check("3 of 4: secure" in _words() and "fall 6 or sooner" in _words(), "securing: " + _words())
	_check("lost" not in _words(), "a region that is ready is not lost for being late")
	sim.state.stages.proving_fall = 5
	_show(sim)
	_check("keep the outpost standing" in _words(), "the proving fall")
	sim.state.stages.stage = "settle"
	_show(sim)
	_check("4 of 4: settle" in _words(), "settling")


func test_calling_the_proving_fall_takes_two_presses() -> void:
	var sim := _ready_run()
	await _frames()
	_check(_control("CallProvingFall").is_visible_in_tree(), "the button shows when it is allowed")
	await _tap(_centre("CallProvingFall"))
	_check(sim.command.is_empty() and "make fall 4 your last stand" in _text("Notice").to_lower(), "the first press asks")
	_check(_text("CallProvingFall") == "stages.call_now", "and the button changes")
	_show(sim)
	_check(_text("CallProvingFall") == "stages.call_now", "the question stays while the run goes on")
	await _tap(_centre("CallProvingFall"))
	_check(sim.command.is_empty(), "a double press does not call it")
	_feature()._asked_at -= StagesFeature.TOO_SOON
	await _tap(_centre("CallProvingFall"))
	_check(sim.command.get("type") == "call_proving_fall", "the second press does")
	sim.state.stages.can_call_proving_fall = false
	_show(sim)
	_check(not _control("CallProvingFall").visible, "then the button goes")


func test_the_last_stand_cannot_always_be_called() -> void:
	var sim := _ready_run()
	sim.state.stages.can_call_proving_fall = false
	# Each is whether the player may call it at all, the waves before that, and what is said.
	for case: Array in [[true, 2, "2 more waves"], [true, 1, "1 more wave"], [false, 0, "fall 6"], [false, 2, "fall 6"]]:
		sim.state.stages.merge({"player_calls": case[0], "waves_before_call": case[1]}, true)
		_send_event({"type": "stage_started", "step": 9, "stage": "secure", "fall": 4})
		_show(sim)
		for words: String in [_words(), _text("Notice"), StagesPanel.lines(sim.state, true)[0]]:
			_check(case[2] in words, "%s: %s" % [case, words])
			_check(case[0] or ("call" not in words.to_lower() and "sooner" not in words), "nothing about calling it: " + words)
	sim.state.stages.merge({"player_calls": true, "waves_before_call": 2}, true)
	_check("fall 6" in StagesPanel.goal(sim.state), "it also says when it comes by itself")
	sim.state.stages.proving_fall = 5
	_show(sim)
	_check("keep the outpost standing" in _words(), "once it is next, only that matters")


func test_the_question_says_which_wave_a_call_brings() -> void:
	var sim := _ready_run()
	sim.state["waves"] = {"coming": null, "here": null, "phase_waits_until_step": null, "enemies": [], "reach": 384,
			"if_called": {"fall": 4, "last_stand": true, "timing": "through_the_fall", "kind": "marcher", "count": 9, "to_come": 9, "route": []}}
	_show(sim)
	await _frames()
	await _tap(_centre("CallProvingFall"))
	_check("fall 4" in _text("Notice") and "9 machines" in _text("Notice"), "how many come: " + _text("Notice"))


func test_the_question_goes_away() -> void:
	var sim := _ready_run()
	await _frames()
	await _tap(_centre("CallProvingFall"))
	await _tap(_centre("Crew2"))
	await _frames()
	_check(_control("CallProvingFall").visible, "it stays while a crew is chosen, as it is about the whole run")
	_check(_text("CallProvingFall") == "stages.call", "but the choice takes the question back")
	await _tap(_centre("CallProvingFall"))
	_check(_text("CallProvingFall") != "stages.call" and orders.chosen_crew() == 2, "it can be asked with a crew chosen")
	orders.clear()
	await _frames()
	_check(_text("CallProvingFall") == "stages.call", "letting go takes it back too")
	await _tap(_centre("CallProvingFall"))
	sim.state.stages.can_call_proving_fall = false
	_show(sim)
	sim.state.stages.can_call_proving_fall = true
	_show(sim)
	_check(_text("CallProvingFall") == "stages.call", "and so does the end of the calm")
	_check(sim.command.is_empty(), "without calling it")


func test_an_audit_that_would_fail() -> void:
	var sim := _ready_run()
	sim.state["questions"] = {"open": null, "house_rule": null, "audit": {"state": "running", "first_fall": 4, "last_fall": 5}}
	_show(sim)
	await _frames()
	await _tap(_centre("CallProvingFall"))
	_check("stake" in _text("Notice"), "the question says what else would be lost")
	sim.state.questions.audit.last_fall = 4
	orders.toggle_crew(1)
	orders.clear()
	await _frames()
	await _tap(_centre("CallProvingFall"))
	_check("stake" not in _text("Notice"), "but not when the audit ends with this fall")


func test_the_one_line_of_a_small_screen() -> void:
	var sim := _ready_run()
	_check(StagesPanel.lines(sim.state, true) == [tr("stages.short.secure").format({"fall": sim.state.stages.prove_by})],
			"it says the stage")
	sim.state.scouting.hidden_zones = 3
	_check(StagesPanel.lines(sim.state, true) == ScoutingPanel.what_comes(sim.state, true), "slag out of sight comes first")


func test_messages() -> void:
	var sim := _staged_run()
	_send_event({"type": "stage_started", "step": 9, "stage": "clear", "fall": 4})
	_send_event({"type": "stage_started", "step": 9, "stage": "secure", "fall": 4})
	sim.state.stages.merge({"stage": "secure", "prove_by": 6}, true)
	_show(sim)
	_check("fall 6" in _text("Notice") and "ready" in _text("Notice"), "only the stage that lasts is told: " + _text("Notice"))
	_send_event({"type": "stage_started", "step": 9, "stage": "secure", "fall": 12})
	_send_event({"type": "proving_fall_called", "step": 9, "fall": 12, "reason": "waited"})
	_show(sim)
	_check("Fall 12 is the last stand" in _text("Notice"), "a proving fall that comes at once matters more")
	_send_event({"type": "proving_fall_called", "step": 9, "fall": 5, "reason": "order"})
	_check("You called it" in _text("Notice"), "an order is answered")
	_send_event({"type": "order_refused", "step": 9, "reason": "not_secured_yet"})
	_check("not ready" in _text("Notice"), "a refusal says why")


func test_how_it_ends() -> void:
	var sim := _staged_run()
	var ending := {"type": "run_ended", "step": 90, "fall": 12, "rare_metal": 3, "rare_metal_gathered": 9}
	_send_event(ending.merged({"outcome": "not_secured"}))
	_check(_text("ReportTitle") == "The region was not taken", "a region that was never ready has its own title")
	_check("unseen" in _text("ReportText"), "and the reason")
	sim = _staged_run()
	sim.state.stages.stage = "settle"
	_show(sim)
	_send_event(ending.merged({"outcome": "survived"}))
	_check(_text("ReportTitle") == "The region is yours", "a region that was taken")
	_staged_run()
	_send_event(ending.merged({"outcome": "pad_lost"}))
	_check("The region is yours" not in _text("ReportTitle"), "a lost pad takes no region")


func test_the_list_of_the_map() -> void:
	_staged_run()
	hud.targets.open()
	var words: String = (_control("Things").get_child(0) as Button).text
	_check("1 of 4: scout" in words and words.count("14 slag") == 1, "the pad says the stage once: " + words)
	hud.targets.close()


## Upright, sideways and with double-sized text, on a phone with a camera and rounded corners.
func test_fits_on_phones() -> void:
	var sim := _ready_run()
	hud.notice.hide()
	sim.state.scouting.hidden_zones = 3
	_show(sim)
	hud.status.show_status(tr("screen.step.running").format({"step": 2451, "checksum": "b14065cfc18be8d2"}))
	hud.status.story_opening.hide()
	var area: SafeArea = hud.get_node("SafeArea")
	var was_clear := area.clear_part
	area.on_phone = true
	for factor: float in [1.0, 2.0]:
		TextSize.apply(tree, factor)
		for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360), Vector2i(400, 890), Vector2i(890, 400)]:
			var strip := Vector2i(0, 45) if size.y > size.x else Vector2i(45, 0)
			var clear := Rect2(strip, size - strip)
			area.clear_part = func() -> Rect2i: return Rect2i(strip, size - strip)
			tree.root.size = size
			area._fit_screen()
			await _frames(12)
			for key: String in ["question", "question.audit", "question.wave", "question.audit.wave", "called.order", "called.waited", "begins.clear", "begins.clear.hive", "begins.clear.hive.found", "begins.secure", "begins.secure.waits", "begins.secure.alone", "begins.settle"]:
				hud.notice.show_notice(tr("stages." + key).format({"fall": 12, "count": 40}))
				await _frames(3)
				_check(clear.encloses(_control("Notice").get_global_rect()),
						"%s fits at %s with text at %s: %s" % [key, size, factor, _control("Notice").get_global_rect()])
			for name: String in ["StagesPanel", "CallProvingFall"]:
				var part := _control(name)
				var row: Control = hud.get_node("SafeArea/Rows/TopScroll") if name == "StagesPanel" else hud.get_node("SafeArea/Rows")
				var rect := part.get_global_rect()
				var shown := rect.intersection(row.get_global_rect())
				var when := "%s at %s with text at %s" % [name, size, factor]
				_check(rect.position.x >= clear.position.x and rect.end.x <= clear.end.x, "no words are cut off at the side: " + when)
				if factor == 1.0:
					_check(shown.is_equal_approx(rect), "it is whole: %s, %s in %s" % [when, rect, row.get_global_rect()])
				if shown.has_area():
					var straight := Rect2(Vector2.ZERO, size).grow(-SafeArea.CORNER)
					_check(clear.encloses(shown), "it is clear of the camera: " + when)
					for corner: Vector2 in [shown.position, shown.end, Vector2(shown.position.x, shown.end.y), Vector2(shown.end.x, shown.position.y)]:
						_check((corner - corner.clamp(straight.position, straight.end)).length() <= SafeArea.CORNER,
								"it is clear of the rounded corners: " + when)
	TextSize.apply(tree, 1.0)
	area.on_phone = false
	area.clear_part = was_clear
	area._fit_screen()
	tree.root.size = Vector2i(1280, 720)


func _staged_run() -> FakeSim:
	var sim := _new_paused_run()
	sim.state["scouting"] = {"seen_tiles": 1270, "seen_percent": 31, "goal_percent": 60, "fall_slag": 14, "hidden_zones": 0, "view_number": 7}
	sim.state["stages"] = {"stage": "scout", "prove_by": null, "proving_fall": null, "can_call_proving_fall": false,
			"player_calls": true, "waves_before_call": 0}
	sim.state.last_fall = 12
	_show(sim)
	return sim


func test_the_hive_has_words_of_its_own() -> void:
	var sim := _staged_run()
	sim.state["hive"] = {"nests": [], "pods": null, "watcher": null, "tactics": []}
	_show(sim)
	_check("Find the First Nest" in _words(), "scouting is about the First Nest: " + _words())
	sim.state.stages.stage = "clear"
	_send_event({"type": "stage_started", "step": 9, "stage": "clear", "fall": 4})
	_show(sim)
	_check("Break every nest" in _words() and "machines" not in _words(), "clearing is about nests: " + _words())
	_check("You found the First Nest" in _text("Notice"), "a message says what was found: " + _text("Notice"))
	sim.state.erase("scouting")
	sim.state.stages.stage = "scout"
	_show(sim)
	_check("2 of 4" in _words() and "Break every nest" in _words(), "without scouting, nests come first: " + _words())
	sim.state.stages.stage = "clear"
	_send_event({"type": "stage_started", "step": 9, "stage": "clear", "fall": 1})
	_show(sim)
	_check("by fall 12, or lose the region" in _words(), "the goal says what missing it costs: " + _words())
	_check("The hive holds this region" in _text("Notice"), "but not if nothing had to be: " + _text("Notice"))
	_send_event({"type": "run_ended", "step": 9, "fall": 12, "outcome": "not_secured", "rare_metal": 0, "rare_metal_gathered": 0})
	_check(_text("ReportText").begins_with("The hive still had nests."), "the report says why, before all else: " + _text("ReportText"))


## A run in which the proving fall can be called.
func _ready_run() -> FakeSim:
	var sim := _staged_run()
	sim.state.fall = 4
	sim.state.last_fall = 6
	sim.state.stages.merge({"stage": "secure", "prove_by": 6, "can_call_proving_fall": true}, true)
	_show(sim)
	return sim


func _show(sim: FakeSim) -> void:
	_sim.advanced.emit(sim.steps)


func _words() -> String:
	return "\n".join(_control("StagesPanel").find_child("ScoutingWords").get_children().filter(
			func(line: Label) -> bool: return line.visible).map(func(line: Label) -> String: return line.text))


func _send_event(event: Dictionary) -> void:
	_sim.event_received.emit(event)


func _feature() -> StagesFeature:
	for feature in screen.get_node("Features").get_children():
		if feature is StagesFeature:
			return feature
	return null


func _frames(count := 3) -> void:
	for frame in count:
		await tree.process_frame


func test_the_last_stand_stays_in_view_but_covers_no_list() -> void:
	_ready_run()
	for spec: Array in [[Vector2i(1280, 720), 1.0], [Vector2i(916, 411), 1.0], [Vector2i(640, 360), 1.0], [Vector2i(801, 360), 2.0], [Vector2i(360, 640), 2.0], [Vector2i(360, 640), 1.0]]:
		tree.root.size = spec[0]
		TextSize.apply(tree, spec[1])
		hud.orders.menu.close()
		hud.notice.hide()
		await _frames(14)
		var when := "at %s, %d%% text" % [spec[0], spec[1] * 100]
		var button := _control("CallProvingFall")
		for crew: int in [1, 2]:
			orders.clear()
			orders.toggle_crew(crew)
			hud.notice.hide()
			await _frames(14)
			_check(button.is_visible_in_tree() and hud.safe_part().grow(1.0).encloses(button.get_global_rect()), "it is whole " + when)
			for part in hud.orders.parts():
				_check(part is not Button or not part.is_visible_in_tree() or not part.get_global_rect().intersects(button.get_global_rect()),
						"%s is free %s: %s, %s" % [part.name, when, part.get_global_rect(), button.get_global_rect()])
		hud.orders.menu._press()
		await _frames(14)
		for offer: Control in hud.orders.menu.get_children():
			_check(not button.is_visible_in_tree() or not offer.is_visible_in_tree() or not offer.get_global_rect().intersects(button.get_global_rect()), "%s is free %s" % [offer.name, when])
		hud.orders.menu.close()
		await _frames(14)
		_check(button.is_visible_in_tree(), "closing the list brings it back " + when)
	orders.clear()
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)
