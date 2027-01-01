extends "screen_test.gd"
## One Build button for all that can be put on the map.

const SIZES: Array[Vector2i] = [Vector2i(360, 640), Vector2i(640, 360)]
const OFFERS: Array[String] = ["Kind_shed", "Kind_drill", "Beacon", "Belt", "Walls"]


## Everything that can be put on the map is on. The shed can be paid for and the drill cannot.
class MenuSim:
	extends FakeSim

	func _init(only_beacon := false) -> void:
		state["beacon"] = {"metal_cost": 40, "reach": 1500, "hold": 5, "standing": null}
		if only_beacon:
			return
		state["buildings"] = {"placed": [], "kinds": [_kind("shed", 10, 0), _kind("drill", 10, 50)]}
		state["chains"] = {"deposits": [], "works": [], "pad": [], "belts": []}
		var sides := range(8).map(func(side: int) -> Dictionary:
			return {"side": side, "x": 8192 + side * 100, "y": 8192, "health": 0, "to_crumble": 0, "slag": null, "traps_with": null, "would_trap_with": null})
		state["walls"] = {"max_health": 60, "most_without_trap": 20, "trapped_sizes": 2, "damage_per_size": 10,
				"crumbles": 40, "metal_per_second": 2, "health_per_metal": 1, "health_per_slag_metal": 2,
				"leans_to": null, "sides": sides}

	func _kind(kind: String, metal: int, rare: int) -> Dictionary:
		return {"kind": kind, "width": 1, "depth": 1, "price": {"metal": metal, "rare_metal": rare},
				"build_seconds": 5, "max_health": 60, "damage_per_size": 20}

	func beacon_spot(x: int, y: int) -> Dictionary:
		return {"x": x, "y": y, "takes": [], "size": 0, "blast_radius": 0, "reach": 1500, "refused": null}


func test_one_thing_keeps_its_own_button() -> void:
	_run_with(MenuSim.new(true))
	await _frames()
	_check(_shown("Beacon") and not _shown("Build"), "the beacon needs no extra tap")
	await _tap(_centre("Beacon"))
	_check(orders.choice == Orders.Choice.PLACE, "and starts at once")


func test_the_only_button_moves_when_more_comes() -> void:
	var sim := _run_with(MenuSim.new(true))
	sim.state = MenuSim.new().state
	_sim.advanced.emit(sim.steps)
	await _frames()
	_check(_shown("Build") and not _shown("Beacon"), "it goes behind Build")
	_run_with(MenuSim.new(true))
	await _frames()
	_check(_shown("Beacon") and not _shown("Build"), "and back")


func test_offers_everything_and_keeps_the_crew() -> void:
	_run_with(MenuSim.new())
	orders.toggle_crew(1)
	await _frames()
	_check(OFFERS.all(func(offer: String) -> bool: return not _shown(offer)), "closed at first")
	await _tap(_centre("Build"))
	await _frames()
	_check(OFFERS.all(_shown), "Build offers everything")
	_check("metal" in _text("Kind_shed") and "metal" in _text("Beacon") and "60 metal" in _text("Walls"), "with prices: " + _text("Walls"))
	_check(orders.chosen_crew() == 1 and _shown("Cancel"), "the crew stays chosen, and Cancel shows")
	await _tap(_centre("Cancel"))
	await _frames()
	_check(not _shown("Beacon") and orders.chosen_crew() == 1, "Cancel only closes it")
	await _tap(_centre("Build"))
	await _press_key(KEY_ESCAPE)
	_check(not _shown("Beacon") and orders.chosen_crew() == 1, "so does Escape")
	await _press_key(KEY_ESCAPE)
	_check(orders.chosen_crew() == 0, "the next one lets the crew go")


func test_closes_after_a_choice() -> void:
	_run_with(MenuSim.new())
	await _frames()
	await _tap(_centre("Build"))
	await _frames()
	await _tap(_centre("Beacon"))
	await _frames()
	_check(orders.choice == Orders.Choice.PLACE and not _shown("Walls"), "a thing closes it")
	await _tap(_centre("Cancel"))
	await _tap(_centre("Build"))
	await _frames()
	_check(orders.placing == null and _shown("Walls"), "after Cancel, Build offers all again")
	await _tap(_centre("Crew1"))
	await _frames()
	_check(orders.chosen_crew() == 1 and not _shown("Walls"), "a crew closes it")
	_check(not (_control("Build") as Button).button_pressed, "and Build is no longer marked")


