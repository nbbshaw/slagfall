extends "screen_test.gd"
## What is drawn on the map.


## Measures the plain look, whatever the game uses.
func open_game() -> void:
	Looks.models = false
	Looks.land = false
	await super()


func test_smooth_movement() -> void:
	_new_paused_run()
	_sim.set_process(false)
	for speed: int in SimLink.SPEEDS:
		_sim.start(1)
		_sim.set_speed(speed)
		_sim.send({"type": "move_crew", "crew": 1, "x": 16000, "y": 8192})
		var places: Array[float] = []
		for frame in 40:
			_sim._process(1.0 / 32.0)
			places.append(view._crews[1].body.position.x)
		# 40 units a step at 20 steps a second.
		var expected := 40.0 / Ground.UNITS_PER_METRE * 20.0 * speed / 32.0
		var even := true
		for frame in range(10, 40):
			even = even and absf(places[frame] - places[frame - 1] - expected) < 0.01
		_check(even, "a crew moves evenly at %dx" % speed)
	_sim.set_speed(1)
	_sim.set_paused(true)
	_sim.set_process(true)


func test_fall() -> void:
	var sim := _new_paused_run()
	_check(_text("Phase") == "Fall 1 of 6: warning in 1:13", "the wait for the warning is shown, not " + _text("Phase"))
	sim.state.phase = "warning"
	sim.state.zones = [
		{"zone": 1, "x": 4096, "y": 4096, "radius": 768, "likely_size": 1, "blast_radius": 512},
		{"zone": 2, "x": 8192, "y": 4096, "radius": 768, "likely_size": 3, "blast_radius": 1536},
	]
	_sim.advanced.emit(sim.steps)
	_check("starts in" in _text("Phase"), "the warning says when the fall starts")
	_check(view._zones.size() == 2, "each landing zone is drawn")
	_check(view._zones[1].position.distance_to(Vector3(64, 0, 64)) < 1.0, "a zone is drawn where it is")
	sim.state.zones.remove_at(0)
	_sim.event_received.emit({"type": "slag_landed", "step": sim.steps, "zone": 1, "pile": 1, "x": 4000, "y": 4000, "size": 1})
	_sim.event_received.emit({"type": "something_new", "step": sim.steps})
	_sim.advanced.emit(sim.steps)
	_check(view._zones.keys() == [2], "a zone goes once its slag is down")
	_check(view._shields[1]._dome.visible, "a working shield has a dome")
	sim.state.shields[0].ready_at_step = sim.steps + 100
	sim.state.crews[0].merge({"task": "shelter", "health": 0}, true)
	sim.state.crews[1].task = "shelter"
	_sim.advanced.emit(sim.steps)
	_check(not view._shields[1]._dome.visible, "a shield being set up has none")
	_check("Down" in _text("Crew1") and "Safe" in _text("Crew2"), "buttons say how crews are")
	_check(view._craters.get_child_count() == 1, "slag leaves a mark")
	_sim.start(1)
	await tree.process_frame
	_check(view._zones.is_empty() and view._craters.get_child_count() == 0, "a new run starts on clean ground")


## Slag beside a shield did land, so it must not look like slag that a shield stopped.
func test_shield_that_takes_a_blast() -> void:
	_new_paused_run()
	FlashLimit.reset()
	var event := {"type": "shield_took_blast", "step": 1, "shield": 1, "zone": 1, "x": 8192, "y": 6000, "size": 2,
			"damage": 30, "health": 60}
	view.show_event(event)
	_check("Shield -30" in _words_on_map() and not "Stopped" in _words_on_map(), "it says what the shield lost, not %s" % [_words_on_map()])
	_check(view._flashes.get_child_count() == 0, "nothing burst at the shield")
	event.health = 0
	view.show_event(event)
	_check("Shield broke" in _words_on_map(), "it says that the shield broke")
	_check(view._flashes.get_child_count() == 1, "a broken shield is marked")


