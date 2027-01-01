extends "screen_test.gd"
## The region screen with large text on phones: nothing is cut off or out of reach.

## A small phone held upright, the same phone sideways, and a larger one sideways.
const PHONES: Array[Vector2i] = [Vector2i(360, 640), Vector2i(640, 360), Vector2i(937, 421)]
const REPORT := "The outpost lost 30 health to medium slag: no shield reached that far.\n"


func test_everything_can_be_reached() -> void:
	_new_paused_run()
	_fill_setup()
	for factor: float in [1.0, 1.3, 2.0]:
		TextSize.apply(tree, factor)
		for size in PHONES:
			var when := "%d%% text at %s" % [roundi(factor * 100), size]
			tree.root.size = size
			hud.report.hide()
			orders.clear()
			orders.toggle_crew(1)
			await _settle()
			_check_message("orders, " + when)
			await _check_buttons("orders, " + when)
			hud.report.show_report("Fall 1: 2 losses", REPORT.repeat(4), false)
			hud.report.open(true)
			await _settle()
			_check_shown(_control("ReportTitle"), "a report, " + when)
			_check_message("report, " + when)
			hud.notice.hide()
			await _settle()
			await _check_buttons("report, " + when)
			(_control("More") as Button).button_pressed = true
			await _settle()
			await _check_buttons("setup, " + when)
			(_control("More") as Button).button_pressed = false
			hud.targets.open()
			await _settle()
			await _check_buttons("the map list, " + when)
			hud.targets.close()
	TextSize.apply(tree, 1.0)


## A report below the other panels is scrolled to, and the time left must not go away with them.
func test_clock_stays_in_view() -> void:
	var sim := _new_paused_run()
	TextSize.apply(tree, 2.0)
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		tree.root.size = size
		hud.report.hide()
		hud.notice.hide()
		orders.clear()
		sim.state.phase = "warning"
		_sim.advanced.emit(sim.steps)
		await _settle()
		_check(not hud._top.pinned_part().has_area(), "the clock is in its panel at first at %s" % size)
		hud.report.show_report("Fall 1: 2 losses", REPORT.repeat(4), false)
		hud.report.open(true)
		await _settle()
		var row := hud._top.get_global_rect()
		var clock := hud._top.pinned_part()
		_check(clock.has_area() and row.encloses(clock), "it stays as the row scrolls to a report at %s: %s in %s" % [size, clock, row])
		_check(hud._top._pinned_words.text == hud.status.phase_text(), "with the same words at %s" % size)
		var title := _control("ReportTitle").get_global_rect()
		_check(title.position.y >= clock.end.y and row.end.y - title.position.y >= 40.0, "the report shows below it at %s" % size)
		hud.report.open(false)
		await _settle()
		hud.report.press_button()
		await _settle()
		var words := _control("ReportScroll").get_global_rect().intersection(row)
		_check(words.size.y >= 20.0, "its button brings its first words into view at %s, not %s" % [size, words])
		sim.state.phase_ends_at_step = sim.steps + 900
		_sim.advanced.emit(sim.steps)
		_check(hud._top._pinned_words.text == hud.status.phase_text(), "it goes on counting at %s" % size)
		await _drag_from_clock(size)
		hud.report.hide()
		await _settle()
		_check(not hud._top.pinned_part().has_area(), "it goes with the report at %s" % size)
	TextSize.apply(tree, 1.0)


