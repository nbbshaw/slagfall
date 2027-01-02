extends "screen_test.gd"
## Looking at upgrades and fitting them to a chosen crew, shield or building, by every way to play.

const PARTS: Array[Dictionary] = [
	{"upgrade": "tuned_dome", "on": "shield", "needs": null, "metal": 40, "rare_metal": 0, "radius": 1000, "damage_per_size": 24},
	{"upgrade": "wide_dome", "on": "shield", "needs": "tuned_dome", "metal": 40, "rare_metal": 10, "radius": 1300, "damage_per_size": 22},
	{"upgrade": "braced_dome", "on": "shield", "needs": "tuned_dome", "metal": 40, "rare_metal": 15, "radius": 1000, "damage_per_size": 21},
	{"upgrade": "padded_suit", "on": "crew", "needs": null, "metal": 30, "rare_metal": 0, "hot_gather_percent": 100, "speed_per_second": 422, "damage_per_size": 40},
	{"upgrade": "runner_frame", "on": "crew", "needs": "padded_suit", "metal": 20, "rare_metal": 10, "speed_per_second": 576, "damage_per_size": 50},
	{"upgrade": "plated_suit", "on": "crew", "needs": "padded_suit", "metal": 20, "rare_metal": 10, "speed_per_second": 346, "damage_per_size": 30},
	{"upgrade": "hot_cutter", "on": "crew", "needs": "padded_suit", "metal": 20, "rare_metal": 10, "speed_per_second": 422, "damage_per_size": 40,
			"hot_gather_percent": 150},
	{"upgrade": "tuned_drill", "on": "building", "kind": "sulphur_drill", "needs": null, "metal": 20, "rare_metal": 0,
			"work_percent": 125, "takes_percent": 100, "damage_per_size": 20},
	{"upgrade": "armored_drill", "on": "building", "kind": "sulphur_drill", "needs": "tuned_drill", "metal": 30, "rare_metal": 0,
			"work_percent": 125, "takes_percent": 100, "damage_per_size": 10},
	{"upgrade": "tuned_mill", "on": "building", "kind": "powder_workshop", "needs": null, "metal": 20, "rare_metal": 0,
			"work_percent": 125, "takes_percent": 100, "damage_per_size": 20},
	{"upgrade": "twin_mill", "on": "building", "kind": "powder_workshop", "needs": "tuned_mill", "metal": 30, "rare_metal": 10,
			"work_percent": 200, "takes_percent": 100, "damage_per_size": 20},
	{"upgrade": "sparing_mill", "on": "building", "kind": "powder_workshop", "needs": "tuned_mill", "metal": 30, "rare_metal": 10,
			"work_percent": 125, "takes_percent": 50, "damage_per_size": 20},
	{"upgrade": "heavy_barrel", "on": "building", "kind": "ground_gun", "needs": null, "metal": 30, "rare_metal": 0,
			"reach": 2048, "max_health": 40, "damage_per_second": 15},
	{"upgrade": "long_barrel", "on": "building", "kind": "ground_gun", "needs": "heavy_barrel", "metal": 30, "rare_metal": 10,
			"reach": 2826, "max_health": 40, "damage_per_second": 15},
	{"upgrade": "armored_mount", "on": "building", "kind": "ground_gun", "needs": "heavy_barrel", "metal": 30, "rare_metal": 10,
			"reach": 2048, "max_health": 120, "damage_per_second": 15},
	{"upgrade": "magnet_beacon", "on": "beacon", "kind": "powder_workshop", "needs": null, "metal": 60, "rare_metal": 15}]


func test_hidden_without_it() -> void:
	_new_paused_run()
	orders.toggle_crew(1)
	await _frames()
	_check(not _shown("Upgrade"), "no button while upgrades are off")
	await _press_key(KEY_U)
	_check(not _shown("UpgradePanel"), "and its key does nothing")


