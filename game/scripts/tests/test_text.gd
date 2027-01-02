extends "screen_test.gd"
## The text files, the text size, keys, and controls that a screen reader can reach.


func test_every_text_exists() -> void:
	var known: Array[String] = []
	var starts: Array[String] = []
	for file in DirAccess.get_files_at("res://text"):
		# The story's own tests check its lines.
		if file.get_extension() != "csv" or file == "voices.csv":
			continue
		starts.append(file.get_basename())
		var table := FileAccess.open("res://text/" + file, FileAccess.READ)
		table.get_csv_line()
		while not table.eof_reached():
			var row := table.get_csv_line()
			if row.size() > 2:
				known.append_array([row[0], row[1]])
	_check("screen" in starts and known.size() > 100, "the text files can be read")
	var wanted := RegEx.create_from_string("\"((?:%s)\\.[a-z0-9_.%%]+)" % "|".join(starts))
	for path in _files("res://scripts") + _files("res://scenes"):
		if "/tests/" in path:
			continue
		for found in wanted.search_all(FileAccess.get_file_as_string(path)):
			# A key that is finished while running only has its start here.
			var start := found.get_string(1).get_slice("%", 0)
			var exists := start in known
			if start.ends_with(".") or start != found.get_string(1):
				exists = known.any(func(key: String) -> bool: return key.begins_with(start))
			_check(exists, "%s has no text for %s" % [path, start])


func test_no_keys_or_blanks_on_screen() -> void:
	var sim := _new_paused_run()
	for phase: String in ["calm", "warning", "fall", "salvage"]:
		sim.state.phase = phase
		_sim.advanced.emit(sim.steps)
		_check_words(phase)
	for task: String in ["idle", "move", "shelter", "gather", "repair_pad", "repair_shield"]:
		sim.state.crews[0].task = task
		_sim.advanced.emit(sim.steps)
		_check_words(task)
	for reason: String in ["wrong_step", "run_over", "outside_map", "no_such_crew", "crew_down", "not_understood"]:
		_sim.event_received.emit({"type": "order_refused", "step": 1, "reason": reason})
		_check_words(reason)
	for reason: String in ["pile_empty", "repaired", "no_metal"]:
		_sim.event_received.emit({"type": "crew_finished", "step": 1, "crew": 1, "reason": reason, "x": 0, "y": 0})
		_check_words(reason)
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": 1, "ends_at_step": 9})
	for cover: String in ["none", "broken", "setting_up", "failed"]:
		for size in [1, 2, 3, 4]:
			for hurt: Dictionary in [{"type": "pad_damaged"}, {"type": "crew_hurt", "crew": 1}, {"type": "crew_hurt", "crew": 2}]:
				_sim.event_received.emit(hurt.merged({"step": 1, "zone": 1, "x": 0, "y": 0, "size": size, "damage": 5,
						"health": 0 if hurt.get("crew") == 1 else 5, "cover": cover, "shield": null if cover == "none" else 1}))
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "salvage", "fall": 1, "ends_at_step": 9})
	_check_words("a report")


func test_text_size() -> void:
	_new_paused_run()
	TextSize.apply(tree, 1.5)
	for part: Array in [["Shelter", 20], ["ReportTitle", 30], ["Status", 20], ["Crew1/First", 20]]:
		var size: int = (_control("Crew1").get_node("First") if part[0] == "Crew1/First" else _control(part[0])).get_theme_font_size("font_size")
		_check(size == part[1], "%s follows the text size: %d" % [part[0], size])
	TextSize.apply(tree, 1.0)
	_check(_control("Shelter").get_theme_font_size("font_size") == 16, "the text goes back to its normal size")


func test_buttons_can_be_read_out() -> void:
	_new_paused_run()
	for button: Button in screen.find_children("*", "Button", true, false):
		# Arrows and Enter work in the list and under More, and nowhere else, so that Space stays free for pause.
		var wanted := Control.FOCUS_ACCESSIBILITY
		if hud.targets.is_ancestor_of(button) or hud.setup.is_ancestor_of(button):
			wanted = Control.FOCUS_ALL
		_check(button.focus_mode == wanted, "a screen reader can reach " + button.name)


func test_messages_are_read_out_once() -> void:
	_new_paused_run()
	var parts := ["Notice", "ReportTitle", "ReportText"]
	for part: String in parts:
		_check(_control(part).accessibility_live == AccessibilityServer.LIVE_POLITE, "a screen reader says the " + part)
	hud.targets.open()
	_check(_control("ListMessage").accessibility_live == AccessibilityServer.LIVE_POLITE, "the open list says its messages")
	for part: String in parts:
		_check(_control(part).accessibility_live == AccessibilityServer.LIVE_OFF, "nothing says the %s as well" % part)
	hud.targets.close()
	for part: String in parts:
		_check(_control(part).accessibility_live == AccessibilityServer.LIVE_POLITE, "the %s is said again" % part)


func test_keys_can_be_changed() -> void:
	_new_paused_run()
	var old := InputMap.action_get_events("pause")
	InputMap.action_erase_events("pause")
	var key := InputEventKey.new()
	key.physical_keycode = KEY_P
	InputMap.action_add_event("pause", key)
	await _press_key(KEY_SPACE)
	_check(_sim.paused, "the old key does nothing")
	await _press_key(KEY_P)
	_check(not _sim.paused, "the new key works")
	InputMap.action_erase_events("pause")
	InputMap.action_add_event("pause", old[0])
	var from := _camera.position
	var move := InputEventKey.new()
	move.physical_keycode = KEY_D
	move.pressed = true
	await _send(move)
	_camera._process(0.1)
	_check(_camera.position.x > from.x, "D moves the view right")
	move = move.duplicate()
	move.pressed = false
	await _send(move)


func test_reduced_motion() -> void:
	_new_paused_run()
	Motion.reduced = true
	var before := view._flashes.get_child_count()
	FlashLimit.reset()
	view._burst(Vector3.ZERO, 3, Palette.SLAG)
	_check(view._flashes.get_child_count() == before + 1, "a burst becomes a ring that stays in place")
	_check(view._flashes.get_child(-1).scale.x == 12.0, "the ring starts at its full size")
	Motion.reduced = false


func _check_words(when: String) -> void:
	for label: Node in screen.find_children("*", "", true, false):
		if label is Label or label is Button or label is Label3D:
			var words := tr(label.text)
			_check(not words.begins_with("screen.") and not "\nscreen." in words and not "{" in words,
					"%s shows words: %s: %s" % [label.name, when, words])


func _files(folder: String) -> Array[String]:
	var found: Array[String] = []
	for name in DirAccess.get_directories_at(folder):
		found += _files(folder.path_join(name))
	for name in DirAccess.get_files_at(folder):
		if name.get_extension() in ["gd", "tscn"]:
			found.append(folder.path_join(name))
	return found


## What is pressed or read in a fall is as large as all other text. Only a second line may be smaller.
func test_nothing_to_press_is_small() -> void:
	_new_paused_run()
	orders.toggle_crew(1)
	await tree.process_frame
	for part in hud.orders.parts():
		if part is CrewButton:
			_check((part.get_node("First") as Label).get_theme_font_size("font_size") >= 16, "%s is large enough" % part.name)
		elif part is Button:
			_check(part.get_theme_font_size("font_size") >= 16, "%s is large enough" % part.name)
