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
	_check(not _control("Cross").visible and not _sim.paused, "and does nothing else")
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
		await _press_key(key)
		_check(sim.command.type == expected[key] and sim.command.crew == 2,
				"%s orders %s while paused" % [OS.get_keycode_string(key), expected[key]])
	await _press_key(KEY_2)
	_check(orders.chosen_crew() == 2, "after an order, its number keeps the crew for the next one")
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
	_check(sim.command.type == "move_crew" and absi(sim.command.x - 12000) < 30 and absi(sim.command.y - 12000) < 30,
			"the next press sends the crew to the cross")
	_camera.look_at_ground(Ground.to_world(6000, 6000))
	await _press_key(KEY_ENTER)
	_check(sim.command.type == "gather", "metal under the cross is gathered")
	await _press_key(KEY_B)
	await _press_key(KEY_ENTER)
	_check(sim.command.type == "build_shield", "a shield is built under the cross")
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


func test_damaged_settings() -> void:
	var file := ConfigFile.new()
	file.set_value("other", "text_size", 2)
	file.set_value("keys", "shelter", ["x", -4, KEY_SPACE])
	file.set_value("keys", "treat", 7)
	file.set_value("keys", "gone_action", [KEY_K])
	file.save(SETTINGS_FILE)
	Settings.path = SETTINGS_FILE
	KeyBindings.apply_saved(tree)
	_check(KeyBindings.keys_of(&"shelter") == [KEY_SPACE], "only real keys are taken from a damaged file")
	_check(KeyBindings.keys_of(&"treat") == [KEY_T], "an entry that makes no sense is left out")
	_check(KeyBindings.keys_of(&"pause").is_empty(), "a saved key wins over one the game starts with")
	KeyBindings.reset(tree)
	file.load(SETTINGS_FILE)
	_check(file.get_value("other", "text_size", 0) == 2, "saving keys leaves other settings alone")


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
