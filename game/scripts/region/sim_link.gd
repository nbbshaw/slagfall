class_name SimLink
extends Node
## The only script that talks to the Rust simulation.
##
## Turns frame time, pause and speed into a whole number of simulation steps, so
## the simulation itself never sees a clock. Holds no game rules.
##
## Also keeps the run in a file, so that it can go on after the game was closed.

## A run began, or a saved one goes on. `was_continued` says which.
signal started(run_seed: int)
signal advanced(step: int)
## Sent every frame after any steps, with how far time is towards the next one.
signal frame_passed(part_step: float)
## Sent before the events that answer an order.
signal command_given(command: Dictionary)
signal event_received(event: Dictionary)
signal pace_changed(paused: bool, speed: int)
## The run could not be saved. Sent once for each run.
signal save_failed

## The key of the text for when the Rust library is not loaded.
const NO_SIM := "screen.start.no_library"
const SIM_CLASS := &"SlagfallSim"
const SPEEDS: Array[int] = [1, 2, 4]
## After a long stall, catch up by at most this many seconds.
const MAX_CATCH_UP := 0.25
## A crash loses at most this many seconds of play.
const SAVE_EVERY := 10.0

## Whether runs are saved, and Continue is offered.
static var saves_runs := true

var paused := true
var speed := 1
## A new run stands still until the first order that is not refused, or until the player lets it go on.
var waits_for_order := false
## Whether this run was opened from a save.
var was_continued := false
## Tests keep their runs somewhere else.
var save_path := "user://run.save"

## Makes a new simulation, or returns null when the Rust library is not loaded.
## Tests replace this with a stand-in.
var make_sim := func() -> Object:
	return ClassDB.instantiate(SIM_CLASS) if ClassDB.class_exists(SIM_CLASS) else null

## Where slag landed in this run, also before it was saved.
var craters := CraterLog.new()

var _sim: Object
var _part_step := 0.0
## Seconds of play since the last save.
var _unsaved := 0.0
var _save_wanted := false
var _over := false
var _save_failed := false


func is_running() -> bool:
	return _sim != null


## Starts a new run. Returns what went wrong, or nothing when it worked.
func start(run_seed: int) -> String:
	var sim: Object = make_sim.call()
	if sim == null:
		return tr(NO_SIM)
	var problem := _start_sim(sim, run_seed)
	if not problem.is_empty():
		return problem
	_begin(sim, run_seed, false)
	# At once, so that a crash cannot bring back the run that this one replaces.
	save()
	return ""


## With Tally's lasting upgrades and the danger that the player chose, while those are on.
func _start_sim(sim: Object, run_seed: int) -> String:
	if TallyProgress.is_on():
		var carried := [run_seed, TallyProgress.kept(), TallyProgress.danger()]
		return sim.callv(&"start_on_land_with" if Looks.land else &"start_with", carried)
	return sim.start_on_land(run_seed) if Looks.land else sim.start(run_seed)


## Ends the run that a new one replaces, also one that is only saved, and counts it for Tally's
## lasting upgrades. Nothing brings it back.
func give_up() -> void:
	if is_running():
		set_paused(true)
		_over = true
		save()
		return
	var sim: Object = make_sim.call()
	if sim == null or not saves_runs or not sim.load_run(save_path).is_empty():
		return
	TallyProgress.count(sim)
	CraterLog.remove(save_path)
	sim.remove_run(save_path)


## What kind of map a seed gives and how many falls it has, without a run. Empty while every
## map has the same number of falls.
func run_length(run_seed: int) -> Dictionary:
	var sim: Object = make_sim.call()
	return sim.run_length(run_seed) if sim != null and sim.has_method(&"run_length") else {}


## Says why the saved run cannot go on: `no_save`, `other_version` or `damaged`. Returns
## nothing when it can. Leaves the current run and the file alone.
func check_save() -> String:
	if not saves_runs:
		return "no_save"
	var sim: Object = make_sim.call()
	return sim.load_run(save_path) if sim != null else "no_save"


## Goes on with the saved run, paused at the step where it was saved. Returns what
## `check_save` does, and then leaves the current run alone.
func continue_run() -> String:
	var sim: Object = make_sim.call()
	if sim == null or not saves_runs:
		return "no_save"
	var problem: String = sim.load_run(save_path)
	if not problem.is_empty():
		return problem
	_begin(sim, str(sim.snapshot().seed).to_int(), true)
	return ""


