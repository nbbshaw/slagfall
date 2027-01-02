extends "screen_test.gd"
## Placing a ground gun, having a crew set it up, and moving it.

const SIZES: Array[Vector2i] = [Vector2i(360, 640), Vector2i(640, 360)]
const FREE := Vector2i(11264, 7168)
const OTHER := Vector2i(6144, 10240)
const TAKEN := Vector2i(12288, 9472)


## A gun is a building with more to it.
class GunSim:
	extends FakeSim

	func _init() -> void:
		state["buildings"] = {"placed": [], "kinds": [{"kind": "ground_gun", "width": 2, "depth": 2,
				"price": {"metal": 10, "rare_metal": 0}, "build_seconds": 1, "max_health": 40, "damage_per_size": 20,
				"setup_seconds": 10, "reach": 2048, "damage_per_second": 10,
				"powder": {"goods": "powder", "goods_each": 5, "damage_per_second": 20}}]}
		state["waves"] = {"enemies": [], "coming": null, "here": null}

	func building_spot(_kind: String, x: int, y: int) -> Dictionary:
		return {"x": x, "y": y, "tile_x": x / 256, "tile_y": y / 256, "width": 2, "depth": 2,
				"refused": "tile_taken" if Vector2(x, y).distance_to(TAKEN) < 600 else null}

	func move_spot(_building: int, x: int, y: int) -> Dictionary:
		return building_spot("ground_gun", x, y)

	func use_powder() -> void:
		var kind: Dictionary = state.buildings.kinds[0]
		state.buildings = state.buildings.merged({"kinds": [kind.merged({"powder": {"goods": "powder", "goods_each": 5, "damage_per_second": 20}})]}, true)

	func add(what := {}) -> void:
		state.buildings = state.buildings.merged({"placed": [{"id": 9, "kind": "ground_gun", "x": FREE.x, "y": FREE.y,
				"tile_x": FREE.x / 256, "tile_y": FREE.y / 256, "width": 2, "depth": 2, "health": 40, "max_health": 40,
				"ready_at_step": 0, "refund": 30, "setup_steps_left": 200, "carried_by": null, "target": null}.merged(what, true)]}, true)

	func send(sent: Dictionary) -> Array:
		command = sent
		if sent.type == "place_building":
			add()
			return [{"type": "building_placed", "step": steps, "building": 9, "kind": sent.kind, "x": sent.x, "y": sent.y,
					"ready_at_step": steps}]
		return []


func test_a_new_gun_asks_for_a_crew() -> void:
	var sim := _new_gun_run()
	await _frames()
	await _tap_in_build("Kind_ground_gun")
	await _frames()
	await _tap(_at(FREE))
	await _frames()
	_check("32 metres" in _text("PlacingWords") and "crew" in _text("PlacingWords"), "the place says how far it shoots: " + _text("PlacingWords"))
	_check("nests" not in _text("PlacingWords") and "nests of the hive" in GunWords.about(_feature()._kind, false, true), "and names nests only where the hive lives")
	_check((_feature()._preview as GunShape)._reach_ring.visible, "and a ring shows it")
	await _tap(_centre("BuildHere"))
	await _frames()
	_check(sim.command.get("type") == "place_building" and "Choose the crew" in _text("Notice"), "it asks for a crew: " + _text("Notice"))
	await _tap(_centre("Crew2"))
	await _frames()
	_check(sim.command.get("type") == "set_up_building" and sim.command.crew == 2 and sim.command.building == 9, "the crew goes: %s" % sim.command)


