extends "screen_test.gd"
## Those who died, the goodbye of their crew, and placing and building a memorial.

const SIZES: Array[Vector2i] = [Vector2i(360, 640), Vector2i(640, 360)]


class LossSim:
	extends FakeSim

	func _init() -> void:
		state["memorials"] = []
		state.metal = 200

	## Somebody died in fall 2.
	func lose(place: Variant = null, built := 0) -> void:
		# A new list, because the real simulation never changes a snapshot it has given.
		state.memorials = [{"id": 1, "fall": 2, "people": [{"given_name": 15, "family_name": 17}], "metal_cost": 40, "tiles": 2,
				"place": place, "built_percent": built, "built": built == 100}]

	func memorial_spot(x: int, y: int) -> Dictionary:
		var tile := Vector2i(x / 256, y / 256)
		return {"x": tile.x * 256, "y": tile.y * 256, "tile_x": tile.x - 1, "tile_y": tile.y - 1, "width": 2, "depth": 2,
				"refused": "tile_taken" if x < 4000 else null}

	func send(sent: Dictionary) -> Array:
		command = sent
		match sent.type:
			"place_memorial":
				lose({"x": sent.x, "y": sent.y, "tile_x": 1, "tile_y": 1})
				return [{"type": "memorial_placed", "step": steps, "memorial": 1, "x": sent.x, "y": sent.y, "metal": 40}]
			"build_memorial":
				return []
		return super(sent)


func test_hidden_while_the_feature_is_off() -> void:
	_new_paused_run()
	orders.toggle_crew(1)
	for button: String in ["Memorial", "BuildMemorial", "MemorialPanel"]:
		_check(not _control(button).visible, "no %s without loss" % button)


func test_a_death_is_told() -> void:
	var sim := _loss_run()
	_event({"type": "phase_started", "phase": "warning", "fall": 2, "ends_at_step": 999})
	_event({"type": "person_died", "person": 7, "crew": 2, "given_name": 15, "family_name": 17, "zone": 1, "x": 7000, "y": 9500,
			"size": 1, "cover": "none", "shield": null})
	var name := PeopleText.full_name({"given_name": 15, "family_name": 17})
	_check(name + " has died" in _notice() and "Ember" in _notice(), "with the whole name: " + _notice())
	_event({"type": "phase_started", "phase": "salvage", "fall": 2, "ends_at_step": 999})
	_check("1 loss" in _text("ReportTitle") and name + " of Ember died." in _text("ReportText"), "the report says it: " + _text("ReportText"))
	_event({"type": "phase_started", "phase": "warning", "fall": 3, "ends_at_step": 999})
	_event({"type": "crew_grieves", "crew": 2, "person": 7, "reason": "shelters", "x": 8192, "y": 8192})
	await tree.process_frame
	_check("Ember says goodbye to " + name in _notice(), "and the next warning why the crew goes: " + _notice())
	_event({"type": "crew_grieves", "crew": 2, "person": 99, "reason": "shelters", "x": 8192, "y": 8192})
	await tree.process_frame
	_check("goodbye to a friend" in _notice(), "also in a run from a save: " + _notice())
	sim.lose()
	sim.state["people"] = [{"id": 10, "crew": 2, "given_name": 3, "family_name": 4, "job": 1, "reason": 1, "habit": 1, "hurt_worst": false,
			"moments": [{"type": "joined", "crew": 2, "fall": 4}, {"type": "carried", "crew": 1, "fall": 4},
			{"type": "lost_someone", "given_name": 15, "family_name": 17, "fall": 4}]}]
	_show(sim)
	_event({"type": "person_joined", "person": 10, "crew": 2, "x": 8192, "y": 8192})
	await tree.process_frame
	_check("has joined Ember" in _notice(), "somebody new is named: " + _notice())
	var story := PeopleText.story(sim.state.people[0], {1: "Flint", 2: "Ember"})
	_check("Joined Ember in fall 4" in story and "Carried home by Flint" in story and "Lost " + name in story, "people remember: " + story)
	_event({"type": "run_ended", "outcome": "survived", "fall": 4, "rare_metal": 5, "rare_metal_gathered": 5})
	_check("In memory of " + name in _text("ReportText"), "and so does the end of the run: " + _text("ReportText"))