## Beside "Build here", it must not look like the button that builds, because it lets go of the place.
func test_build_is_grey_while_a_place_is_chosen() -> void:
	_run_with(MenuSim.new())
	for start: Callable in [func() -> void: await _tap(_centre("Build")); await _tap(_centre("Beacon")),
			func() -> void: orders.toggle_new_shield()]:
		await start.call()
		await _frames()
		await _tap(_on_screen(8192, 7000))
		await _frames()
		var was := orders.choice
		_check(_shown("Build") and (_control("Build") as Button).disabled and not _pressed("Build"), "Build is grey meanwhile")
		await _tap(_centre("Build"))
		_check(was in [Orders.Choice.PLACE, Orders.Choice.NEW_SHIELD] and orders.choice == was, "and a press on it drops nothing")
		await _tap(_centre("Cancel"))
		await _frames()
		_check(not (_control("Build") as Button).disabled, "Cancel brings it back")


func test_keys_go_straight_to_their_thing() -> void:
	_run_with(MenuSim.new())
	await _frames()
	for one: Array in [[KEY_V, "Beacon"], [KEY_K, "Walls"], [KEY_J, "Belt"], [KEY_G, "Kind_shed"]]:
		await _press_key(one[0])
		_check(orders.placing != null and (_control(one[1]) as Button).button_pressed, "the key for " + one[1])
		_check(not _shown(one[1]), "with the list closed: " + one[1])


func test_greyed_out_without_metal() -> void:
	var sim := _run_with(MenuSim.new())
	_check((_control("Kind_drill") as Button).disabled and not (_control("Kind_shed") as Button).disabled, "too little rare metal")
	sim.state = sim.state.merged({"metal": 0}, true)
	_sim.advanced.emit(sim.steps)
	_check(OFFERS.all(func(offer: String) -> bool: return (_control(offer) as Button).disabled), "nothing without metal")
	sim.state.walls = sim.state.walls.duplicate(true)
	sim.state.walls.sides[2].slag = 1
	_sim.advanced.emit(sim.steps)
	_check(not (_control("Walls") as Button).disabled, "slag beside the pad makes a wall for free")


func test_gone_after_the_run() -> void:
	var sim := _run_with(MenuSim.new())
	(_control("Build") as Button).pressed.emit()
	sim.state = sim.state.merged({"outcome": "pad_lost"}, true)
	_sim.advanced.emit(sim.steps)
	_check(not _shown("Build") and not _shown("Beacon") and not _control("BuildMenu").visible, "nothing to build")


func test_map_between_the_buttons_can_be_tapped() -> void:
	_run_with(MenuSim.new())
	(_control("Build") as Button).pressed.emit()
	await _frames()
	_check(_control("Beacon").get_global_rect() in hud.covers() and _control("BuildMenu").get_global_rect() not in hud.covers(),
			"only the buttons cover the map")


## Slag lands while a finger is on its way to Shelter.
func test_damage_moves_no_button() -> void:
	_run_with(MenuSim.new())
	var state: Dictionary = _sim._sim.state
	for spec: Array in [[Vector2i(801, 360), 2.0], [Vector2i(916, 411), 2.0], [Vector2i(916, 411), 1.5], [Vector2i(640, 360), 1.5], [Vector2i(640, 360), 2.0], [Vector2i(801, 360), 1.0]]:
		var when := "%s, %d%% text" % [spec[0], spec[1] * 100]
		tree.root.size = spec[0]
		TextSize.apply(tree, spec[1])
		_damage(state, 100, 100)
		orders.clear()
		orders.toggle_crew(1)
		await _frames(14)
		# The repair comes first for the shield, which stands after the outpost in the usual row.
		for health: Array in [[100, 50], [50, 50], [100, 50], [100, 100], [50, 100]]:
			var before := _button_places()
			_damage(state, health[0], health[1])
			await _frames(14)
			var after := _button_places()
			for button: Button in before:
				_check(after.get(button) == before[button], "%s stays put at %s: %s, %s" % [button.name, when, before[button], after.get(button)])
		if hud.orders._beside:
			var seen := _control("OrderScroll").get_global_rect().grow(1.0)
			for button: Button in _button_places():
				_check(not hud.orders._actions.is_ancestor_of(button) or seen.encloses(button.get_global_rect()), "%s is whole at %s" % [button.name, when])
		orders.toggle_crew(2)
		_damage(state, 100, 100)
		orders.toggle_crew(3)
		await _frames(14)
		_check(_control("RepairPad").visible != hud.orders._beside, "another choice clears away what nothing needs at %s" % when)
	TextSize.apply(tree, 1.0)
	orders.clear()


