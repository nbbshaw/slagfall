extends "screen_test.gd"
## What the region screen says and draws while shields lack power.


func _show(sim: FakeSim, needed: int, supply := 2) -> void:
	sim.state["power"] = {"needed": needed, "supply": supply, "is_short": needed > supply, "short_damage_percent": 200}
	sim.steps += 1
	_sim.advanced.emit(sim.steps)


func _feature() -> PowerFeature:
	return screen.get_node("Features").get_children().filter(
			func(feature: Node) -> bool: return feature is PowerFeature)[0]


## Moves only the dimming on, and gives how bright the shields are after each frame.
func _dim(seconds: float, frame := 1.0 / 60.0) -> Array[float]:
	var found: Array[float] = []
	for index in roundi(seconds / frame):
		_feature()._dim(frame)
		found.append(ShieldShape.brightness)
	return found


## The most that one frame changes.
func _steepest(all: Array[float]) -> float:
	var most := 0.0
	for index in range(1, all.size()):
		most = maxf(most, absf(all[index] - all[index - 1]))
	return most


## The least time from bright to dim or back, in seconds, counted from one turn to the next.
func _quickest_swing(all: Array[float], frame := 1.0 / 60.0) -> float:
	var quickest := INF
	var turned := 0
	for index in range(1, all.size() - 1):
		if (all[index] - all[index - 1]) * (all[index + 1] - all[index]) < 0.0:
			quickest = minf(quickest, (index - turned) * frame)
			turned = index
	return quickest


func _alpha(shape: ShieldShape) -> float:
	return ((shape._dome.mesh as PrimitiveMesh).material as StandardMaterial3D).albedo_color.a


func test_nothing_shows_without_the_feature_or_with_enough_power() -> void:
	var sim := _new_paused_run()
	_sim.advanced.emit(sim.steps)
	_check(not _control("PowerPanel").visible, "no panel while power is off")
	_show(sim, 2)
	_check(not _control("PowerPanel").visible, "and none with enough of it")
	_check(view._shields[1].label.text == "90/100", "the shield says only its health")
	_check(_dim(5.0).all(func(bright: float) -> bool: return bright == 1.0), "and does not dim")


func test_it_says_so_while_paused() -> void:
	var sim := _new_paused_run()
	_show(sim, 3)
	_check(_control("PowerPanel").is_visible_in_tree(), "the panel stays while power is short")
	_check("for 2 of 3 shields" in _text("PowerText") and "2× damage" in _text("PowerText"),
			"it says how much is missing and what that does: " + _text("PowerText"))
	_check(view._shields[1].label.text == "90/100", "the map stays free: " + view._shields[1].label.text)
	orders.pick({"kind": "shield", "id": 1, "x": sim.state.shields[0].x, "y": sim.state.shields[0].y})
	_check(view._shields[1].label.text == "90/100\nLow power", "a chosen shield says it at once: " + view._shields[1].label.text)
	_show(sim, 3)
	_check(view._shields[1].label.text == "90/100\nLow power", "and goes on saying it")
	orders.clear()
	_check(view._shields[1].label.text == "90/100", "until the choice ends")
	var list := MapTargets.new().list(sim.snapshot(), 20)
	var shield: String = list.filter(func(entry: Dictionary) -> bool: return entry.kind == "shield")[0].text
	_check("is working" in shield and tr("power.map.short") in shield and "2× damage" in shield, "and its row in the list: " + shield)
	_check("2 of 3 shields" in _feature().words_at("pad", Vector2i(8192, 8192)), "and the pad's")
	_sim.event_received.emit({"type": "power_short", "step": 1, "supply": 2, "needed": 3})
	_check(_text("Notice") == "Not enough power. Shields take 2× damage.", "a message comes too: " + _text("Notice"))
	_show(sim, 3, 3)
	_check(not _control("PowerPanel").visible and view._shields[1].label.text == "90/100", "all of it goes with a generator")


