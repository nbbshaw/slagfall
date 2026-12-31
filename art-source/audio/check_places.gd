extends SceneTree
## Checks that the background sounds of places follow the snapshot. Import the project first.
## Run: godot --headless --path game --script ../art-source/audio/check_places.gd

var _failed := 0
var _places: PlaceSound


func _initialize() -> void:
	await process_frame
	_places = PlaceSound.new()
	root.add_child(_places)
	_places.clear()
	var snapshot := _example_snapshot()
	_check(not snapshot.is_empty(), "the example snapshot was found")
	_check_files()
	await _check_work(snapshot)
	_check_crowd(snapshot)
	_check_pad(snapshot)
	_check_shields(snapshot)
	_check_slag(snapshot)
	_check_fog(snapshot)
	_check_march(snapshot)
	_check_trucks(snapshot)
	await _check_wind()
	await _check_variety(snapshot)
	await _check_long_pause(snapshot)
	_check_new_run(snapshot)
	_places.queue_free()
	# The audio thread needs a moment to let go of what was playing.
	await create_timer(0.3).timeout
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


## Every file can be played, and every sound the script can ask for has at least two versions.
func _check_files() -> void:
	var used: Array[String] = ["pad_hum", "pad_hum_hurt", "shield_hum", "slag_hot", "fog", "enemy_march", "truck_drive"]
	used.append_array(PlaceSound.WORK.values())
	for land in PlaceSound.LANDS:
		used.append("wind_" + land)
	for sound in PlaceSound._versions:
		_check(sound in used, "%s is used" % sound)
	for sound in used:
		_check(PlaceSound._versions.get(sound, 0) >= 2, "%s has versions" % sound)
		for version in range(1, PlaceSound._versions.get(sound, 0) + 1):
			_check(ResourceLoader.exists("res://audio/places/%s_%d.ogg" % [sound, version]), "%s has a version %d" % [sound, version])


## A snapshot with one crew, changed as given, and nothing else that sounds but the pad.
func _with_crew(snapshot: Dictionary, change: Dictionary) -> Dictionary:
	return snapshot.merged({"crews": [snapshot.crews[0].merged(change, true)], "shields": [], "piles": []}, true)


## Runs the fades at once instead of waiting for them.
func _settle() -> void:
	# Godot starts a sound in space at the next physics step, and cannot pause it before that.
	await physics_frame
	await process_frame
	_places._process(PlaceSound.FADE_SECONDS)
	await process_frame


func _count(kind: String) -> int:
	return _places._loops.keys().filter(func(key: String) -> bool: return key.begins_with(kind)).size()


func _check_work(snapshot: Dictionary) -> void:
	var gathering := _with_crew(snapshot, {"id": 1, "task": "gather"})
	_places.follow(gathering)
	await _settle()
	_check(_places.target("work_gather 1") == 1.0, "a crew gathering is heard")
	var crew: Dictionary = gathering.crews[0]
	var site: PlaceSound.Loop = _places._loops["work_gather 1"]
	_check(site.player.position == Ground.to_world(crew.x, crew.y), "the sound is where the crew is")
	_check(site.player.playing and site.level == 1.0, "the sound plays")
	_places.follow(gathering)
	_check(_places._loops["work_gather 1"] == site and _places._leaving.is_empty(), "the same snapshot twice changes nothing")

	_places.set_paused(true)
	await _settle()
	_check(site.level == 0.0 and site.player.stream_paused, "work is silent while paused")
	_places.follow(gathering)
	_check(_places.target("work_gather 1") == 0.0, "and stays silent when an order is given while paused")
	_places.set_paused(false)
	_check(_places.target("work_gather 1") == 1.0, "work is heard again after a pause")

	_places.follow(_with_crew(snapshot, {"id": 1, "task": "repair_pad"}))
	_check(_places.target("work_repair 1") == 1.0, "a repair is heard")
	_check(_places.target("work_gather 1") == 0.0, "and the old job is not")
	await _settle()
	_check(_places._leaving.is_empty() and not is_instance_valid(site.player), "the old job has faded out")
	_places.follow(_with_crew(snapshot, {"id": 1, "task": "gather", "target_x": 1}))
	_check(_count("work") == 0, "a crew on its way makes no work sound")
	_places.follow(_with_crew(snapshot, {"id": 1, "task": "shelter"}))
	_check(_count("work") == 0, "a sheltering crew makes no work sound")
	_places.follow(gathering.merged({"outcome": "survived"}, true))
	_check(_count("work") == 0, "work ends with the run")


