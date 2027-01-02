extends "screen_test.gd"
## Playing with a keyboard and mouse, and changing the keys.


func test_new_run_by_key() -> void:
	_sim.make_sim = func() -> Object: return FakeSim.new()
	await _press_key(KEY_1)
	_check("Press Start first" in _text("Notice"), "a crew key before a run says what to do")
	await _press_key(KEY_TAB)
	_check(_control("Seed").has_focus(), "Tab reaches the seed box")
	await _press_key(KEY_TAB)
	_check(_control("Start").has_focus(), "Tab goes on to the buttons beside it")
	var place := _camera.position
	await _hold(KEY_D)
	_check(_camera.position == place, "the map stays still while a button has the keys")
	await _press_key(KEY_ENTER)
	_check(_sim.is_running(), "Enter presses the button in focus")
	_check(not _control("Cross").visible and _sim.waits_for_order, "and does nothing else")
	_check(tree.root.gui_get_focus_owner() == null, "a pressed button gives the keys back")

	var first := _sim._sim
	await _press_key(KEY_N)
	_check(_sim._sim == first and _text("Start") == "End this run?", "the first press only asks")
	hud.setup._asked_at -= SetupPanel.TOO_SOON
	await _press_key(KEY_N)
	_check(_sim._sim != first and not hud.setup.visible, "the second press starts a new run")
	await _press_key(KEY_M)
	_check(hud.setup.visible, "M opens More")
	await _press_key(KEY_M)
	_check(not hud.setup.visible, "M closes More")
	first = _sim._sim
	first.state.outcome = "survived"
	await _press_key(KEY_N)
	_check(_sim._sim != first, "one press plays again after a run")


func test_map_list_by_key() -> void:
	_new_paused_run()
	await _press_key(KEY_L)
	_check(hud.targets.visible, "L opens the list, also while its button is switched off")
	await _press_key(KEY_L)
	_check(not hud.targets.visible, "L closes the list")
	_check(tree.root.gui_get_focus_owner() == null, "and gives the keys back")


func test_saved_run_by_key() -> void:
	_new_paused_run()
	_main.show_screen(&"region")
	_find_parts()
	_sim.make_sim = func() -> Object: return FakeSim.new()
	screen.look_for_save()
	for frame in 2:
		await tree.process_frame
	await _press_key(KEY_N)
	_check(not _sim.is_running() and _text("Start") == "Replace?", "N asks before it replaces a saved run")
	await _press_key(KEY_TAB)
	_check(_control("Continue").has_focus(), "Tab reaches Continue first")
	for button: String in ["Menu", "Settings"]:
		if _control(button).visible:
			await _press_key(KEY_TAB)
			_check(_control(button).has_focus(), "then %s" % button)
	await _press_key(KEY_TAB)
	_check(_control("Seed").has_focus(), "and then the seed box")
	_control("Continue").grab_focus()
	await _press_key(KEY_ENTER)
	_check(_sim.is_running() and _sim.was_continued, "Enter on Continue goes on with the saved run")
	_check(not _control("Cross").visible, "and does nothing else")
	_check(tree.root.gui_get_focus_owner() == null, "Continue gives the keys back")


func test_waiting_run_by_key() -> void:
	_sim.make_sim = func() -> Object: return FakeSim.new()
	_sim.start(1)
	await _press_key(KEY_X)
	_check(_sim.speed == 2 and _sim.waits_for_order, "a speed key does not begin a run that waits")
	await _press_key(KEY_1)
	_check(_sim.waits_for_order, "nor does choosing a crew")
	await _press_key(KEY_Q)
	_check(not _sim.waits_for_order and not _sim.paused, "the first order by key begins it")
	_sim.start(1)
	await _press_key(KEY_SPACE)
	_check(not _sim.waits_for_order and not _sim.paused, "so does the pause key")
	await _press_key(KEY_SPACE)
	_check(_sim.paused, "which then pauses")