func test_a_place_where_it_hits_nothing() -> void:
	var sim := _new_gun_run()
	var warning := tr("guns.path_out_of_reach").format({"metres": 32})
	var wave := {"fall": 3, "last_stand": false, "timing": "in_calm", "kind": "marcher", "count": 3, "to_come": 3, "left": 3,
			"route": [{"x": 128, "y": OTHER.y}, {"x": OTHER.x, "y": OTHER.y}, {"x": 8192, "y": 8192}]}
	sim.state.waves = {"enemies": [], "here": null, "coming": wave}
	_show(sim)
	await _tap_in_build("Kind_ground_gun")
	await _tap(_at(FREE))
	await _frames()
	_check(_text("PlacingWords").begins_with(warning), "the path comes from the other side: " + _text("PlacingWords"))
	_check(not (_control("BuildHere") as Button).disabled, "a warning, not a refusal")
	_check(warning in _feature().words_at("place", FREE), "the list says it too")
	await _tap(_at(OTHER))
	await _frames()
	_check("fits here" in _text("PlacingWords") and warning not in _text("PlacingWords"), "beside the path all is well: " + _text("PlacingWords"))
	orders.clear()
	await _tap_in_build("Kind_ground_gun")
	await _move_mouse(_at(FREE))
	_look_at_preview()
	await _click(_at(FREE))
	_check(sim.command.is_empty() and not _feature()._marked.is_empty(), "one click with a mouse does not pay for such a place")
	orders.clear()
	var kind: Dictionary = sim.state.buildings.kinds[0]
	var spot := sim.building_spot("ground_gun", FREE.x, FREE.y)
	var nest := {"x": FREE.x + 2000, "y": FREE.y, "health": 5}
	for case: Array in [[{}, true], [{"waves": {"enemies": [], "here": null, "coming": null}}, false],
			[{"waves": {"enemies": [], "here": wave, "coming": null}}, true], [{"hive": {"nests": [nest]}}, false],
			[{"hive": {"nests": [nest.merged({"health": 0}, true)]}}, true]]:
		_check(GunWords.out_of_reach(kind, spot, sim.state.merged(case[0], true)).is_empty() != case[1], "with %s" % case[0])
	# It ends at the edge of the pad, so what is behind the pad is further away than its middle.
	var behind := Vector2(8192 + 2000, 8192)
	_check(WaveRoute.distance_to([{"x": 128, "y": 8192}, {"x": 8192, "y": 8192}], behind, 640) == 2640.0, "machines stop at the pad")


func test_a_gun_says_how_it_is() -> void:
	var sim := _new_gun_run()
	sim.add()
	_show(sim)
	var shape: GunShape = _feature()._shapes[9]
	_check("Not set up" in shape.label.text and shape._top.rotation.x < 0.0, "the map shows that it needs a crew")
	await _tap(_at(FREE))
	await _frames()
	_check("A crew has to set it up" in _text("PlacingWords"), "so does the panel: " + _text("PlacingWords"))
	_check(_shown("SetUpGun") and _shown("MoveGun") and not _shown("RepairBuilding"), "with what can be done")
	_check(shape._reach_ring.visible, "a chosen gun shows its reach")
	sim.add({"setup_steps_left": 0})
	_show(sim)
	_check("Ready to shoot" in _text("PlacingWords") and not _shown("SetUpGun"), "ready: " + _text("PlacingWords"))
	_check(shape.label.text.is_empty() and is_zero_approx(shape._top.rotation.x), "and without words on the map")
	sim.state.waves = sim.state.waves.merged({"enemies": [{"id": 4, "kind": "marcher", "x": FREE.x + 1000, "y": FREE.y,
			"at_pad": false, "health": 100, "max_health": 100}]}, true)
	sim.add({"setup_steps_left": 0, "target": 4})
	_show(sim)
	_check("shooting" in _text("PlacingWords"), "it says when it shoots")
	_check((shape._top.global_basis * Vector3.FORWARD).is_equal_approx(Vector3.RIGHT), "and points at the enemy")
	_check(not shape._drum.visible, "without powder it has no drum")
	sim.add({"setup_steps_left": 0, "target": 4, "powder": {"on": true, "loaded": true}})
	_show(sim)
	_check("Powder loaded: 2× damage." in _text("PlacingWords") and shape._drum.visible, "a loaded one says and shows it: " + _text("PlacingWords"))
	_check(shape.solids().has("top loaded"), "its shadow is another one")
	sim.state.outcome = "pad_lost"
	_show(sim)
	_check(not shape._drum.visible, "once the run is over, nothing is loaded")
	sim.state.outcome = null
	sim.add({"setup_steps_left": 200, "carried_by": 1})
	_show(sim)
	_check("Crew" in _text("PlacingWords") or "is taking it" in _text("PlacingWords"), "somebody carries it: " + _text("PlacingWords"))
	_check(not _shown("SetUpGun"), "and sets it up there without another order")
	sim.add({"health": 0})
	_show(sim)
	_check("Broken" in _text("PlacingWords") and "set it up" not in _text("PlacingWords"), "a broken one needs repair first")
	_check(_shown("RepairBuilding") and not shape._top.visible, "which it offers")