func test_words_do_not_cover_each_other() -> void:
	_new_paused_run()
	view._rising.clear()
	for event: Dictionary in [
		{"type": "shield_took_blast", "shield": 1, "damage": 45, "health": 25, "x": 8192, "y": 8192},
		{"type": "pad_saved", "shield": 1, "x": 8192, "y": 8192},
		{"type": "crew_saved", "shield": 1, "reason": "shield", "crew": 1, "x": 8400, "y": 8192},
		{"type": "crew_hurt", "damage": 50, "x": 8192, "y": 8300},
	]:
		view.show_event(event.merged({"step": 900, "zone": 40, "size": 3}))
	var words := view._rising
	_check(words.size() == 3, "saving two things from one piece is said once, not %d words" % words.size())
	for word: MapLabel in words:
		for other: MapLabel in words:
			_check(word == other or not word._rect_on_screen(_camera).intersects(other._rect_on_screen(_camera)),
					"%s covers %s" % [word.text, other.text])


## The words that rise from the map and go away.
func _words_on_map() -> Array:
	return view.get_children().filter(func(part: Node) -> bool: return part is MapLabel).map(
			func(label: MapLabel) -> String: return label.text)


func test_flashes() -> void:
	_new_paused_run()
	FlashLimit.reset()
	var flashes: Node3D = view._flashes
	var before := flashes.get_child_count()
	_sim.event_received.emit({"type": "crew_hurt", "step": 1, "crew": 1, "zone": 8, "x": 4000, "y": 4000, "size": 1,
			"cover": "none", "damage": 5, "health": 9})
	_sim.event_received.emit({"type": "shield_held", "step": 1, "shield": 1, "zone": 8, "x": 4000, "y": 4000, "size": 2,
			"health": 10})
	for slag in 6:
		_sim.event_received.emit({"type": "slag_landed", "step": 1, "zone": 9, "pile": 9, "x": 4000, "y": 4000, "size": 3})
	_check(flashes.get_child_count() - before == 3, "balls and rings share a limit of three a second")
	_sim.event_received.emit({"type": "crew_ordered", "step": 1, "crew": 1, "x": 5000, "y": 4000, "task": "move"})
	_check(flashes.get_child_count() - before == 3, "a ring past the limit is not drawn")
	_check(view.get_children().any(func(node: Node) -> bool: return node is MapLabel and node.text == "On the way"),
			"an order past the limit is answered in words")
	for repair in 6:
		_sim.event_received.emit({"type": "pad_repaired", "step": 1, "crew": 1, "x": 4000, "y": 4000, "health": 9})
	_check(flashes.get_child_count() - before == 3 and view._glows.size() == 1, "repairs keep one steady ring")
	FlashLimit.reset()
	_sim.event_received.emit({"type": "slag_landed", "step": 1, "zone": 9, "pile": 9, "x": 4000, "y": 4000, "size": 3})
	_check(flashes.get_child_count() - before == 4, "a later landing is bright again")


## A crew at work, the metal it gathers and what it gains are all in one place.
func test_words_where_a_crew_gathers() -> void:
	var sim := _new_paused_run()
	view._rising.clear()
	var pile: Dictionary = sim.state.piles[0]
	for step in 2:
		sim.state.crews[0].merge({"x": pile.x, "y": pile.y, "target_x": pile.x, "target_y": pile.y, "task": "gather"}, true)
		_sim.advanced.emit(sim.steps + step)
	view.choose([1] as Array[int], 0)
	await tree.process_frame
	await tree.process_frame
	view.show_event({"type": "metal_gathered", "step": 1, "crew": 1, "pile": 4, "x": pile.x, "y": pile.y, "metal": 1, "rare_metal": 0})
	var words: Array = [view._crews[1].number, view._piles[4].get_child(0), view._rising[-1]]
	for word: MapLabel in words:
		for other: MapLabel in words:
			_check(word == other or word.layers == 0 or other.layers == 0
					or not word._rect_on_screen(_camera).grow(-1.0).intersects(other._rect_on_screen(_camera)),
					"%s covers %s" % [word.text, other.text])


