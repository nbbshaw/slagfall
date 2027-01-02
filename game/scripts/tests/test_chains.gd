extends "screen_test.gd"
## Laying, bending, mending and taking up belts, and reading how the work gets on, by every way
## to play.

const SIZES: Array[Vector2i] = [Vector2i(360, 640), Vector2i(640, 360), Vector2i(890, 400)]
const DRILL := Vector2i(10240, 6912)
const SHOP := Vector2i(10240, 9984)
const PAD := Vector2i(8192, 8192)
const OTHER_SHOP := Vector2i(12800, 8448)
const GROUND := Vector2i(11776, 8448)


class ChainSim:
	extends FakeSim

	func _init() -> void:
		state["buildings"] = {"kinds": [], "placed": [_building(1, "sulphur_drill", DRILL), _building(2, "powder_workshop", SHOP)]}
		state["chains"] = {
			"deposits": [{"id": 1, "goods": "sulphur", "x": DRILL.x, "y": DRILL.y, "left": 90, "held": 120, "building": 1},
					{"id": 2, "goods": "sulphur", "x": 5120, "y": 9216, "left": 300, "held": 300, "building": null}],
			"works": [{"building": 1, "makes": "sulphur", "state": "stopped", "lacks": null, "stocks": []},
					{"building": 2, "makes": "powder", "state": "stopped", "lacks": "sulphur", "stocks": []}],
			"pad": [{"goods": "powder", "count": 6, "holds": 20}], "belts": []}

	func _building(id: int, kind: String, at: Vector2i) -> Dictionary:
		return {"id": id, "kind": kind, "x": at.x, "y": at.y, "width": 2, "depth": 2, "tile_x": 0, "tile_y": 0,
				"health": 60, "max_health": 60, "ready_at_step": 0, "refund": 20}

	func change(what: Dictionary) -> void:
		state.chains = state.chains.merged(what, true)

	func lay(more := {}) -> void:
		change({"belts": [{"id": 1, "from": 1, "to": 2, "goods": "sulphur", "route": _line(1, 2, null), "tiles": 10,
				"goods_an_hour": 720, "goods_a_fall": 36, "cuts": [], "waits": false, "ready_at_step": 0, "refund": 3}.merged(more, true)]})

	func add_second_belt() -> void:
		var second: Dictionary = state.chains.belts[0].merged({"id": 2, "route": _line(1, 2, GROUND)}, true)
		change({"belts": state.chains.belts + [second]})

	func belt_ends(from: int) -> Array:
		if from != 1:
			return [null]
		return [2, 3] if state.buildings.placed.size() > 2 else [2]

	func belt_route(from: int, to: Variant, bend: Variant) -> Dictionary:
		var route := _line(from, to, bend)
		var metal := 6 if bend == null else 9
		var refused: Variant = "not_enough_metal" if state.metal < metal else null
		var moves: Variant = null
		for belt: Dictionary in state.chains.belts:
			if state.chains.get("wait_and_move", false) and belt.from == from and belt.to == to:
				if belt.has("split"):
					refused = "same_belt"
					continue
				moves = belt.id
				metal -= 6
				refused = "same_belt" if bend == null else "not_now" if state.phase == "salvage" and not belt.waits else null
		return {"route": route, "tiles": 12, "metal": metal, "refund": 0, "moves": moves, "refused": refused}

	func split_route(_belt: int, at: Vector2i, to: Variant, bend: Variant) -> Dictionary:
		var route := [_corner(at), _corner(PAD if to == null else OTHER_SHOP)]
		if bend != null:
			route.insert(1, _corner(bend))
		return {"route": route, "tiles": 5, "metal": 4, "refund": 0, "moves": null, "refused": null}

	## A second workshop, which takes sulphur too.
	func add_other_shop() -> void:
		state.buildings.placed.append(_building(3, "powder_workshop", OTHER_SHOP))
		state.chains.works.append({"building": 3, "makes": "powder", "state": "stopped", "lacks": "sulphur", "stocks": []})
		change({"split_metal": 1})

	## Answers as the simulation does, unless it refuses.
	func send(sent: Dictionary) -> Array:
		if sent.type != "lay_belt" or not refusal.is_empty():
			return super(sent)
		command = sent
		for belt: Dictionary in state.chains.belts:
			if state.chains.get("wait_and_move", false) and belt.from == sent.from and belt.to == sent.to:
				return [{"type": "belt_moved", "step": steps, "belt": belt.id, "x": 0, "y": 0, "metal": 3, "ready_at_step": steps}]
		var id: int = state.chains.belts.size() + 1
		change({"belts": state.chains.belts + [{"id": id, "from": sent.from, "to": sent.to, "goods": "sulphur" if sent.from == 1 else "powder",
				"route": _line(sent.from, sent.to, null), "tiles": 10, "goods_an_hour": 0, "goods_a_fall": 0, "cuts": [], "waits": false, "ready_at_step": 0, "refund": 3}]})
		return [{"type": "belt_laid", "step": steps, "belt": id, "from": sent.from, "to": sent.to, "goods": "sulphur",
				"x": 0, "y": 0, "metal": 6, "ready_at_step": steps}]

	func _line(from: int, to: Variant, bend: Variant) -> Array:
		var line := [_corner(DRILL if from == 1 else SHOP)]
		if bend != null:
			line.append(_corner(bend))
		line.append(_corner(PAD if to == null else SHOP))
		return line

	func _corner(at: Vector2i) -> Dictionary:
		return {"x": at.x, "y": at.y}


func test_hidden_while_the_feature_is_off() -> void:
	_new_paused_run()
	await _frames()
	_check(not _shown("Belt"), "no button without belts")
	await _press_key(KEY_J)
	_check(orders.placing == null, "and its key does nothing")


