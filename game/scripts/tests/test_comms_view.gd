extends "screen_test.gd"
## What Tally and the crews say besides the game's messages, and what it makes way for.

const LONG := "Cold snap on an ice sheet. My thermometers just gave up and started displaying sad faces. Please do not mention it."
const SIZES: Array[Vector2i] = [Vector2i(1280, 720), Vector2i(360, 640), Vector2i(640, 360)]


## Stands in for whatever decides what is said.
class Director:
	signal line_said(line: Dictionary)
	signal silenced


var _director := Director.new()
var _comms: CommsView


func test_a_line_has_its_speaker() -> void:
	_new_paused_run()
	_comms = screen.get_node("CommsView")
	_comms.watch(_director)
	await _frames()
	hud.notice.hide()
	_check(_comms.can_show(_tally(LONG)), "there is room in a calm")
	_director.line_said.emit(_tally(LONG))
	await _frames()
	_check(hud.notice.is_comms() and _text("Notice") == LONG, "Tally's line shows")
	_check(_text("CommsTag") == "TALLY // ORBITAL OPS" and _control("CommsTag").is_visible_in_tree(), "under Tally's tag")
	_check(not hud.notice.is_showing(LONG), "and is no message of the game")
	_director.line_said.emit(_crew(2, "Read the room, Tally!", false, true))
	await _frames()
	_check(_text("Notice") == LONG and _text("Answer") == "Read the room, Tally!", "a crew's answer stands below it")
	_check(_text("AnswerTag") == str(_sim.snapshot().crews[1].name).to_upper() + " // FIELD CREW", "with the crew's name: " + _text("AnswerTag"))
	_director.silenced.emit()
	_check(not hud.notice.visible, "silence takes both away")
	_director.line_said.emit(_crew(2, "On it.", false, true))
	await _frames()
	_check(_text("Notice") == "On it." and not _control("Answer").visible, "a crew can also speak first")
	_director.silenced.emit()


func test_messages_come_first() -> void:
	hud.notice.show_notice("A message.")
	_check(not _comms.can_show(_tally(LONG)) and not _comms.can_show(_tally(LONG, 0)), "no line while a message shows")
	_director.line_said.emit(_tally(LONG))
	_check(_text("Notice") == "A message.", "nor does one replace it")
	hud.notice.hide()
	_director.line_said.emit(_tally(LONG))
	hud.notice.add_news("News.")
	_check(_text("Notice") == "News." and not _control("CommsTag").visible and not hud.notice.is_comms(), "news takes the place of a line")
	hud.notice.hide()
	_director.line_said.emit(_tally(LONG))
	hud.notice.make_way()
	_check(hud.notice.is_comms(), "an order leaves it")
	hud.notice.take_back(LONG)
	_check(hud.notice.is_comms(), "and so does what takes messages back")
	await _frames()
	await _tap(_centre("NoticePanel"))
	_check(not hud.notice.visible, "a press on it puts it away")


func test_lines_make_way_for_a_report() -> void:
	_director.line_said.emit(_tally(LONG))
	hud.report.show_report("Fall 1", "Nothing was lost.", false)
	await _frames()
	_check(not hud.notice.visible, "a line goes as a report opens")
	_check(not _comms.can_show(_tally(LONG)), "and none comes")
	_check(_comms.can_show(_tally(LONG, 0)), "unless it is urgent")
	hud.report.hide()
	await _frames()


func test_a_line_waits_in_a_pause() -> void:
	_sim.set_paused(true)
	_director.line_said.emit(_tally(LONG))
	_director.line_said.emit(_crew(1, "On it.", true, false))
	await _frames()
	_check(hud.notice._timer.paused, "its time stands still")
	var left: float = hud.bubbles._bubbles[0].left
	await _frames()
	_check(hud.bubbles._bubbles[0].left == left, "and so does a bubble's")
	_director.silenced.emit()
	_check(hud.bubbles.places().is_empty(), "silence takes bubbles away")


