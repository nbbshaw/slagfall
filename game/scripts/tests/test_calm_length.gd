extends "screen_test.gd"
## The panel and the list say why a calm is short or long.


func test_reasons() -> void:
	var sim := _new_paused_run()
	for case: Array in [
		[1, 20, 20, 100, 0, ""],
		[2, 60, 60, 100, 0, ""],
		[3, 55, 55, 100, 0, "Each calm is shorter"],
		[3, 46, 55, 85, 0, "shorter on this land"],
		[3, 60, 55, 110, 0, "longer on this land"],
		[3, 56, 55, 85, 10, "10 more seconds"],
		# The rules do not let this one get any shorter, so 10 seconds would be untrue.
		[6, 30, 40, 40, 10, "shorter on this land"],
	]:
		sim.state.merge({"fall": case[0], "calm": {"seconds": case[1], "usual_seconds": case[2],
				"land_percent": case[3], "hard_fall_seconds": case[4]}}, true)
		_sim.advanced.emit(sim.steps)
		_check((case[5].is_empty() or case[5] in _text("Calm")) and _control("Calm").is_visible_in_tree() != case[5].is_empty(),
				"%s says %s" % [case, _text("Calm")])
	hud.targets.open()
	_check("shorter on this land" in _control("Things").get_child(0).text, "the list says it too")
	hud.targets.close()
	sim.state.calm = null
	_sim.advanced.emit(sim.steps)
	_check(not _control("Calm").is_visible_in_tree(), "nothing is said outside a calm")
