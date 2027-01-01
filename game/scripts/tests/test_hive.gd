extends "screen_test.gd"
## The player finds the hive, sends crews against it, and reads what it has learned.


func test_nothing_shows_without_it() -> void:
	_new_paused_run()
	await _frames()
	_check(not _control("HivePanel").visible, "a run without the hive has no panel for it")
	_check(_feature().standing().is_empty(), "and nothing stands on the map")


func test_nests_say_what_they_are() -> void:
	var sim := _hive_run()
	var first: HivePart = _feature()._nests[2]
	_check(first.label.text == "First Nest", "the First Nest has its name: " + first.label.text)
	_check(_feature()._nests[1].label.text.is_empty(), "a whole nest needs no words")
	sim.state.hive.nests[0].health = 270
	_show(sim)
	_check(_feature()._nests[1].label.text == "270/450", "a hurt one shows what it has left")
	_check(_words("nest", 1) == "Nest of the hive. Health 270 of 450. Whoever breaks it, 40 metal stays on the ground.", "the list says so too: " + _words("nest", 1))
	sim.state.hive.nests[0].health = 0
	_show(sim)
	_check(_feature()._nests[1].look == "nest_broken", "a broken one looks broken")
	_check("broken" in _words("nest", 1), "and is called that")
	_check("80 metal and 10 rare metal stay" in _words("nest", 2), "the First Nest leaves both: " + _words("nest", 2))
	var pile: Dictionary = sim.state.piles[0].duplicate()
	pile.merge({"id": 90, "x": 5000, "y": 8000, "size": 0, "metal": 40, "rare_metal": 0}, true)
	sim.state.piles.append(pile)
	_show(sim)
	_check(_words("nest", 1).is_empty(), "a tap there is for its metal while that lies in it")


func test_a_nest_heals() -> void:
	var sim := _hive_run()
	sim.state.hive.nests[0].health = 270
	_show(sim)
	_event({"type": "nest_healed", "nest": 1, "x": 5000, "y": 8000, "health": 290})
	sim.state.hive.nests[0].health = 290
	_show(sim)
	_check(_feature()._nests[1].label.text == "290/450 +20", "its number says so: " + _feature()._nests[1].label.text)
	sim.steps += HiveFeature.HEALED_SECONDS * sim.steps_per_second()
	_show(sim)
	_check(_feature()._nests[1].label.text == "290/450", "for a while")


## Guns shoot at enemies where there are waves and at nests where there is a hive, and a region can
## have either or both. Whoever draws a shot must be on whenever it can be fired.
func test_every_shot_is_drawn() -> void:
	for waves: bool in [true, false]:
		for hive: bool in [true, false]:
			var sim := _hive_run()
			if not hive:
				sim.state.erase("hive")
			sim.state.erase("waves")
			if waves:
				sim.state["waves"] = {"enemies": [{"id": 1, "kind": "marcher", "x": 12000, "y": 7000, "at_pad": false, "health": 100, "max_health": 100}],
						"coming": null, "here": null}
			_show(sim)
			var when := "with waves %s, hive %s" % [waves, hive]
			if waves:
				_event({"type": "gun_fired", "building": 3, "enemy": 1, "x": 11000, "y": 7000})
				_check(_shots_of("gun 3") == 1, "a shot at an enemy is drawn " + when)
			if hive:
				_event({"type": "nest_shot", "nest": 2, "building": 4, "x": 11000, "y": 7000, "nest_x": 12000, "nest_y": 6000, "health": 674})
				_check(_shots_of("gun 4") == 1, "a shot at a nest is drawn " + when)


## How many lines this one has on the map now.
func _shots_of(who: String) -> int:
	return view.get_parent().find_children("*", "EnemyShapes", true, false).filter(func(shapes: EnemyShapes) -> bool: return who in shapes._hits).size()