## A message takes most of the room above the buttons, and may be about what the clock counts to.
func test_clock_above_a_message() -> void:
	var sim := _new_paused_run()
	TextSize.apply(tree, 2.0)
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		tree.root.size = size
		hud.report.hide()
		for phase: String in ["calm", "warning", "fall", "salvage"]:
			sim.state.phase = phase
			hud.notice.show_notice("Ember: tap ground, metal, a shield or the outpost.")
			_sim.advanced.emit(sim.steps)
			await _settle()
			var clock := hud._top.pinned_part()
			_check(hud._top._pinned_words.text == hud.status.short_phase() and clock.has_area(),
					"it is short in a %s at %s: %s" % [phase, size, clock])
			_check(clock.end.y <= hud.notice.get_global_rect().position.y + 8.0, "the message leaves it in view in a %s at %s: %s, %s" % [phase, size, clock, hud.notice.get_global_rect()])
		sim.state.phase = "warning"
		_sim.advanced.emit(sim.steps)
		hud.report.show_report("Fall 1: 2 losses", REPORT.repeat(4), false)
		await _settle()
		_check(hud._top._pinned_words.text == hud.status.short_phase() and hud._top.pinned_part().has_area(),
				"in a warning, a report does not hide it either at %s" % size)
		hud.report.hide()
		hud.notice.hide()
		await _settle()
		_check(not hud._top.pinned_part().has_area(), "the whole one is back after it at %s" % size)
		hud.notice.show_notice(tr("screen.warning"))
		await _settle()
		var message := hud.notice.get_global_rect()
		_check(hud._top.pinned_part().end.y <= message.position.y + 1.0, "the clock hides no line of a long message at %s: %s" % [size, message])
		_check(message.end.y <= hud._controls.get_global_rect().position.y, "which stays above Pause at %s" % size)
		hud.notice.hide()
		await _settle()
		_check(is_zero_approx(hud.notice.offset_bottom), "and goes back to its place at %s" % size)
	TextSize.apply(tree, 1.0)


## The clock lies over the row and the map, and is large enough that a thumb lands on it.
func _drag_from_clock(size: Vector2i) -> void:
	var looked_at := _camera.looking_at()
	var from := hud._top.pinned_part().get_center()
	var before := hud._top.scroll_vertical
	await _touch(0, from, true)
	await _slide(0, from + Vector2(0, 30), Vector2(0, 30))
	_check(hud._top.scroll_vertical == before - 30, "the row follows a finger from the clock at %s" % size)
	await _slide(0, from + Vector2(0, 900), Vector2(0, 870))
	_check(hud._top.scroll_vertical == 0, "also past where the clock is in its panel again at %s" % size)
	await _slide(0, from, Vector2(0, -900))
	_check(hud._top.scroll_vertical == before, "and back at %s" % size)
	await _touch(0, from, false)
	await _slide(0, from + Vector2(0, 30), Vector2(0, 30))
	_check(hud._top.scroll_vertical == before, "until it is lifted at %s" % size)
	await _mouse_button(from, MOUSE_BUTTON_WHEEL_UP, true)
	await _mouse_button(from, MOUSE_BUTTON_WHEEL_UP, false)
	_check(hud._top.scroll_vertical < before, "a mouse wheel scrolls it too at %s" % size)
	hud._top.scroll_vertical = before
	_check(_camera.looking_at().is_equal_approx(looked_at), "the map stays where it is at %s" % size)


## What only testers need does not take room from the rest.
func test_line_for_testers() -> void:
	_new_paused_run()
	var line := _control("Status")
	_sim.set_paused(false)
	hud.status.show_status("Step 1", true)
	_check(not line.visible, "it is hidden while playing")
	(_control("More") as Button).button_pressed = true
	_check(line.visible, "More shows it")
	(_control("More") as Button).button_pressed = false
	_check(not line.visible, "and hides it again")
	hud.status.show_status("Give an order")
	_check(line.visible, "words for the player always show")


## Each automatic pause says why, and all of that can be read.
func test_pause_messages_fit() -> void:
	_new_paused_run()
	TextSize.apply(tree, 2.0)
	for size in PHONES:
		tree.root.size = size
		for key: String in ["accessibility.paused.warning", "accessibility.paused.report", "screen.warning"]:
			hud.report.hide()
			if key.ends_with("report"):
				hud.report.show_report("Fall 1: 2 losses", REPORT.repeat(4), false)
			hud.notice.show_notice(tr(key))
			await _settle()
			var safe := (screen.find_child("SafeArea", true, false) as Control).get_global_rect()
			var rect := _control("NoticePanel").get_global_rect()
			_check(safe.encloses(rect), "%s fits at 200%% text at %s, top at %d" % [key, size, rect.position.y])
	hud.notice.hide()
	TextSize.apply(tree, 1.0)


