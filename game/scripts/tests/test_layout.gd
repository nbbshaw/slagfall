extends "screen_test.gd"
## Controls that fit on small screens and are large enough for a finger.


func test_touch_target_sizes() -> void:
	_new_paused_run()
	_fill_setup()
	# A small phone held upright, then sideways.
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		tree.root.size = size
		orders.clear()
		orders.toggle_crew(1)
		hud.report.show_report("Fall 1", "One line.\n".repeat(9), false)
		hud.report.open(true)
		await _check_controls_fit("orders at %s" % size)
		(_control("More") as Button).button_pressed = true
		await _check_controls_fit("setup at %s" % size)
		(_control("More") as Button).button_pressed = false


func _check_controls_fit(when: String) -> void:
	for frame in 3:
		await tree.process_frame
	var count := 0
	for control: Control in screen.find_children("*", "Control", true, false):
		if not control.is_visible_in_tree() or not (control is Button or control is LineEdit):
			continue
		count += 1
		var rect := control.get_global_rect()
		_check(rect.size.x >= 48 and rect.size.y >= 48, "%s is finger sized: %s" % [control.name, when])
		_check(tree.root.get_visible_rect().encloses(rect), "%s is on screen: %s" % [control.name, when])
	_check(count >= 8, "the controls are there: %s" % when)


## A phone with a camera at one edge and rounded corners: nothing lies under either.
func test_clear_of_cameras_and_corners() -> void:
	_new_paused_run()
	_fill_setup()
	var area: SafeArea = hud.get_node("SafeArea")
	var was_clear := area.clear_part
	area.on_phone = true
	for size: Vector2i in [Vector2i(400, 890), Vector2i(890, 400), Vector2i(360, 640), Vector2i(640, 360)]:
		var camera := Rect2i(0, 0, size.x, 45) if size.y > size.x else Rect2i(0, 0, 45, size.y)
		var clear := Rect2i(Vector2i.ZERO, size)
		if size.y > size.x:
			clear = clear.grow_side(SIDE_TOP, -45)
		else:
			clear = clear.grow_side(SIDE_LEFT, -45)
		area.clear_part = func() -> Rect2i: return clear
		tree.root.size = size
		area._fit_screen()
		orders.clear()
		orders.toggle_crew(1)
		hud.report.show_report("Fall 1", "One line.\n".repeat(4), false)
		for more: bool in [false, true]:
			(_control("More") as Button).button_pressed = more
			for frame in 12:
				await tree.process_frame
			_check_clear(camera, "at %s%s" % [size, " with More open" if more else ""])
		(_control("More") as Button).button_pressed = false
		hud.targets.open()
		for frame in 12:
			await tree.process_frame
		_check_clear(camera, "at %s with the map list open" % size)
		hud.targets.close()
	area.on_phone = false
	area.clear_part = was_clear
	area._fit_screen()


## Turning a phone sends only the new size. With large text the panels measure their room at once.
func test_turned_phone_stays_clear() -> void:
	_new_paused_run()
	var area: SafeArea = hud.get_node("SafeArea")
	var was_clear := area.clear_part
	area.on_phone = true
	TextSize.apply(tree, 2.0)
	for size: Vector2i in [Vector2i(400, 890), Vector2i(890, 400), Vector2i(400, 890)]:
		var strip := Vector2i(0, 45) if size.y > size.x else Vector2i(45, 0)
		area.clear_part = func() -> Rect2i: return Rect2i(strip, size - strip)
		tree.root.size = size
		orders.clear()
		orders.toggle_crew(1)
		for frame in 12:
			await tree.process_frame
		var camera := Rect2i(Vector2i.ZERO, Vector2i(size.x, 45) if size.y > size.x else Vector2i(45, size.y))
		_check_clear(camera, "after turning to %s" % size)
	TextSize.apply(tree, 1.0)
	area.on_phone = false
	area.clear_part = was_clear
	area._fit_screen()


