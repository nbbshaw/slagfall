extends "screen_test.gd"
## Laying, bending and mending roads, and reading where they are, by every way to play.

const SIZES: Array[Vector2i] = [Vector2i(360, 640), Vector2i(640, 360), Vector2i(890, 400)]
const START := Vector2i(9856, 7296)
const END := Vector2i(11392, 7296)
const GROUND := Vector2i(10624, 8832)
const PAD := Vector2i(8192, 8192)


class RoadSim:
	extends FakeSim

	var asked := 0

	func _init() -> void:
		state["roads"] = {"metal_per_tile": 2, "repair_metal_per_tile": 1, "speed_percent": 200, "open": [], "cut": []}

	func change(what: Dictionary) -> void:
		state.roads = state.roads.merged(what, true)

	func road_plan(x: int, y: int, to_x: int, to_y: int, bend: Variant) -> Dictionary:
		asked += 1
		var tiles := []
		var places := [Vector2i(x, y), Vector2i(to_x, to_y)]
		if bend != null:
			places.insert(1, bend)
		for index in range(1, places.size()):
			for part in 41:
				var tile := RoadShape.tile_at(Vector2i(Vector2(places[index - 1]).lerp(places[index], part / 40.0)))
				if tile not in tiles and tile not in state.roads.open:
					tiles.append(tile)
		var metal: int = tiles.size() * 2
		if to_y > 15000:
			return {"tiles": [], "metal": 0, "refused": "no_way_there"}
		return {"tiles": tiles, "metal": metal, "refused": "not_enough_metal" if state.metal < metal else null}


func test_hidden_while_the_feature_is_off() -> void:
	_new_paused_run()
	await _frames()
	_check(not _shown("Road"), "no button without roads")
	await _press_key(KEY_PERIOD)
	_check(orders.placing == null, "and its key does nothing")


func test_dragging_by_touch() -> void:
	var sim := _new_road_run()
	await _tap(_centre("Road"))
	await _frames()
	_check(_said() == tr("roads.choose_start" if DisplayServer.is_touchscreen_available() else "roads.choose_start_mouse") and _disabled("LayRoad"), "it says what to do: " + _said())
	var looking := _camera.looking_at()
	await _drag([_at(START), _at(END)])
	await _frames()
	_check(_camera.looking_at() == looking, "the map stays where it is")
	_check(_is_near(_feature()._from, START) and _is_near(_feature().spot.get("to"), END) and sim.command.is_empty(),
			"both ends are found, and nothing is laid yet: %s" % _feature().spot)
	_check("2×" in _said() and "14 metal" in _text("LayRoad"), "it says what and how much: %s, %s" % [_said(), _text("LayRoad")])
	_check("14 metal" in _feature()._plan_label.text and _feature()._rings.size() == 3, "on the map too, with three places to hold")
	await _drag([_at(_feature()._handle()), _at(GROUND)])
	await _frames()
	_check(_is_near(_feature().spot.bend, GROUND), "dragging its middle bends it: %s" % _feature().spot)
	await _drag([_at(END), _at(END + Vector2i(512, 0))])
	_check(_is_near(_feature().spot.to, END + Vector2i(512, 0)) and _is_near(_feature().spot.bend, GROUND), "its end can move")
	await _drag([_at(START), _at(START - Vector2i(0, 512))])
	_check(_is_near(_feature()._from, START - Vector2i(0, 512)), "and its start")
	_check(_camera.looking_at() == looking, "all with the map at rest")
	await _drag([_at(PAD), _at(PAD) + Vector2(60, 0)])
	_check(_camera.looking_at() != looking and not _feature().spot.is_empty(), "a drag elsewhere moves the map and keeps the plan")
	await _tap(_centre("LayRoad"))
	_check(sim.command.get("type") == "lay_road" and _is_near(Vector2i(sim.command.x, sim.command.y), START - Vector2i(0, 512))
			and _is_near(Vector2i(sim.command.bend_x, sim.command.bend_y), GROUND), "and the button lays it: %s" % sim.command)
	_check(orders.placing == null and _feature()._plan == null and _feature()._rings.is_empty(), "then the plan is gone")