func test_dragging_by_touch() -> void:
	var sim := _new_chain_run()
	await _tap_in_build("Belt")
	await _frames()
	_check(_said() == tr("chains.choose_start") and _disabled("LayBelt"), "it says what to do: " + _said())
	_check(_feature()._rings.size() == 2, "rings show where a belt can start")
	var looking := _camera.looking_at()
	await _drag([_at(DRILL), _at(GROUND), _at(SHOP)])
	await _frames()
	_check(_camera.looking_at() == looking, "the map stays where it is")
	_check(_feature().spot.get("to") == 2 and sim.command.is_empty(), "the end is found, and nothing is laid yet")
	_check("sulphur" in _said() and "6 metal" in _text("LayBelt"), "it says what and how much: %s, %s" % [_said(), _text("LayBelt")])
	_check("6 metal" in _feature()._plan.label.text, "on the map too")
	await _drag([_camera.unproject_position(_feature()._plan.middle), _at(GROUND)])
	await _frames()
	_check(_feature().spot.bend != null and Vector2(_feature().spot.bend).distance_to(GROUND) < 60,
			"dragging its middle bends it: %s" % _feature().spot)
	_check("9 metal" in _text("LayBelt") and _camera.looking_at() == looking, "with a new price")
	await _tap(_centre("LayBelt"))
	_check(sim.command.get("type") == "lay_belt" and sim.command.from == 1 and sim.command.to == 2
			and sim.command.bend_x == _was_bent(sim), "and the button lays it: %s" % sim.command)
	await _frames()
	_check(_feature()._from == 2 and _feature()._plan == null and "powder" in _said(), "it goes on from the workshop: " + _said())
	await _tap(_at(PAD))
	await _frames()
	sim.refusal = "not_enough_metal"
	await _tap(_centre("LayBelt"))
	await _frames()
	_check(not _feature().spot.is_empty(), "a refused belt stays planned")
	sim.refusal = ""
	await _tap(_centre("LayBelt"))
	await _frames()
	_check(sim.command.from == 2 and sim.command.to == null, "the next one goes to the outpost: %s" % sim.command)
	_check(orders.placing == null and _feature()._plan == null and _feature()._rings.is_empty(), "then the chain is whole, and it ends")
	await _drag([_at(DRILL), _at(DRILL) + Vector2(80, 0)])
	_check(_camera.looking_at() != looking, "and drags move the map again")


func test_a_drag_that_ends_nowhere() -> void:
	var sim := _new_chain_run()
	await _tap_in_build("Belt")
	await _drag([_at(DRILL), _at(GROUND)])
	await _frames()
	_check(_feature().spot.is_empty() and _feature()._plan == null and _feature()._from == 1, "the start is kept")
	_check("sulphur" in _said(), "and it says how to go on: " + _said())
	var looking := _camera.looking_at()
	await _drag([_at(GROUND), _at(GROUND) + Vector2(60, 0)])
	_check(_camera.looking_at() != looking, "a drag on open ground still moves the map")
	_check(sim.command.is_empty(), "nothing is ordered")


func test_the_choice_ends_during_a_drag() -> void:
	var sim := _new_chain_run()
	await _tap_in_build("Belt")
	await _touch(0, _at(DRILL), true)
	await _move_finger(_at(DRILL), _at(GROUND))
	_check(_feature()._dragging == ChainsFeature.Drag.END, "the drag began")
	sim.state.phase = "fall"
	_show(sim)
	await _move_finger(_at(GROUND), _at(SHOP))
	await _touch(0, _at(SHOP), false)
	await _frames()
	_check(orders.placing == null and _feature()._plan == null and _disabled("Belt"), "the fall ends it at once")


func test_a_belt_goes_while_it_is_dragged() -> void:
	for switches: Dictionary in [{"wait_and_move": true}, {"split_metal": 1}, {"wait_and_move": true, "split_metal": 1}]:
		var sim := _new_chain_run()
		sim.change(switches)
		sim.lay()
		_show(sim)
		await _tap_in_build("Belt")
		var middle := _camera.unproject_position(_feature()._belts[1].middle)
		await _touch(0, middle, true)
		await _move_finger(middle, _at(GROUND))
		_check(_feature()._dragging == ChainsFeature.Drag.BELT, "the drag began")
		sim.change({"belts": []})
		_show(sim)
		await _move_finger(_at(GROUND), _at(SHOP))
		await _touch(0, _at(SHOP), false)
		await _frames()
		_check(orders.placing == null and _feature()._plan == null, "nothing is left to drag with %s" % switches)


func test_a_belt_from_the_chosen_building() -> void:
	var sim := _new_chain_run()
	_check(not _shown("BeltFromHere"), "nothing is chosen yet")
	await _tap(_at(SHOP))
	await _frames()
	_check(_shown("BeltFromHere"), "a chosen workshop offers a belt")
	await _tap(_centre("BeltFromHere"))
	await _frames()
	_check(_feature()._from == 2 and "powder" in _said() and not _shown("BeltFromHere"), "it starts there: " + _said())
	await _tap(_at(PAD))
	await _tap(_centre("LayBelt"))
	await _frames()
	_check(sim.command.get("from") == 2 and orders.placing == null, "and the button lays it: %s" % sim.command)
	sim.state.phase = "fall"
	_show(sim)
	await _tap(_at(DRILL))
	await _frames()
	_check(_shown("BeltFromHere") and _disabled("BeltFromHere"), "it is grey while no belt can be laid")
	# After a belt to a workshop that has one already, there is nothing to go on with.
	sim.state.phase = "calm"
	_show(sim)
	await _tap(_centre("BeltFromHere"))
	await _tap(_at(SHOP))
	await _tap(_centre("LayBelt"))
	await _frames()
	_check(sim.command.from == 1 and orders.placing == null, "the chain is whole")