func test_the_first_step_by_touch() -> void:
	var sim := _upgrade_run()
	await _frames()
	_check((_control("Upgrade") as Button).disabled and _control("Upgrade").get_meta(&"why") == tr("upgrades.choose_first"), "there is nothing to upgrade before something is chosen")
	orders.pick(_shield(sim))
	await _frames()
	_check(not (_control("Upgrade") as Button).disabled and not _shown("UpgradePanel"), "a chosen shield makes it possible")
	await _tap(_centre("Upgrade"))
	await _frames()
	_check("Tuned dome" in _words() and "Hits and near misses cost 20% less" in _words(), "it says what the first step does: " + _words())
	_check("sets up again" in _words(), "and that the shield is off meanwhile")
	_check(not _shown("Part_wide_dome"), "the choice comes later")
	_check("40 metal" in _text("FitUpgrade"), "the button has the price")
	_check(sim.command.get("type") != "fit_upgrade", "looking costs nothing")
	await _tap((_control("UpgradePanel").find_child("PlacingWords", true, false) as Label).get_global_rect().get_center())
	_check(sim.command.get("type") not in ["move_shield", "fit_upgrade"] and orders.choice == Orders.Choice.SHIELD and _shown("UpgradePanel"), "a tap on the words orders nothing: %s" % sim.command)
	await _tap(_centre("FitUpgrade"))
	_check(_ordered(sim) == ["fit_upgrade", "tuned_dome", 1], "the button orders it: %s" % sim.command)
	await _frames()
	_check(not _shown("UpgradePanel") and orders.choice == Orders.Choice.NOTHING, "the next tap does not move the shield")


func test_a_broken_shield_stays_broken() -> void:
	var sim := _upgrade_run()
	sim.state.shields[0].health = 0
	_sim.advanced.emit(sim.steps)
	orders.pick(_shield(sim))
	await _press_key(KEY_U)
	_check("until a crew repairs it" in _words() and "sets up" not in _words(), "it says so before paying: " + _words())
	_sim.event_received.emit({"type": "upgrade_fitted", "step": 1, "upgrade": "tuned_dome", "on": "shield", "id": 1,
			"x": 0, "y": 0, "metal": 40, "rare_metal": 0, "ready_at_step": 9})
	_check("until a crew repairs it" in _text("Notice"), "and after: " + _text("Notice"))
	sim.state.shields[0].health = 100


func test_the_choice() -> void:
	var sim := _upgrade_run({"on": "shield", "id": 1, "upgrade": "tuned_dome"})
	orders.pick(_shield(sim))
	await _frames()
	await _tap(_centre("Upgrade"))
	await _frames()
	_check(_shown("Part_wide_dome") and _shown("Part_braced_dome"), "both parts are offered")
	_check("30% wider" in _words() and "8% less" in _words(), "compared with the shield as it is: " + _words())
	await _tap(_centre("Part_braced_dome"))
	await _frames()
	_check("wider" not in _words() and "12% less" in _words(), "the other part has its own words: " + _words())
	_check("40 + ◆15" in _text("FitUpgrade") and _pressed("Part_braced_dome"), "and its own price")
	sim.state.upgrades = _upgrades([{"on": "shield", "id": 1, "upgrade": "braced_dome"}])
	_sim.advanced.emit(sim.steps)
	await _frames()
	_check(not _shown("Part_wide_dome") and "Wide dome" in _words(), "later only the other one is left")
	_check("30% wider" in _words() and "5% more" in _words(), "with what gets worse: " + _words())


func test_a_crew() -> void:
	var sim := _upgrade_run()
	sim.state.crews[0].merge({"x": 8192, "y": 8192}, true)
	orders.toggle_crew(1)
	await _press_key(KEY_U)
	await _frames()
	_check("Padded suit" in _words() and "hurts them 20% less" in _words(), "a crew has its own: " + _words())
	_check("at the outpost" not in _words(), "one at the pad needs nothing else")
	sim.state.crews[0].x = 12000
	_sim.advanced.emit(sim.steps)
	_check("must be at the outpost" in _words(), "one further away has to come first")
	sim.state.upgrades["crew_speed_per_second"] = 384
	_sim.advanced.emit(sim.steps)
	_check("10% faster" in _words(), "its speed is compared too, once the simulation tells the usual one")
	sim.state.crews[0].health = 0
	_sim.advanced.emit(sim.steps)
	_check((_control("Upgrade") as Button).disabled and not _shown("UpgradePanel"), "one that is down gets none")
	sim.state.crews[0].health = 100


func test_by_keys() -> void:
	var sim := _upgrade_run({"on": "crew", "id": 1, "upgrade": "padded_suit"})
	orders.toggle_crew(1)
	await _press_key(KEY_I)
	_check(sim.command.get("type") != "fit_upgrade", "nothing is fitted before it was looked at")
	await _press_key(KEY_U)
	_check(_pressed("Part_runner_frame"), "U opens the choice")
	await _press_key(KEY_U)
	_check(_pressed("Part_plated_suit"), "and goes on to the next part")
	await _press_key(KEY_I)
	_check(_ordered(sim) == ["fit_upgrade", "plated_suit", 1], "I fits it: %s" % sim.command)
	_check(orders.chosen_crew() == 1 and not _shown("UpgradePanel"), "the crew stays chosen for its next order")