## A phone on its side that is turned right over keeps its size, but not the side of its camera.
func test_phone_turned_right_over() -> void:
	_new_paused_run()
	var area: SafeArea = hud.get_node("SafeArea")
	var was_clear := area.clear_part
	area.on_phone = true
	tree.root.size = Vector2i(890, 400)
	area.clear_part = func() -> Rect2i: return Rect2i(45, 0, 845, 400)
	area._fit_screen()
	area.clear_part = func() -> Rect2i: return Rect2i(0, 0, 845, 400)
	area.look_for_camera()
	for frame in 12:
		await tree.process_frame
	_check_clear(Rect2i(845, 0, 45, 400), "after turning it right over")
	_check(area.get_theme_constant("margin_left") == SafeArea.PHONE_GAP, "and the other side is free again")
	area.on_phone = false
	area.clear_part = was_clear
	area._fit_screen()


## A report must not hide the pad for the whole calm.
func test_an_order_uncovers_the_pad() -> void:
	_new_paused_run()
	var pad := Ground.to_world(8192, 8192)
	for size: Vector2i in [Vector2i(412, 915), Vector2i(1280, 720)]:
		tree.root.size = size
		hud.report.show_report("Fall 3", "One line.\n".repeat(9), false)
		for frame in 12:
			await tree.process_frame
		# The pad is moved under the report, or well away from it.
		for covered: bool in [false, true]:
			hud.report.open(true)
			_camera.go_to(pad)
			var at := _camera.unproject_position(pad)
			if covered:
				_camera._move_and_zoom(at, hud.report.get_global_rect().get_center(), 1.0)
			else:
				_camera._move_and_zoom(at, Vector2(size) * 0.99, 1.0)
			orders.command_given.emit({"type": "shelter_crew", "crew": 1})
			_check(hud.report.visible and hud.report._scroll.visible != covered,
					"the report shrinks only when it covers the pad: %s at %s" % [covered, size])
	hud.report.press_button()
	_check(hud.report._scroll.visible, "its button shows it all again")
	hud.report.show_report("Over", "One line.\n".repeat(9), true)
	orders.command_given.emit({"type": "shelter_crew", "crew": 1})
	_check(hud.report._scroll.visible, "the report on the whole run stays open")
	hud.report.hide()


func _check_clear(camera: Rect2i, when: String) -> void:
	var whole := tree.root.get_visible_rect()
	var straight := whole.grow(-SafeArea.CORNER)
	for part: Control in hud.find_children("*", "Control", true, false):
		if not part.is_visible_in_tree() or not (part is Button or part is LineEdit or part is PanelContainer):
			continue
		var rect := part.get_global_rect()
		var around := part.get_parent()
		while around is Control:
			if around is ScrollContainer:
				rect = rect.intersection((around as Control).get_global_rect())
			around = around.get_parent()
		# Scrolled out of view, because this phone is small.
		if not rect.has_area():
			continue
		_check(not rect.intersects(Rect2(camera)), "%s is clear of the camera %s" % [part.name, when])
		for corner: Vector2 in [rect.position, rect.end, Vector2(rect.position.x, rect.end.y), Vector2(rect.end.x, rect.position.y)]:
			# Distance from the part of the screen where edges are straight.
			var off := (corner - corner.clamp(straight.position, straight.end)).length()
			_check(off <= SafeArea.CORNER, "%s is clear of the rounded corners %s" % [part.name, when])


func test_a_press_puts_a_message_away() -> void:
	_new_paused_run()
	hud.notice.show_notice("Slag will land")
	await tree.process_frame
	await tree.process_frame
	await _tap(Vector2(640, 200))
	_check(_control("NoticePanel").visible, "a press elsewhere leaves it")
	hud.notice.show_notice("Slag will land")
	await tree.process_frame
	await _tap(_centre("NoticePanel"))
	_check(not _control("NoticePanel").visible, "a press on it puts it away")


