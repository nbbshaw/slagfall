class_name SimLink
extends Node
## The only script that talks to the Rust simulation.
##
## Turns frame time, pause and speed into a whole number of simulation steps, so
## the simulation itself never sees a clock. Holds no game rules.

signal started(run_seed: int)
signal advanced(step: int)
## Sent every frame after any steps, with how far time is towards the next one.
signal frame_passed(part_step: float)
## Sent before the events that answer an order.
signal command_given(command: Dictionary)
signal event_received(event: Dictionary)
signal pace_changed(paused: bool, speed: int)

## The key of the text for when the Rust library is not loaded.
const NO_SIM := "screen.start.no_library"
const SIM_CLASS := &"SlagfallSim"
const SPEEDS: Array[int] = [1, 2, 4]
## After a long stall, catch up by at most this many seconds.
const MAX_CATCH_UP := 0.25

var paused := true
var speed := 1
## A new run stands still until the first order that is not refused, or until the player lets it go on.
var waits_for_order := false

## Makes a new simulation, or returns null when the Rust library is not loaded.
## Tests replace this with a stand-in.
var make_sim := func() -> Object:
	return ClassDB.instantiate(SIM_CLASS) if ClassDB.class_exists(SIM_CLASS) else null

var _sim: Object
var _part_step := 0.0


func is_running() -> bool:
	return _sim != null


## Starts a new run. Returns what went wrong, or nothing when it worked.
func start(run_seed: int) -> String:
	var sim: Object = make_sim.call()
	if sim == null:
		return tr(NO_SIM)
	var problem: String = sim.start_on_land(run_seed) if Looks.land else sim.start(run_seed)
	if not problem.is_empty():
		return problem
	_sim = sim
	_part_step = 0.0
	started.emit(run_seed)
	advanced.emit(step())
	waits_for_order = true
	speed = 1
	set_paused(true)
	return ""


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
	command["step"] = step()
	command_given.emit(command)
	var events: Array = _sim.send(command)
	_report(events)
	if waits_for_order and not events.any(func(event: Dictionary) -> bool: return event.type == "order_refused"):
		set_paused(false)


func step() -> int:
	return _sim.step() if is_running() else 0


## A read-only picture of the region. crates/sim/FORMATS.md lists its fields.
func snapshot() -> Dictionary:
	return _sim.snapshot() if is_running() else {}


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


func _process(delta: float) -> void:
	if not paused and is_running():
		_advance_by(delta)
	frame_passed.emit(_part_step)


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
		event_received.emit(event)
