extends "screen_test.gd"
## The main menu, the credits, and the way between the menu and a run.


func _init() -> void:
	starts_on_menu = true


## The game opens on the menu here, so the region screen's parts come later. New run itself would
## start at once, and could replace a saved run of the person who starts the tests.
func _open_run() -> void:
	_main.show_screen(&"region")
	await _frames()
	_find_parts()


func test_menu_can_be_off() -> void:
	_check(_main.screen is MainMenu, "with the menu on, the game starts there")
	Main.with_menu = false
	var plain: Main = load("res://scenes/main.tscn").instantiate()
	tree.root.add_child(plain)
	_check(plain.screen is RegionScreen, "with the menu off, the game starts on the region screen")
	_check(not plain.screen.find_child("Menu", true, false).visible, "there is no Menu button")
	_check(plain.screen.find_child("Settings", true, false).visible, "the settings can be reached without the menu")
	plain.free()
	Main.with_menu = true


func test_menu_plays_its_music() -> void:
	var music := _main._menu_music
	_check(music.current() == "menu", "the menu has its music")
	_main.show_screen(&"region")
	_check(music.current() == "" and is_instance_valid(music), "the music fades out after the menu")
	await tree.create_timer(GameSound.FADE_SECONDS + 0.2).timeout
	_check(not is_instance_valid(music), "then it is gone")
	_main.show_screen(&"menu")
	_find_menu()
	await _frames()


func test_menu_with_keys() -> void:
	_menu_part("NewRun").grab_focus()
	await _press_key(KEY_DOWN)
	await _press_key(KEY_ENTER)
	await _frames()
	_check(_main.settings != null and not _main.screen.visible, "the settings open from the menu")
	await _press_key(KEY_ESCAPE)
	await _frames()
	_check(_main.settings == null and _menu_part("Settings").has_focus(), "closing them goes back to their button")
	await _press_key(KEY_DOWN)
	await _press_key(KEY_ENTER)
	await _frames()
	_check(_credits() != null, "the credits open from the menu")
	await _press_key(KEY_PAGEDOWN)
	_check(_credits()._scroll.scroll_vertical > 0, "the credits scroll with keys")
	await _press_key(KEY_ESCAPE)
	await _frames()
	_check(_credits() == null and _menu_part("Credits").has_focus(), "closing them goes back to their button")


func test_credits_name_everything() -> void:
	(_menu_part("Credits") as Button).pressed.emit()
	await _frames()
	var text := _words(_credits())
	for asset in CreditsScreen._assets():
		_check(asset.title in text and asset.author in text and asset.licence in text, "%s is credited" % asset.title)
	_check(CreditsScreen._assets().size() > 10, "the credits file can be read")
	_check("Godot Engine" in text and not "{" in text, "the engine is credited")
	(_credits().find_child("Licences", true, false) as Button).pressed.emit()
	await _frames()
	text = _words(_credits())
	for part in Engine.get_copyright_info():
		_check(part.name in text, "%s is credited" % part.name)
	for library in CreditsScreen.LIBRARIES:
		var licence: String = CreditsScreen.LIBRARIES[library][1]
		_check(Engine.get_license_info().has(licence.replace("MIT", "Expat")), "the licence of %s is shown" % library)
	_credits().closed.emit()
	await _frames()


## Every Rust library that ends up in the game has to be credited.
func test_libraries_are_credited() -> void:
	# Only used while building, or parts of godot-rust.
	var build_only: Array[String] = ["gdextension-api", "heck", "nanoserde", "nanoserde-derive", "proc-macro2",
			"quote", "serde_core", "serde_derive", "syn", "unicode-ident", "venial"]
	var lock := FileAccess.get_file_as_string(ProjectSettings.globalize_path("res://").path_join("../Cargo.lock"))
	var names := RegEx.create_from_string("(?m)^name = \"(.+)\"").search_all(lock)
	_check(names.size() > 10, "Cargo.lock can be read")
	for found in names:
		var name := found.get_string(1)
		_check(name in CreditsScreen.LIBRARIES or name in build_only or name == "godot"
				or name.begins_with("godot-") or name.begins_with("slagfall-"), "%s is credited" % name)


