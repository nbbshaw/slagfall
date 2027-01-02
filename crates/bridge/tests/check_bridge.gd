extends SceneTree
## Play the real simulation through Godot, to check that messages cross over unharmed.
## Run: godot --headless --path game --script ../crates/bridge/tests/check_bridge.gd

const TIME_LIMIT := 60.0

var _failed := 0


func _initialize() -> void:
	# A script error ends this function early and would leave Godot running for ever.
	create_timer(TIME_LIMIT).timeout.connect(_give_up)
	# ClassDB, because this script must still load when the library is missing.
	var sim: Object = ClassDB.instantiate(&"SlagfallSim")
	if sim == null:
		printerr("The Rust library is not loaded.")
		quit(1)
		return
	_expect(sim.advance(5), [], "nothing happens before the start")
	_expect(sim.snapshot(), {}, "nothing to draw before the start")

	_expect(sim.start(-7), "", "the shipped rules are accepted")
	_expect(
		sim.send({"step": 0, "type": &"move_crew", "crew": 1, "x": 5, "y": 6}),
		[{"step": 0, "type": "crew_ordered", "crew": 1, "task": "move", "x": 5, "y": 6}],
		"an order is answered at once"
	)
	var typed: Dictionary[String, Variant] = {"step": 0, "type": "shelter_crew", "crew": 2}
	_expect(sim.send(typed)[0]["type"], "crew_ordered", "a typed dictionary is understood")
	var refused := [{"step": 0, "type": "order_refused", "reason": "not_understood"}]
	for wrong: Variant in [5.5, 5.0, "5", null, Vector2.ZERO, -1099511627776]:
		var order := {"step": 0, "type": "move_crew", "crew": 1, "x": wrong, "y": 6}
		_expect(sim.send(order), refused, "x of %s is refused" % var_to_str(wrong))

	_expect(sim.building_spot("shed", 5, 6), {}, "there is nothing to build while buildings are off")
	_expect(sim.move_spot(1, 5, 6), {}, "and nothing to move")
	_expect(sim.memorial_spot(5, 6), {}, "there is no memorial to place while loss is off")
	var spot: Dictionary = sim.beacon_spot(5, 6)
	_expect([spot.x, spot.y, spot.metal, spot.refused], [5, 6, 40, "not_enough_metal"],
			"the beacon can be tried at a place")

	_expect(sim.belt_route(1, null, null).refused, "no_such_building", "there is no route without buildings")
	_expect(sim.belt_ends(1), [], "a belt goes nowhere without buildings")
	_expect(sim.split_route(1, Vector2i(5, 6), null, null), {}, "no belt splits while that is off")
	_expect(sim.road_plan(5, 6, 700, 800, null), {}, "there is no road to lay while roads are off")

	# Only an order that was read whole gets as far as the switch.
	var parts: Array[Dictionary] = [{"kind": "shed", "x": 0, "y": 0}]
	var blueprint := {"buildings": parts, "belts": [{"from": 0, "to": null}]}
	var order := {"step": 0, "type": "place_blueprint", "x": 5, "y": 6, "blueprint": blueprint}
	_expect(sim.send(order)[0]["reason"], "switched_off", "lists inside an order cross over")
	_expect(sim.blueprint_spot(blueprint, 5, 6), {}, "no blueprint can be tried while they are off")
	_expect(sim.blueprint_of([1]), {}, "there is nothing to copy while blueprints are off")
	blueprint["buildings"] = [blueprint]
	_expect(sim.send(order), refused, "an order that holds itself is refused")
	blueprint.clear()

	var types := []
	for event: Dictionary in sim.advance(1500):
		types.append(event["type"])
	_expect(types.count("zone_forecast"), 4, "events from every step arrive")
	_expect(sim.step(), 1500, "time moves on")

	var now: Dictionary = sim.snapshot()
	_expect(now["seed"], "-7", "the seed keeps its sign")
	_expect(now["outcome"], null, "an empty value stays empty")
	_expect(typeof(now["step"]), TYPE_INT, "whole numbers stay whole")
	_expect(now["crews"][0]["can_be_treated"], false, "yes and no stay yes and no")
	_expect(now["crews"].size(), 3, "lists keep every item")

	var before: String = sim.checksum()
	var file := FileAccess.open("res://../crates/sim/tests/platform_check.json", FileAccess.READ)
	var recording: Dictionary = JSON.parse_string(file.get_as_text())
	_expect(sim.platform_check(), recording["checksum"], "the recording gives its checksum")
	_expect(sim.checksum(), before, "the recording leaves the run alone")
	_expect(before.length(), 16, "a checksum has 16 digits")

	var path := "user://check_bridge.save"
	_expect(sim.remove_run(path), "", "removing a save that is not there is fine")
	_expect(sim.load_run(path), "no_save", "a missing save is named")
	_expect(sim.save_run(path), "", "a run can be saved")
	var copy: Object = ClassDB.instantiate(&"SlagfallSim")
	_expect(copy.load_run(path), "", "a saved run can be loaded")
	_expect(copy.checksum(), before, "a loaded run is the same run")
	_expect(copy.advance(3000), sim.advance(3000), "a loaded run goes on the same way")
	_expect(copy.checksum(), sim.checksum(), "a loaded run gets to the same state")
	var broken := FileAccess.open(path, FileAccess.WRITE)
	broken.store_string("broken")
	broken.close()
	_expect(copy.load_run(path), "damaged", "a damaged save is named")
	_expect(copy.checksum(), sim.checksum(), "a damaged save leaves the run alone")
	_expect(sim.remove_run(path), "", "a save can be removed")
	_expect(copy.load_run(path), "no_save", "a removed save is gone")

	var flat: Dictionary = sim.region()
	_expect(flat["size"], 64, "a region is 64 tiles wide")
	_expect(flat["heights"].count(flat["heights"][0]), 64 * 64, "the first land is flat")
	_expect(flat["biome"], "", "flat land has no kind")
	_expect(sim.start_on_land(-7), "", "a run can start on generated land")
	var land: Dictionary = sim.region()
	for part: String in ["heights", "ground", "fall_risk"]:
		_expect(land[part].size(), 64 * 64, "every tile has its " + part)
	_expect(typeof(land["heights"]), TYPE_PACKED_INT32_ARRAY, "heights are packed")
	_expect(land["heights"] == flat["heights"], false, "generated land is not flat")
	_expect(land["biome"], "canyon", "the kind of land has a name")
	_expect(sim.advance(1500).size() > 0, true, "the run plays on that land")
	_expect(sim.save_run(path), "", "a run on generated land can be saved")
	_expect(copy.load_run(path), "", "a run on generated land can be loaded")
	_expect(copy.region(), land, "it goes on on the same land")
	_expect(copy.checksum(), sim.checksum(), "it is the same run")
	_expect(copy.advance(500), sim.advance(500), "it goes on the same way")
	_expect(copy.save_run(path), "", "a loaded run can be saved again")
	_expect(sim.load_run(path), "", "and loaded again")
	sim.remove_run(path)

	# Lasting upgrades are off, so nothing is kept, and a run starts as it always does.
	var kept := "user://check_bridge_progress.save"
	var progress: Object = ClassDB.instantiate(&"SlagfallProgress")
	_expect(progress.open(kept), "", "what is kept between runs can be opened")
	_expect(progress.view(), {}, "there is nothing to show while lasting upgrades are off")
	_expect(sim.start_with(-7, progress, 0), "", "a run can start with what is kept")
	_expect(progress.count_run(sim), "", "a run can be counted")
	_expect(progress.pick("grace_period"), "no_pick_waiting", "there is nothing to pick")
	_expect(FileAccess.file_exists(kept), false, "no file is left behind")
	var damaged := FileAccess.open(kept, FileAccess.WRITE)
	damaged.store_string("x")
	damaged.close()
	_expect(progress.open(kept), "", "a file that is there is not looked at")
	_expect(FileAccess.get_file_as_string(kept), "x", "nor changed")
	DirAccess.remove_absolute(ProjectSettings.globalize_path(kept))
	_expect(copy.start(-7), "", "the same run can start without it")
	_expect(sim.checksum(), copy.checksum(), "what is kept changes nothing while it is off")

	# Stops this script if a message holds something that the bridge does not know, so the failing
	# end is set first. The `quit` below then sets the real one.
	if sim.has_method(&"write_recordings"):
		quit(1)
		_expect(sim.write_recordings() > 0, true, "every message of the recorded runs crosses over")
	else:
		print("The recorded runs are left out, because this is a release library.")
	print("Failed bridge checks: %d" % _failed)
	quit(1 if _failed else 0)


func _give_up() -> void:
	printerr("The bridge checks did not finish.")
	quit(1)


func _expect(found: Variant, wanted: Variant, what: String) -> void:
	if typeof(found) != typeof(wanted) or found != wanted:
		printerr("Not true: %s. Found %s, wanted %s" % [what, found, wanted])
		_failed += 1
