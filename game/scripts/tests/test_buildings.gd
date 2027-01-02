extends "screen_test.gd"
## Choosing, placing, repairing and removing buildings, by every way to play.

const SIZES: Array[Vector2i] = [Vector2i(360, 640), Vector2i(640, 360), Vector2i(890, 400)]
## A free place, and one that is taken, in the simulation's units.
const FREE := Vector2i(11136, 7040)
const TAKEN := Vector2i(12288, 9472)
const LONG_REASON := "Nobody has seen that ground yet. Send a crew there first."


## Has two kinds, and refuses tiles near TAKEN.
class BuildSim:
	extends FakeSim

	func _init() -> void:
		state["buildings"] = {"kinds": [
			{"kind": "shed", "width": 1, "depth": 1, "price": {"metal": 10, "rare_metal": 0},
					"build_seconds": 5, "max_health": 60, "damage_per_size": 20},
			{"kind": "powder_workshop", "width": 3, "depth": 2, "price": {"metal": 20, "rare_metal": 5},
					"build_seconds": 10, "max_health": 100, "damage_per_size": 30}],
			"placed": []}

	func building_spot(kind: String, x: int, y: int) -> Dictionary:
		for one: Dictionary in state.buildings.kinds:
			if one.kind == kind:
				var tile_x := roundi(x / 256.0 - one.width / 2.0)
				var tile_y := roundi(y / 256.0 - one.depth / 2.0)
				var middle := Vector2(tile_x + one.width / 2.0, tile_y + one.depth / 2.0) * 256.0
				var refused: Variant = "not_seen" if middle.distance_to(TAKEN) < 600 else null
				return {"x": int(middle.x), "y": int(middle.y), "tile_x": tile_x, "tile_y": tile_y,
						"width": one.width, "depth": one.depth, "refused": refused}
		return {}

	func add(id: int, at: Vector2i, health := 60, ready_at := 0) -> void:
		var building := building_spot("shed", at.x, at.y).merged(
				{"id": id, "kind": "shed", "health": health, "max_health": 60, "ready_at_step": ready_at})
		building.erase("refused")
		state.buildings.placed.append(building)

	func send(sent: Dictionary) -> Array:
		command = sent
		if sent.type == "place_building":
			add(9, Vector2i(sent.x, sent.y), 60, steps + 100)
			return [{"type": "building_placed", "step": steps, "building": 9, "kind": sent.kind, "x": sent.x, "y": sent.y,
					"ready_at_step": steps + 100}]
		if sent.type == "remove_building":
			# A new one, because the real simulation never changes a snapshot it has given.
			state.buildings = state.buildings.merged({"placed": []}, true)
			return [{"type": "building_removed", "step": steps, "building": sent.building, "x": 0, "y": 0, "metal": 5}]
		if sent.type == "repair_building":
			return []
		return super(sent)


func test_hidden_while_the_feature_is_off() -> void:
	_new_paused_run()
	await tree.process_frame
	_check(not hud.orders.menu.get_children().any(func(offer: Button) -> bool: return offer.visible and offer.name.begins_with("Kind_")), "nothing to choose without buildings")
	await _press_key(KEY_G)
	_check(orders.choice == Orders.Choice.NOTHING, "and its key does nothing")


