extends "screen_test.gd"
## Where the story's lines show on the region screen. story_tests.gd checks how they are chosen.


## The screen starts with the story off, as it ships.
func test_off() -> void:
	_new_paused_run()
	_play_a_fall(1)
	for label: String in ["StoryOpening", "StoryAbove", "StoryBelow"]:
		_check(not _control(label).visible, label + " stays hidden while the story is off")
	_sim.send({"type": "move_crew", "crew": 1, "x": 0, "y": 0})
	_check(_reply(1) == null, "crews say nothing while the story is off")


func test_lines_have_a_place() -> void:
	var rules: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(StoryLines.FILE))
	rules.enabled = true
	(screen.get_node("StoryReader") as StoryReader).watch(_sim, StoryLines.new(rules))
	_new_paused_run()
	_check(_control("StoryOpening").is_visible_in_tree(), "a run opens with a line")
	_sim.send({"type": "move_crew", "crew": 1, "x": 0, "y": 0})
	_check(not _control("StoryOpening").visible, "which goes at the first order")
	_check(_reply(1) != null and _reply(1).text != "", "a crew answers beside itself")
	_check(_reply(2) == null, "and only that crew")

	_play_a_fall(1)
	_check(_control("StoryAbove").is_visible_in_tree(), "the first report starts with a line")
	_play_a_fall(2)
	for frame in 3:
		await tree.process_frame
	_check(not _control("StoryAbove").visible, "later reports do not")
	var claim := _control("StoryBelow")
	_check(claim.is_visible_in_tree() and _control("ReportScroll").get_global_rect().encloses(claim.get_global_rect()),
			"a claim can be read without scrolling")
	_check("The pad lost" in _text("ReportText"), "the plain facts are still there")


func test_small_screens() -> void:
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		tree.root.size = size
		orders.toggle_crew(1)
		hud.report.open(true)
		for frame in 3:
			await tree.process_frame
		for part: String in ["ReportPanel", "Crews", "Shelter", "Pause"]:
			_check(tree.root.get_visible_rect().encloses(_control(part).get_global_rect()),
					"%s stays on a screen of %s with a story line" % [part, size])
		orders.clear()
	tree.root.size = Vector2i(1280, 720)


func _play_a_fall(fall: int) -> void:
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": fall, "ends_at_step": 9})
	_sim.event_received.emit({"type": "pad_damaged", "step": 2, "zone": 3, "x": 0, "y": 0, "size": 2,
			"damage": 30, "health": 70, "cover": "none", "shield": null})
	_sim.event_received.emit({"type": "phase_started", "step": 3, "phase": "salvage", "fall": fall, "ends_at_step": 9})


## The words over a crew, apart from its number.
func _reply(crew: int) -> MapLabel:
	for child in view.crew_body(crew).get_children():
		if child is MapLabel and child.text != str(crew):
			return child
	return null