func test_only_in_calm() -> void:
	var sim := _upgrade_run()
	sim.state.phase = "warning"
	_sim.advanced.emit(sim.steps)
	orders.toggle_crew(1)
	await _press_key(KEY_U)
	_check((_control("FitUpgrade") as Button).disabled and "in a calm" in _words(), "a warning is too late, and it says so")
	sim.state.phase = "calm"


func test_words_for_lists_and_messages() -> void:
	var sim := _upgrade_run({"on": "shield", "id": 1, "upgrade": "wide_dome"})
	var rows := MapTargets.new().list(_sim.snapshot(), 10).filter(func(row: Dictionary) -> bool: return "Wide dome" in row.text)
	_check(rows.size() == 1 and rows[0].kind == "shield", "the list says what is fitted, and to what")
	_sim.event_received.emit({"type": "upgrade_fitted", "step": 1, "upgrade": "wide_dome", "on": "shield", "id": 1,
			"x": 0, "y": 0, "metal": 40, "rare_metal": 10, "ready_at_step": 9})
	_check("Wide dome is fitted" in _text("Notice"), "a message comes when it is paid: " + _text("Notice"))
	for reason: String in ["no_such_upgrade", "already_fitted", "needs_first_step", "not_at_pad", "out_of_use"]:
		_check(PlacingFeature.refusal(reason) != tr("screen.refused.other"), reason + " has words")
	for part: Dictionary in JSON.parse_string(FileAccess.get_file_as_string("res://data/upgrades.json")).parts:
		_check(tr("upgrades.part." + part.name) != "upgrades.part." + part.name, part.name + " has a name")


func test_fits_phones() -> void:
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		tree.root.size = size
		var sim := _upgrade_run({"on": "shield", "id": 1, "upgrade": "tuned_dome"})
		orders.pick(_shield(sim))
		await _press_key(KEY_U)
		await _frames()
		for part: String in ["WordsPanel", "Part_wide_dome", "Part_braced_dome", "FitUpgrade", "Upgrade", "Cancel"]:
			var control := _control("UpgradePanel").find_child(part, true, false) as Control
			var rect := (control if control != null else _control(part)).get_global_rect()
			_check(Rect2(Vector2.ZERO, size).encloses(rect), "%s holds %s: %s" % [size, part, rect])
	_check(is_equal_approx(_control("FitUpgrade").global_position.y, _control("Part_wide_dome").global_position.y),
			"a phone held sideways has all of it in one row")


func _upgrades(fitted: Array) -> Dictionary:
	return {"parts": PARTS.duplicate(true), "fitted": fitted}


## A paused run in a calm, with one upgrade in place if it is given.
func _upgrade_run(fitted := {}) -> FakeSim:
	var sim := _new_paused_run()
	sim.state.upgrades = _upgrades([] if fitted.is_empty() else [fitted])
	sim.state.phase = "calm"
	sim.state.shields[0].radius = 1000
	sim.state["damage_per_size"] = {"pad": 15, "shield": 30, "crew": 50, "shield_by_blast": 0}
	_sim.advanced.emit(sim.steps)
	hud.notice.hide()
	return sim


func _ordered(sim: FakeSim) -> Array:
	return [sim.command.get("type"), sim.command.get("upgrade"), sim.command.get("id")]


func _shield(sim: FakeSim) -> Dictionary:
	return {"kind": "shield", "id": 1, "x": sim.state.shields[0].x, "y": sim.state.shields[0].y}


func _words() -> String:
	return (_control("UpgradePanel").find_child("PlacingWords", true, false) as Label).text


func _shown(part: String) -> bool:
	var control := _control(part)
	return control != null and control.is_visible_in_tree()


func _frames(count := 3) -> void:
	for frame in count:
		await tree.process_frame


func test_a_third_part() -> void:
	_upgrade_run({"on": "crew", "id": 1, "upgrade": "padded_suit"})
	orders.toggle_crew(1)
	for press in 3:
		await _press_key(KEY_U)
	_check(_pressed("Part_hot_cutter"), "keys reach the third part")
	_check(_words().begins_with("Cuts hot slag 50% faster. The crew"), "and only what changes is named: " + _words())
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		tree.root.size = size
		await _frames()
		for part: String in ["Part_runner_frame", "Part_hot_cutter", "FitUpgrade", "Upgrade", "Cancel"]:
			var control := _control("UpgradePanel").find_child(part, true, false) as Control
			var rect := (control if control != null else _control(part)).get_global_rect()
			_check(Rect2(Vector2.ZERO, size).encloses(rect), "%s holds %s: %s" % [size, part, rect])
	_check(is_equal_approx(_control("FitUpgrade").global_position.y, _control("Part_hot_cutter").global_position.y),
			"a phone held sideways has three parts in one row too: %s" % _control("UpgradePanel").size)


