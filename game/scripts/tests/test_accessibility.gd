extends "screen_test.gd"
## The accessibility settings, and what each of them does.


func test_starts_off() -> void:
	_check(TextSize.factor == 1.0, "text starts at its normal size")
	_check(not AccessOptions.pause_at_warning and not AccessOptions.pause_at_report and not AccessOptions.map_list,
			"everything that changes the game's pace or screen starts off")


func test_choices_apply_and_stay() -> void:
	_main.open_settings()
	_part("Text150").set("button_pressed", true)
	(_part("Text150") as Button).pressed.emit()
	_check(TextSize.factor == 1.5, "a new text size shows at once")
	for name: String in ["LessMotion", "PauseAtWarning", "PauseAtReport", "MapList"]:
		(_part(name) as Button).button_pressed = true
	_check(Motion.reduced and AccessOptions.pause_at_warning and AccessOptions.pause_at_report and AccessOptions.map_list,
			"each switch turns its own thing on")
	_forget()
	AccessibilitySection.apply_saved(tree)
	_check(TextSize.factor == 1.5 and Motion.reduced and AccessOptions.pause_at_warning
			and AccessOptions.pause_at_report and AccessOptions.map_list, "they are still on after a restart")
	_main._close_settings()
	_main.open_settings()
	_check((_part("Text150") as Button).button_pressed and (_part("MapList") as Button).button_pressed,
			"the settings show what is chosen")
	_check(not (_part("Text100") as Button).button_pressed, "only one size is chosen")
	(_part("LessMotion") as Button).button_pressed = false
	_check(not Motion.reduced and AccessOptions.map_list, "a switch turns off alone")
	_check(tr(_part("LessMotion").text).ends_with(": off") and tr(_part("MapList").text).ends_with(": on"),
			"each switch says in words whether it is on")
	Settings.write("accessibility", "text_size", 1000)
	AccessibilitySection.apply_saved(tree)
	_check(TextSize.factor == 1.0, "a size that is not offered is ignored")
	Settings.clear("accessibility")
	AccessibilitySection.apply_saved(tree)
	_main._close_settings()


func test_automatic_pauses() -> void:
	_new_paused_run()
	_sim.set_paused(false)
	_start_phase("warning")
	_start_phase("salvage")
	_check(not _sim.paused, "nothing pauses by itself while the settings are off")
	AccessOptions.pause_at_warning = true
	_start_phase("warning")
	_check(_sim.paused and "Paused. Slag will land" in _text("Notice"), "a warning pauses, and says why")
	_check(_control("Pause").is_visible_in_tree() and _text("Pause") == "Resume", "Resume is in reach")
	_sim.set_paused(false)
	_sim._process(0.2)
	_check(not _sim.paused, "it does not pause again for the same warning")
	_start_phase("salvage")
	_check(not _sim.paused, "the report has a setting of its own")
	AccessOptions.pause_at_report = true
	_start_phase("salvage")
	_check(_sim.paused and "read the report" in _text("Notice"), "a report pauses, and says why")
	AccessOptions.pause_at_warning = false
	AccessOptions.pause_at_report = false


## With the real simulation, because it alone starts phases by itself.
func test_automatic_pause_then_continue() -> void:
	_check(SimLink.saves_runs, "runs are saved")
	AccessOptions.pause_at_warning = true
	_sim.make_sim = func() -> Object: return ClassDB.instantiate(SimLink.SIM_CLASS)
	_sim.start(43)
	_sim.set_paused(false)
	for frame in 2000:
		if _sim.paused:
			break
		_sim._process(0.2)
	var step := _sim.step()
	_check(_sim.paused and _sim.snapshot().phase == "warning", "the run pauses at its first warning")
	_check(_sim.continue_run().is_empty() and _sim.step() == step, "that moment was saved")
	_check(_sim.paused, "a continued run opens paused")
	_sim.set_paused(false)
	_sim._process(0.2)
	_check(not _sim.paused and _sim.step() > step, "Resume goes on, without pausing again for the same warning")
	AccessOptions.pause_at_warning = false


func test_list_button_follows_the_setting() -> void:
	_new_paused_run()
	_main.open_settings()
	(_part("MapList") as Button).button_pressed = true
	_main._close_settings()
	_check(_control("OpenList").visible, "the button is there after the settings close, even while paused")
	_main.open_settings()
	(_part("MapList") as Button).button_pressed = false
	_main._close_settings()
	_check(not _control("OpenList").visible, "and goes when it is turned off")


func _start_phase(phase: String) -> void:
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": phase, "fall": 1, "ends_at_step": 9})


func _part(name: String) -> Control:
	return _main.settings.find_child(name, true, false)


## Goes back to how the game starts, and reads the file again.
func _forget() -> void:
	Settings.path = SETTINGS_FILE
	TextSize.apply(tree, 1.0)
	Motion.reduced = false
	AccessOptions.pause_at_warning = false
	AccessOptions.pause_at_report = false
	AccessOptions.map_list = false