## A message must not hide the pad and the landing zones around it, which are in the middle.
func test_messages_leave_the_pad_in_sight() -> void:
	_new_paused_run()
	_camera.go_to(Ground.to_world(8192, 8192))
	for size: Vector2i in [Vector2i(640, 360), Vector2i(890, 400), Vector2i(360, 640), Vector2i(412, 915)]:
		tree.root.size = size
		hud.report.hide()
		orders.toggle_crew(1)
		hud.notice.show_notice(tr("screen.warning"))
		for frame in 5:
			await tree.process_frame
		var message := _control("NoticePanel").get_global_rect()
		_check(not message.has_point(_on_screen(8192, 8192)), "the pad stays in sight at %s, not under %s" % [size, message])
		_check(Rect2(Vector2.ZERO, size).encloses(message), "the message is whole at %s" % size)
		_check(not message.intersects(_control("StatusPanel").get_global_rect()), "it is beside the panel at %s" % size)
		orders.clear()
	hud.report.show_report("Fall 1", "Nothing", false)
	for frame in 3:
		await tree.process_frame
	hud.report.hide()
	tree.root.size = Vector2i(1280, 720)


## The panel at the top measures its lines only when they change, so it must see every change.
func test_status_lines_wrap_and_unwrap() -> void:
	_new_paused_run()
	tree.root.size = Vector2i(360, 640)
	var stores: Label = _control("Stores")
	var now: Dictionary = _sim.snapshot()
	hud.status.show_snapshot(now, 10)
	var narrow := stores.autowrap_mode
	hud.status.show_snapshot(now.merged({"metal": 10 ** 15}, true), 10)
	_check(stores.autowrap_mode != TextServer.AUTOWRAP_OFF, "a line that grows too wide wraps")
	hud.status.show_snapshot(now, 10)
	_check(stores.autowrap_mode == narrow, "and goes back with its words")
	tree.root.size = Vector2i(1280, 720)
	await tree.process_frame
	hud.status.show_snapshot(now, 10)
	_check(stores.autowrap_mode == TextServer.AUTOWRAP_OFF, "a wide screen needs no wrapping, with the same words")


## A message makes less room for a report on a phone held sideways. Its words then scroll, not the
## row of panels. The map beside it must still take taps, because the message asks for one.
func test_map_beside_a_long_report() -> void:
	_new_paused_run()
	tree.root.size = Vector2i(915, 412)
	var strip: ScrollContainer = _control("TopScroll")
	var words: ScrollContainer = _control("ReportScroll")
	# Lets the engine treat this computer as one with a touch screen.
	Input.emulate_touch_from_mouse = true
	for lines: int in [7, 9, 30]:
		await _show_long_report(lines)
		_check(hud.notice.visible, "a message shows with %d lines" % lines)
		_check(_control("Top").size.y <= strip.size.y, "the row of panels does not scroll with %d lines" % lines)
		_check(words.size.y >= ReportPanel.LEAST_HEIGHT, "some of %d lines show" % lines)
		_check(hud.report.get_global_rect().end.y <= hud.notice.get_global_rect().position.y,
				"the message covers none of %d lines" % lines)
		var place := _camera.position
		await _check_finger_scrolls("ReportPanel", words, lines)
		_check(_camera.position == place, "scrolling leaves the map alone")
	await _check_taps_beside_report(strip)

	# With large text, the row has to scroll after all.
	TextSize.apply(tree, 2.0)
	tree.root.size = Vector2i(1200, 412)
	await _show_long_report(9)
	_check(_control("Top").size.y > strip.size.y, "large text needs the row to scroll")
	await _check_finger_scrolls("StatusPanel", strip, 9)
	await _check_taps_beside_report(strip)
	TextSize.apply(tree, 1.0)
	Input.emulate_touch_from_mouse = false
	orders.clear()
	hud.report.hide()


