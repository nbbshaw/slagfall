extends "screen_test.gd"
## The steel plates, the font and the icons of the interface.


func test_icons_show_only_where_there_is_room() -> void:
	_new_paused_run()
	orders.toggle_crew(1)
	for spec: Array in [[Vector2i(1280, 720), 1.0, true], [Vector2i(916, 411), 2.0, false], [Vector2i(916, 411), 1.0, true], [Vector2i(360, 640), 1.0, true]]:
		tree.root.size = spec[0]
		TextSize.apply(tree, spec[1])
		for frame in 4:
			await tree.process_frame
		for called: String in ["Shelter", "Build", "Cancel"]:
			var button: Button = hud.find_child(called, true, false)
			_check((button.icon != null) == spec[2], "%s at %s with text %s" % [called, spec[0], spec[1]])
			_check(button.size.y <= _control("RepairPad").get_minimum_size().y + 1.0, "and makes no row higher: %s" % button.size)
		for called: String in ["RepairPad", "RepairShield"]:
			_check((_control(called) as Button).icon == null, "%s has two lines, and no room above them" % called)
	TextSize.apply(tree, 1.0)


func test_the_clock_has_a_warning_plate_and_moves_nothing() -> void:
	var sim := _new_paused_run()
	for friendly: bool in [false, true]:
		Palette.colour_blind_friendly = friendly
		sim.state.phase = "salvage"
		_sim.advanced.emit(sim.steps)
		var calm: StyleBox = hud.status.get_theme_stylebox(&"panel")
		sim.state.phase = "warning"
		_sim.advanced.emit(sim.steps)
		var warning: StyleBoxTexture = hud.status.get_theme_stylebox(&"panel")
		_check(warning != calm, "a warning changes the plate")
		_check(warning.texture.resource_path.ends_with("warning_friendly.svg" if friendly else "warning.svg"), "in the chosen colours")
		_check(warning.get_minimum_size() == calm.get_minimum_size(), "the words stay where they are")
	Palette.colour_blind_friendly = false


func test_fonts_have_every_letter_of_the_game() -> void:
	var theme := ThemeDB.get_project_theme()
	for font: Font in [theme.default_font, theme.get_font(&"font", &"TitleLabel"), theme.get_font(&"font", &"GameTitleLabel")]:
		for letter in "AßéñłžЖя◆×":
			_check(font.has_char(letter.unicode_at(0)) or font.fallbacks.any(
					func(other: Font) -> bool: return other.has_char(letter.unicode_at(0))), "it can write " + letter)
		_check(is_equal_approx(font.get_string_size("1:11").x, font.get_string_size("0:00").x), "a running clock does not jump")
