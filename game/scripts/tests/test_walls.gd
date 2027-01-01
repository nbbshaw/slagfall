extends "screen_test.gd"
## Choosing a side for a slag wall, sending a crew and reading what walls do, by every way to play.

const SIZES: Array[Vector2i] = [Vector2i(360, 640), Vector2i(640, 360), Vector2i(890, 400)]
const DISTANCE := 768


class WallSim:
	extends FakeSim

	func _init() -> void:
		var sides := []
		for side in 8:
			var way := Vector2.from_angle(side * TAU / 8) * DISTANCE
			sides.append({"side": side, "x": state.pad.x + roundi(way.x), "y": state.pad.y + roundi(way.y),
					"health": 0, "to_crumble": 0, "traps_with": null, "would_trap_with": null, "slag": null})
		state["walls"] = {"max_health": 60, "most_without_trap": 20, "trapped_sizes": 2, "damage_per_size": 10,
				"crumbles": 40, "metal_per_second": 2, "health_per_metal": 1, "health_per_slag_metal": 2,
				"leans_to": null, "sides": sides}

	## A new snapshot, because the real simulation never changes one that it has given.
	func change(side: int, what: Dictionary) -> void:
		state.walls = state.walls.duplicate(true)
		state.walls.sides[side].merge(what, true)

	func lean(side: int) -> void:
		state.walls = state.walls.merged({"leans_to": side}, true)


func test_hidden_while_the_feature_is_off() -> void:
	_new_paused_run()
	await tree.process_frame
	_check(not _control("Walls").is_visible_in_tree(), "no button without walls")
	await _press_key(KEY_K)
	_check(orders.placing == null, "and its key does nothing")


func test_a_side_and_then_a_crew_by_touch() -> void:
	var sim := _new_wall_run()
	sim.lean(1)
	_show(sim)
	await _tap(_centre("Walls"))
	await _frames()
	_check(tr("walls.choose_side") in _said() and tr("walls.lean.south_east") in _said(), "it says what to do: " + _said())
	_check("40" in _said(), "and that walls crumble")
	_check((_control("RaiseWall") as Button).disabled, "nothing is raised before a side is chosen")
	_check(_shape(1)._pointer.visible and not _shape(2)._pointer.visible, "the map points at the forecast side")
	_check(_shape(3)._plate.is_visible_in_tree(), "every side can be seen")
	await _tap(_at_side(sim, 1))
	await _frames()
	_check(tr("walls.side.south_east") in _said() and "60 metal" in _text("RaiseWall"), "it names the side and its price: " + _said())
	_check(_shape(1)._chosen.visible, "and marks it")
	await _tap(_centre("RaiseWall"))
	await _frames()
	_check(sim.command.is_empty() and _text("Notice") == tr("walls.choose_crew"), "then it wants a crew")
	orders.toggle_crew(2)
	await _frames()
	_check(_is_raise(sim, 2, 1), "and sends the one that is chosen: %s" % sim.command)
	_check(not _shape(3)._plate.is_visible_in_tree(), "and the plates are gone")


func test_a_crew_and_then_a_side_by_mouse() -> void:
	var sim := _new_wall_run()
	orders.toggle_crew(1)
	await _frames()
	await _tap(_centre("Walls"))
	await _move_mouse(_at_side(sim, 0))
	await _frames()
	_check(tr("walls.side.east") in _said(), "the words follow the mouse: " + _said())
	_look_at_preview()
	await _click(_at_side(sim, 0))
	await _frames()
	_check(_is_raise(sim, 1, 0), "one click sends the crew that was chosen first: %s" % sim.command)


func test_a_standing_wall_takes_the_chosen_crew() -> void:
	var sim := _new_wall_run()
	sim.change(2, {"health": 10})
	_show(sim)
	orders.toggle_crew(1)
	orders.pick(_target(sim, 2))
	await _frames()
	_check(_is_raise(sim, 1, 2), "picking a wall sends the crew: %s" % sim.command)


