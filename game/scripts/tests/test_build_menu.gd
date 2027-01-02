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


func test_build_is_always_there() -> void:
	_run_with(MenuSim.new(true))
	await _frames()
	var place := _control("Build").get_global_rect()
	_check(_shown("Build") and not _shown("Beacon") and not _shown("BuildShield"), "one button, whatever there is to build")
	await _tap_in_build("Beacon")
	_check(orders.choice == Orders.Choice.PLACE, "what it offers starts at once")
	_run_with(MenuSim.new())
	await _frames()
	_check(_control("Build").get_global_rect() == place, "it stays where it is when more comes")
	await _tap(_centre("Build"))
	await _frames()
	_check(_shown("BuildShield"), "a new shield is one press away")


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


## The stand-in has few things to build. These make the list long enough for groups.
func _run_with_many() -> MenuSim:
	var sim := MenuSim.new()
	sim.state.buildings.kinds = ["sulphur_drill", "powder_workshop", "ground_gun", "power_generator"].map(
			func(kind: String) -> Dictionary: return sim._kind(kind, 10, 0))
	return _run_with(sim)


func _offers_in_view() -> Array:
	return hud.orders.menu.offers().filter(func(button: Button) -> bool: return button.is_visible_in_tree()).map(
			func(button: Button) -> String: return button.name)


func test_short_list_has_no_groups() -> void:
	_run_with(MenuSim.new())
	await _tap(_centre("Build"))
	await _frames()
	_check(_offers_in_view() == ["Belt", "BuildShield", "Beacon", "Walls", "Kind_shed", "Kind_drill"], "all six show at once: %s" % [_offers_in_view()])
	_check(not _shown("Group_supply"), "without buttons for groups")


func test_long_list_shows_one_group_at_a_time() -> void:
	_run_with_many()
	await _frames()
	_check(not _shown("Group_supply"), "no groups while the list is closed")
	orders.toggle_crew(1)
	await _tap(_centre("Build"))
	await _frames()
	_check(_offers_in_view() == ["BuildShield", "Beacon", "Walls"], "first what protects: %s" % [_offers_in_view()])
	var places := _tab_places()
	for spec: Array in [["supply", ["Kind_sulphur_drill", "Kind_powder_workshop", "Belt"]], ["fight", ["Kind_ground_gun"]],
			["power", ["Kind_power_generator"]], ["defend", ["BuildShield", "Beacon", "Walls"]]]:
		await _tap(_centre("Group_" + spec[0]))
		await _frames()
		_check(_offers_in_view() == spec[1], "%s has %s" % [spec[0], _offers_in_view()])
		_check(_tab_places() == places, "the groups keep their places")
		for group: StringName in BuildMenu.GROUPS:
			_check(_pressed("Group_" + group) == (group == spec[0]), "only %s is marked" % spec[0])
		_check(orders.chosen_crew() == 1, "the crew stays chosen")
	await _tap(_centre("Group_fight"))
	await _tap(_centre("Group_fight"))
	await _frames()
	_check(_pressed("Group_fight") and _shown("Kind_ground_gun"), "a second press changes nothing")
	await _tap(_centre("Kind_ground_gun"))
	await _frames()
	_check(orders.placing != null and not _shown("Group_fight"), "a thing closes it")
	await _tap(_centre("Cancel"))
	await _tap(_centre("Build"))
	await _frames()
	_check(_shown("Kind_ground_gun"), "it opens where the player left it")
	_run_with_many()
	await _tap(_centre("Build"))
	await _frames()
	_check(_shown("BuildShield") and not _shown("Kind_ground_gun"), "a new run starts with what protects")


## Something may be offered only in the calm.
func test_groups_stay_when_an_offer_ends() -> void:
	var sim := _run_with_many()
	await _tap(_centre("Build"))
	await _frames()
	var places := _tab_places()
	sim.state.buildings.kinds = sim.state.buildings.kinds.slice(0, 2)
	_sim.advanced.emit(sim.steps)
	await _frames()
	_check(_tab_places() == places and places.size() == 4, "the buttons stay")
	hud.notice.hide()
	await _click(_centre("Group_power"))
	_check(_text("Notice") == tr("buildings.group.nothing_now"), "an empty one says why: " + _text("Notice"))
	_check(_shown("BuildShield"), "and the open group stays")


