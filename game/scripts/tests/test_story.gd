extends "screen_test.gd"
## Where the story's lines show on the region screen. story_tests.gd checks how they are chosen.


func test_lines_have_a_place() -> void:
	_new_paused_run()
	_check(_control("StoryOpening").is_visible_in_tree(), "a run opens with a line")
	_sim.send({"type": "move_crew", "crew": 1, "x": 0, "y": 0})
	_check(not _control("StoryOpening").visible, "which goes at the first order")
	_check(_control("StoryReply").is_visible_in_tree() and _text("StoryReply") != "", "a crew answers")
	_camera.go_to(view.crew_body(1).global_position)
	for frame in 3:
		await tree.process_frame
	var over := _camera.unproject_position(view.crew_body(1).global_position)
	var reply := _control("StoryReply").get_global_rect()
	_check(absf(reply.get_center().x - over.x) < 2.0 and reply.end.y < over.y, "above itself")
	_check(_control("StoryReply").accessibility_live == AccessibilityServer.LIVE_POLITE, "a screen reader says it")

	_play_a_fall(1)
	_check(_control("StoryAbove").is_visible_in_tree(), "the first report starts with a line")
	_play_a_fall(2)
	for frame in 3:
		await tree.process_frame
	_check(not _control("StoryAbove").visible, "later reports do not")
	var claim := _control("StoryBelow")
	_check(claim.is_visible_in_tree() and _control("ReportScroll").get_global_rect().encloses(claim.get_global_rect()),
			"a claim can be read without scrolling")
	_check("The outpost lost" in _text("ReportText"), "the plain facts are still there")


func test_small_screens() -> void:
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		tree.root.size = size
		orders.toggle_crew(1)
		hud.report.open(true)
		for frame in 3:
			await tree.process_frame
		var line_is_first := _control("StoryAbove").get_index() < _control("ReportText").get_index()
		_check(line_is_first == (size.y >= ReportPanel.LOW_SCREEN),
				"facts come before the first report's line only on a low screen, not %s" % size)
		for part: String in ["ReportPanel", "Crews", "Shelter", "Pause"]:
			_check(tree.root.get_visible_rect().encloses(_control(part).get_global_rect()),
					"%s stays on a screen of %s with a story line" % [part, size])
		orders.clear()
	tree.root.size = Vector2i(1280, 720)


func test_replies_stay_on_the_screen() -> void:
	var reader: StoryReader = screen.get_node("StoryReader")
	var reply := _control("StoryReply")
	var longest := ""
	for key: String in StoryLines.from_file()._pools.reduce(
			func(keys: Array, pool: Dictionary) -> Array: return keys + (pool.lines if pool.speaker != "tally" else []), []):
		if longest.is_empty() or tr(key).length() > tr(longest).length():
			longest = key
	var crew := view.crew_body(1).global_position
	var number := (view.crew_body(1).get_child(1) as MapLabel).position
	for factor: float in [1.0, 2.0]:
		TextSize.apply(tree, factor)
		for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
			tree.root.size = size
			for away: Vector3 in [Vector3.ZERO, Vector3(40, 0, 0), Vector3(-40, 0, 0), Vector3(0, 0, 40), Vector3(0, 0, -40)]:
				_camera.go_to(crew + away)
				reader._reply(1, {"key": longest, "blanks": {}})
				for frame in 3:
					await tree.process_frame
				_check((reply.get_parent() as Control).get_global_rect().grow(0.5).encloses(reply.get_global_rect()),
						"a long reply stays on a screen of %s with text at %s: %s" % [size, factor, reply.get_global_rect()])
				if away == Vector3.ZERO and factor == 1.0:
					var at := _camera.unproject_position(crew + number)
					_check(reply.get_global_rect().end.y <= at.y - 8.0, "it does not cover the crew's number")
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)


func _play_a_fall(fall: int) -> void:
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": fall, "ends_at_step": 9})
	_sim.event_received.emit({"type": "pad_damaged", "step": 2, "zone": 3, "x": 0, "y": 0, "size": 2,
			"damage": 30, "health": 70, "cover": "none", "shield": null})
	_sim.event_received.emit({"type": "phase_started", "step": 3, "phase": "salvage", "fall": fall, "ends_at_step": 9})


func test_tapping_the_outpost_asks_for_the_door() -> void:
	for with_shield: bool in [false, true]:
		_new_paused_run()
		var fake: FakeSim = _sim._sim
		var pad: Dictionary = fake.state.pad
		fake.state.crews = []
		fake.state.shields = [fake._shield(1, pad.x, pad.y)] if with_shield else []
		_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": 2, "ends_at_step": 9})
		orders.clear()
		hud.notice.hide()
		screen._show_snapshot()
		var outpost := Ground.to_world(pad.x, pad.y)
		_camera.go_to(outpost)
		for frame in 3:
			await tree.process_frame
		fake.command = {}
		for tap in StoryReader.KNOCKS:
			_check(tr("tally.door.1") != _text("Notice") or not hud.notice.visible, "%d taps are not enough" % tap)
			await _tap(_camera.unproject_position(outpost))
		_check(hud.notice.visible and _text("Notice") == tr("tally.door.1"),
				"Tally opens the door, with a shield on the outpost: %s. It says: %s" % [with_shield, _text("Notice")])
		_check(orders.choice == Orders.Choice.NOTHING and fake.command.is_empty(), "and no tap ordered anything")