func _check_crowd(snapshot: Dictionary) -> void:
	var camera := Camera3D.new()
	root.add_child(camera)
	camera.make_current()
	var crowd := []
	for id in range(1, 40):
		# Ten metres apart. The camera stands at the far end.
		crowd.append(snapshot.crews[0].merged({"id": id, "task": "gather", "x": 640 * id, "target_x": 640 * id, "y": 0, "target_y": 0}, true))
	var many := snapshot.merged({"crews": crowd}, true)
	camera.position = Ground.to_world(640 * 39, 0)
	_places.follow(many)
	_check(_count("work") == PlaceSound.MOST_OF_A_KIND, "a crowd of crews is limited")
	_check("work_gather 39" in _places._loops and "work_gather 1" not in _places._loops, "to the closest ones")
	camera.position = Ground.to_world(0, 0) + Vector3.UP * (PlaceSound.FAR + 1.0)
	_places.follow(many)
	_check(_count("work") == 0, "nothing far beyond hearing plays")
	camera.free()


func _check_pad(snapshot: Dictionary) -> void:
	# Health, then how loud the healthy and the hurt hum should be.
	for case: Array in [[100, 1.0, 0.0], [34, 1.0, 0.0], [33, 0.0, 1.0], [0, 0.0, 0.0]]:
		_places.follow(snapshot.merged({"pad": snapshot.pad.merged({"health": case[0], "max_health": 100}, true)}, true))
		_check(_places.target("pad_hum") == case[1] and _places.target("pad_hum_hurt") == case[2],
				"the hum fits a pad with %d health" % case[0])


func _check_shields(snapshot: Dictionary) -> void:
	# Health, the step it is ready, and whether it should hum at step 2100.
	for case: Array in [[30, 1750, true], [30, 2100, true], [30, 2101, false], [0, 1750, false]]:
		var shield: Dictionary = snapshot.shields[0].merged({"id": 1, "health": case[0], "ready_at_step": case[1]}, true)
		_places.follow(snapshot.merged({"step": 2100, "shields": [shield]}, true))
		_check(("shield_hum 1" in _places._loops) == case[2], "only a shield that protects hums: %s" % [case])


func _check_fog(snapshot: Dictionary) -> void:
	# The kind of weather, whether it is here, and whether the fog should be heard.
	for case: Array in [["acid_fog", false, false], ["acid_fog", true, true], ["cold_snap", true, false]]:
		_places.follow(snapshot.merged({"weather": {"fall": 3, "kind": case[0], "is_here": case[1]}}, true))
		_check(("fog" in _places._loops) == case[2], "only fog that is here is heard: %s" % [case])
	_places.follow(snapshot.merged({"weather": {"fall": 3, "kind": "acid_fog", "is_here": true}}, true))
	var calm := snapshot.duplicate()
	calm.erase("weather")
	_places.follow(calm)
	_check("fog" not in _places._loops, "fog ends when there is no weather")


func _check_march(snapshot: Dictionary) -> void:
	var enemies := [{"x": 0, "y": 0, "at_pad": false}, {"x": 6400, "y": 0, "at_pad": false}, {"x": 0, "y": 6400, "at_pad": true}]
	_places.follow(snapshot.merged({"waves": {"enemies": enemies}}, true))
	_check(_count("enemy_march") == 1, "a wave marches with one sound")
	_check(_places._loops["enemy_march"].player.position.is_equal_approx(Ground.to_world(3200, 0)), "in the middle of those on their way")
	_places.set_paused(true)
	_check(_places.target("enemy_march") == 0.0, "nobody marches in a pause")
	_places.set_paused(false)
	_check(_places.target("enemy_march") == 1.0, "and they march on after it")
	_places.follow(snapshot.merged({"waves": {"enemies": [enemies[2]]}}, true))
	_check(_count("enemy_march") == 0, "enemies at the pad do not march")


func _check_trucks(snapshot: Dictionary) -> void:
	var truck := {"id": 1, "x": 640, "y": 0, "driver": 1.0}
	var driving := _with_crew(snapshot, {"id": 1, "task": "move", "x": 640, "target_x": 6400, "y": 0, "target_y": 0})
	_places.follow(driving.merged({"trucks": {"placed": [truck, truck.merged({"id": 2, "driver": null}, true)]}}, true))
	_check(_places._loops.keys().filter(func(key: String) -> bool: return key.begins_with("truck")) == ["truck_drive 1"],
			"only a truck that somebody drives is heard")
	_places.set_paused(true)
	_check(_places.target("truck_drive 1") == 0.0, "trucks are silent in a pause")
	_places.set_paused(false)
	var there := _with_crew(snapshot, {"id": 1, "task": "gather", "x": 640, "target_x": 640, "y": 0, "target_y": 0})
	_places.follow(there.merged({"trucks": {"placed": [truck]}}, true))
	_check(_count("truck") == 0, "a truck that has arrived is not")
	_check(_places.target("work_gather 1") == 1.0, "but its driver at work is")