func test_lines_cover_nothing() -> void:
	for factor: float in [1.0, 1.3, 2.0]:
		TextSize.apply(tree, factor)
		for size in SIZES:
			tree.root.size = size
			await _frames()
			var clock := hud.status.get_global_rect()
			for text: String in ["On it.", LONG]:
				var where := "%d letters at %s and %s" % [text.length(), size, factor]
				var can := _comms.can_show(_tally(text))
				_director.line_said.emit(_tally(text))
				await _frames()
				_check(hud.notice.is_comms() == can, "what was promised shows: " + where)
				# In large text, the panels of a phone leave no room for talk.
				_check(can or text == LONG or factor > 1.0 and size.x < 1000, "a short line has room: " + where)
				if can:
					var needed := hud.notice.size_with(_text("CommsTag"), text, false)
					_check(absf(needed.y - hud.notice.size.y) <= 2.0, "its height is known before, %s, not %s: %s" % [needed, hud.notice.size, where])
					_check_covers_nothing(where)
				_check(hud.status.get_global_rect() == clock, "the clock stays: " + where)
				if _comms.can_show(_crew(1, LONG, false, true)):
					_director.line_said.emit(_crew(1, LONG, false, true))
					await _frames()
					_check_covers_nothing("with an answer, " + where)
				_director.silenced.emit()
	_back_to_normal()


func test_large_text_keeps_sizes_in_sight() -> void:
	TextSize.apply(tree, 2.0)
	tree.root.size = Vector2i(360, 640)
	(_sim._sim as FakeSim).state.phase = "warning"
	await _frames()
	_check(not _comms.can_show(_tally("On it.")), "no line lies over the sizes of landing areas")
	(_sim._sim as FakeSim).state.phase = "calm"
	_back_to_normal()


func test_bubbles() -> void:
	await _frames()
	_look_at_crew(1)
	await _frames()
	_check(_comms.can_show(_crew(1, "Boots on dirt. Where's the fire?", true, false)), "a crew in view can speak")
	_director.line_said.emit(_crew(1, "Boots on dirt. Where's the fire?", true, false))
	_check(hud.bubbles.places().size() == 1, "its words show over it")
	_director.line_said.emit(_crew(1, "On it.", true, false))
	_check(hud.bubbles.places().size() == 1, "what it says next takes their place")
	_director.line_said.emit(_crew(2, "On it.", true, false))
	_check(hud.bubbles.places().size() == 2, "two can speak")
	_check(not _comms.can_show(_crew(3, "On it.", true, false)), "but not three")
	await _frames()
	_check_bubbles("two at once")
	_sim.set_paused(false)
	for bubble in hud.bubbles._bubbles:
		bubble.left = 0.0
	await _frames()
	_check(hud.bubbles.places().is_empty(), "they go after a while")
	_sim.set_paused(true)


func test_bubbles_stay_away() -> void:
	var line := _crew(1, "Boots on dirt. Where's the fire?", true, false)
	hud.story_reply.show()
	_check(not _comms.can_show(line), "no bubble while a crew that is down speaks")
	hud.story_reply.hide()
	_camera.zoom_at(Vector2(640, 360), 10.0)
	_check(not _comms.can_show(line), "nor from far away")
	_look_at_crew(1)
	_director.line_said.emit(line)
	_camera.go_to(Ground.to_world(0, 0))
	await _frames()
	_check(hud.bubbles.places().is_empty(), "nor for a crew out of view")
	_look_at_crew(1)
	var at: Dictionary = _sim.snapshot().crews[0]
	hud.bubbles.show_zones([{"x": at.x, "y": at.y, "radius": 1200, "blast_radius": 2400}])
	_check(not _comms.can_show(line), "nor over a landing area")
	hud.bubbles.show_zones([{"x": at.x - 4000, "y": at.y, "drifts_to": {"x": at.x + 4000, "y": at.y}, "radius": 1000, "blast_radius": 800}])
	_check(not _comms.can_show(line), "nor over one that the wind draws out")
	hud.bubbles.show_zones([])
	_check(_comms.can_show(line), "but once it is gone")
	var under := Ground.to_units(_camera.ground_at(hud.place_for_comms(Vector2(300, 80)).get_center()))
	_check(_comms.can_show(_tally("On it.")), "a line has room there")
	hud.bubbles.show_zones([{"x": under.x, "y": under.y, "radius": 300, "blast_radius": 300}])
	_check(not _comms.can_show(_tally("On it.")), "but not over a landing area")
	hud.bubbles.show_zones([])