func test_menu_screens_fit_phones() -> void:
	for text: float in [1.0, 2.0]:
		TextSize.apply(tree, text)
		for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
			tree.root.size = size
			await _check_fits(_main.screen, "the menu at %s, text %s" % [size, text])
			(_menu_part("Credits") as Button).pressed.emit()
			await _check_fits(_credits(), "the credits at %s, text %s" % [size, text])
			_credits().closed.emit()
			await _frames()
	TextSize.apply(tree, 1.0)


## The same phones as test_layout.gd: a camera along one edge, and round corners.
func test_menu_clear_of_cameras_and_corners() -> void:
	for page: String in ["menu", "credits", "settings"]:
		if page == "credits":
			(_menu_part("Credits") as Button).pressed.emit()
		elif page == "settings":
			_main.open_settings()
		await _frames()
		var shown: Node = {"menu": _main.screen, "credits": _credits(), "settings": _main.settings}[page]
		await _check_clear(shown, page)
		if page != "menu":
			shown.emit_signal("closed")
			await _frames()


## The list of keys is long, so nothing may stand below it.
func test_keys_come_last_in_the_settings() -> void:
	var was := SettingsScreen.has_keyboard
	for keyboard: bool in [true, false]:
		SettingsScreen.has_keyboard = func() -> bool: return keyboard
		_main.open_settings()
		await _frames()
		var sections := _main.settings._content.get_children()
		_check((sections[-1] is KeyPanel) == keyboard, "the keys are last, and only with a keyboard: %s" % keyboard)
		_check(_main.settings.find_children("*", "KeyPanel", true, false).size() == int(keyboard), "and there once: %s" % keyboard)
		_main.settings.closed.emit()
		await _frames()
	SettingsScreen.has_keyboard = was


func test_new_run() -> void:
	var asked := []
	_main.screen.screen_wanted.disconnect(_main.show_screen)
	_main.screen.screen_wanted.connect(func(id: StringName, details: Dictionary) -> void: asked.append([id, details]))
	(_menu_part("NewRun") as Button).pressed.emit()
	_check(asked == [[&"region", {"new": true}]], "New run asks for a run")
	await _open_run()
	_sim.make_sim = func() -> Object: return FakeSim.new()
	screen.open_with({"new": true})
	_check(_sim.is_running(), "it starts at once")
	var first: String = _control("Seed").text
	_check(int(first) in range(1, SetupPanel.MAPS + 1), "on a map with a short number: " + first)
	_main.show_screen(&"menu")
	_find_menu()
	await _frames()


## While maps differ in length, the player knows how long one is before it starts.
func test_length_of_the_next_run() -> void:
	_check(not _menu_part("OtherMap").visible, "while all maps are alike, there is nothing to choose")
	FakeSim.has_lengths = true
	remove_save()
	_find_menu()
	var menu: MainMenu = _main.screen
	menu.pick_map()
	var words := ["Short map: 5 falls", "Normal map: 8 falls", "Hard map: 12 falls"]
	var seen := {}
	for press in 60:
		(_menu_part("OtherMap") as Button).pressed.emit()
		var text: String = _menu_part("NewRun").text
		_check(text == "New run\n" + words[menu._map % 3], "New run says how long this map is: " + text)
		seen[menu._map % 3] = true
	_check(seen.size() == 3, "another map can be of another kind")
	for text: float in [1.0, 2.0]:
		TextSize.apply(tree, text)
		for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
			tree.root.size = size
			await _check_fits(menu, "the menu with lengths at %s, text %s" % [size, text])
	TextSize.apply(tree, 1.0)
	var asked := []
	menu.screen_wanted.disconnect(_main.show_screen)
	menu.screen_wanted.connect(func(id: StringName, details: Dictionary) -> void: asked.append([id, details]))
	(_menu_part("NewRun") as Button).pressed.emit()
	_check(asked == [[&"region", {"new": true, "seed": menu._map}]], "and starts that map: %s" % [asked])
	await _open_run()
	_sim.make_sim = func() -> Object: return FakeSim.new()
	screen.open_with(asked[0][1])
	_check(_control("Seed").text == str(asked[0][1].seed) and _sim._sim.run_seed == asked[0][1].seed, "the run is on it")
	var seed_field: LineEdit = _control("Seed")
	for value: String in ["3", "4", "5"]:
		seed_field.text = value
		seed_field.text_changed.emit(value)
		_check(_text("Length") == words[int(value) % 3], "a seed that is typed says it too: " + _text("Length"))
	FakeSim.has_lengths = false
	seed_field.text_changed.emit("5")
	_check(_text("Length").is_empty(), "or nothing while all maps are alike")
	remove_save()
	_main.show_screen(&"menu")
	_find_menu()
	await _frames()