func test_it_does_not_look_broken_or_unfinished() -> void:
	var sim := _new_paused_run()
	_show(sim, 3)
	_dim(PowerFeature.PERIOD / 2.0)
	var shape := view._shields[1]
	shape._process(0.0)
	_check(shape._dome.visible and _alpha(shape) < ShieldShape.CLEAR / 2.0, "a dim dome is still there")
	_check(_alpha(shape) >= 0.05, "and never goes out")
	shape._cover(20.0)
	_check(_alpha(shape) < ShieldShape.CLEAR / 2.0, "a dome that grows does not flash")
	sim.state.shields[0].health = 0
	_show(sim, 3)
	_check(shape.label.text == "Broken", "a broken one needs no power")


func test_dimming_is_slow_and_the_same_for_all() -> void:
	var sim := _new_paused_run()
	sim.state.shields.append(sim._shield(2, 9000, 9000))
	_show(sim, 3)
	var all := _dim(3.0 * PowerFeature.PERIOD)
	_check(all.min() < 0.05 and all.max() > 0.95, "they grow dim and bright again")
	_check(_steepest(all) <= 1.0 / 60.0 / PowerFeature.QUICKEST + 0.0001, "and never jump")
	var dark := 0
	for index in range(1, all.size()):
		if all[index] < 0.5 and all[index - 1] >= 0.5:
			dark += 1
	_check(_quickest_swing(all) >= 2.0, "each time takes two seconds or more, not %.2f" % _quickest_swing(all))
	_check(dark == 3, "once in each period, not %d times" % dark)
	for id: int in [1, 2]:
		view._shields[id]._process(0.0)
	_check(_alpha(view._shields[1]) == _alpha(view._shields[2]), "all of them together")

	# Power that comes and goes every moment, as at the highest speed.
	var before := ShieldShape.brightness
	for turn in 40:
		_show(sim, 3 if turn % 2 == 0 else 2)
		var after: float = _dim(0.05, 0.05)[0]
		_check(absf(after - before) <= 0.05 / PowerFeature.QUICKEST + 0.0001, "no flash however often power changes")
		before = after
	_feature()._process(5.0)
	_check(absf(ShieldShape.brightness - before) < 0.1, "nor after a frame that took long")


func test_it_stays_dim_with_less_movement() -> void:
	var sim := _new_paused_run()
	Motion.reduced = true
	_show(sim, 3)
	_dim(2.0)
	_check(_dim(6.0).all(func(bright: float) -> bool: return bright == 0.0), "it stays dim and does not swell")
	_show(sim, 2)
	_check(_dim(1.95)[-1] < 1.0 and _dim(0.1)[-1] == 1.0, "and takes two seconds to grow bright again")
	Motion.reduced = false


func test_it_rests_in_a_long_pause() -> void:
	var sim := _new_paused_run()
	_show(sim, 3)
	_dim(1.0)
	var before := ShieldShape.brightness
	FrameSaver.saving = true
	_feature()._process(0.1)
	_check(ShieldShape.brightness == before, "nothing moves while frames are saved")
	FrameSaver.saving = false
	_feature()._process(0.1)
	_check(ShieldShape.brightness != before, "and it goes on afterwards")


func test_the_list_says_both_low_power_and_what_is_fitted() -> void:
	var sim := _new_paused_run()
	sim.state["upgrades"] = {"parts": [], "fitted": [{"on": "shield", "id": 1, "upgrade": "tuned_dome"}]}
	_show(sim, 3)
	var list := MapTargets.new().list(sim.snapshot(), 20)
	var shield: String = list.filter(func(entry: Dictionary) -> bool: return entry.kind == "shield")[0].text
	_check("2× damage.\nUpgrade: Tuned dome." in shield, "one after the other: " + shield)


func test_a_new_run_starts_bright() -> void:
	var sim := _new_paused_run()
	_show(sim, 3)
	_dim(2.0)
	_new_paused_run()
	_check(ShieldShape.brightness == 1.0 and not _control("PowerPanel").visible, "nothing is left of the last run")