func test_moving() -> void:
	var sim := _new_gun_run()
	sim.add({"setup_steps_left": 0})
	_show(sim)
	await _tap(_at(FREE))
	await _frames()
	await _tap(_centre("MoveGun"))
	await _frames()
	_check(orders.placing == _feature() and "new place" in _text("PlacingWords"), "Move waits for a place: " + _text("PlacingWords"))
	_check(not (_control("Kind_ground_gun") as Button).button_pressed, "nobody takes it for a new gun")
	await _tap(_at(TAKEN))
	await _frames()
	_check((_control("BuildHere") as Button).disabled, "a taken place is refused")
	await _tap(_at(OTHER))
	await _frames()
	_check("can move here" in _text("PlacingWords") and _text("BuildHere") == tr("guns.move_here"), "a free one is not: " + _text("PlacingWords"))
	await _tap(_centre("BuildHere"))
	await _frames()
	_check(sim.command.is_empty() and "move it" in _text("Notice"), "then it asks for a crew: " + _text("Notice"))
	await _tap(_centre("Crew3"))
	await _frames()
	_check(sim.command.get("type") == "move_building" and sim.command.crew == 3 and sim.command.building == 9
			and Vector2i(sim.command.x, sim.command.y).distance_to(OTHER) < 3.0, "the crew moves it: %s" % sim.command)
	await _tap_in_build("Kind_ground_gun")
	await _frames()
	_check(_text("BuildHere") == tr("buildings.build_here"), "a new gun is built again, not moved")
	orders.clear()
	sim.state.buildings.placed[-1]["reach"] = 9999
	_show(sim)
	await _tap(_at(FREE))
	await _frames()
	await _tap(_centre("MoveGun"))
	await _tap(_at(OTHER))
	await _frames()
	_check(_feature()._kind.reach == 9999 and (_feature()._preview as GunShape)._far == 9999, "a gun with a long barrel keeps its reach in the preview")


func test_a_crew_and_a_tap() -> void:
	var sim := _new_gun_run()
	sim.add()
	_show(sim)
	orders.toggle_crew(1)
	await _tap(_at(FREE))
	_check(sim.command.get("type") == "set_up_building" and sim.command.crew == 1, "a chosen crew sets it up")
	sim.add({"health": 0})
	_show(sim)
	orders.clear()
	orders.toggle_crew(1)
	await _tap(_at(FREE))
	_check(sim.command.get("type") == "repair_building", "but repairs a broken one first")
	sim.add({"setup_steps_left": 0})
	_show(sim)
	sim.command = {}
	orders.clear()
	orders.toggle_crew(1)
	await _tap(_at(FREE))
	_check(sim.command.get("type") == "move_crew", "beside one that is ready, it only stands guard: %s" % sim.command)


func test_moving_by_keys() -> void:
	var sim := _new_gun_run()
	sim.add({"setup_steps_left": 0})
	_show(sim)
	await _press_key(KEY_H)
	_check("Choose a gun first" in _text("Notice"), "nothing is chosen")
	orders.pick(_feature().things(sim.snapshot())[0].merged({"feature": _feature()}))
	await _press_key(KEY_H)
	orders.pick({"kind": "place", "id": 0, "x": OTHER.x, "y": OTHER.y})
	_feature()._shown_at -= BuildingsFeature.TOO_SOON
	orders.pick({"kind": "place", "id": 0, "x": OTHER.x, "y": OTHER.y})
	await _press_key(KEY_1)
	await _frames()
	_check(sim.command.get("type") == "move_building" and sim.command.crew == 1, "keys do it all: %s" % sim.command)