func test_traps() -> void:
	var sim := _new_wall_run()
	sim.change(0, {"health": 60})
	sim.change(4, {"health": 10, "would_trap_with": 0})
	_show(sim)
	await _tap(_centre("Walls"))
	orders.pick(_target(sim, 4))
	await _frames()
	_check("Above 20" in _said() and "2 sizes" in _said(), "it warns before a trap: " + _said())
	_check(_text("RaiseWall") == tr("walls.raise") + "\n10 metal", "the crew stops by itself, so the button is the usual one")
	sim.change(4, {"health": 20})
	_show(sim)
	await _frames()
	_check(_text("RaiseWall") == tr("walls.raise_anyway") + "\n40 metal", "once it goes on, the button says so")
	orders.clear()
	orders.toggle_crew(1)
	orders.pick(_target(sim, 4))
	await _frames()
	_check(sim.command.is_empty() and "Above 20" in _text("Notice"), "a crew sent straight there is warned of too")
	orders.pick(_target(sim, 4))
	await _frames()
	_check(sim.command.is_empty(), "a hasty second tap does not go on")
	_feature()._warned_at -= WallsFeature.TOO_SOON
	orders.pick(_target(sim, 4))
	await _frames()
	_check(_is_raise(sim, 1, 4), "and the same order again goes on: %s" % sim.command)
	# The simulation stops the crew once more. The player has agreed already.
	_sim.event_received.emit({"type": "crew_ordered", "step": 1, "crew": 1, "task": "raise_wall", "x": 0, "y": 0})
	sim.command = {}
	_sim.event_received.emit({"type": "crew_finished", "step": 1, "crew": 1, "reason": "would_trap"})
	await _frames()
	_check(sim.command.is_empty(), "an order that nobody agreed to is not given again")
	_feature().order_given.connect(func(_order: Dictionary) -> void:
		_sim.event_received.emit({"type": "crew_ordered", "step": 1, "crew": 1, "task": "raise_wall", "x": 0, "y": 0}),
		CONNECT_ONE_SHOT)
	_feature()._send(1, 4, true)
	sim.command = {}
	_sim.event_received.emit({"type": "crew_finished", "step": 1, "crew": 1, "reason": "would_trap"})
	await _frames()
	_check(_is_raise(sim, 1, 4) and _text("Notice") == tr("walls.goes_on"), "one that the player agreed to is: " + _text("Notice"))
	_feature()._agreed[1] = 4
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "salvage", "fall": 1, "ends_at_step": 9})
	sim.command = {}
	_sim.event_received.emit({"type": "crew_finished", "step": 1, "crew": 1, "reason": "would_trap"})
	await _frames()
	_check(sim.command.is_empty(), "but not after the fall, which may have changed the walls")
	sim.change(4, {"health": 30, "traps_with": 0})
	sim.change(0, {"traps_with": 4})
	_show(sim)
	await _frames()
	_check(tr("walls.map.traps") in _shape(4).label.text and tr("walls.map.traps") in _shape(0).label.text,
			"the map marks both walls")


func test_an_old_warning_does_not_count_after_a_fall() -> void:
	var sim := _new_wall_run()
	sim.change(0, {"health": 60})
	sim.change(4, {"health": 20, "would_trap_with": 0})
	_show(sim)
	orders.toggle_crew(1)
	orders.pick(_target(sim, 4))
	await _frames()
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "calm", "fall": 2, "ends_at_step": 9})
	hud.notice.hide()
	_feature()._warned_at -= WallsFeature.TOO_SOON
	orders.pick(_target(sim, 4))
	await _frames()
	_check(sim.command.is_empty() and "Above 20" in _text("Notice"), "the crew is warned of it again")


## The crew is chosen after the button was pressed, and the wall across grows in between.
func test_raise_does_not_agree_to_a_later_trap() -> void:
	var sim := _new_wall_run()
	sim.change(4, {"health": 20})
	_show(sim)
	var agreed: Array[int] = []
	_feature().order_given.connect(func(_order: Dictionary) -> void: agreed.append(_feature()._agreeing))
	await _tap(_centre("Walls"))
	orders.pick(_target(sim, 4))
	await _frames()
	_check(tr("walls.raise_anyway") not in _text("RaiseWall"), "the button warns of nothing yet")
	await _tap(_centre("RaiseWall"))
	sim.change(0, {"health": 60})
	sim.change(4, {"would_trap_with": 0})
	_show(sim)
	orders.toggle_crew(1)
	await _frames()
	_check(_is_raise(sim, 1, 4) and agreed == [-1], "the crew is sent, but nobody agreed to a trap: %s" % [agreed])


func test_slag_to_build_from() -> void:
	var sim := _new_wall_run()
	sim.change(3, {"slag": 1})
	_show(sim)
	await _tap(_centre("Walls"))
	orders.pick(_target(sim, 3))
	await _frames()
	_check(tr("walls.from_slag") in _text("RaiseWall") and tr("walls.map.slag") in _shape(3).label.text, "it says so: " + _text("RaiseWall"))


