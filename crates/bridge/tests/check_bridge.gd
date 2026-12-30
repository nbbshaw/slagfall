extends SceneTree
## Play the real simulation through Godot, to check that messages cross over unharmed.
## Run: godot --headless --path game --script ../crates/bridge/tests/check_bridge.gd

var _failed := 0


func _initialize() -> void:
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
	var refused := [{"step": 0, "type": "order_refused", "reason": "not_understood"}]
	for wrong: Variant in [5.5, 5.0, "5", null, Vector2.ZERO, -1099511627776]:
		var order := {"step": 0, "type": "move_crew", "crew": 1, "x": wrong, "y": 6}
		_expect(sim.send(order), refused, "x of %s is refused" % var_to_str(wrong))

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
	sim.remove_run(path)
	_expect(sim.load_run(path), "there is no save", "a missing save is named")
	_expect(sim.save_run(path), "", "a run can be saved")
	var copy: Object = ClassDB.instantiate(&"SlagfallSim")
	_expect(copy.load_run(path), "", "a run can be loaded")
	_expect(copy.checksum(), before, "a loaded run is the same run")
	_expect(copy.advance(3000), sim.advance(3000), "a loaded run goes on the same way")
	_expect(copy.checksum(), sim.checksum(), "a loaded run ends up in the same state")
	_expect(sim.remove_run(path), "", "a save can be removed")
	_expect(copy.load_run(path), "there is no save", "a removed save is gone")
	print("Failed bridge checks: %d" % _failed)
	quit(1 if _failed else 0)


func _expect(found: Variant, wanted: Variant, what: String) -> void:
	if typeof(found) != typeof(wanted) or found != wanted:
		printerr("Not true: %s. Found %s, wanted %s" % [what, found, wanted])
		_failed += 1