func test_crews_stand_in_front() -> void:
	var sim := _hive_run()
	for place: Array in [[5000, 8000, HiveFeature.NEST_WIDTH], [12000, 6000, HiveFeature.FIRST_NEST_WIDTH], [11000, 6500, HiveFeature.PODS_WIDTH], [1, 1, 0.0]]:
		var crew: Dictionary = sim.state.crews[0]
		crew.merge({"x": place[0], "y": place[1], "target_x": place[0], "target_y": place[1]}, true)
		_check(is_equal_approx(view._width_at(crew, sim.state), place[2]), "a crew at %s is not inside anything" % [place])


func test_a_nest_eats_a_pile() -> void:
	var sim := _hive_run()
	sim.state.hive.nests[0].eats_pile = 4
	sim.state.hive.nests[0].eats_at_step = sim.steps + 12 * sim.steps_per_second()
	_show(sim)
	_check(_feature()._meals.size() == 1, "a line leads to the pile")
	_check("15 s" in _feature()._nests[1].label.text, "with the time that is left: " + _feature()._nests[1].label.text)
	sim.state.hive.nests[0].eats_pile = null
	_show(sim)
	_check(_feature()._meals.is_empty(), "it goes with the pile")


## Skips the models that the game does not have yet.
func test_finished_models() -> void:
	var was := Looks.models
	Looks.models = true
	Palette.colour_blind_friendly = true
	for look: String in ["nest", "nest_broken", "first_nest", "first_nest_broken", "pod", "watcher"]:
		var part := HivePart.new(5.0)
		tree.root.add_child(part)
		part.show_look(look, HiveLook.pods, 5.0)
		var meshes := part.body().find_children("*", "MeshInstance3D", true, false)
		_check(meshes.size() == 1 and meshes[0].mesh != null, "%s is one shape, finished or plain" % look)
		_check((part._shape == null) == ResourceLoader.exists(HivePart.MODELS % look), "%s is the model where there is one" % look)
		part.queue_free()
	Palette.colour_blind_friendly = false
	Looks.models = was
	await _frames()


func test_crews_get_orders() -> void:
	var sim := _hive_run()
	var given: Array[Dictionary] = []
	var note := func(order: Dictionary) -> void: given.append(order)
	_feature().order_given.connect(note)
	_check(_feature().pick({"kind": "nest", "id": 1}, 1), "a crew can be sent to a nest")
	_check(given[-1].type == "break_nest" and given[-1].nest == 1, "to break it: %s" % given[-1])
	_feature().pick({"kind": "pods", "id": 1}, 1)
	_check(given[-1].type == "break_pods", "and to the pods")
	_feature().pick({"kind": "watcher", "id": 1}, 1)
	_check(given[-1].type == "move_crew" and given[-1].x == 6000, "and under the watcher, which sets off from there")
	sim.state.hive.watcher = _watcher("flying_home", {"nest": 2, "x": 12000, "y": 6000})
	sim.state.crews[0].x = 9000
	sim.state.crews[0].y = 7000
	_show(sim)
	_feature().pick({"kind": "watcher", "id": 1}, 1)
	_check(given[-1].x == 9000 and given[-1].y == 6000, "or onto the nearest place of its way: %s" % given[-1])
	var count := given.size()
	_feature().pick({"kind": "nest", "id": 1}, 0)
	_check(given.size() == count and "Choose a crew" in _text("Notice"), "without a crew it says how: " + _text("Notice"))
	_feature().order_given.disconnect(note)


func test_the_way_home_is_drawn() -> void:
	var sim := _hive_run()
	_check(_feature()._way.visible, "its way shows in the calm")
	var end: Vector3 = _feature()._way.places[0].origin
	var start := Ground.to_world(6000, 6000)
	_check(end.distance_to(start) < WatcherWay.ONLY_A_DIRECTION, "but only its direction while the nest is not found")
	_check("to the east" in _words("watcher", 1) or "east" in _words("watcher", 1), "the list says which way: " + _words("watcher", 1))
	sim.state.hive.watcher = _watcher("watching", {"nest": 2, "x": 12000, "y": 6000})
	_show(sim)
	end = _feature()._way.places[0].origin
	_check(end.distance_to(Ground.to_world(12000, 6000)) < WatcherWay.APART, "and all of it once the nest is found")
	sim.state.hive.watcher = _watcher("stopped", null)
	_show(sim)
	_check(_feature()._watcher == null and _feature()._way == null, "a stopped watcher is gone")


