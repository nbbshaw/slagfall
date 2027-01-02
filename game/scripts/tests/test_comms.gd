extends "screen_test.gd"
## Comms on the region screen and in the settings. comms_tests.gd checks who says what, and when.


func _init() -> void:
	has_comms = true


func _part(name: String) -> Control:
	return _main.settings.find_child(name, true, false)


## Reads the file again, as a restart does.
func _reload() -> void:
	Settings.path = SETTINGS_FILE


func test_only_one_speaks_over_a_crew() -> void:
	_new_paused_run()
	_sim.send({"type": "move_crew", "crew": 1, "x": 0, "y": 0})
	_check(not _control("StoryReply").visible, "the story leaves answers to orders to the director")
	_sim.event_received.emit({"type": "crew_hurt", "step": 2, "crew": 1, "zone": 3, "x": 0, "y": 0, "size": 3,
			"damage": 100, "health": 0, "cover": "none", "shield": null})
	_check(_control("StoryReply").visible, "but a crew that goes down speaks as before")


func test_setting() -> void:
	_main.open_settings()
	await tree.process_frame
	_check(CommsSection.chatter() == CommsSection.FULL and _part("Full").button_pressed, "everybody talks at first")
	for choice in CommsSection.CHOICES:
		_part(choice.capitalize()).button_pressed = true
		_reload()
		_check(CommsSection.chatter() == choice, "%s is still there after a restart" % choice)
		_check(_part("Full").button_group.get_pressed_button() == _part(choice.capitalize()), "only one is chosen")
	Settings.write(CommsSection.SECTION, CommsSection.CHATTER, "nonsense")
	_check(CommsSection.chatter() == CommsSection.FULL, "a value from nowhere means Full")
	Settings.clear(CommsSection.SECTION)
	for factor: float in [1.0, 2.0]:
		TextSize.apply(tree, factor)
		for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
			tree.root.size = size
			for frame in 3:
				await tree.process_frame
			for part: String in ["Full", "Reduced", "Minimal"]:
				var button: Control = _part(part)
				_check(button.get_global_rect().end.x <= tree.root.get_visible_rect().end.x and button.size.y >= 48.0,
						"%s fits a screen of %s with text at %s" % [part, size, factor])
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)
	_main._close_settings()


func test_setting_goes_with_the_feature() -> void:
	CommsDirector.enabled = false
	_main.open_settings()
	await tree.process_frame
	_check(_main.settings.find_child("Reduced", true, false) == null, "without comms there is nothing to choose")
	_main._close_settings()
	CommsDirector.enabled = true