func test_orders_by_key() -> void:
	var sim := _new_paused_run()
	await tree.process_frame
	await _press_key(KEY_Q)
	_check("Choose a crew" in _text("Notice") and sim.command.is_empty(), "an order needs a crew")
	await _press_key(KEY_9)
	_check("no crew 9" in _text("Notice"), "a key for a crew that is not there is answered")
	await _press_key(KEY_M)
	await _press_key(KEY_2)
	_check(orders.chosen_crew() == 2 and hud.orders.visible, "a number chooses its crew and shows the orders")
	var expected := {KEY_Q: "shelter_crew", KEY_T: "treat_crew", KEY_E: "repair_pad", KEY_R: "repair_shield"}
	for key: Key in expected:
		orders.clear()
		await _press_key(KEY_2)
		await _press_key(key)
		_check(sim.command.type == expected[key] and sim.command.crew == 2,
				"%s orders %s while paused" % [OS.get_keycode_string(key), expected[key]])
	_check(orders.chosen_crew() == 0, "an order lets go of the crew")
	await _press_key(KEY_2)
	_check(orders.chosen_crew() == 2, "after an order, its number chooses the crew again")
	await _press_key(KEY_2)
	_check(orders.chosen_crew() == 0, "the same number lets the crew go")
	await _press_key(KEY_B)
	_check(orders.choice == Orders.Choice.NEW_SHIELD, "B starts a new shield")
	await _press_key(KEY_ESCAPE)
	_check(orders.choice == Orders.Choice.NOTHING, "Escape puts it away")

	var copy := InputEventKey.new()
	copy.physical_keycode = KEY_C
	copy.ctrl_pressed = true
	copy.pressed = true
	await _send(copy)
	_check(_sim.speed == 1, "Ctrl+C is not the key for speed")
	await _press_key(KEY_C)
	_check(_sim.speed == 4, "C sets 4x")
	_sim.set_speed(1)


func test_places_by_key() -> void:
	var sim := _new_paused_run()
	await tree.process_frame
	var cross: Control = _control("Cross")
	_check(not cross.visible, "there is no cross until a key asks for it")
	_camera.look_at_ground(Ground.to_world(12000, 12000))
	await _press_key(KEY_1)
	await _press_key(KEY_ENTER)
	_check(cross.visible and sim.command.is_empty(), "the first press shows the cross and orders nothing")
	await _press_key(KEY_ENTER)
	# On generated land, a hill can lie in front of the place that the camera looks at.
	var aim := _camera.ground_at(cross.spot) * Ground.UNITS_PER_METRE
	_check(sim.command.type == "move_crew" and absf(sim.command.x - aim.x) < 30 and absf(sim.command.y - aim.z) < 30,
			"the next press sends the crew to the cross")
	await _press_key(KEY_1)
	_camera.look_at_ground(Ground.to_world(6000, 6000))
	await _press_key(KEY_ENTER)
	_check(sim.command.type == "gather", "metal under the cross is gathered")
	sim.state.merge({"metal": 60, "rare_metal": 30}, true)
	_sim.advanced.emit(sim.steps)
	await _press_key(KEY_B)
	await _press_key(KEY_ENTER)
	_check(sim.command.type != "build_shield", "Enter marks a place for a shield under the cross")
	(orders.shield_placer as PlacingFeature)._shown_at -= PlacingFeature.TOO_SOON
	await _press_key(KEY_ENTER)
	_check(sim.command.type == "build_shield", "and builds it there")
	await _tap(_centre("Crew3"))
	_check(not cross.visible, "a touch takes the cross away")


func test_list_and_keys() -> void:
	_new_paused_run()
	await tree.process_frame
	orders.toggle_crew(1)
	hud.targets.open()
	await tree.process_frame
	var place := _camera.position
	await _hold(KEY_DOWN)
	_check(_camera.position == place, "arrows move through the open list, not the map")
	await _press_key(KEY_ESCAPE)
	_check(not hud.targets.visible and orders.chosen_crew() == 1, "Escape closes the list and keeps the crew")
	await _hold(KEY_DOWN)
	_check(_camera.position != place, "arrows move the map again")