func test_huge_slag_breaks_even_a_full_shield_depends_on_parts() -> void:
	var sim := _new_paused_run()
	sim.state.merge({"next_fall": {"fall": 1, "kind": "hammer", "total_size": 4, "pieces": 1}, "damage_per_size": {"shield": 30}})
	_check("breaks" in FallForecast.words(sim.snapshot()), "30 for each size breaks a full shield")
	sim.state["upgrades"] = {"parts": [{"upgrade": "braced_dome", "damage_per_size": 21}],
			"fitted": [{"on": "shield", "id": 1, "upgrade": "braced_dome"}]}
	_check(not "breaks" in FallForecast.words(sim.snapshot()), "but not one with braces")


func test_it_fits_on_a_phone() -> void:
	var sim := _new_paused_run()
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		for factor: float in [1.0, 2.0]:
			TextSize.apply(tree, factor)
			tree.root.size = size
			var orders_at: Array[Rect2] = []
			for needed: int in [2, 3]:
				_show(sim, needed)
				for frame in 6:
					await tree.process_frame
				orders_at.append(_control("OrderScroll").get_global_rect())
			var width := _control("PowerPanel").get_global_rect().size.x
			_check(width <= hud.safe_part().size.x, "the panel is no wider than %s at %sx" % [size, factor])
			_check(_text("PowerTitle") == "Low power: 2 of 3 shields" and not _control("PowerText").visible,
					"one line has to do on %s at %sx" % [size, factor])
			_check(orders_at[0] == orders_at[1], "the orders stay where they are on %s at %sx" % [size, factor])
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)
	await tree.process_frame
	_check(_text("PowerTitle") == "Not enough power." and _control("PowerText").visible, "a large screen says it all")


func test_warned_before_paying_for_a_shield_too_many() -> void:
	var sim := _new_paused_run()
	sim.state.merge({"metal": 60, "rare_metal": 30}, true)
	_show(sim, 1)
	orders.toggle_new_shield()
	_check(not _control("PowerPanel").visible and _words_of_place().begins_with("Tap"), "a shield that will have power needs no warning")
	orders.clear()
	_show(sim, 2)
	orders.toggle_new_shield()
	_check(_control("PowerPanel").is_visible_in_tree() and "another shield" in _text("PowerTitle"),
			"one that will not is told while its place is chosen: " + _text("PowerTitle"))
	_check("2× damage" in _text("PowerText"), "with what it does to all: " + _text("PowerText"))
	_check(_words_of_place().begins_with("No power for it. Get another generator working first, or all shields take 2× damage. Tap"), "also beside the button: " + _words_of_place())
	orders.pick({"kind": "place", "id": 0, "x": 8192, "y": 8192})
	_check(_words_of_place().begins_with("No power for it. Get another generator working first, or all shields take 2× damage. It would cover"), "and once a place is chosen: " + _words_of_place())
	_check(sim.command.get("type") != "build_shield", "before anything is paid")
	tree.root.size = Vector2i(360, 640)
	await tree.process_frame
	_check("another shield" in _text("PowerTitle") and not _control("PowerText").visible, "one line has to do on a phone")
	tree.root.size = Vector2i(1280, 720)
	await tree.process_frame
	_check("another shield" in _feature().words_at("place", Vector2i(5000, 5000)), "also in the list")
	sim.state.power["weakened_by_flare"] = true
	_sim.advanced.emit(sim.steps)
	_check(_words_of_place().begins_with("The flare takes power until the next warning.") and "enerator" not in _words_of_place(),
			"after a solar flare no generator is needed: " + _words_of_place())
	orders.clear()
	_check(not _control("PowerPanel").visible, "the warning goes with the choice")
	_check(_feature().words_at("place", Vector2i(5000, 5000)).is_empty(), "in the list too")


func _words_of_place() -> String:
	return (_control("NewShieldPanel").find_child("PlacingWords", true, false) as Label).text