func test_zone_words_stay_in_sight() -> void:
	var sim := _new_paused_run()
	_camera.look_at_ground(Vector3(128, 0, 128))
	var status := _control("StatusPanel").get_global_rect()
	var under := _camera.ground_at(Vector2(status.get_center().x, status.end.y - 8.0)) * Ground.UNITS_PER_METRE
	var side := _camera.ground_at(Vector2(1275, 400)) * Ground.UNITS_PER_METRE
	for place: Vector3 in [under, side]:
		sim.state.zones.append({"zone": sim.state.zones.size() + 1, "x": int(place.x), "y": int(place.z),
				"radius": 500, "likely_size": 2, "blast_radius": 900})
	_sim.advanced.emit(sim.steps)
	await tree.process_frame
	await tree.process_frame
	var rects := view._zones.values().map(
			func(zone: Node) -> Rect2: return (zone.get_child(0) as MapLabel)._rect_on_screen(_camera))
	_check(not rects[0].grow(-1.0).intersects(status), "words come out from under a panel, not %s" % rects[0])
	_check(rects[1].end.x <= hud.safe_part().end.x + 1.0, "words keep clear of cameras and corners, not %s" % rects[1])


## Many copies of a word, rising together, would flicker.
func test_same_words_once() -> void:
	_new_paused_run()
	view._rising.clear()
	for x: int in [4000, 4300, 4600, 9000]:
		view.show_event({"type": "shield_held", "step": 1, "shield": 1, "zone": x, "x": x, "y": 4000, "size": 1,
				"damage": 1, "health": 9})
	var stopped := view._rising.filter(func(words: MapLabel) -> bool: return words.text == "Stopped")
	_check(stopped.size() == 2, "it is said once for each place, not %d times" % stopped.size())


## At 4x, metal comes faster than words go away.
func test_gains_add_up() -> void:
	_new_paused_run()
	view._rising.clear()
	for gain in 5:
		view.show_event({"type": "metal_gathered", "step": gain, "crew": 1, "pile": 4, "x": 3000, "y": 3000, "metal": 1, "rare_metal": 0})
	view.show_event({"type": "metal_gathered", "step": 9, "crew": 1, "pile": 4, "x": 3000, "y": 3000, "metal": 0, "rare_metal": 2})
	_check(view._rising.map(func(words: MapLabel) -> String: return words.text) == ["+5", "+◆2 rare"], "one word for each kind of metal")


func test_a_treated_crew_is_at_the_pad_at_once() -> void:
	var sim := _new_paused_run()
	var crew: Dictionary = sim.state.crews[0]
	crew.merge({"x": 3000, "y": 3000, "health": 0}, true)
	_sim.advanced.emit(sim.steps)
	crew.merge({"x": 8192, "y": 8192, "health": 100}, true)
	_sim.advanced.emit(sim.steps)
	for part: float in [0.0, 0.5, 1.0]:
		view.draw(part)
		_check(view._crews[1].body.position.distance_to(Ground.to_world(8192, 8192)) < 0.1, "it is not drawn on the way")


## Amounts of metal make way in a crowd, and come back once there is room.
func test_metal_gives_way() -> void:
	var sim := _new_paused_run()
	var pile: Dictionary = sim.state.piles[0]
	for id in range(5, 12):
		sim.state.piles.append(pile.merged({"id": id}, true))
	_sim.advanced.emit(sim.steps)
	await tree.process_frame
	await tree.process_frame
	var drawn := func() -> int: return view._piles.values().filter(
			func(drawn_pile: Node) -> bool: return (drawn_pile.get_child(0) as MapLabel).layers != 0).size()
	_check(drawn.call() in [2, 3, 4], "eight piles in one place show a few amounts, not %d" % drawn.call())
	sim.state.piles.resize(1)
	_sim.advanced.emit(sim.steps)
	await tree.process_frame
	await tree.process_frame
	_check(drawn.call() == 1, "one alone always shows its amount")


func test_labels_do_not_cover_each_other() -> void:
	var sim := _new_paused_run()
	sim.state.shields[0].y = 8192
	for id in [1, 2, 3]:
		sim.state.zones.append({"zone": id, "x": 8192, "y": 8300, "radius": 500, "likely_size": id, "blast_radius": 900})
	_sim.advanced.emit(sim.steps)
	await tree.process_frame
	await tree.process_frame
	var labels: Array = [view._pad_label, view._shields[1].label]
	labels += view._zones.values().map(func(zone: Node) -> Node: return zone.get_child(0))
	var places: Array[Rect2] = []
	for label: MapLabel in labels:
		var rect := label._rect_on_screen(_camera).grow(-0.5)
		_check(not places.any(func(other: Rect2) -> bool: return other.intersects(rect)), "%s has room of its own" % label.text)
		places.append(rect)
	_check(labels.size() == 5, "all five labels are there")