func test_right_click() -> void:
	_new_paused_run()
	await tree.process_frame
	orders.toggle_crew(2)
	var at := Vector2(640, 300)
	await _mouse_button(at, MOUSE_BUTTON_RIGHT, true)
	await _move_mouse(at + Vector2(90, 0))
	await _mouse_button(at + Vector2(90, 0), MOUSE_BUTTON_RIGHT, false)
	_check(orders.chosen_crew() == 2, "dragging with the right button only moves the map")
	await _mouse_button(at, MOUSE_BUTTON_RIGHT, true)
	await _mouse_button(at, MOUSE_BUTTON_RIGHT, false)
	_check(orders.chosen_crew() == 0, "a right click lets the crew go")


func test_report_by_key() -> void:
	_new_paused_run()
	await _press_key(KEY_F)
	_check("no report" in _text("Notice"), "asking for a report too early is answered")
	hud.report.show_report("Fall 1", "A line\n".repeat(40), false)
	for frame in 3:
		await tree.process_frame
	var scroll: ScrollContainer = _control("ReportScroll")
	await _press_key(KEY_PAGEDOWN)
	_check(scroll.scroll_vertical > 0, "Page Down moves the report")
	await _press_key(KEY_PAGEUP)
	_check(scroll.scroll_vertical == 0, "Page Up moves it back")
	await _press_key(KEY_F)
	_check(not hud.report.visible, "F closes the report")


func test_key_panel() -> void:
	_new_paused_run()
	_main.open_settings()
	await tree.process_frame
	var panel: KeyPanel = _main.settings.find_children("*", "KeyPanel", true, false)[0]
	var message: Label = panel.find_child("Message")
	var reset: Button = panel.get_node("Reset")
	for action in KeyBindings.actions():
		_check(KeyBindings.action_name(action) != "keys.action." + action, "%s has a name to show" % action)
		_check(not KeyBindings.keys_of(action).is_empty(), "%s starts with a key" % action)
		_check((panel.find_child(action + "_1", true, false) != null) == KeyBindings.is_used(action),
				"%s is listed only if it does something" % action)
	for action in KeyBindings.FEATURES:
		_check(action in KeyBindings.actions() and FileAccess.file_exists("res://data/%s.json" % KeyBindings.FEATURES[action].get_slice("/", 0)),
				"%s belongs to a feature that exists" % action)

	var shelter: Button = panel.find_child("shelter_1", true, false)
	shelter.grab_focus()
	await _press_key(KEY_ENTER)
	_check(shelter.text == "Press a key", "Enter on a key waits for a new one")
	await _press_key(KEY_ESCAPE)
	_check(shelter.text == "Q", "Escape leaves the key as it is")
	_check(_main.settings != null, "and does not close the settings")
	shelter.pressed.emit()
	await _press_key(KEY_SHIFT)
	_check(shelter.text == "Press a key", "Shift alone cannot be a key")
	await _press_key(KEY_SPACE)
	_check(shelter.text == "Space", "the new key shows")
	_check(_sim.paused, "a new key does not also do its old job")
	_check("no key now: Pause" in message.text, "it says which action lost the key")
	_check(KeyBindings.keys_of(&"pause").is_empty(), "a key never does two things")
	_check("Space" in _control("Shelter").tooltip_text, "the button in the game shows the new key")
	(panel.find_child("shelter_2", true, false) as Button).pressed.emit()
	await _press_key(KEY_V)
	_check(KeyBindings.is_used(&"beacon") or KeyBindings.action_name(&"beacon") not in message.text,
			"no message names an action that is not in the list: " + message.text)
	(panel.find_child("shelter_2", true, false) as Button).pressed.emit()
	await _press_key(KEY_J)
	_check(KeyBindings.keys_of(&"shelter") == [KEY_SPACE, KEY_J], "an action can have two keys")

	KeyBindings.apply_saved(tree)
	_check(KeyBindings.keys_of(&"shelter") == [KEY_SPACE, KEY_J], "changed keys are there after a restart")
	_check(KeyBindings.keys_of(&"pause").is_empty(), "and so is a lost one")
	(panel.find_child("report_down_1", true, false) as Button).pressed.emit()
	for frame in 3:
		await tree.process_frame
	var view_of_rows: Control = _main.settings.find_children("*", "ScrollContainer", true, false)[0]
	_check(view_of_rows.get_global_rect().encloses(message.get_global_rect()), "the message is in view, however long the list")
	await _press_key(KEY_ESCAPE)
	reset.pressed.emit()
	KeyBindings.apply_saved(tree)
	_check(KeyBindings.keys_of(&"shelter") == [KEY_Q] and KeyBindings.keys_of(&"pause") == [KEY_SPACE],
			"every key can be put back")
	await _press_key(KEY_ESCAPE)
	await tree.process_frame
	_check(_main.settings == null, "Escape closes the settings when no key is awaited")