func test_placing_by_touch() -> void:
	var sim := _new_build_run()
	await _frames()
	await _tap(_centre("Build"))
	await _frames()
	_check(_shown("Kind_shed") and _shown("Kind_powder_workshop"), "Build offers every kind")
	_check("10 metal" in _text("Kind_shed") and "20 + ◆5" in _text("Kind_powder_workshop"), "with its price")
	_check("3×2" in _text("Kind_powder_workshop"), "and its size")
	await _tap_in_build("Kind_shed")
	await _frames()
	_check(orders.placing != null and not _shown("Kind_shed"), "a kind waits for a place")
	_check(not _control("NoticePanel").visible, "no message hides the map, because the panel says it")
	_check((_control("BuildHere") as Button).disabled, "nothing can be built before a place is chosen")
	await _tap(_at(TAKEN))
	await _frames()
	_check(_text("PlacingWords") == LONG_REASON, "a bad place says why: " + _text("PlacingWords"))
	_check((_control("BuildHere") as Button).disabled and _feature()._preview._cross.visible, "and shows a cross")
	await _tap(_at(FREE))
	await _frames()
	_check(sim.command.is_empty(), "one tap only shows the building")
	_check("fits here" in _text("PlacingWords") and not _feature()._preview._cross.visible, "a good place says so")
	# On generated land, it stands on the highest ground under it.
	var preview := _feature()._preview.position
	var place := Ground.to_world(FREE.x, FREE.y)
	_check(is_equal_approx(preview.x, place.x) and is_equal_approx(preview.z, place.z) and preview.y >= place.y, "the preview is under the finger")
	await _tap(_at(FREE))
	_check(sim.command.is_empty(), "a hasty second tap does not build")
	await _tap(_centre("BuildHere"))
	await _frames()
	_check(sim.command.get("type") == "place_building" and sim.command.kind == "shed"
			and Vector2i(sim.command.x, sim.command.y) == FREE, "Build here builds: %s" % sim.command)
	_check(orders.placing == null and not _shown("BuildHere") and _feature()._preview == null, "and ends the choice")
	_check("Ready in" in _feature()._shapes[9].label.text, "the building shows, with its time")


func test_the_same_place_again_builds() -> void:
	var sim := _new_build_run()
	await _choose("shed")
	await _tap(_at(FREE))
	_feature()._shown_at -= BuildingsFeature.TOO_SOON
	await _tap(_at(FREE))
	_check(sim.command.get("type") == "place_building", "a second tap builds")


## From far away a tile is smaller than a fingertip.
func test_a_second_tap_beside_the_first_builds() -> void:
	var sim := _new_build_run()
	_camera._distance = MapCamera.MAX_DISTANCE
	_camera.look_at_ground(Ground.to_world(8192, 8192))
	await _choose("shed")
	for case: Array in [[Vector2(40, 0), false], [Vector2(-10, 13), true]]:
		orders.clear()
		await _choose("shed")
		await _tap(_at(FREE))
		var marked := _feature().spot
		_feature()._shown_at -= PlacingFeature.TOO_SOON
		_check(_feature()._ask(Ground.to_units(_camera.ground_at(_at(FREE) + case[0]))).tile_y != marked.tile_y or not case[1], "the finger is on another tile")
		await _tap(_at(FREE) + case[0])
		_check((sim.command.get("type") == "place_building") == case[1], "%s: %s" % [case, sim.command])
		_check(not case[1] or sim.command.x == marked.x and sim.command.y == marked.y, "it stands where it was shown")
	_camera.go_to(Ground.to_world(8192, 8192))


func test_placing_by_mouse() -> void:
	var sim := _new_build_run()
	await _choose("shed")
	await _move_mouse(_at(TAKEN))
	_check(_text("PlacingWords") == LONG_REASON, "the preview follows the mouse")
	await _click(_at(TAKEN))
	_check(sim.command.is_empty() and orders.placing != null, "a click on a bad place builds nothing")
	await _move_mouse(_at(FREE))
	_camera.look_at_ground(_camera.looking_at() + Vector3(12, 0, 0))
	await _frames()
	var under := Ground.tile_at(_camera.ground_at(_feature()._mouse))
	_check(Vector2i(_feature().spot.tile_x, _feature().spot.tile_y) == under, "it follows when the map moves too")
	await _move_mouse(_at(FREE))
	_look_at_preview()
	await _click(_at(FREE))
	_check(sim.command.get("type") == "place_building", "one click builds")
	await _choose("shed")
	await _mouse_button(_at(FREE), MOUSE_BUTTON_RIGHT, true)
	await _mouse_button(_at(FREE), MOUSE_BUTTON_RIGHT, false)
	_check(orders.placing == null, "a right click stops")