func test_what_buildings_hold() -> void:
	var sim := _new_chain_run()
	var sulphur := {"goods": "sulphur", "count": 3, "holds": 10}
	sim.change({"works": [{"building": 1, "makes": "sulphur", "state": "working", "lacks": null, "stocks": [sulphur]},
			{"building": 2, "makes": "powder", "state": "stopped", "lacks": "sulphur",
			"stocks": [sulphur.merged({"count": 1}, true), {"goods": "powder", "count": 4, "holds": 10}]}]})
	_show(sim)
	var marks := _feature()._marks
	_check(marks[1].text == "Sulphur 3/10" and marks[2].text == "Powder 4/10", "each says what it made: %s, %s" % [marks[1].text, marks[2].text])
	_check(marks[2].gives_way and _feature().labels()[-1] in marks.values(), "and makes way for all other words")
	_check("Sulphur 1/10, Powder 4/10" in _building(sim, 2).text, "the list tells all of it: " + _building(sim, 2).text)
	# Four guns: one loaded, one switched off, and two that want the powder.
	var kind := {"kind": "gun", "width": 2, "depth": 2, "reach": 2048, "price": {"metal": 10, "rare_metal": 0}, "build_seconds": 1,
			"max_health": 60, "damage_per_size": 20, "setup_seconds": 10, "damage_per_second": 10,
			"powder": {"goods": "powder", "goods_each": 5, "damage_per_second": 20}}
	sim.state.buildings.kinds = [kind]
	for id: int in [3, 4, 5, 6]:
		sim.state.buildings.placed.append(sim._building(id, "gun", Vector2i(3000 + id * 1000, 5000)).merged(
				{"setup_steps_left": 0, "carried_by": null, "target": null, "powder": {"on": id != 4, "loaded": id == 3}}))
	for case: Array in [[4, "Needs powder"], [6, "May load"], [10, "Will load"]]:
		sim.change({"pad": [{"goods": "powder", "count": case[0], "holds": 20}]})
		_show(sim)
		_check(marks[3].text == "Loaded" and marks[4].text == "Powder off" and marks[5].text == case[1] and marks[6].text == case[1],
				"with %d powder: %s" % [case[0], marks.values().map(func(mark: MapLabel) -> String: return mark.text)])
	sim.state.buildings.placed[-1].powder["missed"] = true
	_show(sim)
	_check(marks[6].text == "Next wave" and marks[5].text == "Will load", "one that got none in this wave waits: " + marks[6].text)
	sim.change({"pad": [{"goods": "powder", "count": 4, "holds": 20}]})
	_show(sim)
	_check(marks[6].text == "Needs powder", "and needs some first: " + marks[6].text)
	sim.state.buildings.placed[-1].powder.erase("missed")
	sim.change({"pad": [{"goods": "powder", "count": 10, "holds": 20}]})
	_show(sim)
	_check("Will load" in _building(sim, 5).text, "the list says it too: " + _building(sim, 5).text)
	sim.state.buildings.placed[-1].setup_steps_left = 20
	_show(sim)
	_check(marks[6].text == "", "one that is not set up says only that")
	_check(GunWords.just_loaded(5, 5, sim.state.buildings) == "5 powder: 2× damage", "in the moment it loads")
	sim.state.buildings.placed.pop_back()
	_show(sim)
	_check(6 not in marks, "a mark goes with its building")


func test_what_a_line_brings_and_its_slowest_part() -> void:
	var sim := _new_chain_run()
	var work := func(building: int, makes: String) -> Dictionary:
		return {"building": building, "makes": makes, "state": "working", "lacks": null, "stocks": [{"goods": makes, "count": 1, "holds": 10}]}
	sim.lay({"goods_an_hour": 720})
	var inner: Dictionary = sim.state.chains.belts[0]
	sim.change({"belts": [inner, inner.merged({"id": 2, "from": 2, "to": null, "goods": "powder", "goods_an_hour": 360, "goods_a_fall": 18}, true)]})
	for case: Array in [[[1], []], [[2], []], [[], [1]], [[], [2]]]:
		sim.change({"works": [work.call(1, "sulphur"), work.call(2, "powder")]})
		for one: Dictionary in sim.state.chains.works:
			one["slowest"] = one.building in case[0]
		for one: Dictionary in sim.state.chains.belts:
			one["slowest"] = one.id in case[1]
		_show(sim)
		for id: int in [1, 2]:
			_check(("Slowest" in _feature()._marks[id].text) == (id in case[0]), "the mark on the building: " + _feature()._marks[id].text)
			_check(("Slowest" in _building(sim, id).text) == (id in case[0]), "and in the list: " + _building(sim, id).text)
			_check(("Slowest" in _feature()._belts[id].label.text) == (id in case[1]), "and on the belt: " + _feature()._belts[id].label.text)
		_check(("Slowest" in _thing(sim, "belt").text) == (1 in case[1]), "and in the list: " + _thing(sim, "belt").text)
	_check(_feature()._belts[2].label.text.begins_with("18 powder a fall") and "a fall" not in _feature()._belts[1].label.text, "one number for the whole line")
	sim.change({"belts": [inner.merged({"goods_an_hour": 0}, true), sim.state.chains.belts[1].merged({"cuts": [{"x": 9000, "y": 9000}], "goods_an_hour": 0, "goods_a_fall": 0}, true)]})
	_show(sim)
	_check(_feature()._belts[2].label.text == "Cut" and not _feature()._belts[2].label.gives_way, "a cut comes first")