func test_no_key_does_two_things() -> void:
	InputMap.load_from_project_settings()
	var used := {}
	for action in KeyBindings.actions():
		for key in KeyBindings.keys_of(action):
			_check(key not in used, "%s and %s have the same key" % [action, used.get(key)])
			used[key] = action


func test_damaged_settings() -> void:
	_save_keys({"shelter": ["x", -4, KEY_SHIFT, KEY_SPACE], "treat": 7, "repair_pad": ["x"], "gone_action": [KEY_K]})
	KeyBindings.apply_saved(tree)
	_check(KeyBindings.keys_of(&"shelter") == [KEY_SPACE], "only usable keys are taken from a damaged file")
	_check(KeyBindings.keys_of(&"treat") == [KEY_T], "an entry that makes no sense is left out")
	_check(KeyBindings.keys_of(&"repair_pad") == [KEY_E], "an entry without any key goes back to the first keys")
	_check(KeyBindings.keys_of(&"pause").is_empty(), "a saved key wins over one the game starts with")
	KeyBindings.reset(tree)
	var file := ConfigFile.new()
	file.load(SETTINGS_FILE)
	_check(file.get_value("other", "text_size", 0) == 2, "saving keys leaves other settings alone")

	_save_keys({"shelter": [KEY_K], "treat": [KEY_K, KEY_J]})
	KeyBindings.apply_saved(tree)
	_check(KeyBindings.keys_of(&"shelter") == [KEY_K] and KeyBindings.keys_of(&"treat") == [KEY_J],
			"a key saved twice only does one thing")
	KeyBindings.reset(tree)


func test_saved_keys_at_start() -> void:
	_save_keys({"shelter": [KEY_K]})
	var other: Main = load("res://scenes/main.tscn").instantiate()
	tree.root.add_child(other)
	_check(KeyBindings.keys_of(&"shelter") == [KEY_K], "the game starts with the saved keys")
	other.queue_free()
	await tree.process_frame
	KeyBindings.reset(tree)


func test_held_keys() -> void:
	_new_paused_run()
	for frame in 2:
		await _send(_key(KEY_1, true, frame > 0))
	await _send(_key(KEY_1, false))
	_check(orders.chosen_crew() == 1, "holding a crew's key does not let the crew go again")
	for frame in 2:
		await _send(_key(KEY_SPACE, true, frame > 0))
	await _send(_key(KEY_SPACE, false))
	_check(not _sim.paused, "holding Space pauses or resumes once")
	_sim.set_paused(true)