func test_a_gun_that_moved_is_drawn_there() -> void:
	var sim := _new_gun_run()
	sim.add()
	_show(sim)
	sim.add({"x": OTHER.x, "y": OTHER.y})
	_show(sim)
	_check(_feature()._shapes[9].position.is_equal_approx(Ground.to_world(OTHER.x, OTHER.y)), "at its new place")


func test_enemies_break_one() -> void:
	var sim := _new_gun_run()
	sim.add({"health": 0})
	_show(sim)
	_sim.event_received.emit({"type": "enemy_hit_building", "step": 1, "enemy": 4, "building": 9, "x": 0, "y": 0, "damage": 5, "health": 0})
	_check("Machines broke: Ground gun" in _text("Notice"), "the player hears of it: " + _text("Notice"))


func test_loading_with_powder() -> void:
	var sim := _new_gun_run()
	sim.add({"setup_steps_left": 0})
	_show(sim)
	await _tap(_at(FREE))
	await _frames()
	_check(_shown("MoveGun") and not _shown("LoadGun"), "no switch without powder")
	sim.use_powder()
	sim.add({"setup_steps_left": 0, "powder": {"on": true, "loaded": false}})
	_show(sim)
	_check(_text("LoadGun") == "Powder:\non" and (_control("LoadGun") as Button).button_pressed, "a switch that is on: " + _text("LoadGun"))
	_check("Loads 5 powder a wave: 2× damage" in _text("PlacingWords"), "with what it does: " + _text("PlacingWords"))
	await _tap(_centre("LoadGun"))
	_check(sim.command.get("type") == "set_gun_powder" and sim.command.building == 9 and not sim.command.on, "a press turns it off: %s" % sim.command)
	sim.add({"setup_steps_left": 0, "powder": {"on": false, "loaded": false}})
	_show(sim)
	_check("off" in _text("LoadGun") and not (_control("LoadGun") as Button).button_pressed, "and it says so: " + _text("LoadGun"))
	_check("Loads" not in _text("PlacingWords"), "so do the words: " + _text("PlacingWords"))
	await _press_key(KEY_SLASH)
	_check(sim.command.on, "and a key turns it on again: %s" % sim.command)
	sim.add({"powder": {"on": true, "loaded": false}})
	_show(sim)
	_check(_shown("SetUpGun") and _shown("LoadGun") and "Loads" not in _text("PlacingWords"), "one that is not set up says nothing of loading")
	orders.look_closer(true)
	_feature().show_event({"type": "gun_powder_set", "step": 1, "building": 9, "on": false})
	_check(_text("Notice") == "Powder: off", "the key answers without the switch too: " + _text("Notice"))
	orders.clear()
	await _press_key(KEY_SLASH)
	_check("Choose a gun first" in _text("Notice"), "and asks for a gun: " + _text("Notice"))


func test_buttons_stay_where_they_are() -> void:
	var sim := _new_gun_run()
	sim.use_powder()
	var places := {}
	for state: Dictionary in [{"health": 20, "setup_steps_left": 0}, {"setup_steps_left": 0}, {"setup_steps_left": 100}, {"health": 0}]:
		sim.add(state.merged({"powder": {"on": true, "loaded": false}}))
		_show(sim)
		if places.is_empty():
			await _tap(_at(FREE))
		await _frames(6)
		for part: String in ["MoveGun", "LoadGun", "RemoveBuilding"]:
			var place := _control(part).get_global_rect()
			var was: Rect2 = places.get_or_add(part, place)
			_check(place.get_center().distance_to(was.get_center()) <= 1.0, "%s stays: %s, %s, %s" % [part, state, was, place])
	sim.add({"setup_steps_left": 0, "powder": {"on": true, "loaded": false}})
	_show(sim)
	await _frames()
	sim.command = {}
	await _tap(_centre("RepairBuilding"))
	_check(sim.command.is_empty() and "not damaged" in _text("Notice"), "the grey one says why: " + _text("Notice"))


