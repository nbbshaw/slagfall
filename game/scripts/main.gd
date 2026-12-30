extends Node3D
## Connects the simulation, the map and the controls.

const NO_SIM := "The simulation library is not built, so nothing can run yet."
const REFUSED: Dictionary[String, String] = {
	"no_such_crew": "That crew is gone.",
	"outside_map": "That is outside the map.",
}
## How close to a crew a tap must be to choose it, in layout units.
const CREW_REACH := 32.0
## The same while another crew waits for its order, so that short trips can be ordered.
const OTHER_CREW_REACH := 12.0

@onready var _sim: SimLink = $SimLink
@onready var _camera: MapCamera = $MapCamera
@onready var _ground: Ground = $Ground
@onready var _region: RegionView = $RegionView
@onready var _hud: Hud = $Hud

## The crew that the next tap on the ground sends, or 0 for none.
var _chosen := 0
var _crews: Array[int] = []


func _ready() -> void:
	_camera.bounds = Rect2(Vector2.ZERO, _ground.size_in_metres())
	_camera.look_at_ground(_ground.position)
	_camera.ground_tapped.connect(_on_ground_tapped)
	_hud.start_pressed.connect(_on_start_pressed)
	_hud.check_pressed.connect(_on_check_pressed)
	_hud.pause_pressed.connect(_on_pause_pressed)
	_hud.speed_pressed.connect(_sim.set_speed)
	_hud.crew_pressed.connect(_choose_crew)
	_sim.pace_changed.connect(_on_pace_changed)
	_sim.started.connect(_on_started)
	_sim.advanced.connect(_on_advanced)
	_sim.frame_passed.connect(_region.draw)
	_sim.event_received.connect(_on_event)
	_hud.show_pace(false, true, _sim.speed)
	_hud.show_status("Press Start to begin.")


func _on_start_pressed(run_seed: int) -> void:
	if not _sim.start(run_seed):
		_hud.show_notice(NO_SIM)


func _on_started(_run_seed: int) -> void:
	_chosen = 0
	_ground.unmark()
	_ground.resize(_sim.snapshot().map_size)
	_camera.bounds = Rect2(Vector2.ZERO, _ground.size_in_metres())
	_region.clear()
	_region.choose_crew(0)
	_hud.hide_notice()


func _on_check_pressed() -> void:
	var result := _sim.platform_check()
	if result.is_empty():
		_hud.show_notice(NO_SIM)
		return
	_sim.set_paused(true)
	_hud.show_status("Device check. Every device must show this:")
	_hud.show_checksum(result)


func _on_pause_pressed() -> void:
	if _sim.is_running():
		_sim.set_paused(not _sim.paused)
	else:
		_hud.show_notice("Nothing is running yet. Press Start first.")


func _on_pace_changed(paused: bool, speed: int) -> void:
	_hud.show_pace(_sim.is_running(), paused, speed)
	if _sim.is_running():
		_show_step(_sim.step())


func _on_advanced(step: int) -> void:
	_show_step(step)
	var snapshot := _sim.snapshot()
	_region.show_snapshot(snapshot)
	var steps_left: int = snapshot.phase_ends_at_step - step
	_hud.show_phase(snapshot.phase, snapshot.fall, ceili(float(steps_left) / _sim.steps_per_second()))
	_crews.clear()
	for crew: Dictionary in snapshot.crews:
		_crews.append(crew.id)
	if _chosen not in _crews:
		_chosen = 0
	_hud.show_crews(_crews, _chosen)


func _show_step(step: int) -> void:
	_hud.show_status("Step %d%s" % [step, ", paused" if _sim.paused else ""])
	_hud.show_checksum(_sim.checksum())


func _on_event(event: Dictionary) -> void:
	_region.show_event(event)
	match event.type:
		"order_refused":
			_hud.show_notice(REFUSED.get(event.reason, "That order could not be carried out."))
		"phase_started":
			if event.phase == "warning":
				_hud.show_notice("Slagfall ahead. The striped rings show where it may land.")


func _on_ground_tapped(point: Vector3) -> void:
	var crew := _crew_near(point)
	if crew != 0:
		_choose_crew(crew)
	elif not _ground.has_point(point):
		_hud.show_notice(REFUSED.outside_map)
	elif _chosen != 0:
		_send_crew(_chosen, point)
	else:
		_ground.mark(Ground.tile_at(point))
		if _sim.is_running():
			_hud.show_notice("Choose a crew first, then tap where to send it.")


## Chooses a crew, or lets it go if it was already chosen.
func _choose_crew(crew: int) -> void:
	_chosen = 0 if crew == _chosen else crew
	_region.choose_crew(_chosen)
	_hud.show_crews(_crews, _chosen)
	if _chosen != 0:
		_hud.show_notice("Tap where to send crew %d." % _chosen)
	else:
		_hud.hide_notice()


func _send_crew(crew: int, point: Vector3) -> void:
	var to := Ground.to_units(point)
	_hud.hide_notice()
	_ground.unmark()
	_sim.send({"type": "move_crew", "crew": crew, "x": to.x, "y": to.y})
	# Shows the new destination even while paused.
	_region.show_snapshot(_sim.snapshot())


## The crew closest to a tap, if it is within reach on screen, or 0. Never the chosen
## crew: a tap beside it sends it a short way, and its button lets it go.
func _crew_near(point: Vector3) -> int:
	var tap := _camera.unproject_position(point)
	var nearest := 0
	var reach := CREW_REACH if _chosen == 0 else OTHER_CREW_REACH
	for crew in _crews:
		if crew == _chosen:
			continue
		# Aim for the middle of the figure, not its feet.
		var distance := tap.distance_to(_camera.unproject_position(_region.crew_position(crew) + Vector3.UP * 3.0))
		if distance < reach:
			nearest = crew
			reach = distance
	return nearest