func test_placing_by_keys() -> void:
	var sim := _new_build_run()
	await _press_key(KEY_G)
	_check(_feature()._kind.kind == "shed", "the key chooses the first kind")
	await _press_key(KEY_G)
	_check(_feature()._kind.kind == "powder_workshop", "then the next")
	await _press_key(KEY_G)
	_camera.go_to(Ground.to_world(FREE.x, FREE.y))
	await _press_key(KEY_ENTER)
	await _press_key(KEY_ENTER)
	_check(not _feature().spot.is_empty() and sim.command.is_empty(), "Enter marks the place under the cross")
	_feature()._shown_at -= BuildingsFeature.TOO_SOON
	await _press_key(KEY_ENTER)
	_check(sim.command.get("type") == "place_building", "and builds there")
	await _press_key(KEY_G)
	await _press_key(KEY_ESCAPE)
	_check(orders.placing == null and not _shown("BuildHere"), "Escape stops")
	await _tap(_centre("Build"))
	await _press_key(KEY_ESCAPE)
	_check(not _shown("Kind_shed"), "Escape closes the offer")
	(screen.find_child("Cross", true, false) as Control).hide()


func test_placing_from_the_list() -> void:
	var sim := _new_build_run()
	await _choose("shed")
	hud.targets.open()
	await _frames()
	hud.targets._place = FREE
	_check("room for Shed" in hud.targets._open_ground().text, "the list says that there is room")
	hud.targets._place = TAKEN
	_check(LONG_REASON in hud.targets._open_ground().text, "or why there is none")
	hud.targets._place = FREE
	(_control("Place") as Button).pressed.emit()
	_check(sim.command.is_empty(), "the first press marks the place")
	_feature()._shown_at -= BuildingsFeature.TOO_SOON
	(_control("Place") as Button).pressed.emit()
	_check(sim.command.get("type") == "place_building", "the second builds")
	sim.add(7, TAKEN)
	_sim.advanced.emit(sim.steps)
	hud.targets.picked.emit(_feature().things(sim.snapshot())[-1].merged({"feature": _feature()}))
	_check(_feature()._chosen == 7, "the list chooses a building")
	hud.targets.close()
	tree.root.size = Vector2i(360, 640)
	await _frames()
	hud.targets.open()
	await _frames()
	orders.clear()
	hud.targets.picked.emit(_feature().things(sim.snapshot())[-1].merged({"feature": _feature()}))
	_check("Close the list" in _text("Notice"), "where the list covers the buttons, it says so")
	hud.targets.close()
	tree.root.size = Vector2i(1280, 720)


func test_repairing() -> void:
	var sim := _new_build_run()
	sim.add(7, FREE, 20)
	_sim.advanced.emit(sim.steps)
	_check(_feature()._shapes[7].label.text == "20/60", "a damaged building shows its health")
	await _tap(_at(FREE))
	await _frames()
	_check(_shown("RepairBuilding") and "Health 20 of 60" in _text("PlacingWords"), "a tap opens it")
	_check(_feature()._shapes[7].ring.visible, "and lights its ring")
	await _tap(_centre("RepairBuilding"))
	_check("crew" in _text("Notice"), "Repair asks for a crew")
	await _tap(_centre("Crew2"))
	await _frames()
	_check(sim.command.get("type") == "repair_building" and sim.command.crew == 2 and sim.command.building == 7,
			"the crew goes: %s" % sim.command)
	sim.command = {}
	orders.clear()
	await _tap(_at(FREE))
	await _tap(_centre("RepairBuilding"))
	orders.clear()
	await _tap(_centre("Crew3"))
	await _frames()
	_check(sim.command.is_empty(), "letting go of the building forgets the repair")
	await _tap(_at(FREE))
	_check(sim.command.get("type") == "repair_building" and sim.command.crew == 3, "a chosen crew and a tap repair it too")
	orders.toggle_crew(3)
	sim.state.buildings.placed[0].health = 60
	_sim.advanced.emit(sim.steps)
	await _tap(_at(FREE))
	_check(sim.command.type == "move_crew", "on a whole building the crew only walks there")
	orders.clear()
	await _tap(_at(FREE))
	await _frames()
	_check((_control("RepairBuilding") as Button).disabled, "a whole one cannot be repaired")