func _damage(state: Dictionary, pad: int, shield: int) -> void:
	state.pad.health = pad
	state.shields[0].health = shield
	_sim.advanced.emit(_sim._sim.steps)


func _button_places() -> Dictionary[Button, Vector2]:
	var places: Dictionary[Button, Vector2] = {}
	for holder: Node in [hud.orders._actions, hud.orders.crews, hud.pace]:
		for button: Button in holder.get_children():
			if button.is_visible_in_tree():
				places[button] = button.global_position
	return places


func test_fits_every_phone() -> void:
	_run_with(MenuSim.new())
	# On a low screen, large text leaves out a repair that nothing needs.
	_sim._sim.state.pad.health = 60
	_sim.advanced.emit(_sim._sim.steps)
	var area: SafeArea = hud.get_node("SafeArea")
	var was_clear := area.clear_part
	var scroll := _control("OrderScroll")
	area.on_phone = true
	for factor: float in [1.0, 2.0]:
		TextSize.apply(tree, factor)
		for size in SIZES:
			var strip := Vector2i(0, 40) if size.y > size.x else Vector2i(40, 0)
			area.clear_part = func() -> Rect2i: return Rect2i(strip, size - strip)
			tree.root.size = size
			area._fit_screen()
			orders.clear()
			orders.toggle_crew(1)
			await _frames(14)
			var when := "at %s, %d%% text" % [size, factor * 100]
			await _check_fit(["Shelter", "RepairPad", "RepairShield", "Build"], factor == 1.0, "a crew " + when)
			(_control("Build") as Button).pressed.emit()
			await _frames(14)
			await _check_fit(OFFERS + (["CloseBuild"] as Array[String]), factor == 1.0, "the list " + when)
			_check(_control("CloseBuild").global_position.y <= scroll.get_global_rect().end.y - 48, "nobody scrolls to Cancel: " + when)
			(_control("CloseBuild") as Button).pressed.emit()
			await _frames()
			_check(_control("CloseBuild").size.x < 160 * factor, "Cancel is as wide as its word: " + when)
			_check(orders.chosen_crew() == 1 and _shown("Shelter"), "the orders come back: " + when)
	TextSize.apply(tree, 1.0)
	area.on_phone = false
	area.clear_part = was_clear
	area._fit_screen()
	(_control("Build") as Button).pressed.emit()
	await _press_key(KEY_V)
	_check(orders.placing != null and not _shown("CloseBuild"), "keys work from the list on a small screen")
	tree.root.size = Vector2i(1280, 720)


func _check_fit(parts: Array[String], whole: bool, when: String) -> void:
	var scroll := _control("OrderScroll") as ScrollContainer
	var safe := (hud.get_node("SafeArea/Rows") as Control).get_global_rect().grow(1)
	var needed := _control("OrderBar").get_combined_minimum_size().y
	if whole:
		_check(scroll.size.y >= needed, "nothing scrolls: %s, %d of %d" % [when, scroll.size.y, needed])
	for part in parts:
		var button := _control(part)
		_check(button.is_visible_in_tree(), "%s shows: %s" % [part, when])
		scroll.ensure_control_visible(button)
		await tree.process_frame
		var rect := button.get_global_rect()
		_check(rect.size.x >= 48 and rect.size.y >= 48, "%s is finger sized: %s" % [part, when])
		_check(safe.encloses(rect), "%s is inside the safe area: %s, %s in %s" % [part, when, rect, safe])
		_check(scroll.get_global_rect().grow(1).encloses(rect), "%s can be reached: %s" % [part, when])


func _run_with(sim: MenuSim) -> MenuSim:
	_sim.make_sim = func() -> Object: return sim
	_sim.start(1)
	_sim.set_paused(false)
	_sim.set_paused(true)
	hud.notice.hide()
	orders.clear()
	return sim


func _shown(part: String) -> bool:
	var control := _control(part)
	return control != null and control.is_visible_in_tree()


func _frames(count := 3) -> void:
	for frame in count:
		await tree.process_frame