## On a large window the list stands in the middle, and its groups must not stay at the left.
func test_groups_line_up_with_the_list() -> void:
	_run_with_many()
	for size: Vector2i in [Vector2i(360, 640), Vector2i(1280, 720), Vector2i(1920, 1080), Vector2i(2560, 1494)]:
		tree.root.size = size
		hud.orders.menu.close()
		await _frames(14)
		# Large windows are scaled, so a tap at a layout position would miss.
		hud.orders.menu.opener.pressed.emit()
		for group: StringName in BuildMenu.GROUPS:
			(_control("Group_" + group) as Button).pressed.emit()
			await _frames(14)
			var list := _around(hud.orders.menu.offers())
			var groups := _around(hud.orders.menu.tabs.values())
			_check(absf(list.get_center().x - groups.get_center().x) <= 2.0 or absf(list.position.x - groups.position.x) <= 2.0,
					"%s lines up at %s: %s, %s" % [group, size, list, groups])
	tree.root.size = Vector2i(1280, 720)


func _around(buttons: Array) -> Rect2:
	var shown := buttons.filter(func(button: Button) -> bool: return button.is_visible_in_tree())
	return shown.reduce(func(all: Rect2, button: Button) -> Rect2: return all.merge(button.get_global_rect()), shown[0].get_global_rect())


func test_more_closes_the_list_and_its_groups() -> void:
	_run_with_many()
	for spec: Array in [[Vector2i(360, 640), 1.0], [Vector2i(640, 360), 2.0], [Vector2i(1280, 720), 1.0]]:
		tree.root.size = spec[0]
		TextSize.apply(tree, spec[1])
		await _frames(14)
		await _tap(_centre("Build"))
		await _frames()
		_check(_shown("Group_fight"), "the groups show at %s" % spec[0])
		await _tap(_centre("More"))
		await _frames(14)
		_check(hud.setup.visible and _tab_places().is_empty() and not hud.orders.menu.visible, "More closes the list and its groups at %s" % spec[0])
		await _tap(_centre("More"))
		await _frames(14)
		_check(not hud.setup.visible and not _shown("Group_fight") and not _pressed("Build"), "and it stays closed at %s" % spec[0])
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)


func test_keys_reach_every_group() -> void:
	_run_with_many()
	for one: Array in [[KEY_V, "Beacon"], [KEY_J, "Belt"], [KEY_G, "Kind_sulphur_drill"]]:
		await _press_key(one[0])
		_check(orders.placing != null and (_control(one[1]) as Button).button_pressed, "the key for " + one[1])


## Whoever adds something to build also gives it a group.
func test_everything_has_a_group() -> void:
	var named: Array = []
	for group: StringName in BuildMenu.GROUPS:
		named.append_array(BuildMenu.GROUPS[group])
		_check(tr("buildings.group." + group) != "buildings.group." + group, "%s has a name" % group)
	for file in DirAccess.get_files_at("res://data"):
		if file.ends_with(".json"):
			for kind in _kinds_in(JSON.parse_string(FileAccess.get_file_as_string("res://data/" + file))):
				_check(StringName(kind) in named, "%s in %s has a group in build_menu.gd" % [kind, file])
	for button in hud.orders.menu.offers():
		if not button.has_meta(&"kind"):
			_check(button.name in named, "%s has a group in build_menu.gd" % button.name)


func _kinds_in(data: Variant) -> Array:
	var found: Array = []
	if data is Dictionary:
		if data.get("building") is Dictionary and data.building.has("name"):
			found.append(data.building.name)
		for part: Variant in data.values():
			found.append_array(_kinds_in(part))
	elif data is Array:
		for part: Variant in data:
			found.append_array(_kinds_in(part))
	return found


func _tab_places() -> Dictionary:
	var places := {}
	for tab: Button in hud.orders.menu.tabs.values():
		if tab.is_visible_in_tree():
			places[tab.name] = tab.get_global_rect()
	return places


func test_groups_fit_every_phone() -> void:
	_run_with_many()
	for spec: Array in [[Vector2i(360, 640), 1.0], [Vector2i(360, 640), 1.3], [Vector2i(360, 640), 2.0], [Vector2i(640, 360), 1.0],
			[Vector2i(640, 360), 2.0], [Vector2i(916, 411), 1.0], [Vector2i(412, 915), 1.0], [Vector2i(1280, 720), 1.0]]:
		tree.root.size = spec[0]
		TextSize.apply(tree, spec[1])
		hud.notice.hide()
		var when := "at %s, %d%% text" % [spec[0], spec[1] * 100]
		hud.orders.menu.close()
		orders.clear()
		await _frames(14)
		var usual := _bar_places()
		hud.orders.menu._press()
		for group: StringName in BuildMenu.GROUPS:
			(_control("Group_" + group) as Button).pressed.emit()
			await _frames(14)
			for button: Button in usual:
				_check(button.is_visible_in_tree() and button.global_position == usual[button], "%s stays put %s" % [button.name, when])
			for tab: Button in hud.orders.menu.tabs.values():
				_check(hud.safe_part().grow(1.0).encloses(tab.get_global_rect()), "%s is whole %s" % [tab.name, when])
				_check(tab.size.x >= 48.0 and tab.size.y >= 48.0, "%s is large enough for a finger %s" % [tab.name, when])
				_check(tab.get_global_rect() in hud.covers(), "%s covers the map %s" % [tab.name, when])
			for offer: String in _offers_in_view():
				await _check_fit([offer] as Array[String], spec[1] == 1.0, when)
				_check(_control(offer).get_global_rect().end.y <= _control("Group_supply").get_global_rect().position.y + 1.0
						, "%s lies above the groups %s" % [offer, when])
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)


