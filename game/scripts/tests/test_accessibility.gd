extends "screen_test.gd"
## The accessibility settings, and what each of them does.


## Measures the plain look, whatever the game uses.
func open_game() -> void:
	Looks.models = false
	Looks.land = false
	await super()


func test_starts_off() -> void:
	_check(TextSize.factor == 1.0, "text starts at its normal size")
	_check(not AccessOptions.pause_at_warning and not AccessOptions.pause_at_report and not AccessOptions.map_list
			and not Palette.colour_blind_friendly, "everything that changes the game's pace or screen starts off")


func test_choices_apply_and_stay() -> void:
	_main.open_settings()
	_part("Text150").set("button_pressed", true)
	(_part("Text150") as Button).pressed.emit()
	_check(TextSize.factor == 1.5, "a new text size shows at once")
	for name: String in ["FriendlyColours", "LessMotion", "PauseAtWarning", "PauseAtReport", "MapList"]:
		(_part(name) as Button).button_pressed = true
	_check(Motion.reduced and AccessOptions.pause_at_warning and AccessOptions.pause_at_report and AccessOptions.map_list
			and Palette.colour_blind_friendly, "each switch turns its own thing on")
	_forget()
	AccessibilitySection.apply_saved(tree)
	_check(TextSize.factor == 1.5 and Motion.reduced and AccessOptions.pause_at_warning
			and AccessOptions.pause_at_report and AccessOptions.map_list and Palette.colour_blind_friendly, "they are still on after a restart")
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


func test_a_wave_warns_like_slag() -> void:
	var wave := {"type": "wave_started", "step": 0, "fall": 2, "timing": "in_calm", "kind": "marcher", "count": 3, "x": 0, "y": 8192}
	var sim := _new_paused_run()
	sim.state["waves"] = {"coming": null, "here": null, "phase_waits_until_step": null, "enemies": [], "reach": 384,
			"pad_damage_per_second": 1, "crew_damage_per_second": 5, "damage_per_size": 50, "crew_hits_for_per_second": 3}
	_sim.advanced.emit(sim.steps)
	_sim.set_paused(false)
	_sim.set_speed(4)
	_sim.event_received.emit(wave.merged({"timing": "through_the_fall"}, true))
	_check(_sim.speed == 4, "one that comes with a slag warning leaves it to that")
	_sim.event_received.emit(wave)
	# Calm begins in the same step, and tells of its fall after the wave.
	hud.notice.show_notice("Something else.")
	await tree.process_frame
	_check(_sim.speed == 1 and not _sim.paused, "a wave goes back to 1x, and the game goes on")
	_check(_text("Notice").begins_with("3 machines are on their way"), "its message stays: " + _text("Notice"))
	_sim.event_received.emit(wave.merged({"count": 1}, true))
	await tree.process_frame
	_check(_text("Notice").begins_with("1 machine is on its way"), "one is not many: " + _text("Notice"))
	_sim.set_speed(4)
	AccessOptions.slow_at_warning = false
	AccessOptions.pause_at_warning = true
	_sim.event_received.emit(wave)
	await tree.process_frame
	_check(_sim.paused and _sim.speed == 4, "the settings count for waves too")
	_check(_text("Notice").begins_with("Paused. 3 machines"), "it says why: " + _text("Notice"))
	AccessOptions.slow_at_warning = true
	AccessOptions.pause_at_warning = false


func test_a_warning_slows_the_game() -> void:
	_check(AccessOptions.slow_at_warning, "it is on for a new player")
	_new_paused_run()
	_sim.set_paused(false)
	_sim.set_speed(4)
	_start_phase("warning")
	_check(_sim.speed == 1 and not _sim.paused, "a warning goes back to 1x, and the game goes on")
	_check((_control("Speed1") as Button).button_pressed, "the button shows it")
	_check("slowed_at_warning" in play_log.text(), "the play log says that the game did it")
	_sim.set_speed(4)
	_sim._process(0.2)
	_start_phase("fall")
	_check(_sim.speed == 4, "the player can speed up again at once")
	_main.open_settings()
	(_part("SlowAtWarning") as Button).button_pressed = false
	_main._close_settings()
	_start_phase("warning")
	_check(_sim.speed == 4, "a setting turns it off")
	Settings.clear("accessibility")
	AccessibilitySection.apply_saved(tree)


func test_a_crew_that_has_to_leave_slows_the_game_once() -> void:
	_new_paused_run()
	_sim.set_paused(false)
	_start_phase("warning")
	_sim.set_speed(4)
	_must_leave(1, 50)
	_must_leave(2, 50)
	_check(_sim.speed == 1 and not _sim.paused, "a crew in danger goes back to 1x, and the game goes on")
	_sim.set_speed(4)
	_must_leave(1, 70)
	_must_leave(2, 90)
	_check(_sim.speed == 4, "the player knows about those two now")
	_must_leave(3, 90)
	_check(_sim.speed == 1, "but not about another crew")
	_start_phase("warning")
	_sim.set_speed(4)
	_must_leave(1, 200)
	_check(_sim.speed == 1, "each fall starts anew")
	_sim.set_speed(4)
	AccessOptions.slow_at_warning = false
	_must_leave(2, 210)
	_check(_sim.speed == 4, "the setting for warnings counts here too")
	AccessOptions.slow_at_warning = true