## Large text on a phone on its side: the bar is whole, and leaves the outpost in view.
func test_large_text_on_a_low_screen() -> void:
	_new_paused_run()
	TextSize.apply(tree, 2.0)
	orders.toggle_crew(1)
	for screen_size: Vector2i in [Vector2i(801, 360), Vector2i(730, 360), Vector2i(916, 411), Vector2i(640, 360)]:
		tree.root.size = screen_size
		for frame in 12:
			await tree.process_frame
		_check_low_rows("%d wide" % screen_size.x)
		_check("Flint 100" in _control("Crew1").accessibility_name and "Waiting" in _control("Crew1").accessibility_name, "a screen reader still gets all of a crew")
		orders.clear()
		hud.notice.hide()
		for frame in 12:
			await tree.process_frame
		var outpost := _on_screen(8192, 8192)
		_check(not hud.covers().any(func(part: Rect2) -> bool: return part.grow(4.0).has_point(outpost)), "nothing covers the outpost, %d wide" % screen_size.x)
		_check(_control("TopScroll").get_global_rect().encloses(_control("Stores").get_global_rect()), "the stores show under the clock, %d wide" % screen_size.x)
		orders.toggle_crew(1)
	tree.root.size = Vector2i(801, 360)
	_sim._sim.state.crews[0].health = 0
	_sim.advanced.emit(_sim._sim.steps)
	for frame in 4:
		await tree.process_frame
	_check(_text("Crew1") == "1 Down", "a crew that is down says so: " + _text("Crew1"))
	hud.pace.open_more(true)
	for frame in 12:
		await tree.process_frame
	hud.setup.show_seed(123456789012345678)
	for frame in 4:
		await tree.process_frame
	_check((_control("SetupScroll") as Control).get_global_rect().encloses(_control("Settings").get_global_rect()), "Settings is whole under More")
	_check_low_rows("under More")
	_sim._sim.state.crews[0].health = 60
	hud.pace.open_more(false)
	_sim.advanced.emit(_sim._sim.steps)
	_check(is_equal_approx((_control("Crew1") as CrewButton)._share, 0.6), "the bar on its button is as long as its health")
	for spec: Array in [[Vector2i(1280, 720), 1.0], [Vector2i(916, 411), 1.0], [Vector2i(640, 360), 1.0], [Vector2i(640, 360), 2.0], [Vector2i(801, 360), 1.5], [Vector2i(360, 640), 1.0], [Vector2i(360, 640), 1.5], [Vector2i(360, 640), 2.0]]:
		tree.root.size = spec[0]
		TextSize.apply(tree, spec[1])
		for one: Array in [[35, "35"], [100, "1"], [88, "88"], [0, "Down"]]:
			_sim._sim.state.crews[0].health = one[0]
			_sim.advanced.emit(_sim._sim.steps)
			for frame in 8:
				await tree.process_frame
			var button := _control("Crew1") as Button
			_check(not _text("Crew1").ends_with("1 %d" % one[0]), "not two numbers that look like one: " + _text("Crew1"))
			_check(one[1] in _text("Crew1") and (button as CrewButton).width_for(_text("Crew1")) <= button.size.x + 1.0,
					"a crew with health %d says so at %s, %d%% text: %s, %s" % [one[0], spec[0], spec[1] * 100, _text("Crew1"), button.size])
	_sim._sim.state.crews[0].health = 100
	_sim.advanced.emit(_sim._sim.steps)
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)
	for frame in 4:
		await tree.process_frame
	_check("\n" in _text("Crew1"), "small text has two lines again")
	_check(_control("Stores").get_index() == _control("Forecast").get_index() + 1, "and the stores are back in their place")


