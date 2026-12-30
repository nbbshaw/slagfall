extends "screen_test.gd"
## Controls that fit on small screens and are large enough for a finger.


func test_touch_target_sizes() -> void:
	_new_paused_run()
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