func _check_slag(snapshot: Dictionary) -> void:
	var last := INF
	for heat in [3, 2, 1]:
		_places.follow(snapshot.merged({"piles": [snapshot.piles[0].merged({"id": 1, "heat": heat}, true)]}, true))
		var loud := _places.target("slag_hot 1")
		_check(loud > 0.0 and loud < last, "slag is quieter at each step of heat, at %d" % heat)
		last = loud
	_places.follow(snapshot.merged({"piles": [snapshot.piles[0].merged({"id": 1, "heat": 0}, true)]}, true))
	_check("slag_hot 1" not in _places._loops, "cold slag is silent")


func _check_wind() -> void:
	await _settle()
	_check(_places._loops.wind.sound == "wind_open" and _places._loops.wind.level == 1.0, "open land by default")
	for land in PlaceSound.LANDS:
		_places.land = land
		_check(_places._loops.wind.sound == "wind_" + land and _places._loops.wind.player.playing, "%s has its own wind" % land)
	_places.land = "open"
	await _settle()
	_check(_places._leaving.is_empty(), "the other winds have died down")


## Over ten minutes the wind and pad change to other versions, and stay as loud while they do.
func _check_variety(snapshot: Dictionary) -> void:
	_places.follow(_with_crew(snapshot, {"task": "idle"}))
	await _settle()
	for key: String in ["wind", "pad_hum"]:
		var heard := {}
		var changes := 0
		var before := 0
		var steady := true
		for second in 600:
			_places._process(1.0)
			var version: int = _places._loops[key].version
			if before != 0 and version != before:
				changes += 1
			before = version
			heard[version] = true
			var power: float = _places._loops[key].level
			for loop in _places._leaving:
				if loop.sound == _places._loops[key].sound:
					power += loop.level
			steady = steady and absf(power - 1.0) < 0.01
		_check(heard.size() > 1 and changes >= 5, "%s changes over time" % key)
		_check(steady, "%s stays as loud while it changes" % key)
	for last in range(1, 5):
		for turn in 20:
			_check(PlaceSound._other_version("wind_open", last) != last, "a version never follows itself")


## The parts of a pause that cost work: sounds that play, whether or not anyone hears them.
func _sounding() -> int:
	return _places.get_children().filter(func(player: Node) -> bool: return not player.stream_paused).size()


func _check_long_pause(snapshot: Dictionary) -> void:
	# Time passes only where this says so, or the few frames it waits would count too.
	_places.set_process(false)
	_places.follow(_with_crew(snapshot, {"id": 1, "task": "gather"}))
	for loop: PlaceSound.Loop in _places._loops.values():
		loop.stay = INF  # Changing to another version by chance is checked above.
	# A change that has begun ends first.
	_places._process(PlaceSound.DRIFT_SECONDS)
	await _settle()
	var before := _places._loops.duplicate()
	_places.set_paused(true)
	await _settle()
	_check(_places._loops.wind.player.volume_linear == 1.0, "the wind blows on in a short pause")

	FrameSaver.saving = true
	_places._process(PlaceSound.FADE_SECONDS / 2.0)
	var halfway: float = _places._loops.wind.player.volume_linear
	_check(halfway > 0.0 and halfway < 1.0 and _sounding() > 0, "places fade in a long pause")
	_places.set_paused(false)
	_places._process(0.0)
	_check(is_equal_approx(_places._loops.wind.player.volume_linear, halfway), "going on during the fade makes no jump")
	FrameSaver.saving = false
	await _settle()
	_check(_places._loops.wind.player.volume_linear == 1.0, "and brings the sounds back")

	_places.set_paused(true)
	FrameSaver.saving = true
	await _settle()
	_check(_sounding() == 0, "places are silent and cost nothing in a long pause")
	var stopped_at: float = _places._loops.wind.player.get_playback_position()
	# A touch, and an order whose result is shown at once.
	FrameSaver.saving = false
	_places.follow(_with_crew(snapshot, {"id": 1, "task": "gather"}))
	_places._process(PlaceSound.LONGEST_STAY * 2.0)
	_check(_sounding() == 0, "a touch does not bring them back")
	await create_timer(0.2).timeout
	_places.set_paused(false)
	await _settle()
	_check(_places._loops == before and _places._leaving.is_empty(), "the same sounds go on after the pause")
	_check(_places._loops.wind.player.playing and _places._loops.wind.level == 1.0
			and _places._loops.wind.player.volume_linear == 1.0, "as loud as before")
	var moved: float = _places._loops.wind.player.get_playback_position() - stopped_at
	_check(moved >= 0.0 and moved < 0.15, "from the same moment, not %.2f seconds on" % moved)
	_places.set_process(true)


func _check_new_run(snapshot: Dictionary) -> void:
	_places.follow(snapshot)
	_places.set_paused(true)
	_places.clear()
	_check(_places._loops.keys() == ["wind"], "a new run keeps only the wind")
	_places.follow(_with_crew(snapshot, {"id": 1, "task": "gather"}))
	_check(_places.target("work_gather 1") == 1.0, "and is not paused")
