extends "screen_test.gd"
## The list of everything on the map: opening it, choosing from it, and keeping one's place.


func test_off_until_wanted() -> void:
	var sim := _new_paused_run()
	_check(not _control("OpenList").visible, "the button is not there while the list is off")
	AccessOptions.map_list = true
	_sim.advanced.emit(sim.steps)
	_check(_control("OpenList").visible, "the button is there once the list is on")
	await tree.process_frame
	hud.pace.open_more(true)
	for frame in 4:
		await tree.process_frame
	await _tap(_centre("OpenList"))
	_check(hud.targets.visible, "the button opens the list")
	_check(_row("pad 0").has_focus(), "the list starts at the top")
	_check(_control("Rows").visible, "a large screen keeps the rest in view")


func test_orders_by_keyboard() -> void:
	var sim: FakeSim = _sim._sim
	await _press_key(KEY_ENTER)
	_check("Choose a crew first" in _text("ListMessage"), "the pad alone means nothing, and it says so")
	await _press_key(KEY_DOWN)
	await _press_key(KEY_DOWN)
	_check(_row("crew 2").has_focus(), "arrows move through the list")
	await _press_key(KEY_ENTER)
	_check(orders.chosen_crew() == 2 and _row("crew 2").button_pressed, "Enter chooses a crew")
	_check("Ember" in _text("ListMessage"), "the list says what to do next")
	_row("pile 4").grab_focus()
	await _press_key(KEY_ENTER)
	_check(sim.command.type == "gather" and sim.command.crew == 2 and sim.command.pile == 4, "Enter on metal gathers it")
	_check("Crew 2, Ember" in _text("ListMessage"), "an order that worked gets an answer")
	_check(orders.chosen_crew() == 0 and not _row("crew 2").button_pressed, "and lets go of the crew")
	sim.command = {}
	await _press_key(KEY_ENTER)
	_check(sim.command.is_empty(), "so the next press sends nobody")
	_row("crew 2").grab_focus()
	await _press_key(KEY_ENTER)
	_row("pile 4").grab_focus()
	_check(not _row("pile 4").button_pressed, "only what is chosen looks chosen")
	_check(_sim.paused, "all of it works while paused")
	sim.refusal = "crew_down"
	await _press_key(KEY_ENTER)
	_check("That crew is down" in _text("ListMessage"), "a refused order says why")
	_check(orders.chosen_crew() == 2 and _row("crew 2").button_pressed, "and keeps the crew for another try")
	sim.refusal = ""
	_row("crew 2").grab_focus()
	await _press_key(KEY_ENTER)
	_check(orders.chosen_crew() == 0 and "no longer chosen" in _text("ListMessage"), "letting a crew go says so")
	await _press_key(KEY_ENTER)
	_check(orders.chosen_crew() == 2, "Enter chooses it again")


func test_open_ground() -> void:
	var sim: FakeSim = _sim._sim
	_press("North")
	_press("North")
	_press("East")
	_check("20 metres north and 10 metres east" in _text("Place"), "the place says where it is: " + _text("Place"))
	_check((screen.get_node("Ground") as Ground)._marker.visible, "the place shows on the map")
	_press("Place")
	_check(sim.command.type == "move_crew" and sim.command.x == 8192 + 640 and sim.command.y == 8192 - 1280,
			"the crew goes to the place")
	for press in 30:
		_press("West")
	_check(hud.targets._place.x == 0, "the place stays on the map")
	sim.state.merge({"metal": 60, "rare_metal": 30}, true)
	_sim.advanced.emit(sim.steps)
	orders.toggle_new_shield()
	_press("Place")
	_check(sim.command.type != "build_shield", "the first press marks the place for a new shield")
	(orders.shield_placer as PlacingFeature)._shown_at -= PlacingFeature.TOO_SOON
	_press("Place")
	_check(sim.command.type == "build_shield" and sim.command.x == 0, "a new shield goes to the place")


func test_keeps_the_place() -> void:
	var sim: FakeSim = _sim._sim
	var row := _row("pile 4")
	row.grab_focus()
	sim.state.zones = [{"zone": 1, "x": 9000, "y": 9000, "radius": 768, "likely_size": 1, "blast_radius": 512}]
	sim.advance(20)
	_sim.advanced.emit(sim.steps)
	_check(row.has_focus() and row == _row("pile 4"), "new things do not move the player")
	_check(row.get_index() == 6, "the new zone is above the metal")
	sim.state.piles = []
	_sim.advanced.emit(sim.steps)
	_check(_row("zone 1").has_focus(), "when a thing goes, the one beside it takes over")
	await _press_key(KEY_ESCAPE)
	_check(not hud.targets.visible, "Escape closes the list")
	_check(not (screen.get_node("Ground") as Ground)._marker.visible, "closing takes away the marker")


func test_fits_small_screens() -> void:
	_new_paused_run()
	for factor: float in [1.0, 1.3, 2.0]:
		TextSize.apply(tree, factor)
		for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360), Vector2i(1280, 720)]:
			tree.root.size = size
			hud.targets.open()
			for frame in 3:
				await tree.process_frame
			var when := "%s at %d%%" % [size, factor * 100]
			if size.x < 1000:
				_check(not _control("Rows").is_visible_in_tree(), "the list has a small screen to itself: " + when)
				_check("warning in" in _text("ListTitle"), "the time left stays in view: " + when)
				orders.clear()
				hud.targets._pick(_row("crew 1").get_meta("target"))
				_check("Close the list for" in _text("ListMessage"), "it says where the hidden orders are: " + when)
			var room := tree.root.get_visible_rect()
			_check(room.encloses(hud.targets.get_global_rect()), "the list is on screen: " + when)
			for button: Button in hud.targets.find_children("*", "Button", true, false):
				button.grab_focus()
				await tree.process_frame
				await tree.process_frame
				var rect := button.get_global_rect()
				_check(rect.size.x >= 48 and rect.size.y >= 48, "%s is finger sized: %s" % [button.name, when])
				_check(rect.position.x >= 0 and rect.end.x <= room.end.x, "%s is not cut off: %s" % [button.name, when])
				_check(room.has_point(rect.position + Vector2(24, 24)) or room.has_point(rect.end - Vector2(24, 24)),
						"%s can be scrolled to: %s" % [button.name, when])
			hud.targets.close()
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)
	AccessOptions.map_list = false


func test_ends_with_the_run() -> void:
	_new_paused_run()
	hud.targets.open()
	_check(hud._place_after_list() == _control("OpenList"), "a screen reader goes back to the button for the list")
	_sim.event_received.emit({"type": "run_ended", "step": 1, "outcome": "survived", "fall": 1, "rare_metal": 1,
			"rare_metal_gathered": 2})
	_check(not hud.targets.visible, "the final report is not hidden behind the list")
	_check(hud._place_after_list() == _control("ReportButton"), "but goes on at the final report")


func _row(key: String) -> Button:
	return hud.targets._rows[key]


func _press(name: String) -> void:
	(_control(name) as Button).pressed.emit()