func test_pods_grow() -> void:
	var sim := _hive_run()
	sim.state.phase = "calm"
	sim.state["calm"] = {"seconds": 100, "usual_seconds": 100, "land_percent": 100, "hard_fall_seconds": 0}
	sim.state.phase_ends_at_step = sim.steps + 100 * sim.steps_per_second()
	_show(sim)
	var small: float = _feature()._pods.body().scale.x
	sim.state.phase_ends_at_step = sim.steps + 10 * sim.steps_per_second()
	_show(sim)
	_check(_feature()._pods.body().scale.x > small, "they grow during the calm")
	sim.state.phase = "warning"
	_show(sim)
	_check(is_equal_approx(_feature()._pods.body().scale.x, 1.0), "and are full grown as slag comes")
	sim.state.hive.pods = null
	_show(sim)
	_check(_feature()._pods == null, "hatched or broken ones are gone")


func test_new_pods_are_told() -> void:
	var sim := _hive_run()
	var growing := {"type": "hive_growing", "tactic": "guns", "hatches_after_fall": 3}
	_event(growing)
	_show(sim)
	_check("hatch after this fall" in _text("Notice"), "pods in sight say when they hatch: " + _text("Notice"))
	_check(_words("pods", 1).ends_with("Broken pods don't hatch, and the present answer stays."), "a tap says what breaking them does: " + _words("pods", 1))
	sim.state.hive.tactics[0].answered = false
	_show(sim)
	_check(_words("pods", 1).ends_with("Broken pods don't hatch."), "without an answer there is none to stay")
	sim.state.hive.pods = null
	_event(growing)
	_show(sim)
	_check(_text("Notice") == "Guns did the most harm last fall. Pods grow against them, out of sight near the First Nest.", "others can't: " + _text("Notice"))


func test_the_panel_says_how_it_answers() -> void:
	var sim := _hive_run()
	var panel := "Harm to nests now: guns 200%, crews 50%\n" \
			+ "Guns did the most harm last fall. Pods grow against them.\nWhen these hatch: crews 200%, guns 50%"
	_check(_text("HiveText") == panel, "what counts now, and what comes, both with the weakness first: " + _text("HiveText"))
	var tactics: Array = sim.state.hive.tactics
	tactics[0].merge({"answered": false, "harm_percent": 200, "percent_once_hatched": null}, true)
	tactics[1].merge({"answered": true, "growing": false, "harm_percent": 50, "percent_once_hatched": null}, true)
	_show(sim)
	panel = "Harm to nests now: crews 200%, guns 50%"
	_check(_text("HiveText") == panel, "the same once they hatched: " + _text("HiveText"))
	tactics[1].grows_nothing = true
	_show(sim)
	panel += "\nGuns did the most harm last fall. The hive already has its answer."
	_check(_text("HiveText") == panel, "and why nothing grows when it learned the same again: " + _text("HiveText"))
	_event({"type": "hive_grows_nothing", "tactic": "guns", "answered": true})
	_check(_text("Notice").begins_with("Guns did the most harm last fall. The hive already"), "a message says so as the calm begins: " + _text("Notice"))
	tactics[1].grows_nothing = false
	_event({"type": "hive_grows_nothing", "tactic": "lures", "answered": false})
	_check(_text("Notice") == "Called slag did the most harm last fall. No pods grow this time.", "without an answer it says only what happens: " + _text("Notice"))
	tactics[0].harm_percent = 100
	tactics[1].merge({"answered": false, "harm_percent": 100}, true)
	_show(sim)
	_check(not _control("HivePanel").visible, "nothing to say while nothing is unusual")
	tactics[0].harm_percent = 133
	_show(sim)
	tree.root.size = Vector2i(360, 640)
	await _frames()
	_check("\n" not in _text("HiveText") and "133%" in _text("HiveText"), "small screens get one line: " + _text("HiveText"))
	_feature().show_snapshot(_feature()._snapshot.merged({"waves": {"here": {}}}), sim.steps_per_second())
	_check(not _control("HivePanel").visible, "and none while a wave is here")
	tree.root.size = Vector2i(1280, 720)
	await _frames()