func test_a_full_wall() -> void:
	var sim := _new_wall_run()
	sim.change(5, {"health": 60})
	_show(sim)
	await _tap(_centre("Walls"))
	orders.pick(_target(sim, 5))
	await _frames()
	_check((_control("RaiseWall") as Button).disabled and "60 of 60" in _said(), "nothing to raise: " + _said())


## In a calm with a wave, what the last fall left still stands but is about to crumble.
func test_a_full_wall_that_will_crumble() -> void:
	var sim := _new_wall_run()
	sim.change(5, {"health": 60, "to_crumble": 40})
	_show(sim)
	await _tap(_centre("Walls"))
	orders.pick(_target(sim, 5))
	await _frames()
	_check("40 of that crumbles" in _said() and "40 metal" in _text("RaiseWall"), "it says what goes, and what that costs: %s, %s" % [_said(), _text("RaiseWall")])
	_check(not (_control("RaiseWall") as Button).disabled, "work on it is allowed")
	orders.clear()
	orders.toggle_crew(1)
	orders.pick(_target(sim, 5))
	await _frames()
	_check(_is_raise(sim, 1, 5), "a crew and a tap do it too")


func test_what_crumbles_does_not_trap() -> void:
	var sim := _new_wall_run()
	sim.change(4, {"health": 40, "to_crumble": 40, "would_trap_with": 0})
	_show(sim)
	_check(not WallWords.next_order_traps(sim.state.walls.sides[4], sim.state.walls), "the first order stops at the limit")
	_check(WallWords.price(sim.state.walls.sides[4], sim.state.walls).begins_with("20 "), "and costs only that much")
	orders.toggle_crew(1)
	orders.pick(_target(sim, 4))
	await _frames()
	_check(_is_raise(sim, 1, 4), "so nobody is asked to agree to a trap")
	sim.change(4, {"to_crumble": 20})
	_check(WallWords.next_order_traps(sim.state.walls.sides[4], sim.state.walls), "past the limit it does")


func test_keys_and_list() -> void:
	var sim := _new_wall_run()
	await _press_key(KEY_K)
	_check(orders.placing == _feature(), "the key starts")
	await _press_key(KEY_K)
	_check(orders.placing == null and not _control("WallPanel").visible, "and stops")
	_check(_feature().things(sim.snapshot()).is_empty(), "the list has no walls that do not stand")
	await _press_key(KEY_K)
	var rows := _feature().things(sim.snapshot())
	_check(rows.size() == 8 and tr("walls.side.north") in rows[6].text, "while choosing, it has every side")
	orders.pick(_target(sim, 6))
	_feature()._shown_at -= WallsFeature.TOO_SOON
	orders.pick(_target(sim, 6))
	orders.toggle_crew(3)
	await _frames()
	_check(_is_raise(sim, 3, 6), "picking it twice and then a crew raises it: %s" % sim.command)
	await _press_key(KEY_K)
	await _press_key(KEY_ESCAPE)
	_check(orders.placing == null, "Escape stops")


func test_only_in_calm_and_salvage() -> void:
	var sim := _new_wall_run()
	await _tap(_centre("Walls"))
	sim.state.phase = "warning"
	_show(sim)
	await _frames()
	_check(orders.placing == null and (_control("Walls") as Button).disabled, "a warning ends the choice")
	sim.change(1, {"health": 30})
	_show(sim)
	orders.pick(_target(sim, 1))
	_check("30 of 60" in _text("Notice"), "a wall can still be read: " + _text("Notice"))
	sim.state.phase = "salvage"
	_show(sim)
	_check(not (_control("Walls") as Button).disabled, "salvage allows it again")


func test_the_report() -> void:
	var sim := _new_wall_run()
	_sim.event_received.emit({"type": "wall_held", "step": 1, "side": 1})
	_sim.event_received.emit({"type": "wall_fell", "step": 1, "side": 2, "passed_percent": 50})
	_sim.event_received.emit({"type": "blast_trapped", "step": 1, "hits_as_size": 5})
	var words := _feature().report(false)
	_check("1 piece" in words and "1 slag wall fell" in words and "size 5" in words, "the report has all three: " + words)
	_check(_feature().losses() == 1, "only the wall that fell is a loss")
	_check(_feature().report(true).is_empty(), "the report of the run leaves them out")
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": 2, "ends_at_step": 9})
	_check(_feature().report(false).is_empty(), "the next fall starts afresh")
	var fall := FallReport.new()
	fall.add({"type": "crew_saved", "crew": 1, "reason": "wall"}, {1: "Anvil"})
	_check("Anvil" not in fall.text(), "no shield is thanked for what a wall did")
	_check(sim.command.is_empty(), "and nothing was ordered")