func test_words_keep_off_a_ring_that_they_would_hide() -> void:
	var sim := _new_paused_run()
	sim.state.zones.append({"zone": 1, "x": 8192, "y": 5000, "radius": 200, "likely_size": 2, "blast_radius": 900})
	sim.state.zones.append({"zone": 2, "x": 8192, "y": 11500, "radius": 1800, "likely_size": 2, "blast_radius": 900})
	_camera.go_to(Ground.to_world(8192, 8192))
	_sim.advanced.emit(sim.steps)
	view.draw(0.0)
	var ring: Node3D = view._zones[1]
	var top := _camera.unproject_position(ring.global_position - Vector3(0, 0, 200.0 / Ground.UNITS_PER_METRE)).y
	_check((ring.get_child(0) as MapLabel)._rect_on_screen(_camera).end.y <= top + 1.0, "they stand above a small ring")
	_check((view._zones[2].get_child(0) as MapLabel).home == Vector2.ZERO, "and stay in the middle of a wide one")


func test_badges_do_not_hide_landing_zones() -> void:
	var sim := _new_paused_run()
	var badge: CrewBadge = view._crews[1].number
	# As much as a crowd of zones would fill around a crew.
	var crowd := MapLabel.new("\n".join(range(9).map(func(_line: int) -> String: return "Large or medium ".repeat(4))), 0.0)
	badge.add_sibling(crowd)
	_camera.look_at_ground(badge.global_position)
	MapLabel.spread([crowd, badge], _camera)
	_check(not crowd._rect_on_screen(_camera).intersects(badge._rect_on_screen(_camera).grow(-0.5)),
			"a badge goes further than words to leave a size in sight")
	crowd.queue_free()
	# People who walk keep their badge above them, and a crowd may leave no room at all.
	sim.state.zones.append({"zone": 1, "x": 8192, "y": 8300, "radius": 500, "likely_size": 2, "blast_radius": 900})
	_sim.advanced.emit(sim.steps)
	_check(view._zones[1].get_child(0).outline_render_priority > badge.render_priority, "a size is drawn over a badge")


## People are small, so a pile must not hide who works on it, and their number finds them.
func test_people_are_small() -> void:
	var sim := _new_paused_run()
	sim.state.crews[0].merge({"x": 6000, "y": 6000, "target_x": 6000, "target_y": 6000}, true)
	_sim.advanced.emit(sim.steps)
	orders.clear()
	var crew: CrewShape = view._crews[1]
	var lump: SphereMesh = view._piles[4].mesh
	_check(crew._figure.get_child_count() == 3, "a crew is three people")
	_check(crew._figure.position.length() > lump.radius + 1.0, "they stand beside the pile that they work on")
	_check(view._crews[2]._figure.position == Vector3.ZERO, "others stand where they are")
	orders.toggle_crew(1)
	_check(crew.number.is_chosen() and not view._crews[2].number.is_chosen(), "the badge of a chosen crew lights up")
	await tree.process_frame
	_check(crew.number._badge.offset == crew.number.offset * CrewBadge.SHARPNESS, "the badge goes where its number goes")
	orders.clear()


func test_the_closest_view_is_above_a_shield() -> void:
	_new_paused_run()
	_camera.go_to(Ground.to_world(8192, 6000))
	_camera.zoom_at(tree.root.get_visible_rect().get_center(), 0.01)
	_check(_camera.position.y > view._shields[1].radius + 1.0, "the camera is not in the dome")
	_camera.go_to(Ground.to_world(8192, 8192))


func test_a_crew_says_why_it_leaves() -> void:
	_new_paused_run()
	view._rising.clear()
	_sim.event_received.emit({"type": "crew_seeks_shelter", "step": 1, "crew": 1, "x": 4000, "y": 4000})
	_check(view._rising.size() == 1 and view._rising[0].text == "Taking shelter", "a crew that goes to safety by itself says so")
	_check(view._rising[0].get_meta("at") == view.crew_body(1).global_position, "over the crew, not over the pad it goes to")