func test_the_watcher_is_explained() -> void:
	var sim := _hive_run()
	_event({"type": "crew_ordered", "crew": 1, "task": "move", "x": 6100, "y": 6100})
	_check("in the watcher's way" in _text("Notice"), "the calm says when it leaves: " + _text("Notice"))
	hud.notice.hide()
	_event({"type": "crew_ordered", "crew": 1, "task": "move", "x": 6000, "y": 9000})
	_check(not hud.notice.visible, "but not for a place out of its way")
	sim.state.phase = "warning"
	_event({"type": "phase_started", "phase": "warning", "fall": 1})
	_show(sim)
	_check("flies home" not in _text("Notice"), "the message about slag comes first")
	sim.steps += HiveFeature.WARNING_FIRST_SECONDS * sim.steps_per_second()
	sim.state.step = sim.steps
	_show(sim)
	_check("A crew in its way stops it" in _text("Notice"), "then what stops the watcher: " + _text("Notice"))
	hud.notice.hide()
	_show(sim)
	_check(not hud.notice.visible, "once")


func test_nothing_suggests_stopping_what_nobody_can_stop() -> void:
	var sim := _hive_run()
	var given: Array[Dictionary] = []
	_feature().order_given.connect(func(order: Dictionary) -> void: given.append(order))
	sim.state.hive.watcher.stopped_within = 0
	_feature()._forget_shapes()
	_show(sim)
	_check(not _feature()._watcher._ring.visible and not _feature()._way._lines[1].visible, "no ring, and one line for its way")
	_feature().pick({"kind": "watcher", "id": 1}, 0)
	_check("watches what hurts the nests" in _text("Notice") and "Nobody can stop it." in _text("Notice"), "a tap says what it is: " + _text("Notice"))
	_feature().pick({"kind": "watcher", "id": 1}, 1)
	_check(given.is_empty(), "no crew is sent to wait for it")
	hud.notice.hide()
	_event({"type": "crew_ordered", "crew": 1, "task": "move", "x": 6000, "y": 6000})
	_check(not hud.notice.visible, "nor told to be in its way")
	sim.state.phase = "warning"
	_event({"type": "phase_started", "phase": "warning", "fall": 1})
	sim.steps += HiveFeature.WARNING_FIRST_SECONDS * sim.steps_per_second()
	sim.state.step = sim.steps
	_show(sim)
	_check(_text("Notice") == "The watcher flies home with what it saw.", "the warning says only what it does: " + _text("Notice"))


func test_harm_shows_beside_a_nest() -> void:
	var sim := _hive_run()
	sim.state.crews[0].merge({"task": "break_nest", "x": 5000, "y": 8000}, true)
	_show(sim)
	_check(_feature()._nests[1].label.text == "Crews: 50% harm\nGuns: 200% harm", "of both, where a crew works: " + _feature()._nests[1].label.text)
	sim.state.hive.nests[0].health = 20
	_show(sim)
	_check(_feature()._nests[1].label.text == "20/450\nCrews: 50% harm\nGuns: 200% harm", "below its health: " + _feature()._nests[1].label.text)
	_check("harm" not in _feature()._nests[2].label.text, "and nowhere else")
	for one: Dictionary in sim.state.hive.tactics:
		one.merge({"answered": false, "harm_percent": 100}, true)
	_show(sim)
	_check(_feature()._nests[1].label.text == "20/450, 100% harm", "without an answer only who is at work: " + _feature()._nests[1].label.text)