func test_too_little_powder() -> void:
	var sim := _new_gun_run()
	sim.add({"setup_steps_left": 0})
	_show(sim)
	var feature := _feature()
	var missed := {"type": "gun_not_loaded", "step": 50, "building": 9, "x": FREE.x, "y": FREE.y}
	feature.show_event({"type": "wave_started", "step": 50, "timing": "in_calm", "count": 3})
	feature.show_event(missed)
	_check("to load a gun" in _text("Notice"), "one gun: " + _text("Notice"))
	feature.show_event(missed)
	_check("to load 2 guns" in _text("Notice"), "two guns: " + _text("Notice"))
	hud.notice.hide()
	feature.show_event({"type": "phase_started", "step": 90, "phase": "warning"})
	_check(feature.report(false).is_empty(), "the next fall starts afresh: " + feature.report(false))
	feature.show_event({"type": "wave_started", "step": 90, "timing": "in_fall", "count": 3})
	feature.show_event(missed.merged({"step": 90}, true))
	_check(not hud.notice.visible and "to load a gun" in feature.report(false), "as the warning begins, only the report says it: " + feature.report(false))


func test_no_known_nest_in_reach() -> void:
	var sim := _new_gun_run()
	var kind: Dictionary = sim.state.buildings.kinds[0]
	var nest := {"id": 1, "x": FREE.x + kind.reach - 300, "y": FREE.y, "first": true, "health": 600, "max_health": 600,
			"eats_pile": null, "eats_at_step": null, "metal": 40, "rare_metal": 0}
	sim.state["hive"] = {"nests": [nest], "pods": null, "watcher": null, "tactics": [], "hit_radius": 512}
	sim.state.erase("waves")
	_show(sim)
	await _frames()
	await _tap_in_build("Kind_ground_gun")
	await _frames()
	_check("known nest" not in _text("PlacingWords"), "nothing is said before a place is chosen")
	await _tap(_at(FREE))
	await _frames()
	_check("No known nest" not in _text("PlacingWords"), "a nest in reach counts: " + _text("PlacingWords"))
	nest.x += 600
	_show(sim)
	await _frames()
	_check(_text("PlacingWords").begins_with("No known nest within 32 metres. "), "one further off does not: " + _text("PlacingWords"))
	_check(not (_control("BuildHere") as Button).disabled, "and the gun can still stand there")
	_check("No known nest" in _feature().words_at("place", FREE), "the list says it too")
	var spot := {"x": FREE.x, "y": FREE.y, "refused": null}
	var words := func(nests: Array, more := {}) -> String:
		return GunWords.out_of_reach(kind, spot, {"hive": {"nests": nests}}.merged(more))
	_check(words.call([nest.merged({"x": FREE.x + kind.reach}, true)]) == "", "one at the very edge counts")
	_check(words.call([nest.merged({"x": FREE.x + kind.reach + 1}, true)]) != "", "and one just outside does not")
	_check(words.call([]) != "", "the same while no nest is found")
	_check(words.call([nest.merged({"health": 0}, true)]) == "", "nothing once every known nest is broken")
	_check(words.call([nest], {"waves": {"here": null, "coming": null}}) == "", "nor where machines attack")
	_check(GunWords.out_of_reach(kind, spot, {}) == "", "nor without the hive")


func test_every_word_is_there() -> void:
	for key: String in ["screen.refused.already_set_up", "screen.refused.cannot_move", "screen.crew.task.set_up_building",
			"screen.crew.task.move_building", "screen.crew.finished.set_up", "screen.crew.finished.building_moved",
			"screen.crew.finished.place_taken", "screen.crew.finished.other_order", "accessibility.crew.set_up_building",
			"accessibility.crew.move_building", "buildings.kind.ground_gun"]:
		_check(tr(key) != key, "there are words for " + key)


