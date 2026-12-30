extends SceneTree
## Close the game while planets are still being made, which must not crash it.
## Run: godot --headless --path game --script ../crates/bridge/tests/check_closing.gd
##
## Starts Godot again for each try, because closing is what it checks.

const TRIES := 3
## Which work is under way as the game closes, and whether something still holds the planet.
const CASES: Array[String] = ["globe", "region", "held"]


func _initialize() -> void:
	var arguments := OS.get_cmdline_user_args()
	if not arguments.is_empty():
		_close_during(arguments[0])
		return
	var failed := 0
	for case in CASES:
		for i in TRIES:
			var output := []
			var code := OS.execute(OS.get_executable_path(), ["--headless", "--path", ProjectSettings.globalize_path("res://"),
					"--script", "../crates/bridge/tests/check_closing.gd", "--", case], output, true)
			if code != 0 or not "Closing now" in output[0]:
				printerr("Closing during '%s' ended with %d:\n%s" % [case, code, output[0]])
				failed += 1
	print("Failed closing checks: %d" % failed)
	quit(1 if failed else 0)


func _close_during(case: String) -> void:
	var planet: Object = ClassDB.instantiate(&"SlagfallPlanet")
	if planet == null:
		quit(1)
		return
	planet.start("5", 4)
	if case == "held":
		Engine.set_meta(&"planet", planet)
	if case == "region":
		while planet.poll().is_empty():
			OS.delay_msec(1)
		# The second one replaces the first, which is still being made.
		planet.start_region(3)
		planet.start_region(4)
	print("Closing now")
	quit()