func test_new_run_with_a_saved_one() -> void:
	FakeSim.saved[SAVE_PATH] = ""
	_find_menu()
	var menu: MainMenu = _main.screen
	var asked := []
	menu.screen_wanted.disconnect(_main.show_screen)
	menu.screen_wanted.connect(func(id: StringName, details: Dictionary) -> void: asked.append([id, details]))
	_check(_menu_part("Continue").visible, "there is a saved run")
	(_menu_part("NewRun") as Button).pressed.emit()
	_check(asked.is_empty() and menu._page is ReplaceScreen, "the menu asks before the saved run is lost")
	for text: float in [1.0, 2.0]:
		TextSize.apply(tree, text)
		for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
			tree.root.size = size
			await _check_fits(menu._page, "the question at %s, text %s" % [size, text])
	TextSize.apply(tree, 1.0)
	await _check_clear(menu._page, "the question")
	await _press_key(KEY_ESCAPE)
	await _frames()
	_check(menu._page == null and menu.visible and _menu_part("NewRun").has_focus() and asked.is_empty(), "going back keeps it")
	(_menu_part("NewRun") as Button).pressed.emit()
	(menu._page.find_child("Replace", true, false) as Button).pressed.emit()
	_check(asked == [[&"region", {"new": true}]], "agreeing starts the run")
	remove_save()
	_main.show_screen(&"menu")
	_find_menu()
	await _frames()


func test_leaving_a_run() -> void:
	await _open_run()
	_check(_main.screen is RegionScreen, "a new run opens the region screen")
	_new_paused_run().problem = "disk full"
	_sim.set_paused(false)
	(_control("More") as Button).button_pressed = true
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		tree.root.size = size
		await _frames()
		for button: String in ["Settings", "Menu", "Start", "Pause"]:
			_check(tree.root.get_visible_rect().encloses(_control(button).get_global_rect()), "%s is on screen at %s" % [button, size])
	await _tap(_centre("Menu"))
	await _frames()
	_check(_main.screen == screen and screen._leave != null and _sim.paused, "the game asks before a run is lost")
	for text: float in [1.0, 2.0]:
		TextSize.apply(tree, text)
		for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
			tree.root.size = size
			await _check_fits(screen._leave, "the question at %s, text %s" % [size, text])
	TextSize.apply(tree, 1.0)
	await _check_clear(screen._leave, "the question")
	await _press_key(KEY_ESCAPE)
	await _frames()
	_check(screen._leave == null and hud.visible and not _sim.paused, "the run goes on")
	tree.root.propagate_notification(Node.NOTIFICATION_WM_GO_BACK_REQUEST)
	await _frames()
	_check(screen._leave != null and not tree.quit_on_go_back, "Android's back button asks as well")
	tree.root.propagate_notification(Node.NOTIFICATION_WM_GO_BACK_REQUEST)
	await _frames()
	_check(screen._leave == null and hud.visible, "pressing it again goes back to the run")
	await _tap(_centre("Menu"))
	await _frames()
	(screen._leave.find_child("Leave", true, false) as Button).pressed.emit()
	await _frames()
	_check(_main.screen is MainMenu, "leaving goes to the menu")
	_check(tree.quit_on_go_back, "Android's back button closes the game from the menu")