func test_removing() -> void:
	var sim := _new_build_run()
	sim.add(7, FREE)
	_sim.advanced.emit(sim.steps)
	await _tap(_at(FREE))
	await _frames()
	await _tap(_centre("RemoveBuilding"))
	await _frames()
	_check(sim.command.is_empty() and _text("RemoveBuilding") == tr("buildings.remove_sure"), "Remove asks first")
	await _tap(_centre("RemoveBuilding"))
	_check(sim.command.is_empty(), "a hasty second press does nothing")
	orders.clear()
	await _tap(_at(FREE))
	await _frames()
	_check(_text("RemoveBuilding") == tr("buildings.remove"), "letting go takes the question back")
	sim.state.buildings.placed[0]["refund"] = 5
	_sim.advanced.emit(sim.steps)
	await _press_key(KEY_DELETE)
	_check("+5 metal" in _text("RemoveBuilding"), "it says what comes back")
	_feature()._asked_at -= BuildingsFeature.TOO_SOON
	await _press_key(KEY_DELETE)
	await _frames()
	_check(sim.command.get("type") == "remove_building" and sim.command.building == 7, "the second press removes it")
	_check("Shed" in _text("Notice") and "5 metal" in _text("Notice"), "a message says so: " + _text("Notice"))
	_check(_feature()._shapes.is_empty() and not _shown("RemoveBuilding"), "and it is gone")


func test_the_list_and_the_report() -> void:
	var sim := _new_build_run()
	sim.add(7, FREE, 0)
	sim.add(8, FREE + Vector2i(1024, 0), 40)
	sim.state.zones = [{"zone": 3, "x": FREE.x, "y": FREE.y, "radius": 768, "blast_radius": 512, "likely_size": 1}]
	_sim.advanced.emit(sim.steps)
	var words: Array = _feature().things(sim.snapshot()).map(func(thing: Dictionary) -> String: return thing.text)
	_check("Broken" in words[0] and tr("buildings.danger") in words[0], "the list says how each is: %s" % [words])
	sim.state.shields[0].merge({"x": FREE.x, "y": FREE.y}, true)
	_check(tr("buildings.danger") not in _feature().things(sim.snapshot())[0].text, "a shield takes the danger away")
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": 1, "ends_at_step": 9})
	for hit: Array in [[8, 40], [7, 0]]:
		_sim.event_received.emit({"type": "building_damaged", "step": 1, "building": hit[0], "zone": 3, "x": FREE.x, "y": FREE.y,
				"size": 1, "damage": 20, "health": hit[1], "cover": "none", "shield": null})
	var said := _feature().report(false)
	_sim.event_received.emit({"type": "phase_started", "step": 2, "phase": "salvage", "fall": 1, "ends_at_step": 9})
	_check("2 losses" in _text("ReportTitle") and tr("screen.report.nothing_hurt") not in _text("ReportText"),
			"the title counts them: " + _text("ReportTitle"))
	_check("Slag broke: Shed" in said and "Slag damaged: Shed" in said, "the report names them: " + said)
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": 2, "ends_at_step": 9})
	_check(_feature().report(false).is_empty(), "the next fall starts afresh")
	sim.state.zones = []


func test_after_the_run() -> void:
	var sim := _new_build_run()
	sim.add(7, FREE)
	sim.state.outcome = "pad_lost"
	_sim.advanced.emit(sim.steps)
	orders.pick({"kind": "building", "id": 7, "x": FREE.x, "y": FREE.y, "feature": _feature()})
	_check(_text("Notice") == tr("screen.refused.run_over"), "nobody is sent to buttons that are gone: " + _text("Notice"))
	_check(not _control("BuildPanel").visible and (_control("Build") as Button).disabled, "and there are none")