func test_buttons_and_keys() -> void:
	_new_paused_run()
	hud.pace.open_more(true)
	await tree.process_frame
	var start: Button = _control("Start")
	var at := _centre("Start")
	await _mouse_button(at, MOUSE_BUTTON_LEFT, true)
	await _move_mouse(Vector2(640, 300))
	await _mouse_button(Vector2(640, 300), MOUSE_BUTTON_LEFT, false)
	await tree.process_frame
	_check(not start.has_focus(), "Start gives the keys back when the mouse slides off it")
	await _press_key(KEY_SPACE)
	_check(not _sim.paused and start.text != "End this run?", "so Space still resumes")
	_sim.set_paused(true)
	await _click(at)
	await tree.process_frame
	_check(tree.root.gui_get_focus_owner() == null, "a clicked button gives the keys back")
	(_control("Check") as Button).grab_focus()
	await _press_key(KEY_ENTER)
	_check("recording" in _text("Status"), "Enter presses the button in focus")
	_check(hud.setup.visible and not _control("Cross").visible, "and does not also choose a place on the map")
	hud.pace.open_more(false)

	KeyBindings.change(tree, &"cancel", 0, KEY_ENTER)
	_main.open_settings()
	await tree.process_frame
	var row: Button = _main.settings.find_child("shelter_1", true, false)
	row.grab_focus()
	await _press_key(KEY_ENTER)
	await tree.process_frame
	_check(_main.settings != null, "Enter on a key row does not also go back, whatever Enter does")
	if _main.settings != null:
		_main.settings.closed.emit()
		await tree.process_frame
	orders.toggle_crew(1)
	hud.targets.open()
	await _press_key(KEY_ENTER)
	_check(hud.targets.visible, "nor does Enter in the list also close it")
	hud.targets.close()
	KeyBindings.reset(tree)


func test_cross_on_a_small_screen() -> void:
	var sim := _new_paused_run()
	# Away from the cross, or it would choose one of them.
	for crew: Dictionary in sim.state.crews:
		crew.merge({"x": 1000, "y": 1000, "target_x": 1000, "target_y": 1000}, true)
	_sim.advanced.emit(sim.steps)
	tree.root.size = Vector2i(640, 360)
	TextSize.apply(tree, 2.0)
	orders.toggle_crew(1)
	for frame in 4:
		await tree.process_frame
	await _press_key(KEY_ENTER)
	await tree.process_frame
	var cross: MapCross = _control("Cross")
	for part: Rect2 in hud.covered_parts():
		_check(not part.has_point(cross.spot), "no panel covers the cross")
	_check(Rect2(Vector2.ZERO, Vector2(640, 360)).has_point(cross.spot), "the cross is on the screen")
	var wanted := Ground.to_units(_camera.ground_at(cross.spot))
	sim.state.piles.clear()
	sim.state.shields.clear()
	_sim.advanced.emit(sim.steps)
	await _press_key(KEY_ENTER)
	_check(sim.command.type in ["move_crew", "shelter_crew"], "the key chooses the ground under the cross")
	if sim.command.type == "move_crew":
		_check(Vector2(sim.command.x - wanted.x, sim.command.y - wanted.y).length() < 30, "and not the middle of the screen")
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)
	for frame in 2:
		await tree.process_frame


func test_cross_without_room() -> void:
	var cross: MapCross = _control("Cross")
	var parts: Array[Rect2] = [Rect2(Vector2.ZERO, cross.size)]
	cross.covered = func() -> Array[Rect2]: return parts.duplicate()
	cross.place()
	cross.show()
	cross.spot = Vector2.ONE
	await tree.process_frame
	await tree.process_frame
	_check(cross.spot == Vector2.ONE, "without room anywhere, it does not search again on every frame")
	parts[0].size.x /= 2.0
	await tree.process_frame
	await tree.process_frame
	_check(cross.spot.x > cross.size.x / 2.0, "it moves into the room that a closed panel leaves")
	cross.hide()
	cross.covered = hud.covered_parts


func _save_keys(keys: Dictionary) -> void:
	var file := ConfigFile.new()
	# Keeps what else is saved, such as the lessons that this player knows.
	file.load(SETTINGS_FILE)
	file.set_value("other", "text_size", 2)
	if file.has_section("keys"):
		file.erase_section("keys")
	for action: String in keys:
		file.set_value("keys", action, keys[action])
	file.save(SETTINGS_FILE)
	Settings.path = SETTINGS_FILE


func _key(key: Key, pressed: bool, echo := false) -> InputEventKey:
	var event := InputEventKey.new()
	event.physical_keycode = key
	event.keycode = key
	event.pressed = pressed
	event.echo = echo
	return event


## Holds a key while the camera takes a tenth of a second.
func _hold(key: Key) -> void:
	var event := InputEventKey.new()
	event.physical_keycode = key
	event.pressed = true
	await _send(event)
	_camera._process(0.1)
	event = event.duplicate()
	event.pressed = false
	await _send(event)