func test_pause_when_a_crew_has_to_leave() -> void:
	_new_paused_run()
	_sim.set_paused(false)
	_start_phase("warning")
	AccessOptions.pause_to_leave = true
	_must_leave(1, 50)
	await tree.process_frame
	_check(_sim.paused and _text("Notice") == "Paused. Flint has to leave: slag lands there soon.", "it pauses and says who: " + _text("Notice"))
	_sim.set_paused(false)
	for crew: int in [1, 2, 1]:
		_must_leave(crew, 70)
	await tree.process_frame
	_check(_sim.paused and _text("Notice") == "Paused. Flint and Ember have to leave: slag lands there soon.",
			"one message names all, each once, also those of before: " + _text("Notice"))
	AccessOptions.pause_to_leave = false
	_sim.set_paused(false)
	_must_leave(3, 90)
	_check(not _sim.paused, "nothing pauses while it is off")


func test_the_setting_shows_with_its_rule() -> void:
	var rules: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(AccessibilitySection.FALL_RULES))
	_main.open_settings()
	_check((_part("PauseToLeave") != null) == rules.get("rough", {}).get("on", false), "a switch without effect does not show")
	_main._close_settings()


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


func test_colours_change_while_paused() -> void:
	var sim := _new_paused_run()
	sim.state.phase = "warning"
	sim.state.zones = [{"zone": 1, "x": 8192, "y": 8192, "radius": 900, "blast_radius": 1200, "likely_size": 2}]
	sim.state.piles = []
	for heat in 4:
		sim.state.piles.append({"id": 10 + heat, "x": 5000 + 900 * heat, "y": 5000, "size": 2, "metal": 20,
				"rare_metal": 5 * heat, "heat": heat, "heat_percent": 25 * heat, "cools_at_step": 200,
				"rare_metal_after_cooling": 0})
	screen._show_snapshot()
	orders.pick({"kind": "shield", "id": 1})
	for on: bool in [false, true, false]:
		_main.open_settings()
		(_part("FriendlyColours") as Button).button_pressed = on
		_main._close_settings()
		await tree.process_frame
		var when := "with the switch %s" % ("on" if on else "off")
		_check(_sim.paused and Palette.colour_blind_friendly == on, "the game stays paused " + when)
		var danger: Color = Palette.FRIENDLY[Palette.DANGER] if on else Palette.DANGER
		var shield: Color = Palette.FRIENDLY[Palette.SHIELD] if on else Palette.SHIELD
		var zone: MeshInstance3D = view._zones[1]
		_check(_material(zone).get_shader_parameter("stripe_colour") == danger, "a landing zone changes " + when)
		_check(view._shields.size() == 1 and _colours(view._shields[1]).has(Color(shield, 0.22)), "a shield changes " + when)
		_check(view._shields[1].ring.visible, "the chosen shield keeps its ring " + when)
		_check(_control("Phase").get_theme_color("font_color") == danger, "the warning changes " + when)
		for heat in 4:
			_check(_colours(view._piles[10 + heat]).has(Palette.slag(heat)), "slag at heat %d changes %s" % [heat, when])
	for still: bool in [true, false]:
		_main.open_settings()
		(_part("LessMotion") as Button).button_pressed = still
		_main._close_settings()
		var speed: float = _material(view._zones[1]).get_shader_parameter("speed")
		_check((speed == 0.0) == still, "the stripes of a landing zone %s" % ("stop" if still else "move again"))
	Settings.clear("accessibility")


func _material(drawn: MeshInstance3D) -> Material:
	return drawn.material_override if drawn.material_override != null else (drawn.mesh as PrimitiveMesh).material


## The plain colours in a shape and everything on it.
func _colours(shape: Node) -> Array[Color]:
	var found: Array[Color] = []
	for part: Node in [shape] + shape.find_children("*", "MeshInstance3D", true, false):
		if part is MeshInstance3D and (part as MeshInstance3D).mesh is PrimitiveMesh:
			var material := _material(part as MeshInstance3D)
			if material is StandardMaterial3D:
				found.append((material as StandardMaterial3D).albedo_color)
	return found


func _start_phase(phase: String) -> void:
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": phase, "fall": 1, "ends_at_step": 9})


func _must_leave(crew: int, step: int) -> void:
	_sim.event_received.emit({"step": step, "type": "crew_in_zone", "crew": crew, "zone": 1, "x": 8100, "y": 9800, "lands_at_step": step + 200})


func _part(name: String) -> Control:
	return _main.settings.find_child(name, true, false)


## Goes back to how the game starts, and reads the file again.
func _forget() -> void:
	Settings.path = SETTINGS_FILE
	TextSize.apply(tree, 1.0)
	Palette.colour_blind_friendly = false
	Motion.reduced = false
	AccessOptions.pause_at_warning = false
	AccessOptions.pause_at_report = false
	AccessOptions.map_list = false
