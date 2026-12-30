class_name SimLink
extends Node
## The only script that talks to the Rust simulation.
##
## Turns frame time, pause and speed into a whole number of simulation steps, so
## the simulation itself never sees a clock. Holds no game rules.

signal started(run_seed: int)
signal advanced(step: int)
signal event_received(event: Dictionary)
signal pace_changed(paused: bool, speed: int)

const SIM_CLASS := &"SlagfallSim"
const SPEEDS: Array[int] = [1, 2, 4]
## After a long stall, catch up by at most this many seconds.
const MAX_CATCH_UP := 0.25

var paused := true
var speed := 1

## Makes a new simulation, or returns null when the Rust library is not loaded.
## Tests replace this with a stand-in.
var make_sim := func() -> Object:
	return ClassDB.instantiate(SIM_CLASS) if ClassDB.class_exists(SIM_CLASS) else null

var _sim: Object
var _part_step := 0.0


func is_running() -> bool:
	return _sim != null


## Starts a new run. Returns false when there is no simulation to run.
func start(run_seed: int) -> bool:
	var sim: Object = make_sim.call()
	if sim == null:
		return false
	_sim = sim
	_sim.start(run_seed)
	_part_step = 0.0
	started.emit(run_seed)
	advanced.emit(step())
	set_paused(false)
	return true


func set_paused(value: bool) -> void:
	paused = value or not is_running()
	pace_changed.emit(paused, speed)


func set_speed(value: int) -> void:
	assert(value in SPEEDS)
	speed = value
	pace_changed.emit(paused, speed)


func send(command: Dictionary) -> void:
	if is_running():
		_sim.send(command)


func step() -> int:
	return _sim.step() if is_running() else 0


func checksum() -> String:
	return _sim.checksum() if is_running() else ""


## Runs a separate simulation for a fixed number of steps and returns its checksum.
## Two devices can only be compared at the same step, which a live run rarely hits.
func check(run_seed: int, steps: int) -> String:
	var sim: Object = make_sim.call()
	if sim == null:
		return ""
	sim.start(run_seed)
	sim.advance(steps)
	return sim.checksum()


func _process(delta: float) -> void:
	if paused or not is_running():
		return
	_part_step += minf(delta, MAX_CATCH_UP) * _sim.steps_per_second() * speed
	var steps := floori(_part_step)
	if steps == 0:
		return
	_part_step -= steps
	for event: Dictionary in _sim.advance(steps):
		event_received.emit(event)
	advanced.emit(step())