func test_bubbles_fit_everywhere() -> void:
	var shown := 0
	for factor: float in [1.0, 2.0]:
		TextSize.apply(tree, factor)
		for size in SIZES:
			tree.root.size = size
			for away: Vector3 in [Vector3.ZERO, Vector3(40, 0, 0), Vector3(-40, 0, 0), Vector3(0, 0, 40), Vector3(0, 0, -40)]:
				_look_at_crew(1, away)
				await _frames()
				for zone: int in [0, 2500]:
					hud.bubbles.show_zones([] if zone == 0 else [{"x": _sim.snapshot().crews[0].x + zone, "y": 8192, "radius": 600, "blast_radius": 900}])
					var line := _crew(1, "Built to code. Nobody asked which code.", true, false)
					var can := _comms.can_show(line)
					_director.line_said.emit(line)
					_check(can == (hud.bubbles.places().size() == 1), "what was promised shows")
					shown += 1 if can else 0
					_check_bubbles("%s, %s, %s" % [size, factor, away])
					_director.silenced.emit()
	hud.bubbles.show_zones([])
	_check(shown >= 20, "most have room: %d of 60" % shown)
	_back_to_normal()


func _check_covers_nothing(where: String) -> void:
	var line := hud.notice.get_global_rect().grow(-0.5)
	_check(hud.safe_part().grow(1.0).encloses(line), "it is on the screen: " + where)
	for part: Control in hud.orders.parts() + [_control("TopScroll")]:
		if part == _control("TopScroll"):
			# The row is as wide as the screen.
			_check(not part.get_global_rect().intersection(hud.status.get_global_rect()).intersects(line), "the clock stays free: " + where)
			continue
		if part.is_visible_in_tree():
			_check(not part.get_global_rect().intersects(line), "%s stays free: %s" % [part.name, where])


func _check_bubbles(where: String) -> void:
	var camera := tree.root.get_camera_3d()
	var places := hud.bubbles.places()
	for place in places:
		_check(hud.safe_part().grow(0.5).encloses(place), "a bubble is on the screen: " + where)
		_check(not hud.covers().any(place.intersects), "and covers no panel: " + where)
		_check(places.filter(place.intersects).size() == 1, "nor another one: " + where)
		for crew in 3:
			_check(not view.crew_badge(crew + 1)._rect_on_screen(camera).intersects(place), "nor a crew's number: " + where)


func _look_at_crew(id: int, away := Vector3.ZERO) -> void:
	var crew: Dictionary = _sim.snapshot().crews[id - 1]
	_camera.go_to(Ground.to_world(crew.x, crew.y) + away)


func _back_to_normal() -> void:
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)
	_look_at_crew(1)


func _frames() -> void:
	for frame in 4:
		await tree.process_frame


func _tally(text: String, priority := 3) -> Dictionary:
	return {"id": "t", "speaker": "tally", "crew": 0, "text": text, "priority": priority, "bubble": false, "banner": true}


func _crew(id: int, text: String, bubble: bool, banner: bool) -> Dictionary:
	return {"id": "c", "speaker": "crew", "crew": id, "text": text, "priority": 3, "bubble": bubble, "banner": banner}