## Scrolling is for large text. At the normal size every order stays in view.
func test_normal_text_does_not_scroll() -> void:
	_new_paused_run()
	for size in PHONES:
		tree.root.size = size
		orders.clear()
		orders.toggle_crew(1)
		await _settle()
		var scroll := _control("OrderScroll")
		_check(scroll.size.y >= _control("OrderBar").get_combined_minimum_size().y,
				"the orders do not scroll at %s" % size)
		_check(scroll.mouse_filter == Control.MOUSE_FILTER_IGNORE, "touches between orders reach the map at %s" % size)


func test_dragging_a_panel_scrolls_it() -> void:
	_new_paused_run()
	TextSize.apply(tree, 2.0)
	tree.root.size = Vector2i(360, 640)
	await _settle()
	var scroll := _control("OrderScroll") as ScrollContainer
	var camera_at := _camera.global_position
	var at := _centre("Crew1")
	await _touch(0, at, true)
	for step in 6:
		await _slide(0, at + Vector2(0, -15 * (step + 1)), Vector2(0, -15))
	await _touch(0, at + Vector2(0, -90), false)
	_check(scroll.scroll_vertical > 0, "a drag that starts on a button scrolls the orders")
	_check(not _pressed("Crew1"), "the drag does not press the button")
	_check(_camera.global_position.is_equal_approx(camera_at), "the drag does not move the map")
	TextSize.apply(tree, 1.0)


func _settle() -> void:
	for frame in FitScroll.SETTLE_FRAMES + 4:
		await tree.process_frame


## Every button is finger sized, shows all its text, and can be scrolled into view.
func _check_buttons(when: String) -> void:
	var count := 0
	for control: Control in screen.find_children("*", "Control", true, false):
		if not control.is_visible_in_tree() or not (control is Button or control is LineEdit):
			continue
		count += 1
		# A button that wraps grows with its text instead.
		if control is Button and control.autowrap_mode == TextServer.AUTOWRAP_OFF:
			_check(_text_width(control) <= control.size.x, "%s shows all its text: %s" % [control.name, when])
		var scroll := _scroll_around(control)
		if scroll != null:
			scroll.ensure_control_visible(control)
			await tree.process_frame
		var rect := control.get_global_rect()
		var room := scroll.get_global_rect() if scroll != null else tree.root.get_visible_rect()
		_check(rect.size.x >= 48 and rect.size.y >= 48, "%s is finger sized: %s" % [control.name, when])
		_check(tree.root.get_visible_rect().encloses(room), "%s's panel is on screen: %s" % [control.name, when])
		# With large text, an entry in the map list can be taller than the list.
		if rect.size.y > room.size.y:
			rect = rect.intersection(room)
			_check(rect.size.y >= 48, "%s is in view: %s" % [control.name, when])
		_check(room.grow(1).encloses(rect), "%s can be reached: %s" % [control.name, when])
	_check(count >= 8, "the controls are there: %s" % when)


## A message is on the screen, and not over the words of the panels at the top.
func _check_message(when: String) -> void:
	var message := _control("NoticePanel")
	var rect := message.get_global_rect()
	_check(message.is_visible_in_tree() and tree.root.get_visible_rect().encloses(rect), "a message is on screen: " + when)
	# The panels share a row that can have room beside them.
	for panel: String in ["StatusPanel", "ReportPanel"]:
		var words := _control(panel).get_global_rect().intersection(_control("TopScroll").get_global_rect())
		_check(not _control(panel).is_visible_in_tree() or not rect.grow(-1).intersects(words),
				"a message does not cover %s: %s" % [panel, when])


## The start of a part that just appeared is in view without scrolling.
func _check_shown(part: Control, when: String) -> void:
	var room := _scroll_around(part).get_global_rect()
	var top := part.get_global_rect().position
	_check(part.is_visible_in_tree() and room.has_point(top + Vector2(1, 1)), "in view: %s" % when)


func _scroll_around(control: Control) -> ScrollContainer:
	var parent := control.get_parent()
	while parent != null and parent is not ScrollContainer:
		parent = parent.get_parent()
	return parent


func _text_width(button: Button) -> float:
	return button.get_theme_font(&"font").get_multiline_string_size(button.tr(button.text), HORIZONTAL_ALIGNMENT_LEFT,
			-1, button.get_theme_font_size(&"font_size")).x
