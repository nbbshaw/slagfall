class_name PlayLog
extends Node
## Writes what a player did in each run to a file on this device, for playtests.
## The game never sends it anywhere. A player can copy it to share it by choice.
##
## Each line is one JSON object with the `step` it happened on, and `ms`, the real time
## since the run began. The seed and the orders are enough to play the run again, unless
## `continued` says that the run was opened from a save. Then the file before this one has the
## part before that. Copying and removing old files both keep the parts of a run together.

const FORMAT := 1
## Older runs are removed, so that they never fill a phone.
const KEPT_RUNS := 20
## Copying reaches at least this many runs, even from before the game was last closed,
## because a run that ended in a crash is the one most worth seeing.
const COPIED_RUNS := 3

## Tests write somewhere else.
var folder := "user://play_logs"

var _sim: SimLink
var _camera: MapCamera
var _file: FileAccess
var _path := ""
var _began := 0
## How many files were begun since the game was opened, which is at least as many as the runs.
var _runs := 0


func watch(sim: SimLink, camera: MapCamera) -> void:
	_sim = sim
	_camera = camera
	sim.started.connect(_on_started)
	sim.command_given.connect(func(command: Dictionary) -> void: _write("order", {"order": command, "view": _view()}))
	sim.pace_changed.connect(func(paused: bool, speed: int) -> void: _write("pace", {"paused": paused, "speed": speed}))
	sim.event_received.connect(_on_event)


func note_play_again() -> void:
	_write("play_again")


## The warning is about to set the speed to 1x. The player did not.
func note_slowed() -> void:
	_write("slowed_at_warning")


## The map is drawn with this share of its width and height from now on, because the phone is slow.
func note_map_sharpness(sharpness: float) -> void:
	_write("map_sharpness", {"sharpness": sharpness})


## The runs since the game was opened, or the newest few if there are more of those.
func text() -> String:
	var all := ""
	for file in _files_of_newest(maxi(_runs, COPIED_RUNS)):
		all += FileAccess.get_file_as_string(file)
	return all


func _notification(what: int) -> void:
	# Phones may close a game that is left like this, without another word.
	if what == NOTIFICATION_APPLICATION_PAUSED:
		_write("left_game")
	elif what == NOTIFICATION_APPLICATION_RESUMED:
		_write("returned")


func _on_started(run_seed: int) -> void:
	DirAccess.make_dir_recursive_absolute(folder)
	# Universal time, because local time goes back an hour once a year.
	var now := Time.get_datetime_string_from_system(true).replace(":", "-")
	_path = "%s/%s_%03d.jsonl" % [folder, now, _runs]
	_file = FileAccess.open(_path, FileAccess.WRITE)
	if _file == null:
		return
	_runs += 1
	_began = Time.get_ticks_msec()
	var size := get_window().size
	_write("run_started", {
		"format": FORMAT,
		# As text, because some JSON readers round large numbers.
		"seed": str(run_seed),
		"continued": _sim.was_continued,
		"version": ProjectSettings.get_setting("application/config/version", ""),
		"system": OS.get_name(),
		"device": OS.get_model_name(),
		"screen": [size.x, size.y],
	})
	var kept := _files_of_newest(KEPT_RUNS)
	for file in _saved_files():
		if file not in kept:
			DirAccess.remove_absolute(file)


## Where the player was looking, in the simulation's units, and from how far, in metres. With
## the size of the screen, this tells where an order was tapped.
func _view() -> Dictionary:
	var at := Ground.to_units(_camera.looking_at())
	return {"x": at.x, "y": at.y, "distance": roundi(_camera.distance())}


func _on_event(event: Dictionary) -> void:
	if event.type == "run_ended":
		_write("run_ended", {"outcome": event.outcome, "fall": event.fall, "rare_metal": event.rare_metal,
				"rare_metal_gathered": event.rare_metal_gathered, "checksum": _sim.checksum()})


func _write(type: String, details := {}) -> void:
	if _file == null:
		return
	var line := {"type": type, "step": _sim.step(), "ms": Time.get_ticks_msec() - _began}
	_file.store_line(JSON.stringify(line.merged(details), "", false))
	# So that nothing is lost if the game is closed.
	_file.flush()


## The files of the newest runs, each with all its parts.
func _files_of_newest(runs: int) -> Array[String]:
	var files := _saved_files()
	var first := files.size()
	while first > 0 and runs > 0:
		first -= 1
		if not _is_later_part(files[first]):
			runs -= 1
	return files.slice(first)


## Whether the run began in an older file.
func _is_later_part(path: String) -> bool:
	var file := FileAccess.open(path, FileAccess.READ)
	return file != null and '"continued":true' in file.get_line()


## From oldest to newest, because each name starts with the time. The log of this run is
## always last, even if the clock was set back. Leaves out files that are not logs.
func _saved_files() -> Array[String]:
	var name := RegEx.create_from_string("^\\d{4}-\\d\\d-\\d\\dT\\d\\d-\\d\\d-\\d\\d_\\d{3,}\\.jsonl$")
	var files: Array[String] = []
	if not DirAccess.dir_exists_absolute(folder):
		return files
	for file in DirAccess.get_files_at(folder):
		if name.search(file) != null:
			files.append(folder.path_join(file))
	files.sort()
	if _path in files:
		files.erase(_path)
		files.append(_path)
	return files
