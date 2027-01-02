extends "screen_test.gd"
## Levels of the outpost, and the specialists that come with them.

class LevelSim:
	extends FakeSim

	func _init() -> void:
		state["levels"] = {"level": 1, "top_level": 3, "next": {"metal_cost": 90, "rare_metal_cost": 0}, "specialists": [
				{"specialist": "gatherer", "gather_percent": 200, "build_percent": 50},
				{"specialist": "builder", "gather_percent": 50, "build_percent": 200}]}
		state.phase = "calm"
		state.metal = 200
		state.rare_metal = 50

	func send(order: Dictionary) -> Array:
		if order.type != "buy_level":
			return super(order)
		command = order
		add(order.specialist)
		state.levels = state.levels.merged({"level": 2, "next": {"metal_cost": 90, "rare_metal_cost": 30}}, true)
		return [{"type": "level_bought", "step": steps, "level": 2, "crew": 4, "name": "Slate", "specialist": order.specialist,
				"x": 8192, "y": 8192, "metal": 90, "rare_metal": 0}]

	func add(job: String) -> void:
		state.crews = state.crews + [_crew(1, 8192).merged({"id": state.crews.size() + 1, "name": "Slate", "specialist": job, "y": 9500}, true)]


func _level_run() -> LevelSim:
	var sim := LevelSim.new()
	_sim.make_sim = func() -> Object: return sim
	_sim.start(1)
	# Begun, so that an order does not end the pause.
	_sim.set_paused(false)
	_sim.set_paused(true)
	hud.notice.hide()
	return sim


func _frames(count := 4) -> void:
	for frame in count:
		await tree.process_frame


func _panel() -> LevelPanel:
	return _control("LevelPanel") as LevelPanel


func _feature() -> LevelsFeature:
	return screen.find_children("*", "LevelsFeature", true, false)[0]


func _words() -> String:
	return (_panel().find_child("PlacingWords") as Label).text


func test_nothing_shows_without_them() -> void:
	_new_paused_run()
	await _frames()
	_check(not _control("LevelUp").visible and not _panel().visible, "a run without levels shows nothing of them")


func test_a_tap_on_the_outpost_buys_a_level() -> void:
	var sim := _level_run()
	await _frames()
	await _tap(_on_screen(8192, 8192))
	await _frames()
	_check(_panel().is_visible_in_tree(), "a tap on the outpost opens it")
	_check("Level 2 brings one more crew" in _words(), "it says what comes: " + _words())
	_check("90 metal" in _text("BuyLevel") and (_control("BuyLevel") as Button).disabled, "the price shows, but first comes the pick")
	await _tap(_centre("BuyLevel"))
	_check(_text("Notice") == tr("levels.pick_first") and sim.command.is_empty(), "the grey button says so: " + _text("Notice"))
	await _tap(_centre("PickBuilder"))
	await _frames()
	_check("build and repair twice as fast" in _words() and "gather half as fast" in _words(), "a kind says what it is good at: " + _words())
	_check((_control("PickBuilder") as Button).button_pressed and not (_control("PickGatherer") as Button).button_pressed, "only one is picked")
	await _tap(_centre("BuyLevel"))
	_check(sim.command.is_empty(), "a hasty press pays nothing")
	_feature()._picked_at -= LevelsFeature.TOO_SOON
	await _tap(_centre("BuyLevel"))
	_check(sim.command.get("type") == "buy_level" and sim.command.specialist == "builder", "the button orders it: %s" % sim.command)
	await _frames()
	_check("Slate is here to build" in _text("Notice") and not _panel().visible, "a message tells of the crew: " + _text("Notice"))


func test_the_job_shows() -> void:
	var sim := _level_run()
	for job: String in LevelsFeature.JOBS:
		sim.add(job)
	_sim.advanced.emit(sim.steps)
	await _frames()
	for crew in 5:
		var mark := _control("Crew%d" % (crew + 1)).get_node("Job") as TextureRect
		_check(mark.visible == (crew > 2), "crew %d has a mark only if it is a specialist" % (crew + 1))
		if crew > 2:
			_check(view._crews[crew + 1].number.job == LevelsFeature.JOBS[crew - 3], "its badge has it too")
			_check(_control("Crew%d" % (crew + 1)).get_global_rect().encloses(mark.get_global_rect()), "the mark is inside its button")
	_check("gathers fast" in _features_words(4), "the list of the map says it in words: " + _features_words(4))


func _features_words(crew: int) -> String:
	return _feature().words_for_crew(crew)


func test_keys_and_the_end_of_the_calm() -> void:
	var sim := _level_run()
	await _frames()
	await _press_key(KEY_F2)
	await _frames()
	_check(_panel().visible, "a key opens it")
	await _press_key(KEY_F2)
	_check((_control("PickGatherer") as Button).button_pressed, "again, it picks")
	await _press_key(KEY_F2)
	_check((_control("PickBuilder") as Button).button_pressed, "and goes on to the other")
	sim.state.phase = "warning"
	_sim.advanced.emit(sim.steps)
	await _frames()
	_check(not _panel().visible and (_control("LevelUp") as Button).disabled, "it closes as the calm ends")
	await _press_key(KEY_F2)
	_check(_text("Notice") == tr("screen.refused.not_calm"), "and says why: " + _text("Notice"))
	sim.state.phase = "calm"
	sim.state.levels = sim.state.levels.merged({"next": null}, true)
	_sim.advanced.emit(sim.steps)
	await _tap(_on_screen(8192, 8192))
	_check(not _panel().visible and not _control("LevelUp").visible, "at the top there is nothing to open")


func test_it_fits() -> void:
	var sim := _level_run()
	sim.add("gatherer")
	sim.add("builder")
	for spec: Array in [[Vector2i(360, 640), 1.0], [Vector2i(640, 360), 1.0], [Vector2i(360, 640), 2.0], [Vector2i(640, 360), 2.0], [Vector2i(1280, 720), 1.0]]:
		tree.root.size = spec[0]
		TextSize.apply(tree, spec[1])
		_sim.advanced.emit(sim.steps)
		_feature().open_at_outpost()
		await _frames(12)
		for part: String in ["PickGatherer", "PickBuilder", "BuyLevel"]:
			var rect := _control(part).get_global_rect()
			_check(rect.position.x >= 0.0 and rect.end.x <= spec[0].x and rect.size.y >= 48.0, "%s fits across %s: %s" % [part, spec, rect])
		orders.clear()
	TextSize.apply(tree, 1.0)