func test_everything_has_words() -> void:
	var keys: Array[String] = ["screen.refused.no_such_side", "screen.refused.too_late", "screen.refused.nothing_to_repair",
			"screen.crew.task.raise_wall", "screen.crew.finished.raised", "screen.crew.finished.would_trap",
			"accessibility.crew.raise_wall"]
	for direction: String in MapTargets.DIRECTIONS:
		keys.append_array(["walls.side." + direction, "walls.lean." + direction])
	for key in keys:
		_check(tr(key) != key, key + " has words")


## On phones, with a camera at an edge and round corners, everything can be read and pressed.
func test_fits_phones() -> void:
	var sim := _new_wall_run()
	sim.state["beacon"] = {"metal_cost": 40, "reach": 1500, "hold": 5, "standing": null}
	sim.state["buildings"] = {"placed": [], "kinds": [{"kind": "powder_workshop", "width": 3, "depth": 2,
			"price": {"metal": 20, "rare_metal": 5}, "build_seconds": 10, "max_health": 100, "damage_per_size": 30}]}
	sim.lean(1)
	sim.change(0, {"health": 60})
	sim.change(4, {"health": 20, "would_trap_with": 0})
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
			for side: int in [-1, 4]:
				orders.clear()
				await _frames()
				(_control("Walls") as Button).pressed.emit()
				if side >= 0:
					orders.pick(_target(sim, side))
				await _frames(14)
				await _check_fit("side %d at %s, %d%% text" % [side, size, factor * 100], factor == 1.0)
	TextSize.apply(tree, 1.0)
	area.on_phone = false
	area.clear_part = was_clear
	area._fit_screen()
	tree.root.size = Vector2i(1280, 720)


func _check_fit(when: String, whole: bool) -> void:
	var panel := _control("WallPanel")
	var scroll := _control("OrderScroll") as ScrollContainer
	var safe := (hud.get_node("SafeArea/Rows") as Control).get_global_rect().grow(1)
	_check(panel.is_visible_in_tree(), "there is a panel: " + when)
	if whole:
		_check(scroll.size.y >= _control("OrderBar").get_combined_minimum_size().y, "nothing scrolls: %s, %s" % [when, _control("OrderBar").get_combined_minimum_size().y - scroll.size.y])
	for part: Control in [panel.get_node("WordsPanel"), _control("RaiseWall"), _control("Build"), _control("Cancel")]:
		scroll.ensure_control_visible(part)
		await tree.process_frame
		var rect := part.get_global_rect()
		_check(rect.size.x >= 48 and rect.size.y >= 48 or part is not Button, "%s is finger sized: %s" % [part.name, when])
		_check(rect.position.x >= safe.position.x and rect.end.x <= safe.end.x, "%s is not cut off: %s" % [part.name, when])
		if rect.size.y <= scroll.size.y:
			_check(safe.encloses(rect) and scroll.get_global_rect().grow(1).encloses(rect), "%s can be reached: %s" % [part.name, when])


func _new_wall_run() -> WallSim:
	_sim.make_sim = func() -> Object: return WallSim.new()
	_sim.start(1)
	_sim.set_paused(false)
	_sim.set_paused(true)
	hud.notice.hide()
	return _sim._sim


func _show(sim: WallSim) -> void:
	_sim.advanced.emit(sim.steps)


func _feature() -> WallsFeature:
	for feature in screen.get_node("Features").get_children():
		if feature is WallsFeature:
			return feature
	return null


func _shape(side: int) -> WallShape:
	return _feature()._shapes[side]


func _at_side(sim: WallSim, side: int) -> Vector2:
	var one: Dictionary = sim.state.walls.sides[side]
	return _on_screen(one.x, one.y)


func _target(sim: WallSim, side: int) -> Dictionary:
	var one: Dictionary = sim.state.walls.sides[side]
	return {"kind": "wall", "id": side + 1, "x": one.x, "y": one.y, "text": WallWords.about(one, sim.state.walls),
			"feature": _feature()}


func _is_raise(sim: WallSim, crew: int, side: int) -> bool:
	return sim.command.get("type") == "raise_wall" and sim.command.crew == crew and sim.command.side == side


func _said() -> String:
	return (_control("WallPanel").get_node("WordsPanel/PlacingWords") as Label).text


func _frames(count := 3) -> void:
	for frame in count:
		await tree.process_frame