## Keeps the run in the file, and returns whether that worked. Once the run is over, makes
## sure that the file is gone.
func save() -> bool:
	_unsaved = 0.0
	_save_wanted = false
	if not saves_runs or not is_running():
		return false
	if _over:
		# Counted first, so that a crash between the two loses nothing.
		var not_counted := TallyProgress.count(_sim)
		if not_counted.is_empty():
			_remove_save()
		else:
			push_warning("The run was not counted for Tally's upgrades: " + not_counted)
		return false
	var problem: String = _sim.save_run(save_path)
	if problem.is_empty():
		craters.save(save_path, str(_sim.snapshot().seed))
		return true
	push_warning("The run was not saved: " + problem)
	if not _save_failed:
		_save_failed = true
		save_failed.emit()
	return false


func set_paused(value: bool) -> void:
	paused = value or not is_running()
	if not paused:
		waits_for_order = false
	pace_changed.emit(paused, speed)


func set_speed(value: int) -> void:
	assert(value in SPEEDS)
	speed = value
	pace_changed.emit(paused, speed)


## Gives the simulation a player's order. It answers at once, even while paused.
func send(command: Dictionary) -> void:
	if not is_running():
		return
	var events := tell(command)
	if waits_for_order and not events.any(func(event: Dictionary) -> bool: return event.type == "order_refused"):
		set_paused(false)


## Gives it a choice from the settings, which does not start the clock as an order does.
## Returns the events.
func tell(command: Dictionary) -> Array:
	command["step"] = step()
	command_given.emit(command)
	var events: Array = _sim.send(command)
	_report(events)
	return events


func step() -> int:
	return _sim.step() if is_running() else 0


## A read-only picture of the region. crates/sim/FORMATS.md lists its fields.
func snapshot() -> Dictionary:
	return _sim.snapshot() if is_running() else {}


## Asks the simulation something that changes nothing, such as `building_spot`, by the name
## of its method. Returns null when nothing runs.
func ask(question: StringName, details: Array = []) -> Variant:
	return _sim.callv(question, details) if is_running() else null


## The land of the run, which never changes. crates/sim/FORMATS.md lists its fields.
func region() -> Dictionary:
	return _sim.region() if is_running() else {}


func steps_per_second() -> int:
	return _sim.steps_per_second() if is_running() else 1


func checksum() -> String:
	return _sim.checksum() if is_running() else ""


## Plays the simulation's built-in recording and returns its checksum, which must be
## the same on every device. Leaves the current run alone.
func platform_check() -> String:
	var sim: Object = make_sim.call()
	return sim.platform_check() if sim != null else ""


func _notification(what: int) -> void:
	# Phones may close a game that is left like this, without another word.
	if what == NOTIFICATION_APPLICATION_PAUSED:
		save()


## The game is closing, or another screen opens.
func _exit_tree() -> void:
	save()


func _process(delta: float) -> void:
	if not paused and is_running():
		_advance_by(delta)
		_unsaved += delta
		if _save_wanted or _unsaved >= SAVE_EVERY:
			save()
	frame_passed.emit(_part_step)


## If this fails, it is tried again when the player leaves or closes the game.
func _remove_save() -> void:
	CraterLog.remove(save_path)
	var problem: String = _sim.remove_run(save_path)
	if not problem.is_empty():
		push_warning("The save of a finished run is still there: " + problem)


func _begin(sim: Object, run_seed: int, continued: bool) -> void:
	_sim = sim
	was_continued = continued
	_part_step = 0.0
	_unsaved = 0.0
	_save_wanted = false
	_over = false
	_save_failed = false
	speed = 1
	if continued:
		craters.restore(save_path, str(sim.snapshot().seed), step())
	else:
		craters.clear()
	# A saved run whose clock never ran still waits too.
	waits_for_order = step() == 0
	started.emit(run_seed)
	advanced.emit(step())
	set_paused(true)


func _advance_by(delta: float) -> void:
	_part_step += minf(delta, MAX_CATCH_UP) * _sim.steps_per_second() * speed
	var steps := floori(_part_step)
	if steps == 0:
		return
	_part_step -= steps
	# The last step goes alone, so that drawing can smooth over exactly one step.
	for count: int in [steps - 1, 1]:
		if count > 0:
			_report(_sim.advance(count))
			advanced.emit(step())


func _report(events: Array) -> void:
	for event: Dictionary in events:
		if event.type == "phase_started":
			_save_wanted = true
		elif event.type == "slag_landed":
			craters.add(event)
		elif event.type == "run_ended":
			_over = true
			save()
		event_received.emit(event)