func test_a_building_that_goes_closes_its_panel() -> void:
	var sim := _new_build_run()
	sim.add(7, FREE)
	_sim.advanced.emit(sim.steps)
	await _tap(_at(FREE))
	sim.state.buildings.placed.clear()
	_sim.advanced.emit(sim.steps)
	_check(not _control("BuildPanel").visible and orders.choice == Orders.Choice.NOTHING, "nothing is left of it")
	await _choose("shed")
	await _tap(_at(FREE))
	_new_paused_run()
	_check(_feature()._preview == null and not _control("Kind_shed").visible and not _control("BuildPanel").visible,
			"a new run without buildings starts clean")


## Every kind that ships has a name, and nothing shows a key.
func test_every_kind_has_a_name() -> void:
	var names: Array = _data("buildings.json").kinds.map(func(kind: Dictionary) -> String: return kind.name)
	# Drills and workshops are listed with what they make.
	if FileAccess.file_exists("res://data/chains.json"):
		names += _data("chains.json").kinds.map(func(kind: Dictionary) -> String: return kind.building.name)
	if FileAccess.file_exists("res://data/power.json"):
		names += _data("power.json").generators.map(func(kind: Dictionary) -> String: return kind.building.name)
	for name: String in names:
		var key := "buildings.kind." + name
		_check(tr(key) != key, "%s has a name in buildings.csv" % name)
	for key: String in ["screen.crew.task.repair_building", "accessibility.crew.repair_building",
			"screen.crew.finished.building_removed", "screen.refused.tile_taken",
			"screen.refused.molten_slag", "screen.refused.too_steep",
			"screen.refused.no_such_kind", "screen.refused.no_such_building"]:
		_check(tr(key) != key, key + " has words")


func test_a_generator_says_what_it_gives() -> void:
	var kind := {"kind": "power_generator", "width": 1, "depth": 1, "price": {"metal": 40, "rare_metal": 0}}
	_check("powers" not in BuildingWords.offer(kind), "other buildings say nothing of power")
	kind["powers"] = 1
	_check("powers 1 shield" in BuildingWords.offer(kind), "one shield")
	kind.powers = 2
	_check("powers 2 shields" in BuildingWords.offer(kind), "two shields")


func test_a_generator_too_early() -> void:
	var sim := _new_build_run()
	sim.state.buildings.kinds.append({"kind": "power_generator", "width": 1, "depth": 1, "price": {"metal": 40, "rare_metal": 0},
			"build_seconds": 5, "powers": 1})
	sim.state.metal = 100
	for needed in [1, 2, 3]:
		sim.state["power"] = {"needed": needed, "supply": 2, "is_short": needed > 2, "short_damage_percent": 200}
		_sim.advanced.emit(sim.steps)
		await _tap_in_build("Kind_power_generator")
		await _frames()
		var words: String = _text("PlacingWords")
		_check(words.begins_with("Power: 1 of 2 used. Not needed yet.") if needed == 1 else "Not needed" not in words,
				"with %d of 2 shields powered: %s" % [needed, words])
		orders.pick({"kind": "place", "id": 0, "x": FREE.x, "y": FREE.y})
		await _frames()
		_check(("Not needed yet" in _text("PlacingWords")) == (needed == 1), "the same once a place is chosen: " + _text("PlacingWords"))
		_check(("Not needed yet" in _feature().words_at("place", FREE)) == (needed == 1), "and in the list: " + _feature().words_at("place", FREE))
		orders.clear()
		await _tap_in_build("Kind_power_generator")
		await _move_mouse(_at(FREE))
		_look_at_preview()
		sim.command = {}
		await _click(_at(FREE))
		_check((sim.command.get("type") == "place_building") == (needed > 1), "one click with a mouse pays only for one that is needed: %s" % sim.command)
		orders.clear()
		await _frames()


func _data(file: String) -> Dictionary:
	return JSON.parse_string(FileAccess.get_file_as_string("res://data/" + file))