## Labels keep their places without another search while nothing changes, and move when it does.
func test_places_are_found_again_after_a_change() -> void:
	var sim := _new_paused_run()
	sim.state.zones.append({"zone": 1, "x": 8192, "y": 8192, "radius": 500, "likely_size": 2, "blast_radius": 900})
	_camera.go_to(Ground.to_world(8192, 8192))
	_sim.advanced.emit(sim.steps)
	view.draw(0.0)
	var words: MapLabel = view._zones[1].get_child(0)
	var found := MapLabel._last_spread
	view.draw(0.0)
	_check(is_same(MapLabel._last_spread, found), "nothing changed, so nothing is searched")
	words.offset += Vector2(500, 0)
	view.draw(0.0)
	_check(words.offset == words.home or words.offset.x < 500.0, "a label that was moved goes back")
	for change: Array in [
		["the camera", func() -> void: _camera.position.x += 5.0],
		["the words", func() -> void: words.text += " and more"],
		["the covered parts", func() -> void: view.covered = func() -> Array[Rect2]: return [Rect2(0, 0, 9, 9)]],
		["the text size", func() -> void: words.pixel_size *= 1.5],
		["what is shown", func() -> void: view._pad_label.hide()],
	]:
		found = MapLabel._last_spread
		change[1].call()
		view.draw(0.0)
		_check(not is_same(MapLabel._last_spread, found), "%s changed, so places are found again" % change[0])
	view.covered = hud.covers


func test_scrap_that_a_shield_left() -> void:
	var sim := _new_paused_run()
	sim.state.piles = [{"id": 9, "x": 9472, "y": 8320, "size": 0, "metal": 6, "rare_metal": 0, "heat": 0, "heat_percent": 0,
			"cools_at_step": null, "rare_metal_after_cooling": 0, "scrap": true}]
	sim.state.zones = []
	_sim.advanced.emit(sim.steps)
	_sim.event_received.emit({"type": "scrap_left", "step": 1, "shield": 1, "pile": 9, "x": 9472, "y": 8320, "metal": 6})
	_check(view._rising[-1].text == "+6 scrap", "the map says what the shield left: " + view._rising[-1].text)
	await _tap(_on_screen(9472, 8320))
	_check("a shield stopped: 6 metal" in _text("Notice"), "a tap says what it is: " + _text("Notice"))
	orders.toggle_crew(1)
	await _tap(_on_screen(9472, 8320))
	_check(sim.command.get("type") == "gather" and sim.command.pile == 9, "a crew can gather it: %s" % sim.command)


func test_metal_that_slag_uncovered() -> void:
	var sim := _new_paused_run()
	var pile := {"size": 0, "metal": 40, "rare_metal": 0, "heat": 0, "heat_percent": 0, "cools_at_step": null, "rare_metal_after_cooling": 0}
	sim.state.phase = "salvage"
	sim.state.zones = []
	sim.state.piles = [pile.merged({"id": 8, "x": 11000, "y": 9000}), pile.merged({"id": 9, "x": 6000, "y": 9000}), pile.merged({"id": 10, "x": 9000, "y": 11000})]
	for id: int in [8, 9]:
		_sim.event_received.emit({"type": "metal_uncovered", "step": 1, "pile": id, "x": 9000, "y": 9000, "metal": 40})
	_sim.advanced.emit(sim.steps)
	await tree.process_frame
	_check("uncovered 2 piles of metal" in _text("Notice"), "one message counts them: " + _text("Notice"))
	var label := func(id: int) -> MapLabel: return view._piles[id].get_child(0)
	_check(label.call(8).text == "New: 40 metal" and label.call(8).visible and not label.call(10).visible, "they are marked with no crew chosen")
	var ringed := func() -> Array: return view._piles.keys().filter(func(id: int) -> bool: return view._piles[id].has_node(^"NewRing"))
	_check(ringed.call() == [8, 9], "with a ring, which needs no room: %s" % [ringed.call()])
	sim.state.crews[0].merge({"task": "gather", "x": 11000, "y": 9000}, true)
	_sim.advanced.emit(sim.steps)
	_check(not label.call(8).visible and label.call(9).visible and ringed.call() == [9], "until a crew is there")
	sim.state.phase = "warning"
	_sim.advanced.emit(sim.steps)
	_check(not label.call(9).visible, "or the calm is over")
	sim.state.phase = "calm"
	sim.state.piles[2]["uncovered"] = true
	view.clear()
	_sim.advanced.emit(sim.steps)
	_check(label.call(10).visible and not label.call(9).visible, "a saved run still marks them")


