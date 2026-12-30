extends Node3D
## Connects the simulation, the map and the controls.

## Steps used to compare devices. Every device must show the same checksum.
const CHECK_STEPS := 10_000
const NO_SIM := "The simulation library is not built, so nothing can run yet."

@onready var _sim: SimLink = $SimLink
@onready var _camera: MapCamera = $MapCamera
@onready var _ground: Ground = $Ground
@onready var _hud: Hud = $Hud


func _ready() -> void:
	_camera.bounds = Rect2(Vector2.ZERO, _ground.size_in_tiles())
	_camera.look_at_ground(_ground.position)
	_camera.ground_tapped.connect(_on_ground_tapped)
	_hud.start_pressed.connect(_on_start_pressed)
	_hud.check_pressed.connect(_on_check_pressed)
	_hud.pause_pressed.connect(_on_pause_pressed)
	_hud.speed_pressed.connect(_sim.set_speed)
	_sim.pace_changed.connect(_on_pace_changed)
	_sim.advanced.connect(_on_advanced)
	_hud.show_pace(false, true, _sim.speed)
	_hud.show_status("Press Start to begin.")


func _on_start_pressed(run_seed: int) -> void:
	if not _sim.start(run_seed):
		_hud.show_status(NO_SIM)


func _on_check_pressed(run_seed: int) -> void:
	var result := _sim.check(run_seed, CHECK_STEPS)
	if result.is_empty():
		_hud.show_status(NO_SIM)
		return
	_sim.set_paused(true)
	_hud.show_status("Device check: seed %d, step %d" % [run_seed, CHECK_STEPS])
	_hud.show_checksum(result)


func _on_pause_pressed() -> void:
	if _sim.is_running():
		_sim.set_paused(not _sim.paused)
	else:
		_hud.show_status("Nothing is running yet. Press Start first.")


func _on_pace_changed(paused: bool, speed: int) -> void:
	_hud.show_pace(_sim.is_running(), paused, speed)
	if _sim.is_running():
		_on_advanced(_sim.step())


func _on_advanced(step: int) -> void:
	_hud.show_status("Step %d%s" % [step, ", paused" if _sim.paused else ""])
	_hud.show_checksum(_sim.checksum())


func _on_ground_tapped(point: Vector3) -> void:
	var tile := _ground.tile_at(point)
	if _ground.has_tile(tile):
		_ground.mark(tile)
