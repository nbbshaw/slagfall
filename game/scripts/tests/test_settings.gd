extends "screen_test.gd"
## The settings screen, what it saves, and the run that waits beneath it.


func test_values_are_kept() -> void:
	Settings.write("test", "size", 3)
	_check(Settings.read("test", "size", 1) == 3, "a value is read back")
	_reload()
	_check(Settings.read("test", "size", 1) == 3, "a value is still there after a restart")
	_check(Settings.read("test", "other", 1) == 1, "a value that was never set has its default")
	_check(Settings.read("test", "size", "none") == "none", "a value of the wrong type is ignored")
	Settings.write("other", "size", 4)
	Settings.clear("test")
	_reload()
	_check(Settings.read("test", "size", 1) == 1, "a cleared section has its defaults")
	_check(Settings.read("other", "size", 1) == 4, "clearing leaves the other sections")
	Settings.clear("other")


func test_run_waits_beneath() -> void:
	_new_paused_run()
	_sim.set_paused(false)
	_main.open_settings()
	_main.open_settings()
	await tree.process_frame
	_check(_sim.paused and not hud.visible, "opening the settings stops the run")
	var p := InputEventKey.new()
	p.physical_keycode = KEY_P
	# Space would press the button that has focus.
	InputMap.action_add_event("pause", p)
	var place := _camera.position
	await _press_key(KEY_P)
	await _press_key(KEY_C)
	await _touch(0, Vector2(5, 400), true)
	await _slide(0, Vector2(300, 300))
	await _touch(0, Vector2(300, 300), false)
	_check(_sim.paused and _sim.speed == 1 and _camera.position == place, "nothing reaches the run")
	InputMap.action_erase_event("pause", p)
	await _press_key(KEY_ESCAPE)
	await tree.process_frame
	_check(_main.settings == null and hud.visible, "Escape closes the settings")
	_check(not _sim.paused, "the run goes on")
	_sim.set_paused(true)
	_main.open_settings()
	await _click(_part("Back").get_global_rect().get_center())
	await tree.process_frame
	_check(_main.settings == null and _sim.paused, "a run that was paused stays paused")
	_main.open_settings()
	tree.root.propagate_notification(Node.NOTIFICATION_WM_GO_BACK_REQUEST)
	_check(not tree.quit_on_go_back, "Android's back button does not close the game")
	await tree.process_frame
	await tree.process_frame
	_check(_main.settings == null and tree.quit_on_go_back, "Android's back button closes the settings")


## On a phone, switches fill most of the page.
func test_dragging_from_a_switch_scrolls() -> void:
	tree.root.size = Vector2i(640, 360)
	_main.open_settings()
	for i in 3:
		await tree.process_frame
	var scroll: ScrollContainer = _part("Scroll")
	var switch: CheckButton = null
	for button: CheckButton in _main.settings.find_children("*", "CheckButton", true, false):
		if switch == null and button.is_visible_in_tree():
			switch = button
	scroll.ensure_control_visible(switch)
	for i in 3:
		await tree.process_frame
	var before := scroll.scroll_vertical
	var was := switch.button_pressed
	var from := switch.get_global_rect().get_center()
	var way := Vector2.UP if before < 100 else Vector2.DOWN
	_touch(1, from, true)
	for step in range(1, 9):
		_slide(1, from + way * 10.0 * step, way * 10.0)
		await tree.process_frame
	_touch(1, from + way * 80.0, false)
	await tree.process_frame
	_check(absi(scroll.scroll_vertical - before) > 30, "the page scrolls: %d to %d" % [before, scroll.scroll_vertical])
	_check(switch.button_pressed == was, "the switch stays as it was")
	scroll.ensure_control_visible(switch)
	for i in 30:
		await tree.process_frame
	await _tap(switch.get_global_rect().get_center())
	_check(switch.button_pressed != was, "a tap still turns it")
	switch.button_pressed = was
	_main._close_settings()