func test_a_cut_line_calls_for_a_crew() -> void:
	var sim := _new_chain_run()
	sim.state.phase = "salvage"
	sim.lay({"cuts": [{"x": 10240, "y": 8448}]})
	for crew: Dictionary in sim.state.crews:
		crew.merge({"x": 10240, "y": 8448 + 500 * crew.id, "task": "gather" if crew.id == 1 else "idle"}, true)
	_show(sim)
	await _frames()
	_check("belt with sulphur is cut" in _said() and not _shown("TakeUpBelt") and _shown("Crew1"), "it says so while nothing is chosen: " + _said())
	orders.toggle_crew(3)
	await _frames()
	_check(not _shown("MendBelt"), "and not while the player does something else")
	orders.clear()
	await _frames()
	await _tap(_centre("MendBelt"))
	_check(sim.command.get("type") == "repair_belt" and sim.command.belt == 1 and sim.command.crew == 2, "one tap sends the nearest free crew: %s" % sim.command)
	sim.state.crews[1].merge({"task": "repair_belt", "target_x": 10300, "target_y": 8400}, true)
	_show(sim)
	await _frames()
	_check(not _shown("MendBelt"), "then it is quiet")
	orders.pick(_thing(sim, "belt"))
	await _frames()
	sim.command = {}
	await _tap(_centre("MendBelt"))
	_check(sim.command.is_empty() and "is on its way to mend it" in _text("Notice"), "no second crew goes: " + _text("Notice"))
	orders.clear()
	# A second cut belt, a tile beside the first.
	var first: Dictionary = sim.state.chains.belts[0]
	sim.change({"belts": [first, first.merged({"id": 2, "cuts": [{"x": 10240 + 256, "y": 8448 + 256}]}, true)]})
	_show(sim)
	await _frames()
	_check(_shown("MendBelt") and _feature()._cut_belts()[0].id == 2, "one crew mends one belt")
	# With nobody free, the question stays while the game runs on.
	for crew: Dictionary in sim.state.crews:
		crew.task = "gather"
	_show(sim)
	await _frames()
	await _tap(_centre("MendBelt"))
	for time in 3:
		sim.steps += 1
		_show(sim)
		await _frames()
	_check(sim.command.is_empty() and _shown("Crew3"), "it asks for a crew")
	orders.toggle_crew(3)
	await _frames()
	_check(sim.command.get("type") == "repair_belt" and sim.command.crew == 3 and sim.command.belt == 1, "the next one chosen goes: %s" % sim.command)
	sim.change({"belts": [first]})
	orders.clear()
	_show(sim)
	await _frames()
	await _tap(_centre("MendBelt"))
	orders.clear()
	_show(sim)
	sim.command = {}
	orders.toggle_crew(3)
	await _frames()
	_check(sim.command.is_empty(), "and not once the player has let it go")
	orders.clear()
	sim.state.crews[1].task = "idle"
	sim.state.phase = "warning"
	_show(sim)
	await _frames()
	_check(not _shown("MendBelt"), "nor does it call a crew out before a fall")


func test_two_taps_do_the_same() -> void:
	var sim := _new_chain_run()
	await _tap_in_build("Belt")
	await _tap(_at(SHOP))
	await _frames()
	_check(_feature()._from == 2 and "powder" in _said(), "one tap starts: " + _said())
	await _tap(_at(PAD))
	await _frames()
	_check(_feature().spot.has("to") and _feature().spot.to == null, "the next ends at the pad")
	await _tap(_at(PAD))
	_check(sim.command.is_empty(), "a hasty tap does nothing")
	_feature()._shown_at -= ChainsFeature.TOO_SOON
	await _tap(_at(PAD))
	_check(sim.command.get("type") == "lay_belt" and sim.command.to == null and not sim.command.has("bend_x"),
			"the same place again lays it: %s" % sim.command)


func test_dragging_by_mouse() -> void:
	_new_chain_run()
	await _press_key(KEY_J)
	_check(orders.placing == _feature(), "the key starts")
	await _mouse_button(_at(DRILL), MOUSE_BUTTON_LEFT, true)
	await _move_mouse(_at(GROUND))
	await _move_mouse(_at(SHOP))
	await _mouse_button(_at(SHOP), MOUSE_BUTTON_LEFT, false)
	await _frames()
	_check(_feature().spot.get("to") == 2, "a mouse drags one too")
	await _press_key(KEY_ESCAPE)
	_check(orders.placing == null and not _shown("BeltPanel"), "Escape stops")


func test_too_little_metal() -> void:
	var sim := _new_chain_run()
	sim.state.metal = 2
	_show(sim)
	await _tap_in_build("Belt")
	await _drag([_at(DRILL), _at(SHOP)])
	await _frames()
	_check(_said() == tr("screen.refused.not_enough_metal") and _disabled("LayBelt"), "it says why not: " + _said())
	_check(_feature()._plan.label.text == tr("chains.map.not_possible"), "on the map too")
	sim.state.metal = 40
	_show(sim)
	await _frames()
	_check(not _disabled("LayBelt"), "until there is enough")


func test_a_belt_that_is_there_moves() -> void:
	var sim := _new_chain_run()
	sim.change({"wait_and_move": true})
	sim.lay()
	_show(sim)
	await _tap_in_build("Belt")
	await _tap(_at(DRILL))
	await _tap(_at(SHOP))
	await _frames()
	_check("Drag its middle" in _said() and _disabled("LayBelt"), "the same way again is no belt: " + _said())
	await _press_key(KEY_ESCAPE)
	# One that leaves another belt can't move, so nothing is said of dragging it.
	sim.lay({"split": {"belt": 9, "x": 0, "y": 0}})
	_show(sim)
	await _tap_in_build("Belt")
	await _tap(_at(DRILL))
	await _tap(_at(SHOP))
	await _frames()
	_check(_said() == tr("chains.joined_already") and _disabled("LayBelt"), "no second belt beside a split: " + _said())
	await _press_key(KEY_ESCAPE)
	sim.lay()
	_show(sim)
	await _tap_in_build("Belt")
	var looking := _camera.looking_at()
	await _drag([_camera.unproject_position(_feature()._belts[1].middle), _at(GROUND)])
	await _frames()
	_check(_camera.looking_at() == looking and _feature().spot.get("moves") == 1, "a finger takes hold of it: %s" % _feature().spot)
	_check(_text("LayBelt").begins_with("Move belt") and "3 metal" in _text("LayBelt"), "only the rest is paid: " + _text("LayBelt"))
	await _tap(_centre("LayBelt"))
	await _frames()
	_check(sim.command.get("type") == "lay_belt" and sim.command.from == 1 and sim.command.to == 2 and sim.command.has("bend_x"),
			"the button moves it: %s" % sim.command)
	_check(orders.placing == null and "moving" in _text("Notice"), "and that is all: " + _text("Notice"))


func test_a_short_belt_can_be_taken_hold_of() -> void:
	var sim := _new_chain_run()
	sim.change({"wait_and_move": true})
	for one: Dictionary in sim.state.buildings.placed:
		if one.id == 2:
			one.y = DRILL.y + 5 * 256
	sim.lay({"route": [{"x": DRILL.x, "y": DRILL.y + 384}, {"x": DRILL.x, "y": DRILL.y + 896}], "tiles": 3})
	_show(sim)
	await _tap_in_build("Belt")
	var middle := _camera.unproject_position(_feature()._belts[1].middle)
	_check(_feature()._building_under(middle) != 0, "a building is in reach too")
	await _drag([middle, _at(GROUND)])
	await _frames()
	_check(_feature().spot.get("moves") == 1, "but the belt is nearer: %s" % _feature().spot)
	await _press_key(KEY_ESCAPE)
	await _tap_in_build("Belt")
	await _drag([_at(DRILL), _at(GROUND)])
	await _frames()
	_check(_feature()._from == 1 and _feature()._dragging == ChainsFeature.Drag.NOTHING and _feature().spot.get("moves") == null,
			"on the building, a new one starts: %s" % _feature().spot)