func test_two_fingers_move_the_map() -> void:
	_new_road_run()
	await _tap(_centre("Road"))
	var looking := _camera.looking_at()
	await _touch(0, _at(START), true)
	await _touch(1, _at(END), true)
	for step in 6:
		await _slide(0, _at(START) + Vector2(0, 10.0 * step))
		await _slide(1, _at(END) + Vector2(0, 10.0 * step))
	await _touch(0, _at(START), false)
	await _touch(1, _at(END), false)
	_check(_camera.looking_at() != looking and _feature()._from == null, "two fingers never draw")


func test_two_taps_do_the_same() -> void:
	var sim := _new_road_run()
	await _tap(_centre("Road"))
	await _tap(_at(START))
	await _frames()
	_check(_feature()._from != null and _said() == tr("roads.choose_end"), "one tap starts: " + _said())
	var looking := _camera.looking_at()
	await _drag([_at(PAD), _at(PAD) + Vector2(20, 0)])
	_check(_camera.looking_at() != looking and _feature().spot.is_empty(), "the map can be moved before the next")
	await _tap(_at(END))
	_check(_is_near(_feature().spot.get("to"), END), "the next ends it")
	await _tap(_at(END))
	_check(sim.command.is_empty(), "a hasty tap does nothing")
	_feature()._shown_at -= RoadsFeature.TOO_SOON
	await _tap(_at(END))
	_check(sim.command.get("type") == "lay_road" and not sim.command.has("bend_x"), "the same place again lays it: %s" % sim.command)


func test_dragging_by_mouse_and_keys() -> void:
	var sim := _new_road_run()
	await _press_key(KEY_PERIOD)
	_check(orders.placing == _feature(), "the key starts")
	await _mouse_button(_at(START), MOUSE_BUTTON_LEFT, true)
	await _move_mouse(_at(GROUND))
	await _move_mouse(_at(END))
	await _mouse_button(_at(END), MOUSE_BUTTON_LEFT, false)
	await _frames()
	_check(_is_near(_feature().spot.get("to"), END), "a mouse drags one too")
	await _press_key(KEY_ESCAPE)
	_check(orders.placing == null and not _shown("RoadPanel") and sim.command.is_empty(), "Escape stops")


func test_what_is_not_possible() -> void:
	var sim := _new_road_run()
	sim.state.metal = 4
	_show(sim)
	await _tap(_centre("Road"))
	await _drag([_at(START), _at(END)])
	await _frames()
	_check(_said() == tr("screen.refused.not_enough_metal") and _disabled("LayRoad"), "it says why not: " + _said())
	_check(_feature()._plan_label.text == tr("roads.map.not_possible"), "on the map too")
	sim.state.metal = 40
	_show(sim)
	await _frames()
	_check(not _disabled("LayRoad"), "until there is enough")
	orders.clear()
	orders.place_with(_feature(), "")
	_feature().start_placing()
	_feature().place(START, {})
	_feature().place(Vector2i(8192, 16000), {})
	_check(_said() == tr("screen.refused.no_way_there"), "no way: " + _said())
	_feature().place(END, {})
	_check(_feature().spot.to == END and _feature().spot.refused == null, "then the next place is a new end and no bend")
	sim.state.metal = 1
	orders.clear()
	_show(sim)
	_check(_disabled("Road"), "without metal for one tile, the button is off")


func test_the_run_ends_during_a_drag() -> void:
	var sim := _new_road_run()
	await _tap(_centre("Road"))
	await _touch(0, _at(START), true)
	await _move_finger(_at(START), _at(GROUND))
	_check(_feature()._dragging == RoadsFeature.Drag.END, "the drag began")
	sim.state.outcome = "lost"
	_show(sim)
	await _move_finger(_at(GROUND), _at(END))
	await _touch(0, _at(END), false)
	_check(orders.placing == null and _feature()._plan == null, "the end of the run ends it at once")
	sim.state.outcome = null


