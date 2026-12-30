extends SceneTree
## Checks that the background sounds of places follow the snapshot. Import the project first.
## Run: godot --headless --path game --script ../art-source/audio/check_places.gd

var _failed := 0
var _places: PlaceSound
var _errors := ErrorCounter.new()


## Counts script errors, because one stops a check early without any other sign.
class ErrorCounter:
	extends Logger
	var count := 0
	func _log_error(_function: String, _file: String, _line: int, _code: String, _rationale: String,
			_editor_notify: bool, error_type: int, _backtraces: Array[ScriptBacktrace]) -> void:
		if error_type == ERROR_TYPE_SCRIPT:
			count += 1


func _initialize() -> void:
	OS.add_logger(_errors)
	await process_frame
	_places = PlaceSound.new()
	root.add_child(_places)
	_places.clear()
	var snapshot := _example_snapshot()
	_check(not snapshot.is_empty(), "the example snapshot was found")
	_check_files()
	await _check_work(snapshot)
	await _check_pad(snapshot)
	await _check_wind()
	_check_new_run(snapshot)
	_places.queue_free()
	# The audio thread needs a moment to let go of what was playing.
	await create_timer(0.3).timeout
	_check(_errors.count == 0, "no script errors, not %d" % _errors.count)
	print("Failed checks: %d" % _failed)
	quit(1 if _failed else 0)


func _check(passed: bool, what: String) -> void:
	if not passed:
		_failed += 1
		printerr("Failed: " + what)


## The example in FORMATS.md is kept true by a test of the simulation.
func _example_snapshot() -> Dictionary:
	var path := ProjectSettings.globalize_path("res://").path_join("../crates/sim/FORMATS.md")
	var section := FileAccess.get_file_as_string(path).get_slice("## State snapshot", 1)
	for line in section.split("\n"):
		if line.begins_with("{"):
			return JSON.parse_string(line)
	return {}


func _check_files() -> void:
	var used: Array[String] = ["wind_open", "wind_canyon", "pad_hum", "pad_hum_hurt"]
	used.append_array(PlaceSound.WORK.values())
	for file in ResourceLoader.list_directory("res://audio/places"):
		if file.get_extension() == "ogg":
			_check(file.get_basename() in used, "%s is used" % file)
	for sound in used:
		_check(ResourceLoader.exists("res://audio/places/%s.ogg" % sound), "%s has a file" % sound)


## A snapshot with one crew, changed as given.
func _with_crew(snapshot: Dictionary, change: Dictionary) -> Dictionary:
	return snapshot.merged({"crews": [snapshot.crews[0].merged(change, true)]}, true)


## Runs the fades at once instead of waiting for them. A removed loop goes at the end of the frame.
func _settle() -> void:
	_places._process(PlaceSound.FADE_SECONDS)
	await process_frame


func _check_work(snapshot: Dictionary) -> void:
	var gathering := _with_crew(snapshot, {"id": 1, "task": "gather"})
	_places.follow(gathering)
	await _settle()
	_check(_places.target("work_gather 1") == 1.0, "a crew gathering is heard")
	var crew: Dictionary = gathering.crews[0]
	_check(_places._loops["work_gather 1"].position == Ground.to_world(crew.x, crew.y), "the sound is where the crew is")
	_check(_places._loops["work_gather 1"].playing, "the sound plays")
	var count := _places._loops.size()
	_places.follow(gathering)
	_check(_places._loops.size() == count, "the same snapshot twice changes nothing")

	_places.set_paused(true)
	await _settle()
	_check(_places._levels["work_gather 1"] == 0.0, "work is silent while paused")
	_places.follow(gathering)
	_check(_places.target("work_gather 1") == 0.0, "and stays silent when an order is given while paused")
	_places.set_paused(false)
	_check(_places.target("work_gather 1") == 1.0, "work is heard again after a pause")

	_places.follow(_with_crew(snapshot, {"id": 1, "task": "repair_pad"}))
	_check(_places.target("work_repair 1") == 1.0, "a repair is heard")
	await _settle()
	_check("work_gather 1" not in _places._loops, "the old job has faded out")
	_places.follow(_with_crew(snapshot, {"id": 1, "task": "gather", "target_x": 1}))
	_check(_places.target("work_gather 1") == 0.0, "a crew on its way makes no work sound")
	_places.follow(_with_crew(snapshot, {"id": 1, "task": "shelter"}))
	await _settle()
	_check("work_repair 1" not in _places._loops, "a sheltering crew makes no work sound")

	var crowd := []
	for id in range(1, 40):
		crowd.append(crew.merged({"id": id}, true))
	_places.follow(snapshot.merged({"crews": crowd}, true))
	var sites := _places._loops.keys().filter(func(loop: String) -> bool: return loop.begins_with("work"))
	_check(sites.size() == PlaceSound.MOST_SITES, "a crowd of crews is limited")
	_places.follow(gathering.merged({"outcome": "survived"}, true))
	await _settle()
	_check(_places.target("work_gather 1") == 0.0, "work ends with the run")


func _check_pad(snapshot: Dictionary) -> void:
	# Health, then how loud the healthy and the hurt hum should be.
	for case: Array in [[100, 1.0, 0.0], [34, 1.0, 0.0], [33, 0.0, 1.0], [0, 0.0, 0.0]]:
		_places.follow(snapshot.merged({"pad": snapshot.pad.merged({"health": case[0], "max_health": 100}, true)}, true))
		_check(_places.target("pad_hum") == case[1] and _places.target("pad_hum_hurt") == case[2],
				"the hum fits a pad with %d health" % case[0])
	await _settle()
	_check(_places._loops.pad_hum_hurt.stream_paused, "a silent loop is paused")


func _check_wind() -> void:
	await _settle()
	_check(_places._levels.wind_open == 1.0 and _places._levels.wind_canyon == 0.0, "open land by default")
	_places.enclosed = 1.0
	await _settle()
	_check(_places._levels.wind_open == 0.0 and _places._levels.wind_canyon == 1.0, "canyon wind between walls")
	_check(not _places._loops.wind_canyon.stream_paused and _places._loops.wind_canyon.playing, "and it plays")
	_places.enclosed = 0.0


func _check_new_run(snapshot: Dictionary) -> void:
	_places.follow(snapshot)
	_places.set_paused(true)
	_places.clear()
	_check(_places._loops.keys() == ["wind_open", "wind_canyon"], "a new run keeps only the wind")
	_places.follow(_with_crew(snapshot, {"id": 1, "task": "gather"}))
	_check(_places.target("work_gather 1") == 1.0, "and is not paused")