func test_fits_every_phone() -> void:
	var sim := _new_gun_run()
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
			for what: String in ["new", "damaged", "move", "nothing in reach", "no nest in reach", "powder", "powder, loaded", "powder, damaged"]:
				orders.clear()
				var state := {"health": 20, "setup_steps_left": 0} if "damaged" in what else {"setup_steps_left": 0} if "powder" in what else {}
				if "powder" in what:
					sim.use_powder()
					state.powder = {"on": true, "loaded": "loaded" in what}
				if "loaded" in what:
					state.target = 4
				sim.add(state)
				_show(sim)
				orders.pick(_feature().things(sim.snapshot())[0].merged({"feature": _feature()}))
				var parts: Array[String] = ["SetUpGun", "MoveGun", "RemoveBuilding", "Cancel"]
				if "damaged" in what:
					parts[0] = "RepairBuilding"
				elif "powder" in what:
					parts[0] = "RepairBuilding"
				elif what == "move":
					_feature()._press_move()
					orders.pick({"kind": "place", "id": 0, "x": OTHER.x, "y": OTHER.y})
					parts = ["BuildHere", "Cancel"]
				elif what == "nothing in reach":
					orders.clear()
					sim.state.waves = {"enemies": [], "here": null, "coming": {"fall": 3, "last_stand": false, "timing": "in_calm", "kind": "marcher",
							"count": 3, "to_come": 3, "left": 3, "route": [{"x": 128, "y": 15000}, {"x": 8192, "y": 8192}]}}
					_show(sim)
					(_control("Kind_ground_gun") as Button).pressed.emit()
					orders.pick({"kind": "place", "id": 0, "x": FREE.x, "y": FREE.y})
					_check(tr("guns.path_out_of_reach").format({"metres": 32}) in _text("PlacingWords"), "it warns: " + _text("PlacingWords"))
					sim.state.waves = {"enemies": [], "here": null, "coming": null}
					parts = ["BuildHere", "Cancel"]
				elif what == "no nest in reach":
					orders.clear()
					var waves: Variant = sim.state.get("waves")
					sim.state.erase("waves")
					sim.state.hive = {"nests": [], "pods": null, "watcher": null, "tactics": [], "hit_radius": 512}
					_show(sim)
					(_control("Kind_ground_gun") as Button).pressed.emit()
					orders.pick({"kind": "place", "id": 0, "x": FREE.x, "y": FREE.y})
					_check("No known nest" in _text("PlacingWords"), "it warns: " + _text("PlacingWords"))
					sim.state.erase("hive")
					sim.state.waves = waves
					parts = ["BuildHere", "Cancel"]
				if "powder" in what:
					parts.append("LoadGun")
				await _frames(14)
				await _check_fit(parts, factor == 1.0, "%s at %s, %d%% text" % [what, size, factor * 100])
	TextSize.apply(tree, 1.0)
	area.on_phone = false
	area.clear_part = was_clear
	area._fit_screen()
	tree.root.size = Vector2i(1280, 720)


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
		_check(safe.encloses(rect) and _row_of(button).get_global_rect().grow(1).encloses(rect), "%s can be reached: %s" % [part, when])


func _new_gun_run() -> GunSim:
	_sim.make_sim = func() -> Object: return GunSim.new()
	_sim.start(1)
	_sim.set_paused(false)
	_sim.set_paused(true)
	hud.notice.hide()
	orders.clear()
	return _sim._sim


func _show(sim: GunSim) -> void:
	_sim.advanced.emit(sim.steps)


func _feature() -> BuildingsFeature:
	for feature in screen.get_node("Features").get_children():
		if feature is BuildingsFeature:
			return feature
	return null


func _at(place: Vector2i) -> Vector2:
	return _on_screen(place.x, place.y)


func _shown(part: String) -> bool:
	var control := _control(part)
	return control != null and control.is_visible_in_tree()


func _frames(count := 3) -> void:
	for frame in count:
		await tree.process_frame