func test_a_belt_splits_by_a_drag_to_another_end() -> void:
	for moves: bool in [false, true]:
		var sim := _new_chain_run()
		sim.add_other_shop()
		sim.change({"wait_and_move": moves})
		sim.lay()
		_show(sim)
		await _tap_in_build("Belt")
		_check("or belt" in _said(), "it says that a belt will do: " + _said())
		var looking := _camera.looking_at()
		var middle := _camera.unproject_position(_feature()._belts[1].middle)
		await _drag([middle, _at(GROUND)])
		await _frames()
		_check(_camera.looking_at() == looking, "the map stays")
		if moves:
			_check(_feature().spot.get("moves") == 1 and _text("LayBelt").begins_with("Move belt"), "over the ground it moves")
		else:
			_check(_feature().spot.is_empty() and "where else" in _said() and _disabled("LayBelt"), "the ground is no end: " + _said())
		await _press_key(KEY_ESCAPE)
		await _tap_in_build("Belt")
		await _drag([middle, _at(GROUND), _at(OTHER_SHOP)])
		await _frames()
		_check(_feature().spot.get("to") == 3 and _feature().spot.get("leaves") == 1, "over another end it splits: %s" % _feature().spot)
		_check(_text("LayBelt").begins_with("Split belt") and "4 metal" in _text("LayBelt"), "the button says so: " + _text("LayBelt"))
		_check("Takes some sulphur to" in _said(), "and the words: " + _said())
		await _tap(_centre("LayBelt"))
		await _frames()
		var sent := sim.command
		_check(sent.get("type") == "split_belt" and sent.belt == 1 and sent.to == 3 and not sent.has("bend_x") and not sent.has("from"),
				"and orders it: %s" % sent)
		_check(Vector2(sent.get("x", 0), sent.get("y", 0)).distance_to(Ground.to_units(_feature()._belts[1].middle)) < 300, "at the finger")


func test_a_belt_splits_by_taps_and_bends() -> void:
	var sim := _new_chain_run()
	sim.add_other_shop()
	sim.lay()
	_show(sim)
	await _tap_in_build("Belt")
	await _tap(_camera.unproject_position(_feature()._belts[1].middle))
	await _frames()
	_check(_feature()._split == 1 and "where else" in _said(), "a tap on the belt starts: " + _said())
	await _tap(_at(SHOP))
	await _frames()
	_check(_feature().spot.is_empty(), "not to where it goes already")
	await _press_key(KEY_ESCAPE)
	await _tap_in_build("Belt")
	await _tap(_camera.unproject_position(_feature()._belts[1].middle))
	await _tap(_at(OTHER_SHOP))
	await _frames()
	_check(_feature().spot.get("leaves") == 1, "a tap on the end plans it: %s" % _feature().spot)
	await _drag([_camera.unproject_position(_feature()._plan.middle), _at(GROUND)])
	await _frames()
	_check(_feature().spot.get("bend") != null and _feature().spot.leaves == 1, "the new one bends")
	await _tap(_centre("LayBelt"))
	await _frames()
	_check(sim.command.get("type") == "split_belt" and sim.command.has("bend_x"), "and is laid so: %s" % sim.command)
	_feature().start_placing()
	sim.change({"belts": []})
	await _tap(_at(DRILL))
	_show(sim)
	_check(_feature()._split == 0, "a building starts a whole belt")


func test_no_split_while_that_is_off_or_in_the_salvage() -> void:
	var sim := _new_chain_run()
	sim.add_other_shop()
	sim.lay()
	sim.change({"wait_and_move": true})
	sim.state.phase = "salvage"
	_show(sim)
	await _tap_in_build("Belt")
	_check("or belt" not in _said(), "no word of it: " + _said())
	await _drag([_camera.unproject_position(_feature()._belts[1].middle), _at(OTHER_SHOP)])
	await _frames()
	_check(_feature()._split == 0 and _feature().spot.get("to") == 2, "a drag only moves: %s" % _feature().spot)
	_feature().clear()
	_check(_feature()._plan == null and _feature()._old_way == 0, "leaving the run in the middle of it is fine")


func test_a_move_that_changes_nothing_says_so() -> void:
	var sim := _new_chain_run()
	sim.lay()
	sim.change({"wait_and_move": true})
	_show(sim)
	_feature()._from = 1
	var route := {"refused": "same_belt", "moves": 1, "bend": Vector2i(1, 1)}
	_check(_feature()._why_not(route) == tr("chains.same_way"), "it doesn't ask for the drag that it got")
	route.bend = null
	_check("Drag its middle" in _feature()._why_not(route), "but it does before")


func test_the_old_way_looks_unlike_the_plan() -> void:
	var sim := _new_chain_run()
	sim.state.phase = "salvage"
	sim.change({"wait_and_move": true})
	sim.lay({"waits": true, "ready_at_step": 900})
	_show(sim)
	await _tap_in_build("Belt")
	var belt: BeltShape = _feature()._belts[1]
	var color := func() -> Color: return belt._strip.multimesh.mesh.material.albedo_color
	_check(color.call() == Palette.LAMP, "one that waits looks like a plan")
	await _drag([_camera.unproject_position(belt.middle), _at(GROUND)])
	await _frames()
	_check(color.call() == Palette.ASH_DARK and belt.label.text.is_empty(), "but not beside the plan")
	_show(sim)
	_check(belt.label.text.is_empty(), "also later")
	await _press_key(KEY_ESCAPE)
	await _frames()
	_check(color.call() == Palette.LAMP and belt.label.text == tr("chains.map.waits"), "and it does again after that")