func test_place_and_build() -> void:
	var sim := _loss_run()
	_check(not _control("Memorial").visible, "nothing to place while nobody died")
	sim.lose()
	_show(sim)
	_check(_control("Memorial").visible and "40" in _text("Memorial"), "the offer has its price: " + _text("Memorial"))
	await _press_key(KEY_BRACKETLEFT)
	_check(_control("MemorialPanel").visible and "stays there for good" in _panel_words(), "its key asks for a place: " + _panel_words())
	_tap_ground(3000, 9000)
	_check((_control("PlaceMemorial") as Button).disabled, "not where something stands")
	_tap_ground(6000, 9000)
	_check(not (_control("PlaceMemorial") as Button).disabled and sim.command.get("type") != "place_memorial", "one tap only shows it")
	(_control("PlaceMemorial") as Button).pressed.emit()
	_check(sim.command.type == "place_memorial" and sim.command.memorial == 1, "the button places it: %s" % sim.command)
	_check("send a crew" in _notice(), "then it asks for a crew: " + _notice())
	await tree.process_frame
	_check(not _control("Memorial").visible and _feature()._shapes.size() == 1, "it is on the map")
	_check(not _feature()._shapes[1]._stone.visible, "without its stone")
	orders.toggle_crew(1)
	_check(_control("BuildMemorial").visible, "a crew can build it")
	(_control("BuildMemorial") as Button).pressed.emit()
	_check(_was_sent(sim, {"type": "build_memorial", "crew": 1, "memorial": 1}), "by the button: %s" % sim.command)
	sim.command = {}
	orders.toggle_crew(1)
	_tap_ground(sim.state.memorials[0].place.x, sim.state.memorials[0].place.y)
	_check(_was_sent(sim, {"type": "build_memorial", "crew": 1, "memorial": 1}), "or a tap: %s" % sim.command)
	sim.lose(sim.state.memorials[0].place, 100)
	_show(sim)
	_check((_control("BuildMemorial") as Button).disabled and _feature()._shapes[1]._stone.visible, "once it stands, nobody builds it")
	_event({"type": "memorial_built", "memorial": 1, "crew": 1, "x": 6000, "y": 9000})
	await tree.process_frame
	_check("stands" in _notice(), "and that is said: " + _notice())
	hud.targets.open()
	await tree.process_frame
	_check(hud.targets.find_children("*", "Button", true, false).any(func(row: Button) -> bool: return "Memorial for" in row.text),
			"the list of the map has it")
	hud.targets.close()


func test_words_for_every_reason() -> void:
	for key: String in ["screen.refused.no_such_memorial", "screen.refused.already_placed", "screen.refused.not_placed",
			"screen.refused.already_built", "screen.crew.finished.built", "screen.crew.task.build_memorial",
			"accessibility.crew.build_memorial"]:
		_check(tr(key) != key, key + " has words")


func test_fits_on_phones() -> void:
	var sim := _loss_run()
	sim.lose()
	for factor: float in [1.0, 2.0]:
		TextSize.apply(tree, factor)
		for size in SIZES:
			tree.root.size = size
			_show(sim)
			orders.clear()
			_feature().start_placing()
			_feature()._show_panel()
			for frame in 4:
				await tree.process_frame
			var rect := _control("PlaceMemorial").get_global_rect()
			_check(rect.size.x >= 48 and rect.size.y >= 48 and rect.position.x >= 0
					and rect.end.x <= tree.root.get_visible_rect().size.x, "the button at %s, %s" % [size, factor])
	TextSize.apply(tree, 1.0)


func _loss_run() -> LossSim:
	_sim.make_sim = func() -> Object: return LossSim.new()
	_sim.start(1)
	_sim.set_paused(false)
	_sim.set_paused(true)
	return _sim._sim


func _show(sim: FakeSim) -> void:
	sim.steps += 1
	_sim.advanced.emit(sim.steps)


func _event(event: Dictionary) -> void:
	_sim.event_received.emit(event.merged({"step": 1}))


func _feature() -> LossFeature:
	return screen.find_children("*", "LossFeature", true, false)[0]


func _tap_ground(x: int, y: int) -> void:
	orders.tap(Ground.to_world(x, y), _camera.unproject_position)


func _panel_words() -> String:
	return (_control("MemorialPanel").find_child("PlacingWords", true, false) as Label).text


func _was_sent(sim: FakeSim, order: Dictionary) -> bool:
	return sim.command.merged(order, true) == sim.command


func _notice() -> String:
	return hud.notice.find_children("*", "Label", true, false).reduce(
			func(all: String, label: Label) -> String: return all + label.text, "")