func test_a_building() -> void:
	var sim := _building_run()
	_pick_building(1)
	await _frames()
	_check(_shown("BuildPanel") and _shown("Upgrade"), "a chosen building has its panel and the button")
	await _press_key(KEY_U)
	await _frames()
	_check(_shown("UpgradePanel") and not _shown("BuildPanel"), "its own panel makes way")
	_check("Tuned mill" in _words() and "Works 25% faster" in _words() and "drill" not in _words(), "only what fits it: " + _words())
	_check("Off for 7 seconds" in _words() and "No refund" in _words(), "and what it costs besides: " + _words())
	_check(not _shown("Part_magnet_beacon"), "nothing for the beacon")
	_sim.advanced.emit(sim.steps)
	await _frames()
	_check(_shown("UpgradePanel") and not _shown("BuildPanel"), "it stays open as the run goes on")
	await _press_key(KEY_I)
	_check(_ordered(sim) == ["fit_upgrade", "tuned_mill", 1], "the order names the building: %s" % sim.command)
	await _frames()
	_check(_shown("BuildPanel") and not _shown("UpgradePanel"), "the building stays chosen, with its own panel back")
	await _press_key(KEY_U)
	await _tap(_centre("Upgrade"))
	await _frames()
	_check(_shown("BuildPanel") and not _shown("UpgradePanel"), "a second press on the button goes back too")
	await _press_key(KEY_U)
	await _press_key(KEY_DELETE)
	_check(_shown("BuildPanel") and sim.command.get("type") == "fit_upgrade", "Delete asks where the question can be read")
	await _press_key(KEY_U)
	_pick_building(2)
	await _frames()
	_check(_shown("BuildPanel") and not _shown("UpgradePanel"), "another building starts with its own panel")
	_check(hud.orders.makes_room, "and the crews still make way for it")
	_pick_building(3)
	await _frames()
	_check(_shown("BuildPanel") and (_control("Upgrade") as Button).disabled, "one without upgrades has none to choose")


func test_the_choice_for_a_building() -> void:
	var sim := _building_run({"on": "building", "id": 1, "upgrade": "tuned_mill"})
	_pick_building(1)
	await _frames()
	_check("Upgrade: Tuned mill" in (_control("BuildPanel").find_child("PlacingWords", true, false) as Label).text,
			"its panel says what is fitted")
	await _press_key(KEY_U)
	_check("Works 60% faster" in _words() and "Uses" not in _words(), "compared with what is fitted: " + _words())
	await _press_key(KEY_U)
	_check("Uses 50% less" in _words() and "Slag" not in _words() and "Works" not in _words(),
			"each part has its own words: " + _words())
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		tree.root.size = size
		_sim.advanced.emit(sim.steps)
		await _frames(10)
		for part: String in ["Part_twin_mill", "Part_sparing_mill", "FitUpgrade", "Upgrade", "Cancel"]:
			var control := _control("UpgradePanel").find_child(part, true, false) as Control
			var rect := (control if control != null else _control(part)).get_global_rect()
			_check(Rect2(Vector2.ZERO, size).encloses(rect), "%s holds %s: %s" % [size, part, rect])
		var over := _too_high()
		_check(over <= 0.0, "nothing scrolls at %s, %s" % [size, over])
	sim.state.upgrades = _upgrades([{"on": "building", "id": 2, "upgrade": "tuned_drill"}])
	_sim.advanced.emit(sim.steps)
	_pick_building(2)
	await _press_key(KEY_U)
	_check("Armored drill. Slag hurts it 50% less" in _words(), "a drill has its own: " + _words())
	_pick_building(1)
	await _press_key(KEY_U)
	for broken: Dictionary in [{"health": 0}, {"ready_at_step": sim.steps + 50}]:
		sim.state.buildings.placed[0] = _building(1, "powder_workshop", 6000).merged(broken, true)
		_sim.advanced.emit(sim.steps)
		_check((_control("FitUpgrade") as Button).disabled and tr("screen.refused.out_of_use" if broken.has("health") else "upgrades.not_ready") in _words(),
				"none while it is out of use: " + _words())