func test_belts_in_the_salvage() -> void:
	var sim := _new_chain_run()
	sim.state.phase = "salvage"
	sim.lay()
	_show(sim)
	_check(_disabled("Belt"), "belts don't wait while that is off")
	sim.change({"wait_and_move": true})
	_show(sim)
	await _tap_in_build("Belt")
	await _drag([_camera.unproject_position(_feature()._belts[1].middle), _at(GROUND)])
	await _frames()
	_check(_said() == tr("chains.moves_in_calm") and _disabled("LayBelt"), "one that runs stays until the calm: " + _said())
	await _press_key(KEY_ESCAPE)
	await _tap_in_build("Belt")
	await _tap(_at(SHOP))
	await _tap(_at(PAD))
	await _tap(_centre("LayBelt"))
	await _frames()
	_check(sim.command.get("from") == 2 and "when the calm begins" in _text("Notice"), "a new one waits, and it says so: " + _text("Notice"))
	sim.lay({"waits": true, "ready_at_step": 900, "goods_an_hour": 0, "goods_a_fall": 0})
	_show(sim)
	orders.pick(_thing(sim, "belt"))
	await _frames()
	_check("when the calm begins" in _said() and _feature()._belts[1].label.text == tr("chains.map.waits"), "so does the chosen one: " + _said())
	_check(not _feature()._belts[1]._goods.visible, "nothing runs on it")
	orders.clear()
	sim.state.fall = sim.state.last_fall
	_show(sim)
	_check(_disabled("Belt"), "after the last fall there is no calm to wait for")


func test_mending_and_taking_up() -> void:
	var sim := _new_chain_run()
	sim.lay()
	_show(sim)
	orders.pick(_thing(sim, "belt"))
	await _frames()
	_check("Carries 12 a minute" in _said() and _disabled("MendBelt"), "a chosen belt says how it is: " + _said())
	sim.lay({"cuts": [{"x": 10240, "y": 8448}]})
	_show(sim)
	await _frames()
	_check("Cut in 1 place" in _said() and _feature()._belts[1].label.text == tr("chains.map.cut"), "and where it is cut")
	_check(_feature()._belts[1]._crosses.get_child_count() == 2, "a cross marks the cut")
	for crew: Dictionary in sim.state.crews:
		crew.task = "gather"
	_show(sim)
	await _tap(_centre("MendBelt"))
	_check(sim.command.get("type") != "repair_belt", "no crew leaves its work by itself")
	orders.toggle_crew(2)
	await _frames()
	_check(sim.command.get("type") == "repair_belt" and sim.command.crew == 2 and sim.command.belt == 1, "the next crew mends it")
	orders.clear()
	orders.toggle_crew(1)
	orders.pick(_thing(sim, "belt"))
	_check(sim.command.crew == 1, "a chosen crew can be sent straight there")
	orders.clear()
	orders.pick(_thing(sim, "belt"))
	await _frames()
	await _press_key(KEY_DELETE)
	_check("+3 metal" in _text("TakeUpBelt") and sim.command.type != "remove_belt", "taking it up asks first")
	_feature()._asked_at -= ChainsFeature.TOO_SOON
	await _tap(_centre("TakeUpBelt"))
	_check(sim.command.type == "remove_belt" and sim.command.belt == 1, "then does it")
	_sim.event_received.emit({"type": "belt_removed", "step": 1, "belt": 1, "x": 1, "y": 1, "metal": 3})
	_check("3 metal" in _text("Notice"), "and says what came back: " + _text("Notice"))


## Only with that rule, and where the building has another belt. Mending comes before it.
func test_one_belt_comes_first() -> void:
	var sim := _new_chain_run()
	sim.lay()
	sim.add_second_belt()
	_show(sim)
	orders.pick(_thing(sim, "belt"))
	await _frames()
	_check(not _shown("FirstBelt") and _shown("MendBelt"), "nothing new without the rule")
	sim.change({"split_metal": 1})
	_show(sim)
	await _frames()
	_check(_text("FirstBelt") == "Fill first" and not _shown("MendBelt"), "a whole belt can come first: " + _text("FirstBelt"))
	_check("F5" in _control("FirstBelt").tooltip_text, "its hint has the key: " + _control("FirstBelt").tooltip_text)
	var beside := _control("FirstBelt").size.x
	await _tap(_centre("FirstBelt"))
	_check(sim.command.get("type") == "set_belt_first" and sim.command.belt == 1 and sim.command.on, "it gives the order: %s" % sim.command)
	_sim.event_received.emit({"type": "belt_first_set", "step": 1, "belt": 1, "on": true})
	_check("sulphur goes to the Powder workshop first" in _text("Notice"), "and a message says what changed: " + _text("Notice"))
	sim.state.chains.belts[0]["first"] = true
	_show(sim)
	orders.clear()
	orders.pick(_thing(sim, "belt"))
	await _frames()
	_check(_text("FirstBelt") == "Share evenly" and "Comes first." in _said(), "the panel shows it: %s, %s" % [_text("FirstBelt"), _said()])
	_check(_control("FirstBelt").size.x == beside, "as wide as before: %s, %s" % [_control("FirstBelt").size.x, beside])
	await _tap(_centre("FirstBelt"))
	_check(sim.command.type == "set_belt_first" and not sim.command.on, "and the button takes it back: %s" % sim.command)
	sim.state.chains.belts[0].cuts = [{"x": 10240, "y": 8448}]
	_show(sim)
	orders.clear()
	orders.pick(_thing(sim, "belt"))
	await _frames()
	_check(_shown("MendBelt") and not _shown("FirstBelt"), "a cut belt has to be mended")
	sim.state.chains.belts[0].cuts = []
	_show(sim)
	await _frames()
	var place := _centre("FirstBelt")
	sim.state.chains.belts[0].cuts = [{"x": 10240, "y": 8448}]
	_show(sim)
	await _frames()
	sim.command = {}
	await _tap(place)
	_check(_control("MendBelt").size.x == beside, "and Mend is as wide as what it replaces")
	_check(sim.command.is_empty(), "a tap as the cut comes sends nobody: %s" % sim.command)
	_feature()._panel._mend_came_at -= ChainsFeature.TOO_SOON
	await _tap(_centre("MendBelt"))
	_check(sim.command.get("type") == "repair_belt", "a later one does: %s" % sim.command)
	sim.lay()
	_show(sim)
	await _frames()
	_check(not _shown("FirstBelt"), "the only belt of a building has nobody to come before")
	sim.add_second_belt()
	sim.state.chains.belts[1].from = 2
	_show(sim)
	await _frames()
	_check(not _shown("FirstBelt"), "and a belt from another building does not count")