## The buttons that show before the list is open, without Cancel, which shares its place.
func _bar_places() -> Dictionary[Button, Vector2]:
	var places := _button_places()
	places.erase(hud.orders._cancel)
	places.erase(hud.orders.unfold)
	return places


func test_closes_after_a_choice() -> void:
	_run_with(MenuSim.new())
	await _frames()
	await _tap(_centre("Build"))
	await _frames()
	await _tap_in_build("Beacon")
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
	for start: Callable in [func() -> void: await _tap_in_build("Beacon"),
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


func test_grey_offers_give_their_real_reason() -> void:
	var sim := _run_with(MenuSim.new())
	sim.state.metal = 500
	for spec: Array in [
			["calm", "Kind_drill", "screen.refused.not_enough_rare_metal"],
			["warning", "Walls", "walls.not_now"], ["fall", "Walls", "walls.not_now"],
			["fall", "Beacon", "beacon.not_now"], ["salvage", "Beacon", "beacon.not_now"],
			["fall", "Belt", "screen.refused.not_now"], ["salvage", "Belt", "screen.refused.not_now"]]:
		sim.state.phase = spec[0]
		_sim.advanced.emit(sim.steps)
		hud.orders.menu.close()
		(_control("Build") as Button).pressed.emit()
		await _frames()
		hud.notice.hide()
		await _click(_centre(spec[1]))
		_check(_text("Notice") == tr(spec[2]) and _text("Notice") != spec[2], "%s in %s: %s" % [spec[1], spec[0], _text("Notice")])
	sim.state.metal = 0
	for phase: String in ["calm", "warning", "fall", "salvage"]:
		sim.state.phase = phase
		_sim.advanced.emit(sim.steps)
		for button: Button in hud.orders.menu.offers():
			_check(not button.disabled or not button.get_meta(&"why", "").is_empty(), "%s has a reason in %s" % [button.name, phase])


func test_large_words_about_a_place_leave_the_map() -> void:
	_run_with(MenuSim.new())
	for spec: Array in [[Vector2i(640, 360), 2.0, 1], [Vector2i(360, 640), 2.0, 2], [Vector2i(916, 411), 1.0, 0]]:
		tree.root.size = spec[0]
		TextSize.apply(tree, spec[1])
		await _frames()
		var panel: BuildPanel = screen.find_children("*", "BuildPanel", true, false)[0]
		panel.show_place("Ground gun fits here. Shoots machines up to 40 metres away, and nothing that flies. It stays where it is until you move it, and costs nothing to keep.", true)
		await _frames()
		_check(spec[2] == 0 and panel._words.max_lines_visible < 0 or panel._words.get_visible_line_count() == spec[2], "%s at %d%%: %d lines" % [spec[0], spec[1] * 100, panel._words.get_visible_line_count()])
		if spec[2] > 0:
			var free := panel.get_global_rect().position.y - hud._top.get_global_rect().end.y
			_check(free >= 64.0, "there is map to tap at %s: %d units" % [spec[0], free])
			await _click(panel._words_panel.get_global_rect().get_center())
			await _frames()
			_check(panel._words.get_visible_line_count() > spec[2], "a tap shows the rest")
			await _click(panel._words_panel.get_global_rect().get_center())
			await _frames()
			_check(panel._words.get_visible_line_count() == spec[2], "and another puts it away")
		panel.hide()
	TextSize.apply(tree, 1.0)


func test_gone_after_the_run() -> void:
	var sim := _run_with(MenuSim.new())
	(_control("Build") as Button).pressed.emit()
	sim.state = sim.state.merged({"outcome": "pad_lost"}, true)
	_sim.advanced.emit(sim.steps)
	_check((_control("Build") as Button).disabled and not _shown("Beacon") and not _control("BuildMenu").visible, "nothing to build")
	await _frames()
	hud.notice.hide()
	await _click(_centre("Build"))
	_check(_text("Notice") == tr("screen.refused.run_over"), "and it says why: " + _text("Notice"))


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
		var safe := hud.safe_part().grow(1.0)
		for button: Button in _button_places():
			_check(safe.encloses(button.get_global_rect()), "%s is whole at %s" % [button.name, when])
			_check(button.size.x >= 48.0 and button.size.y >= 48.0, "%s is large enough for a finger at %s: %s" % [button.name, when, button.size])
		# Nor does a choice move anything.
		var usual := _button_places()
		_damage(state, 100, 100)
		for choice: Callable in [orders.clear, orders.toggle_crew.bind(3), orders.pick.bind({"kind": "shield", "id": 1, "x": 8192, "y": 6000}), hud.orders.menu._press, hud.orders.menu.close]:
			choice.call()
			await _frames(6)
			var now := _button_places()
			for button: Button in usual:
				# Cancel and the orders for a crew may share a place.
				if button not in [hud.orders._cancel, hud.orders.unfold]:
					_check(now.get(button) == usual[button], "%s keeps its place whatever is chosen at %s: %s, %s" % [button.name, when, usual[button], now.get(button)])
		orders.clear()
		await _frames(6)
		# Nor what a crew is doing.
		usual = _button_places()
		for task: String in ["move", "gather", "repair_building", "shelter", "idle"]:
			for crew: Dictionary in state.crews:
				crew.task = task
			_sim.advanced.emit(_sim._sim.steps)
			await _frames(6)
			_check(_button_places() == usual, "nothing moves while the crews %s at %s" % [task, when])
	TextSize.apply(tree, 1.0)
	orders.clear()


func _damage(state: Dictionary, pad: int, shield: int) -> void:
	state.pad.health = pad
	state.shields[0].health = shield
	_sim.advanced.emit(_sim._sim.steps)


func _button_places() -> Dictionary[Button, Vector2]:
	var places: Dictionary[Button, Vector2] = {}
	for holder: Node in [hud.orders._actions, hud.orders.crews, hud.pace, hud.orders]:
		for button: Button in holder.find_children("*", "Button", false, false):
			if button.is_visible_in_tree():
				places[button] = button.global_position
	return places


func test_fits_every_phone() -> void:
	_run_with(MenuSim.new())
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
			orders.clear()
			orders.toggle_crew(1)
			await _frames(14)
			var when := "at %s, %d%% text" % [size, factor * 100]
			await _check_fit(["Shelter", "RepairPad", "RepairShield", "Build"], factor == 1.0, "a crew " + when)
			(_control("Build") as Button).pressed.emit()
			await _frames(14)
			await _check_fit(OFFERS + (["Cancel"] as Array[String]), factor == 1.0, "the list " + when)
			(_control("Cancel") as Button).pressed.emit()
			await _frames()
			_check(orders.chosen_crew() == 1 and _shown("Shelter"), "the orders come back: " + when)
	TextSize.apply(tree, 1.0)
	area.on_phone = false
	area.clear_part = was_clear
	area._fit_screen()
	(_control("Build") as Button).pressed.emit()
	await _press_key(KEY_V)
	_check(orders.placing != null and not _shown("BuildMenu"), "keys work from the list on a small screen")
	tree.root.size = Vector2i(1280, 720)


func test_dragging_a_panel_scrolls_it() -> void:
	_run_with(MenuSim.new())
	TextSize.apply(tree, 2.0)
	tree.root.size = Vector2i(360, 640)
	await _frames(14)
	var scroll := _control("OrderScroll") as ScrollContainer
	var camera_at := _camera.global_position
	(_control("Build") as Button).pressed.emit()
	await _frames(14)
	var at := _centre("BuildShield")
	await _touch(0, at, true)
	for step in 6:
		await _slide(0, at + Vector2(0, -15 * (step + 1)), Vector2(0, -15))
	await _touch(0, at + Vector2(0, -90), false)
	_check(scroll.scroll_vertical > 0, "a drag that starts on a button scrolls the orders")
	_check(not _pressed("BuildShield"), "the drag does not press the button")
	_check(_camera.global_position.is_equal_approx(camera_at), "the drag does not move the map")
	TextSize.apply(tree, 1.0)


func _check_fit(parts: Array[String], whole: bool, when: String) -> void:
	var scroll := _control("OrderScroll") as ScrollContainer
	var safe := (hud.get_node("SafeArea/Rows") as Control).get_global_rect().grow(1)
	var needed := _control("OrderPanels").get_combined_minimum_size().y
	if whole:
		_check(scroll.size.y >= needed, "nothing scrolls: %s, %d of %d" % [when, scroll.size.y, needed])
	for part in parts:
		var button := _control(part)
		_check(button.is_visible_in_tree(), "%s shows: %s" % [part, when])
		_scroll_to(button)
		await tree.process_frame
		var rect := button.get_global_rect()
		_check(rect.size.x >= 48 and rect.size.y >= 48, "%s is finger sized: %s" % [part, when])
		_check(safe.encloses(rect), "%s is inside the safe area: %s, %s in %s" % [part, when, rect, safe])
		_check(_row_of(button).get_global_rect().grow(1).encloses(rect), "%s can be reached: %s" % [part, when])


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