func test_volumes() -> void:
	_main.open_settings()
	var slider: HSlider = _part("Music")
	_check(slider.value == 100, "the music starts at full volume")
	slider.grab_focus()
	await _press_key(KEY_LEFT)
	_check(slider.value == 95, "an arrow key changes a volume")
	slider.value = 50
	_check(_volume("Music") == 0.25 and _volume("Effects") == 1.0, "a slider changes its own volume only")
	_reload()
	_part("Master").set("value", 0)
	_check(_volume("Master") == 0.0, "the sound can be turned off")
	AudioServer.set_bus_volume_linear(AudioServer.get_bus_index("Music"), 1.0)
	SoundSection.apply_saved(tree)
	_check(_volume("Music") == 0.25, "the volume is the same after a restart")
	for bus in SoundSection.BUSES:
		_part(bus).set("value", 100)
	await _press_key(KEY_ESCAPE)
	await tree.process_frame


func test_settings_fit_phones() -> void:
	_main.open_settings()
	for text: float in [1.0, 2.0]:
		TextSize.apply(tree, text)
		for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360), Vector2i(844, 390)]:
			tree.root.size = size
			for frame in 3:
				await tree.process_frame
			var screen_area := tree.root.get_visible_rect()
			for control: Control in _main.settings.find_children("*", "Control", true, false):
				if control is Label or control.focus_mode == Control.FOCUS_NONE:
					var rect := control.get_global_rect()
					_check(rect.position.x >= 0 and rect.end.x <= screen_area.end.x,
							"%s is not cut off at %s, text %s" % [control.name, size, text])
					continue
				control.grab_focus()
				await tree.process_frame
				await tree.process_frame
				var rect := control.get_global_rect()
				_check(rect.size.x >= 48 and rect.size.y >= 48, "%s is finger sized" % control.name)
				_check(screen_area.encloses(rect), "%s can be reached at %s, text %s" % [control.name, size, text])
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)
	for label: Label in _main.settings.find_children("*", "Label", true, false):
		_check(not tr(label.text).begins_with("menu.") and not "{" in label.text, "%s shows words" % label.text)
	# Also when the text is already large as the settings open.
	_part("Back").pressed.emit()
	await tree.process_frame
	await tree.process_frame
	tree.root.size = Vector2i(844, 390)
	TextSize.apply(tree, 2.0)
	_main.open_settings()
	for frame in 3:
		await tree.process_frame
	_check(tree.root.get_visible_rect().encloses(_part("Scroll").get_global_rect()), "the settings fit when text is already large")
	TextSize.apply(tree, 1.0)
	_part("Back").pressed.emit()
	await tree.process_frame


func _part(name: String) -> Control:
	return _main.settings.find_child(name, true, false)


func _volume(bus: String) -> float:
	return snappedf(AudioServer.get_bus_volume_linear(AudioServer.get_bus_index(bus)), 0.001)


## Reads the file again, as a restart does.
func _reload() -> void:
	Settings.path = SETTINGS_FILE


func test_player_can_open_the_settings() -> void:
	_new_paused_run()
	(_control("More") as Button).button_pressed = true
	await tree.process_frame
	await tree.process_frame
	await _tap(_centre("Settings"))
	_check(_main.settings != null and _part("Music").is_visible_in_tree(), "the music volume is under More, Settings")
	await _press_key(KEY_ESCAPE)
	await tree.process_frame
	_check(_main.settings == null and _sim.is_running(), "the run is still there afterwards")


func test_jokes() -> void:
	_main.open_settings()
	_check(_part("Jokes").get("value") == 75, "three reports in four may joke at first")
	var usual: String = _part("Answer").get("text")
	_part("Jokes").set("value", 100)
	var at_most: String = _part("Answer").get("text")
	_part("Jokes").set("value", 0)
	_reload()
	_check(JokeSection.percent() == 0, "the choice is still there after a restart")
	_check(_part("Answer").get("text") not in [usual, at_most] and usual != at_most, "Tally answers at both ends")
	Settings.clear(JokeSection.SECTION)
	_part("Back").pressed.emit()
	await tree.process_frame