func test_what_it_says_of_the_first_belt() -> void:
	var sim := _new_chain_run()
	sim.lay()
	sim.add_second_belt()
	_show(sim)
	var event := {"type": "belt_first_set", "step": 1, "belt": 1, "on": true}
	sim.state.chains.belts[0].to = null
	_sim.event_received.emit(event)
	_check("sulphur goes to the outpost first" in _text("Notice"), "the outpost: " + _text("Notice"))
	sim.state.chains.belts[0].ready_at_step = 100
	_sim.event_received.emit(event)
	_check("first once it is ready" in _text("Notice"), "one that is still being laid: " + _text("Notice"))
	_sim.event_received.emit(event.merged({"on": false}, true))
	_check("get the sulphur from there share it evenly again" in _text("Notice"), "sharing: " + _text("Notice"))


func test_the_first_belt_by_key() -> void:
	var sim := _new_chain_run()
	sim.lay()
	_show(sim)
	orders.pick(_thing(sim, "belt"))
	await _press_key(KEY_F5)
	_check(sim.command.is_empty(), "the key does nothing without the rule")
	sim.change({"split_metal": 1})
	_show(sim)
	await _press_key(KEY_F5)
	_check(sim.command.is_empty() and "only belt from there" in _text("Notice"), "or for a single belt: " + _text("Notice"))
	sim.add_second_belt()
	_show(sim)
	await _press_key(KEY_F5)
	_check(sim.command.get("type") == "set_belt_first" and sim.command.belt == 1 and sim.command.on, "it gives the order: %s" % sim.command)
	sim.command = {}
	sim.state.chains.belts[0].cuts = [{"x": 10240, "y": 8448}]
	_show(sim)
	await _press_key(KEY_F5)
	_check(sim.command.is_empty() and "is cut" in _text("Notice"), "not for a belt with a cut: " + _text("Notice"))
	_check(KeyBindings.is_used(&"belt_first") == JSON.parse_string(FileAccess.get_file_as_string("res://data/splits.json")).get("on", true),
			"the settings list it only with the rule")
	orders.clear()
	sim.command = {}
	await _press_key(KEY_F5)
	_check(sim.command.is_empty(), "but not while no belt is chosen")


func test_removing_a_building_counts_its_belts() -> void:
	var sim := _new_chain_run()
	sim.lay()
	_show(sim)
	orders.pick(_building(sim, 2))
	await _frames()
	await _tap(_centre("RemoveBuilding"))
	_check("+23 metal" in _text("RemoveBuilding"), "the belts are in it: " + _text("RemoveBuilding"))


func test_what_the_list_and_map_say() -> void:
	var sim := _new_chain_run()
	sim.lay()
	_show(sim)
	await _frames()
	var texts := "\n".join(screen.get_node("Features").things().map(func(thing: Dictionary) -> String: return thing.text))
	for part: String in ["Stopped until sulphur arrives.", "its sulphur has nowhere to go", "300 of 300 left",
			"from Sulphur drill to Powder workshop"]:
		_check(part in texts, "the list says '%s': %s" % [part, texts])
	_check("6 of 20 powder" in _feature().words_at("pad", PAD), "and what the pad keeps")
	_check(_feature()._troubles[1].text == "Full" and _feature()._troubles[2].text == "Needs sulphur", "the map says what is wrong")
	_check("300" in _feature()._deposits[2].label.text and not _feature()._deposits[1].label.visible, "and what lies in the ground")
	orders.pick(_thing(sim, "deposit"))
	_check("300 of 300" in _text("Notice"), "a touched deposit says so too")


func test_by_the_list() -> void:
	var sim := _new_chain_run()
	await _press_key(KEY_J)
	orders.pick(_building(sim, 1))
	orders.pick(_building(sim, 2))
	_check("9 metal" in _feature().words_at("place", GROUND), "the list says what a bend costs")
	orders.pick({"kind": "place", "id": 0, "x": GROUND.x, "y": GROUND.y})
	_check(_feature().spot.bend == GROUND, "any other place bends it")
	_feature()._shown_at -= ChainsFeature.TOO_SOON
	orders.pick({"kind": "place", "id": 0, "x": GROUND.x, "y": GROUND.y})
	_check(sim.command.get("type") == "lay_belt" and sim.command.bend_x == GROUND.x, "and the same place again lays it")


func test_the_report() -> void:
	_new_chain_run()
	_sim.event_received.emit({"type": "belt_cut", "step": 1, "belt": 1, "zone": 1, "x": 1, "y": 1, "size": 2})
	_check(_feature().report(false) == "Slag cut 1 belt.", "the report has it")
	_check(_feature().losses() == 1, "as a loss")
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": 2, "ends_at_step": 9})
	_check(_feature().report(false).is_empty(), "the next fall starts afresh")


## Two belts that split share a stretch, which only the simulation can count.
func test_what_the_belts_of_a_building_give_back() -> void:
	var sim := ChainSim.new()
	sim.lay()
	_check(ChainWords.refund(1, sim.state) == 3, "what its belt gives back")
	sim.change({"belt_refunds": [{"building": 1, "metal": 5}]})
	_check(ChainWords.refund(1, sim.state) == 5 and ChainWords.refund(9, sim.state) == 0, "or what the simulation says")


func test_everything_has_words() -> void:
	for key: String in ["no_deposit", "no_such_belt", "wrong_goods", "no_route", "not_now", "belt_is_cut", "belt_splits", "same_belt", "no_way_there", "not_seen"]:
		_check(tr("screen.refused." + key) != "screen.refused." + key, key + " has words")
	for key: String in ["screen.crew.task.repair_belt", "screen.crew.finished.belt_removed", "accessibility.crew.repair_belt"]:
		_check(tr(key) != key, key + " has words")


