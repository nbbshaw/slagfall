extends "screen_test.gd"
## The people in each crew: their panel, their part in the report, and their words.


func test_nothing_shows_while_people_are_off() -> void:
	_new_paused_run()
	orders.toggle_crew(1)
	_check(not _panel().visible, "no panel without people")


func test_choosing_a_crew_shows_its_people() -> void:
	var sim := _run_with_people()
	_check(not _panel().visible, "nothing shows until a crew is chosen")
	orders.toggle_crew(2)
	_check(_panel().visible and _text("CrewTitle") == "Ember", "the panel names the crew")
	var words := _panel_words()
	for index in 3:
		_check(PeopleText.name_and_job(sim.state.people[3 + index]) in words, "it names person %d" % index)
	_check(PeopleText.full_name(sim.state.people[0]) not in words, "and nobody from another crew")
	_check("Was hit" not in words, "the rest waits")
	(_control("CrewDetails") as Button).button_pressed = true
	words = _panel_words()
	_check("Was hit in fall 2" in words, "details tell what happened")
	_check(tr("people.habit.4") in words, "and what someone always does")
	_check("future" not in words, "a moment it does not know is left out")
	_check("is hurt the worst" not in words, "nobody is hurt yet")
	# The real simulation gives new lists each time.
	sim.state.people = sim.state.people.duplicate(true)
	sim.state.people[3].hurt_worst = true
	_sim.advanced.emit(sim.steps)
	_check("is hurt the worst" in _panel_words(), "news shows at once")
	(_control("CrewDetails") as Button).button_pressed = false
	orders.clear()
	_check(not _panel().visible, "it goes with the choice")


func test_small_screens_start_with_one_line() -> void:
	var sim := _run_with_people()
	for factor: float in [1.0, 2.0]:
		TextSize.apply(tree, factor)
		for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
			tree.root.size = size
			orders.clear()
			orders.toggle_crew(1)
			await _settle()
			var when := "%s at %d%%" % [size, roundi(factor * 100)]
			_check(_text("CrewTitle") == "Abeni, Aino, Amir", "given names only: %s: %s" % [when, _text("CrewTitle")])
			_check(not _control("CrewPeople").visible, "no list: " + when)
			var in_view := _panel().get_global_rect().intersection(_control("TopScroll").get_global_rect())
			_check(in_view.intersection(hud.notice.get_global_rect()).get_area() < 1, "a message covers none of it: " + when)
			for open: bool in [false, true]:
				(_control("CrewDetails") as Button).button_pressed = open
				await _settle()
				var room := tree.root.get_visible_rect()
				var rect := _panel().get_global_rect()
				_check(rect.position.x >= 0 and rect.end.x <= room.size.x, "it is not too wide: " + when)
				var scroll: ScrollContainer = _control("TopScroll")
				scroll.ensure_control_visible(_control("CrewDetails"))
				await tree.process_frame
				var seen := scroll.get_global_rect().intersection(_control("CrewDetails").get_global_rect())
				_check(seen.size.y >= 47, "the button can be reached: %s: %s" % [when, seen])
			(_control("CrewDetails") as Button).button_pressed = false
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)
	await _settle()
	_check(sim.state.people.size() == 9, "looking changes nothing")


func test_enemies_hide_the_panel_on_small_screens_only() -> void:
	var sim := _run_with_people()
	orders.toggle_crew(1)
	var wave := {"fall": 1, "last_stand": false, "timing": "in_calm", "kind": "marcher", "count": 3, "to_come": 3, "left": 3,
			"route": [{"x": 0, "y": 8192}, {"x": 7808, "y": 8192}]}
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360), Vector2i(1280, 720)]:
		tree.root.size = size
		await _settle()
		var small := size.x < 1280
		for here: bool in [false, true, false]:
			sim.state["waves"] = {"coming": null, "here": wave if here else null, "phase_waits_until_step": null,
					"enemies": [], "reach": 384, "pad_damage_per_second": 1, "crew_damage_per_second": 5,
					"damage_per_size": 50, "crew_hits_for_per_second": 3}
			_sim.advanced.emit(sim.steps)
			_check(_panel().visible == not (small and here), "%s, enemies here: %s" % [size, here])
	sim.state.erase("waves")
	_sim.advanced.emit(sim.steps)
	_check(_panel().visible, "it shows while waves are off")


func test_the_report_names_who_was_hurt() -> void:
	_run_with_people()
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": 1, "ends_at_step": 9})
	for down: bool in [false, true]:
		_sim.event_received.emit({"type": "crew_hurt", "step": 2, "crew": 1, "zone": 1, "x": 0, "y": 0, "size": 1,
				"damage": 50, "health": 0 if down else 50, "cover": "none", "shield": null})
		_sim.event_received.emit({"type": "person_hurt", "step": 2, "person": 2, "crew": 1, "zone": 1, "x": 0, "y": 0,
				"down": down})
	_sim.event_received.emit({"type": "phase_started", "step": 3, "phase": "salvage", "fall": 1, "ends_at_step": 9})
	var report := _text("ReportText")
	_check("\nFlint: Aino Achterberg is hurt the worst." in report, "the report names who was hurt: " + report)
	_check("took the worst" not in report, "a second hit on the same crew takes the place of the first")
	_check("2 losses" in _text("ReportTitle"), "a name is not another loss")


## The simulation gives numbers up to these lengths, so each must have words.
func test_every_list_is_as_long_as_the_rules_say() -> void:
	var rules: Dictionary = JSON.parse_string(FileAccess.get_file_as_string("res://data/people.json"))
	for list: Array in [["given_names", "given"], ["family_names", "family"], ["jobs", "job"], ["reasons", "reason"],
			["habits", "habit"]]:
		var length: int = rules[list[0]]
		for number in range(1, length + 1):
			var key := "people.%s.%d" % [list[1], number]
			_check(tr(key) != key, key + " has words")
		var next := "people.%s.%d" % [list[1], length + 1]
		_check(tr(next) == next, "people.json counts all of " + list[0])


func _run_with_people() -> FakeSim:
	var sim := _new_paused_run()
	var people := []
	for id in range(1, 10):
		people.append({"id": id, "crew": (id - 1) / 3 + 1, "given_name": id, "family_name": id, "job": id, "reason": id,
				"habit": id, "hurt_worst": false, "moments": []})
	people[3].moments = [{"type": "future", "fall": 1, "x": 1}, {"type": "hit", "fall": 2}]
	sim.state.people = people
	_sim.advanced.emit(sim.steps)
	return sim


func _panel() -> CrewPanel:
	return _control("CrewPanel") as CrewPanel


func _panel_words() -> String:
	var words := ""
	for label: Label in _panel().find_children("*", "Label", true, false):
		if label.is_visible_in_tree():
			words += label.text + "\n"
	return words


func _settle() -> void:
	for frame in FitScroll.SETTLE_FRAMES + 4:
		await tree.process_frame