func test_mending() -> void:
	var sim := _new_road_run()
	sim.change({"open": [1832, 1833, 1838], "cut": [1834, 1835, 1836, 2900]})
	_show(sim)
	await _frames()
	var gaps := _feature().things(sim.snapshot())
	_check(gaps.size() == 2 and "3 tiles" in gaps[0].text and "3 metal" in gaps[0].text and "1 tile " in gaps[1].text,
			"cut tiles that touch are one thing in the list: %s" % [gaps])
	_check(_feature()._roads._crosses.multimesh.instance_count == 8 and _feature()._gap_labels.size() == 2, "each cut tile has a cross")
	orders.pick(gaps[0].merged({"feature": _feature()}))
	await _frames()
	_check("3 tiles" in _said(), "a chosen gap says how wide it is: " + _said())
	await _tap(_centre("MendRoad"))
	orders.toggle_crew(2)
	await _frames()
	_check(sim.command.get("type") == "repair_road" and sim.command.crew == 2
			and RoadShape.tile_at(Vector2i(sim.command.x, sim.command.y)) in [1834, 1836], "the next crew mends it from an end: %s" % sim.command)
	orders.clear()
	orders.toggle_crew(1)
	orders.pick(gaps[1].merged({"feature": _feature()}))
	_check(sim.command.crew == 1 and RoadShape.tile_at(Vector2i(sim.command.x, sim.command.y)) == 2900, "a chosen crew can be sent straight there")
	sim.change({"cut": []})
	_show(sim)
	_check(_feature().things(sim.snapshot()).is_empty() and _feature()._gap_labels.is_empty(), "a mended gap is gone")


func test_by_the_list() -> void:
	var sim := _new_road_run()
	sim.change({"open": [RoadShape.tile_at(GROUND)]})
	_show(sim)
	_check("2× as fast" in _feature().words_at("place", GROUND), "the list says where a road is")
	await _press_key(KEY_PERIOD)
	_pick(START)
	_check("14 metal" in _feature().words_at("place", END), "it says what a road there costs: " + _feature().words_at("place", END))
	_pick(END)
	_check("through here" in _feature().words_at("place", GROUND), "and what a bend costs")
	_pick(GROUND)
	_check(_feature().spot.bend == GROUND, "any other place bends it")
	_feature()._shown_at -= RoadsFeature.TOO_SOON
	_pick(GROUND)
	_check(sim.command.get("type") == "lay_road" and sim.command.bend_x == GROUND.x, "and the same place again lays it")


func test_the_report() -> void:
	_new_road_run()
	_sim.event_received.emit({"type": "road_cut", "step": 1, "zone": 1, "x": 1, "y": 1, "size": 2, "tiles": [5]})
	_check(_feature().report(false) == "Slag cut roads in 1 place.", "the report has it")
	_check(_feature().losses() == 1, "and it counts as one loss")
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": 2, "ends_at_step": 9})
	_check(_feature().report(false).is_empty(), "the next fall starts afresh")
	_check(_feature().losses() == 0, "without losses")


func test_everything_has_words() -> void:
	for key: String in ["screen.refused.no_such_road", "screen.refused.nothing_to_lay", "screen.refused.molten_slag",
			"screen.refused.not_seen", "screen.crew.task.repair_road", "accessibility.crew.repair_road"]:
		_check(tr(key) != key, key + " has words")