func test_continue_from_the_menu() -> void:
	remove_save()
	_find_menu()
	_check(not _menu_part("Continue").visible and _menu_part("NewRun").has_focus(), "without a save, New run comes first")
	await _open_run()
	_new_paused_run().steps = 345
	(_control("More") as Button).button_pressed = true
	await _frames()
	await _tap(_centre("Menu"))
	await _frames()
	_check(_main.screen is MainMenu, "a run that is saved can be left without a question")
	_find_menu()
	_check(_menu_part("Continue").visible and _menu_part("Continue").has_focus(), "Continue is there, and comes first")
	_check(not _menu_part("SaveProblem").visible, "nothing is wrong with the save")
	await _check_fits(_main.screen, "the menu with a saved run")
	var asked := []
	_main.screen.screen_wanted.connect(func(id: StringName, details: Dictionary) -> void: asked.append([id, details]))
	(_menu_part("Continue") as Button).pressed.emit()
	await _frames()
	_check(asked == [[&"region", {"continue": true}]] and _main.screen is RegionScreen, "it asks for the saved run")
	_main.show_screen(&"menu")
	await _frames()
	for reason: String in ["other_version", "damaged"]:
		FakeSim.saved[SAVE_PATH] = reason
		_find_menu()
		_check(not _menu_part("Continue").visible, "a save that is %s is not offered" % reason)
		_check(tr("menu.save." + reason) in _words(_main.screen), "the menu says why")
		_check(_menu_part("NewRun").has_focus(), "then New run comes first")
		for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
			tree.root.size = size
			await _check_fits(_main.screen, "the menu with a %s save at %s" % [reason, size])


func test_no_question_without_a_run() -> void:
	await _open_run()
	await _tap(_centre("Settings"))
	await _frames()
	_check(_main.settings != null, "the settings open from the region screen")
	await _press_key(KEY_ESCAPE)
	await _frames()
	await _tap(_centre("Menu"))
	await _frames()
	_check(_main.screen is MainMenu, "without a run, the menu opens at once")


func _check_fits(page: Node, what: String) -> void:
	await _frames()
	var area := tree.root.get_visible_rect()
	for control: Control in page.find_children("*", "Control", true, false):
		if not control.is_visible_in_tree():
			continue
		if control is Button:
			control.grab_focus()
			await _frames()
			var rect := control.get_global_rect()
			_check(rect.size.x >= 48 and rect.size.y >= 48 and area.encloses(rect), "%s can be reached: %s: %s in %s" % [control.name, what, rect, area])
		elif control is Label:
			var rect := control.get_global_rect()
			_check(rect.position.x >= 0 and rect.end.x <= area.end.x, "%s is not cut off: %s" % [control.name, what])
			_check(not tr(control.text).begins_with("menu."), "%s shows words: %s" % [control.text, what])


func _check_clear(page: Node, what: String) -> void:
	var area: SafeArea = page.get_node("SafeArea")
	var old_size := tree.root.size
	var old_clear := area.clear_part
	area.on_phone = true
	for size: Vector2i in [Vector2i(400, 890), Vector2i(890, 400), Vector2i(360, 640), Vector2i(640, 360)]:
		var upright := size.y > size.x
		var clear := Rect2i(Vector2i.ZERO, size).grow_side(SIDE_TOP if upright else SIDE_LEFT, -45)
		area.clear_part = func() -> Rect2i: return clear
		tree.root.size = size
		area._fit_screen()
		await _frames()
		var straight := tree.root.get_visible_rect().grow(-SafeArea.CORNER)
		for part: Control in page.find_children("*", "Control", true, false):
			if not part.is_visible_in_tree() or not (part is Button or part is Label or part is Slider):
				continue
			var rect := part.get_global_rect()
			var parent := part.get_parent()
			while parent != page:
				if parent is ScrollContainer:
					rect = rect.intersection(parent.get_global_rect())
				parent = parent.get_parent()
			# Scrolled out of view.
			if not rect.has_area():
				continue
			_check(Rect2(clear).encloses(rect), "%s is clear of the camera: %s at %s" % [part.name, what, size])
			for corner: Vector2 in [rect.position, rect.end, Vector2(rect.position.x, rect.end.y), Vector2(rect.end.x, rect.position.y)]:
				var off := (corner - corner.clamp(straight.position, straight.end)).length()
				_check(off <= SafeArea.CORNER, "%s is clear of the corners: %s at %s" % [part.name, what, size])
	area.on_phone = false
	area.clear_part = old_clear
	tree.root.size = old_size
	area._fit_screen()
	await _frames()


func _words(page: Node) -> String:
	var text := ""
	for label: Label in page.find_children("*", "Label", true, false):
		text += tr(label.text) + "\n"
	return text


func _credits() -> CreditsScreen:
	return (_main.screen as MainMenu)._page as CreditsScreen


func _menu_part(name: String) -> Node:
	return _main.screen.find_child(name, true, false)


func _frames() -> void:
	for frame in 3:
		await tree.process_frame