## On phones, with a camera at an edge and round corners, everything can be read and pressed.
func test_fits_phones() -> void:
	var sim := _new_chain_run()
	sim.state["beacon"] = {"metal_cost": 40, "reach": 1500, "hold": 5, "standing": null}
	var kind := {"width": 2, "depth": 2, "price": {"metal": 40, "rare_metal": 0}, "build_seconds": 5,
			"max_health": 60, "damage_per_size": 20}
	sim.state.buildings.kinds = [kind.merged({"kind": "powder_workshop", "makes": "powder"}),
			kind.merged({"kind": "ground_gun", "reach": 2048, "damage_per_second": 10,
			"powder": {"goods": "powder", "goods_each": 5, "damage_per_second": 20}})]
	sim.state["charges"] = {"goods": "powder", "goods_each": 5, "gather_times": 4, "least_rare_metal": 10, "crews": []}
	sim.lay({"cuts": [{"x": 10240, "y": 8448}, {"x": 10240, "y": 8704}]})
	_show(sim)
	var area: SafeArea = hud.get_node("SafeArea")
	var was_clear := area.clear_part
	area.on_phone = true
	for factor: float in [1.0, 1.25, 1.5, 2.0]:
		TextSize.apply(tree, factor)
		for size in SIZES:
			var strip := Vector2i(0, 40) if size.y > size.x else Vector2i(40, 0)
			area.clear_part = func() -> Rect2i: return Rect2i(strip, size - strip)
			tree.root.size = size
			area._fit_screen()
			for state: String in ["start", "plan", "belt", "first", "workshop", "cut"]:
				orders.clear()
				if state == "first":
					# Without a cut, next to another belt.
					sim.lay()
					sim.add_second_belt()
					sim.state.chains.belts[0]["first"] = true
					sim.change({"split_metal": 1})
				else:
					sim.state.chains.erase("split_metal")
					sim.lay({"cuts": [{"x": 10240, "y": 8448}, {"x": 10240, "y": 8704}]})
				_show(sim)
				await _frames()
				var parts: Array[String] = ["Build", "Cancel"]
				sim.state.phase = "salvage" if state == "cut" else "calm"
				if state == "cut":
					parts = ["Build", "MendBelt", "Crew1"]
				_show(sim)
				if state in ["start", "plan"]:
					parts.append("LayBelt")
					(_control("Belt") as Button).pressed.emit()
				if state == "plan":
					orders.pick(_building(sim, 1))
					orders.pick(_building(sim, 2))
				elif state == "belt":
					parts.append_array(["MendBelt", "TakeUpBelt"])
					orders.pick(_thing(sim, "belt"))
				elif state == "first":
					parts.append_array(["FirstBelt", "TakeUpBelt"])
					orders.pick(_thing(sim, "belt"))
				elif state == "workshop":
					parts.append_array(["RepairBuilding", "RemoveBuilding", "BeltFromHere"])
					orders.pick(_building(sim, 2))
				await _frames(14)
				await _check_fit("BuildPanel" if state == "workshop" else "BeltPanel", parts,
						"%s at %s, %d%% text" % [state, size, factor * 100], factor == 1.0)
				if state == "workshop":
					var words := (_control("BuildPanel").get_node("WordsPanel").get_child(0) as Label).text
					_check(("Powder makes guns" in words) == (factor == 1.0),
							"what powder is for shows only where it pushes no button away: %s at %d%%" % [words, factor * 100])
	TextSize.apply(tree, 1.0)
	area.on_phone = false
	area.clear_part = was_clear
	area._fit_screen()
	tree.root.size = Vector2i(1280, 720)


func _check_fit(called: String, parts: Array[String], when: String, whole: bool) -> void:
	var panel := _control(called)
	var scroll := _control("OrderScroll") as ScrollContainer
	var safe := (hud.get_node("SafeArea/Rows") as Control).get_global_rect().grow(1)
	_check(panel.is_visible_in_tree(), "there is a panel: " + when)
	if whole:
		var over := _too_high()
		_check(over <= 0, "nothing scrolls: %s, %s" % [when, over])
	for part: Control in [panel.get_node("WordsPanel")] + parts.map(_control):
		_scroll_to(part)
		await tree.process_frame
		var rect := part.get_global_rect()
		_check(rect.size.x >= 48 and rect.size.y >= 48 or part is not Button, "%s is finger sized: %s" % [part.name, when])
		_check(rect.position.x >= safe.position.x and rect.end.x <= safe.end.x, "%s is not cut off: %s" % [part.name, when])
		if rect.size.y <= scroll.size.y:
			_check(safe.encloses(rect) and _row_of(part).get_global_rect().grow(1).encloses(rect), "%s can be reached: %s" % [part.name, when])


func _new_chain_run() -> ChainSim:
	_sim.make_sim = func() -> Object: return ChainSim.new()
	_sim.start(1)
	_sim.set_paused(false)
	_sim.set_paused(true)
	hud.notice.hide()
	_camera.go_to(Ground.to_world(PAD.x, PAD.y))
	return _sim._sim


func _show(sim: ChainSim) -> void:
	_sim.advanced.emit(sim.steps)


func _feature() -> ChainsFeature:
	for feature in screen.get_node("Features").get_children():
		if feature is ChainsFeature:
			return feature
	return null


func _was_bent(sim: ChainSim) -> int:
	return sim.command.get("bend_x", -1) if absi(sim.command.get("bend_x", 0) - GROUND.x) < 60 else -2


func _thing(sim: ChainSim, kind: String) -> Dictionary:
	for thing in _feature().things(sim.snapshot()):
		if thing.kind == kind:
			return thing.merged({"feature": _feature()})
	return {}


func _building(_of: ChainSim, id: int) -> Dictionary:
	for thing: Dictionary in screen.get_node("Features").things():
		if thing.kind == "building" and thing.id == id:
			return thing
	return {}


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
	return (_control("BeltPanel").get_node("WordsPanel/PlacingWords") as Label).text


func _shown(part: String) -> bool:
	return _control(part) != null and _control(part).is_visible_in_tree()


func _disabled(part: String) -> bool:
	return (_control(part) as Button).disabled


func _frames(count := 3) -> void:
	for frame in count:
		await tree.process_frame