## On phones, with a camera at an edge and round corners, everything can be read and pressed.
## The beacon is on as well, so that the row is as long as it gets.
func test_fits_phones() -> void:
	var sim := _new_build_run()
	sim.state["beacon"] = {"metal_cost": 40, "reach": 1500, "hold": 5, "standing": null}
	sim.add(7, FREE, 20)
	_sim.advanced.emit(sim.steps)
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
			for what: String in ["the offer", "a place", "a good place", "a building"]:
				orders.clear()
				await _open(what)
				await _frames(14)
				await _check_fit("%s at %s, %d%% text" % [what, size, factor * 100], factor == 1.0)
				if what == "a building":
					var before := _control("RemoveBuilding").get_global_rect()
					_feature()._press_remove()
					await _frames(14)
					_check(_control("RemoveBuilding").get_global_rect() == before,
							"Remove stays where it was at %s, %d%% text" % [size, factor * 100])
	TextSize.apply(tree, 1.0)
	area.on_phone = false
	area.clear_part = was_clear
	area._fit_screen()
	tree.root.size = Vector2i(1280, 720)


func _open(what: String) -> void:
	match what:
		"the offer":
			(_control("Build") as Button).pressed.emit()
		"a place":
			_feature().choose_kind("shed")
			orders.pick({"kind": "place", "id": 0, "x": TAKEN.x, "y": TAKEN.y})
		"a good place":
			_feature().choose_kind("powder_workshop")
			orders.pick({"kind": "place", "id": 0, "x": FREE.x, "y": FREE.y})
		"a building":
			orders.pick({"kind": "building", "id": 7, "x": FREE.x, "y": FREE.y, "feature": _feature()})


func _check_fit(when: String, whole: bool) -> void:
	var panel := _control("BuildMenu" if "the offer" in when else "BuildPanel")
	var scroll := _control("OrderScroll") as ScrollContainer
	var safe := (hud.get_node("SafeArea/Rows") as Control).get_global_rect().grow(1)
	_check(panel.is_visible_in_tree(), "there is a panel: " + when)
	if whole:
		_check(_too_high() <= 0.0, "nothing scrolls: %s, %d high" % [when, _control("OrderBar").get_combined_minimum_size().y])
	else:
		var top := Rect2(panel.global_position, Vector2(48, 40))
		_check(scroll.get_global_rect().grow(1).encloses(top), "the panel is in view: " + when)
	for part: Control in panel.find_children("*", "Control", true, false):
		if not part.is_visible_in_tree() or not (part is Button or part is PanelContainer):
			continue
		_scroll_to(part)
		await tree.process_frame
		var rect := part.get_global_rect()
		_check(rect.size.x >= 48 and (part is not Button or rect.size.y >= 48), "%s is finger sized: %s" % [part.name, when])
		_check(rect.position.x >= safe.position.x and rect.end.x <= safe.end.x, "%s is not cut off: %s" % [part.name, when])
		# The rows around it grow with what is in them, so they do not tell.
		_check(rect.size.x <= SafeArea.room(part).x + 1, "%s is no wider than the screen: %s" % [part.name, when])
		if whole and "a building" in when:
			_check(is_equal_approx(rect.position.y, panel.global_position.y), "its parts share a line: " + when)
		if rect.size.y <= scroll.size.y:
			_check(safe.encloses(rect) and _row_of(part).get_global_rect().grow(1).encloses(rect),
					"%s can be reached: %s, %s in %s" % [part.name, when, rect, scroll.get_global_rect()])


func _new_build_run() -> BuildSim:
	_sim.make_sim = func() -> Object: return BuildSim.new()
	_sim.start(1)
	_sim.set_paused(false)
	_sim.set_paused(true)
	hud.notice.hide()
	return _sim._sim


func _feature() -> BuildingsFeature:
	for feature in screen.get_node("Features").get_children():
		if feature is BuildingsFeature:
			return feature
	return null


func _choose(kind: String) -> void:
	await _frames()
	await _tap(_centre("Build"))
	await _frames()
	await _tap(_centre("Kind_" + kind))
	await _frames()


func _at(place: Vector2i) -> Vector2:
	return _on_screen(place.x, place.y)


func _shown(part: String) -> bool:
	var control := _control(part)
	return control != null and control.is_visible_in_tree()


func _frames(count := 3) -> void:
	for frame in count:
		await tree.process_frame