func test_a_broken_hive_has_no_panel() -> void:
	var sim := _hive_run()
	for nest: Dictionary in sim.state.hive.nests:
		nest.health = 0
	sim.state["scouting"] = {"seen_tiles": 1270, "seen_percent": 31, "goal_percent": 60, "fall_slag": 14, "hidden_zones": 0, "view_number": 7}
	_show(sim)
	_check(_control("HivePanel").visible, "there may be nests that nobody has found")
	sim.state.erase("scouting")
	_show(sim)
	_check(not _control("HivePanel").visible, "nothing is left to say once every nest is broken")


func test_events_are_told() -> void:
	_hive_run()
	var told := {
		"found a nest": {"type": "nest_found", "nest": 1, "first": false},
		"First Nest": {"type": "nest_found", "nest": 2, "first": true},
		"waiting for the watcher.": {"type": "hive_crew_waits", "crew": 1, "back_in_time": true},
		"before the fall": {"type": "hive_crew_waits", "crew": 1, "back_in_time": false},
		"stopped the watcher": {"type": "hive_watcher_stopped", "crew": 1},
		"called slag 30%": {"type": "hive_learned", "shares": [{"tactic": "breaking", "percent": 70}, {"tactic": "lures", "percent": 30}]},
		"Thick shells hatched. Harm to nests now: guns 200%, crews 50%": {"type": "hive_hatched", "tactic": "breaking"},
		"A gun broke a nest. Its 40 metal lies there": {"type": "nest_broken", "nest": 1, "crew": null, "zone": null, "building": 4, "pile": 9, "metal": 40, "rare_metal": 0},
		"Slag broke a nest.": {"type": "nest_broken", "nest": 1, "crew": null, "zone": 2, "building": null, "pile": null, "metal": 0, "rare_metal": 0},
		"Burrowers hatched. Harm to nests now": {"type": "hive_hatched", "tactic": "guns"},
		"ate a pile": {"type": "nest_ate", "nest": null, "pile": 3},
	}
	for words: String in told:
		_event(told[words])
		# What hatched is told once the snapshot has the new harm.
		_show(_sim._sim)
		_check(words in _text("Notice"), "'%s' is in: %s" % [words, _text("Notice")])
	_event({"type": "hive_hurt_crew", "crew": 1, "health": 40})
	_check(_feature().losses() == 0, "a hurt crew is no loss")
	_event({"type": "hive_hurt_crew", "crew": 1, "health": 0})
	_check(_feature().losses() == 1, "one that is down is")
	_check("is down" in _feature().report(false) and "learned" in _feature().report(false), "the report has it all")
	_event({"type": "phase_started", "phase": "salvage", "fall": 1})
	_event({"type": "phase_started", "phase": "warning", "fall": 2})
	_check(_feature().report(false).is_empty() and _feature().losses() == 0, "and the next one starts anew")