## Two rows: the speeds and the crews, and below them pause, More and the orders. Nothing is cut off.
func _check_low_rows(when: String) -> void:
	_check(hud.orders._rows.size() == 2, "two rows, %s" % when)
	for crew: String in ["Crew1", "Crew2", "Crew3"]:
		var button := _control(crew) as Button
		_check(is_equal_approx(button.global_position.y, _control("Speed1").global_position.y), "%s is beside the speeds, %s" % [crew, when])
	for part in hud.orders.parts():
		if part is Button:
			_check(hud.safe_part().encloses(part.get_global_rect()), "%s is inside the screen, %s: %s" % [part.name, when, part.get_global_rect()])
			_check((part.width_for(part.words) if part is CrewButton else TextSize.button_width(part, tr(part.text))) <= part.size.x + 1.0, "%s shows all its text, %s: %s" % [part.name, when, part.text])


func _show_long_report(lines: int) -> void:
	hud.report.hide()
	hud.report.show_report("Fall 1", "\n".join(PackedStringArray(range(lines))), false)
	hud.report.open(true)
	# The last touch put the message away, so this brings it back.
	orders.clear()
	orders.toggle_crew(1)
	for frame in 12:
		await tree.process_frame


func _check_taps_beside_report(strip: ScrollContainer) -> void:
	await _show_long_report(9)
	var tapped := [false]
	var note := func(_at: Vector3) -> void: tapped[0] = true
	_camera.ground_tapped.connect(note)
	var beside := Vector2(strip.get_global_rect().end.x - 20, 100)
	if hud.report.get_global_rect().has_point(beside):
		# It reaches the side of the screen. The map then shows between the panels.
		beside.x = (hud.status.get_global_rect().end.x + hud.report.get_global_rect().position.x) / 2.0
	await _tap(beside)
	_check(tapped[0], "a tap beside the report reaches the map")
	tapped[0] = false
	await _tap(hud.report.get_global_rect().intersection(strip.get_global_rect()).get_center())
	_check(not tapped[0], "a tap on the report does not")
	_camera.ground_tapped.disconnect(note)


## A report that would cover the pad starts as its title, unless the game waits for the player.
func test_a_new_report_leaves_the_pad_in_view() -> void:
	var pad := Ground.to_world(8192, 8192)
	for size: Vector2i in [Vector2i(915, 412), Vector2i(412, 915)]:
		tree.root.size = size
		for covered: bool in [false, true]:
			for waits: bool in [false, true]:
				_new_paused_run()
				AccessOptions.pause_at_report = waits
				hud.report.show_report("Fall 1", "One line.\n".repeat(9), false)
				for frame in 12:
					await tree.process_frame
				var middle := hud.report.get_global_rect().get_center()
				hud.report.hide()
				_camera.go_to(pad)
				_camera._move_and_zoom(_camera.unproject_position(pad), middle if covered else Vector2(size) * 0.99, 1.0)
				_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": 1, "ends_at_step": 9})
				for crew in 3:
					_sim.event_received.emit({"type": "crew_hurt", "step": 2, "crew": crew + 1, "zone": 2, "x": 0, "y": 0, "size": 3, "damage": 10, "health": 9, "cover": "none"})
				_sim.event_received.emit({"type": "phase_started", "step": 3, "phase": "salvage", "fall": 1, "ends_at_step": 9})
				for frame in 4:
					await tree.process_frame
				_check(hud.report.is_visible_in_tree() and hud.report.modulate.a == 1.0, "the report shows")
				_check(hud.report._scroll.visible == (waits or not covered),
						"it is whole only beside the pad or in a pause: %s, %s at %s" % [covered, waits, size])
	AccessOptions.pause_at_report = false
	hud.report.hide()


func _check_finger_scrolls(panel: String, scrolled: ScrollContainer, lines: int) -> void:
	scrolled.scroll_vertical = 0
	var from := _control(panel).get_global_rect().intersection(scrolled.get_global_rect()).get_center()
	await _touch(0, from, true)
	for move in range(1, 6):
		await _slide(0, from + Vector2(0, -8 * move), Vector2(0, -8))
	await _touch(0, from + Vector2(0, -40), false)
	_check(scrolled.scroll_vertical > 0, "a finger on %s scrolls with %d lines" % [panel, lines])
