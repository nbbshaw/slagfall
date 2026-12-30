extends "screen_test.gd"
## The region screen with large text on phones: nothing is cut off or out of reach.

## A small phone held upright, the same phone sideways, and a larger one sideways.
const PHONES: Array[Vector2i] = [Vector2i(360, 640), Vector2i(640, 360), Vector2i(937, 421)]
const REPORT := "The pad lost 30 health to medium slag: no shield reached that far.\n"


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