func test_messages_fit_on_phones() -> void:
	_hive_run()
	var area: SafeArea = hud.get_node("SafeArea")
	var was_clear := area.clear_part
	area.on_phone = true
	for factor: float in [1.0, 2.0]:
		TextSize.apply(tree, factor)
		for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
			var strip := Vector2i(0, 45) if size.y > size.x else Vector2i(45, 0)
			var clear := Rect2(strip, size - strip)
			area.clear_part = func() -> Rect2i: return Rect2i(strip, size - strip)
			tree.root.size = size
			area._fit_screen()
			await _frames(12)
			for event: Dictionary in [
				{"type": "hive_crew_waits", "crew": 1, "back_in_time": false},
				{"type": "hive_watcher_stopped", "crew": 1},
				{"type": "hive_learned", "shares": [{"tactic": "breaking", "percent": 70}, {"tactic": "lures", "percent": 30}]},
				{"type": "hive_growing", "tactic": "lures", "hatches_after_fall": 3},
				{"type": "hive_hatched", "tactic": "guns"},
				{"type": "hive_grows_nothing", "tactic": "lures", "answered": false},
				{"type": "nest_broken", "nest": 1, "crew": 1, "zone": null, "building": null, "pile": 9, "metal": 80, "rare_metal": 10},
				{"type": "nest_ate", "nest": null, "pile": 3},
				{"type": "crew_ordered", "crew": 1, "task": "move", "x": 6100, "y": 6100},
				{"type": "hive_hurt_crew", "crew": 1, "health": 0},
				{"type": "hive_pods_broken", "crew": 1},
				{"type": "crew_finished", "crew": 1, "reason": "too_hurt", "x": 5000, "y": 8000},
			]:
				_event(event)
				_show(_sim._sim)
				await _frames()
				_check(clear.encloses(_control("Notice").get_global_rect()), "%s fits at %s with text at %s: %s" % [event.type, size, factor, _control("Notice").get_global_rect()])
			hud.notice.show_notice(tr("hive.watcher_leaves"))
			await _frames()
			_check(clear.encloses(_control("Notice").get_global_rect()), "what stops the watcher fits at %s with text at %s" % [size, factor])
			for thing in _feature().things(_feature()._snapshot):
				_feature().pick(thing, 0)
				await _frames()
				_check(clear.encloses(_control("Notice").get_global_rect()), "%s fits at %s with text at %s: %s" % [thing.text, size, factor, _control("Notice").get_global_rect()])
	area.on_phone = false
	area.clear_part = was_clear
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)
	area._fit_screen()
	await _frames()


## Two nests, pods, and a watcher that watches. Nobody knows yet where the watcher lives.
func _hive_run() -> FakeSim:
	var sim := _new_paused_run()
	sim.state["hive"] = {
		"nests": [_nest(1, 5000, 8000, false, 450), _nest(2, 12000, 6000, true, 675)],
		"pods": {"x": 11000, "y": 6500, "health": 45, "max_health": 45},
		"watcher": _watcher("watching", {"nest": null, "x": 6256, "y": 6000}),
		"tactics": [
			{"tactic": "breaking", "last_share": 30, "answered": true, "growing": false, "grows_nothing": false, "harm_percent": 50, "percent_once_hatched": 200},
			{"tactic": "guns", "last_share": 70, "answered": false, "growing": true, "grows_nothing": false, "harm_percent": 200, "percent_once_hatched": 50},
		],
		"hit_radius": 512, "beacon_within": 768, "crew_damage_per_second": 2, "crew_stops_at": 20,
	}
	_show(sim)
	return sim


func _nest(id: int, x: int, y: int, first: bool, health: int) -> Dictionary:
	return {"id": id, "x": x, "y": y, "first": first, "health": health, "max_health": health, "eats_pile": null, "eats_at_step": null,
			"metal": 80 if first else 40, "rare_metal": 10 if first else 0}


func _watcher(state: String, flight: Variant) -> Dictionary:
	return {"state": state, "x": 6000, "y": 6000, "stopped_within": 256, "flight": flight}


func _words(kind: String, id: int) -> String:
	for thing in _feature().things(_feature()._snapshot):
		if thing.kind == kind and thing.id == id:
			return thing.text
	return ""


func _show(sim: FakeSim) -> void:
	_sim.advanced.emit(sim.steps)


func _event(event: Dictionary) -> void:
	event["step"] = _sim.step()
	_sim.event_received.emit(event)


func _feature() -> HiveFeature:
	for feature in screen.get_node("Features").get_children():
		if feature is HiveFeature:
			return feature
	return null


func _frames(count := 3) -> void:
	for frame in count:
		await tree.process_frame