func test_the_choice_for_a_gun() -> void:
	var sim := _building_run()
	sim.state["waves"] = {"here": null, "coming": null, "enemies": []}
	sim.state.buildings.kinds.append({"kind": "ground_gun", "width": 1, "depth": 1, "price": {"metal": 40, "rare_metal": 0}, "build_seconds": 5,
			"max_health": 40, "damage_per_size": 20, "setup_seconds": 10, "reach": 2048, "damage_per_second": 10})
	sim.state.buildings.placed.append(_building(4, "ground_gun", 7000).merged({"health": 40, "max_health": 40, "reach": 2048,
			"setup_steps_left": 0, "carried_by": null, "target": null}, true))
	_sim.advanced.emit(sim.steps)
	_pick_building(4)
	await _frames()
	await _press_key(KEY_U)
	_check("Heavy barrel. Hits 50% harder. A crew must set it up again." in _words(), "the first step: " + _words())
	_check("farther" not in _words() and "health" not in _words(), "only what changes is said")
	_sim.event_received.emit({"type": "upgrade_fitted", "step": 1, "upgrade": "heavy_barrel", "on": "building", "id": 4,
			"x": 0, "y": 0, "metal": 30, "rare_metal": 0, "ready_at_step": 1})
	_check("A crew must set the gun up again" in _text("Notice"), "the message says it too: " + _text("Notice"))
	sim.state.upgrades = _upgrades([{"on": "building", "id": 4, "upgrade": "heavy_barrel"}])
	_sim.advanced.emit(sim.steps)
	_check("Shoots 38% farther." in _words() and "Hits" not in _words(), "then the choice, compared with what is fitted: " + _words())
	await _press_key(KEY_U)
	_check("200% more health." in _words() and "farther" not in _words(), "and the other part: " + _words())
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		tree.root.size = size
		_sim.advanced.emit(sim.steps)
		await _frames(10)
		_check(_too_high() <= 0.0, "nothing scrolls at %s, %s" % [size, _too_high()])


func _building_run(fitted := {}) -> FakeSim:
	var sim := _upgrade_run(fitted)
	var kinds := ["powder_workshop", "sulphur_drill", "shed"].map(func(kind: String) -> Dictionary: return {"kind": kind,
			"width": 2, "depth": 2, "price": {"metal": 40, "rare_metal": 0}, "build_seconds": 7, "max_health": 60, "damage_per_size": 20})
	sim.state["buildings"] = {"kinds": kinds, "placed": [_building(1, "powder_workshop", 6000),
			_building(2, "sulphur_drill", 9000), _building(3, "shed", 12000)]}
	_sim.advanced.emit(sim.steps)
	return sim


func _building(id: int, kind: String, x: int) -> Dictionary:
	return {"id": id, "kind": kind, "x": x, "y": 9000, "width": 2, "depth": 2, "tile_x": 0, "tile_y": 0, "health": 60,
			"max_health": 60, "ready_at_step": 0, "refund": 20}


func _pick_building(id: int) -> void:
	orders.clear()
	for feature: RegionFeature in screen.get_node("Features").get_children():
		if feature is BuildingsFeature:
			orders.choose_thing(feature, id, "")


func test_a_drag_on_the_words_scrolls_large_text() -> void:
	tree.root.size = Vector2i(640, 360)
	TextSize.apply(tree, 2.0)
	var sim := _upgrade_run()
	orders.pick(_shield(sim))
	await _press_key(KEY_U)
	await _frames()
	hud.notice.hide()
	await _frames()
	var scroll := _control("OrderScroll") as FitScroll
	var words := (_control("UpgradePanel").find_child("WordsPanel", true, false) as Control).get_global_rect().intersection(scroll.get_global_rect())
	scroll.scroll_vertical = 0
	await _frames()
	_check(words.has_area() and scroll.get_v_scroll_bar().max_value > scroll.get_v_scroll_bar().page, "there is more to scroll to")
	var at := words.get_center()
	await _touch(0, at, true)
	for step in 6:
		await _slide(0, at + Vector2(0, -15 * (step + 1)), Vector2(0, -15))
	await _touch(0, at + Vector2(0, -90), false)
	_check(scroll.scroll_vertical > 0, "a finger on the words scrolls the row")
	_check(sim.command.get("type") not in ["move_shield", "fit_upgrade"] and _shown("UpgradePanel"), "and orders nothing: %s" % sim.command)
	TextSize.apply(tree, 1.0)
