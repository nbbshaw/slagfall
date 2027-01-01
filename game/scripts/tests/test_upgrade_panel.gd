extends "screen_test.gd"
## Looking at upgrades and fitting them to a chosen crew or shield, by every way to play.

const PARTS: Array[Dictionary] = [
	{"upgrade": "tuned_dome", "on": "shield", "needs": null, "metal": 40, "rare_metal": 0, "radius": 1000, "damage_per_size": 24},
	{"upgrade": "wide_dome", "on": "shield", "needs": "tuned_dome", "metal": 40, "rare_metal": 10, "radius": 1300, "damage_per_size": 22},
	{"upgrade": "braced_dome", "on": "shield", "needs": "tuned_dome", "metal": 40, "rare_metal": 15, "radius": 1000, "damage_per_size": 21},
	{"upgrade": "padded_suit", "on": "crew", "needs": null, "metal": 30, "rare_metal": 0, "hot_gather_percent": 100, "speed_per_second": 422, "damage_per_size": 40},
	{"upgrade": "runner_frame", "on": "crew", "needs": "padded_suit", "metal": 20, "rare_metal": 10, "speed_per_second": 576, "damage_per_size": 50},
	{"upgrade": "plated_suit", "on": "crew", "needs": "padded_suit", "metal": 20, "rare_metal": 10, "speed_per_second": 346, "damage_per_size": 30},
	{"upgrade": "hot_cutter", "on": "crew", "needs": "padded_suit", "metal": 20, "rare_metal": 10, "speed_per_second": 422, "damage_per_size": 40,
			"hot_gather_percent": 150}]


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
	_check(not _shown("Upgrade"), "there is nothing to upgrade before something is chosen")
	orders.pick(_shield(sim))
	await _frames()
	_check(_shown("Upgrade") and not _shown("UpgradePanel"), "a chosen shield brings the button")
	await _tap(_centre("Upgrade"))
	await _frames()
	_check("Tuned dome" in _words() and "Hits and near misses cost 20% less" in _words(), "it says what the first step does: " + _words())
	_check("sets up again" in _words(), "and that the shield is off meanwhile")
	_check(not _shown("Part_wide_dome"), "the choice comes later")
	_check("40 metal" in _text("FitUpgrade"), "the button has the price")
	_check(sim.command.get("type") != "fit_upgrade", "looking costs nothing")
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
	_check("40 + 15 rare" in _text("FitUpgrade") and _pressed("Part_braced_dome"), "and its own price")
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
	_check(not _shown("Upgrade") and not _shown("UpgradePanel"), "one that is down gets none")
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