## On phones, with a camera at an edge and round corners, everything can be read and pressed.
func test_fits_phones() -> void:
	var sim := _new_road_run()
	sim.state["beacon"] = {"metal_cost": 40, "reach": 1500, "hold": 5, "standing": null}
	sim.change({"cut": [1834, 1835]})
	_show(sim)
	var area: SafeArea = hud.get_node("SafeArea")
	var was_clear := area.clear_part
	area.on_phone = true
	for factor: float in [1.0, 2.0]:
		TextSize.apply(tree, factor)
		for size in SIZES:
			var strip := Vector2i(0, 40) if size.y > size.x else Vector2i(40, 0)
			area.clear_part = func() -> Rect2i: return Rect2i(strip, size - strip)
			tree.root.size = size
			area._fit_screen()
			for state: String in ["start", "plan", "gap"]:
				orders.clear()
				await _frames()
				var button := "MendRoad" if state == "gap" else "LayRoad"
				if state == "gap":
					orders.pick(_feature().things(sim.snapshot())[0].merged({"feature": _feature()}))
				else:
					(_control("Road") as Button).pressed.emit()
				if state == "plan":
					_pick(START)
					_pick(END)
				await _frames(14)
				await _check_fit(["Build", "Cancel", button], "%s at %s, %d%% text" % [state, size, factor * 100], factor == 1.0)
	TextSize.apply(tree, 1.0)
	area.on_phone = false
	area.clear_part = was_clear
	area._fit_screen()
	tree.root.size = Vector2i(1280, 720)


func _check_fit(parts: Array[String], when: String, whole: bool) -> void:
	var panel := _control("RoadPanel")
	var scroll := _control("OrderScroll") as ScrollContainer
	var safe := (hud.get_node("SafeArea/Rows") as Control).get_global_rect().grow(1)
	_check(panel.is_visible_in_tree(), "there is a panel: " + when)
	if whole:
		var over := _control("OrderBar").get_combined_minimum_size().y - scroll.size.y
		_check(over <= 0, "nothing scrolls: %s, %s" % [when, over])
	for part: Control in [panel.get_node("WordsPanel")] + parts.map(_control):
		scroll.ensure_control_visible(part)
		await tree.process_frame
		var rect := part.get_global_rect()
		_check(rect.size.x >= 48 and rect.size.y >= 48 or part is not Button, "%s is finger sized: %s" % [part.name, when])
		_check(rect.position.x >= safe.position.x and rect.end.x <= safe.end.x, "%s is not cut off: %s" % [part.name, when])
		if rect.size.y <= scroll.size.y:
			_check(safe.encloses(rect) and scroll.get_global_rect().grow(1).encloses(rect), "%s can be reached: %s" % [part.name, when])


func _new_road_run() -> RoadSim:
	_sim.make_sim = func() -> Object: return RoadSim.new()
	_sim.start(1)
	_sim.set_paused(false)
	_sim.set_paused(true)
	hud.notice.hide()
	_sim._sim.state.metal = 60
	_show(_sim._sim)
	_camera.go_to(Ground.to_world(PAD.x, PAD.y))
	return _sim._sim


func _show(sim: RoadSim) -> void:
	_sim.advanced.emit(sim.steps)


func _feature() -> RoadsFeature:
	for feature in screen.get_node("Features").get_children():
		if feature is RoadsFeature:
			return feature
	return null


func _pick(at: Vector2i) -> void:
	orders.pick({"kind": "place", "id": 0, "x": at.x, "y": at.y})


func _is_near(one: Variant, other: Vector2i) -> bool:
	return one != null and Vector2(one).distance_to(other) < 128


func _at(place: Vector2i) -> Vector2:
	return _on_screen(place.x, place.y)


func _move_finger(from: Vector2, to: Vector2) -> void:
	for step in 6:
		await _slide(0, from.lerp(to, (step + 1) / 6.0))


func _drag(through: Array) -> void:
	await _touch(0, through[0], true)
	for index in range(1, through.size()):
		await _move_finger(through[index - 1], through[index])
	await _touch(0, through[-1], false)


func _said() -> String:
	return (_control("RoadPanel").get_node("WordsPanel/PlacingWords") as Label).text


func _shown(part: String) -> bool:
	return _control(part) != null and _control(part).is_visible_in_tree()


func _disabled(part: String) -> bool:
	return (_control(part) as Button).disabled


func _frames(count := 3) -> void:
	for frame in count:
		await tree.process_frame