func test_crews_do_not_hide_rare_metal_beside_the_outpost() -> void:
	var sim := _new_paused_run()
	var pile: Dictionary = sim.state.piles[0]
	sim.state.piles = [pile.merged({"id": 1, "x": 8450, "y": 8500}, true), pile.merged({"id": 2, "x": 7900, "y": 8450}, true)]
	for crew: Dictionary in sim.state.crews:
		crew.merge({"x": 8000 + 150 * crew.id, "y": 8300}, true)
	sim.state.shields[0].health = sim.state.shields[0].max_health
	for size: Vector2i in [Vector2i(916, 411), Vector2i(411, 916), Vector2i(640, 360)]:
		tree.root.size = size
		_sim.advanced.emit(sim.steps)
		for frame in 6:
			await tree.process_frame
		view.draw(0.0)
		for id: int in view._piles:
			_check((view._piles[id].get_child(0) as MapLabel).layers == 1, "pile %d shows its rare metal at %s" % [id, size])


func test_a_warning_shows_sizes_and_crews_before_numbers() -> void:
	var sim := _new_paused_run()
	orders.toggle_crew(1)
	sim.state.piles[0].rare_metal = 0
	sim.state.shields[0].health = sim.state.shields[0].max_health
	_sim.advanced.emit(sim.steps)
	var pile: MapLabel = view._piles.values()[0].get_child(0)
	view.draw(0.0)
	_check(pile.visible, "amounts show while a crew is chosen")
	sim.state.zones.append({"zone": 1, "x": 8192, "y": 8192, "radius": 500, "likely_size": 2, "blast_radius": 900})
	for crew: Dictionary in sim.state.crews:
		crew.merge({"x": 8192 + 40 * crew.id, "y": 8192, "task": "move"}, true)
	_sim.advanced.emit(sim.steps)
	view.draw(0.0)
	_check(not pile.visible, "but not while slag is on its way")
	_check(view._pad_label.may_go and view._shields[1].label.may_go, "numbers that the panel tells too make way for the sizes")
	var size: MapLabel = view._zones[1].get_child(0)
	_check(not size.may_go and size.layers == 1, "the sizes stay")
	for crew: CrewShape in view._crews.values():
		_check(crew.number.layers == 1 and not crew.number._rect_on_screen(_camera).grow(-0.5).intersects(size._rect_on_screen(_camera)),
				"and the crews keep off them in a pause")
	sim.state.shields[0].health = 40
	_sim.advanced.emit(sim.steps)
	view.draw(0.0)
	_check(not view._shields[1].label.may_go, "a damaged shield keeps its number")
	sim.state.zones.clear()
	_sim.advanced.emit(sim.steps)
	view.draw(0.0)
	_check(pile.visible and view._pad_label.layers == 1, "afterwards everything is back")
	orders.clear()


func test_a_label_goes_only_where_nothing_is_free() -> void:
	_new_paused_run()
	var label: MapLabel = view._pad_label
	var crowd := MapLabel.new("\n".join(range(20).map(func(_line: int) -> String: return "Large or medium ".repeat(6))), 0.0)
	label.add_sibling(crowd)
	_camera.look_at_ground(label.global_position)
	label.may_go = true
	MapLabel.spread([crowd, label], _camera)
	_check(label.layers == 0, "it goes where others fill everything near it")
	crowd.text = "Large"
	MapLabel.spread([crowd, label], _camera)
	_check(label.layers == 1, "and is back as soon as there is room")
	crowd.free()


func test_a_label_finds_a_gap_that_just_fits() -> void:
	var others: Array[Rect2] = [Rect2(0, 0, 300, 133), Rect2(0, 190, 300, 200)]
	var room := Rect2(0, 0, 300, 400)
	_check(MapLabel._gap_beside(Rect2(50, 160, 100, 54), others, room, 90.0).position == Vector2(50, 136), "close to where it was")
	_check(not MapLabel._gap_beside(Rect2(50, 160, 100, 60), others, room, 90.0).has_area(), "none if it is too narrow")
