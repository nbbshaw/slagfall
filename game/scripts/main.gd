extends Node3D
## Connects the simulation, the map, the orders and the controls.

const REFUSED: Dictionary[String, String] = {
	"crew_down": "That crew is down. Choose it and press Treat once it is calm.",
	"crew_not_down": "That crew does not need treatment.",
	"not_calm": "Crews can only be treated while it is calm.",
	"no_such_crew": "That crew is gone.",
	"no_such_pile": "That metal is gone.",
	"no_such_shield": "That shield is gone.",
	"not_enough_metal": "Not enough metal.",
	"not_enough_rare_metal": "Not enough rare metal. Gather it from slag while it is hot.",
	"nothing_to_repair": "Nothing to repair there.",
	"outside_map": "That is outside the map.",
	"run_over": "This run is over.",
}
const FINISHED: Dictionary[String, String] = {
	"no_metal": "%s stopped: there is no metal left for repairs.",
	"pile_empty": "%s has gathered everything there.",
	"repaired": "%s has finished the repair.",
}

@onready var _sim: SimLink = $SimLink
@onready var _orders: Orders = $Orders
@onready var _camera: MapCamera = $MapCamera
@onready var _ground: Ground = $Ground
@onready var _region: RegionView = $RegionView
@onready var _hud: Hud = $Hud
@onready var _play_log: PlayLog = $PlayLog

var _report := FallReport.new()
var _crew_names := {}
var _run_over := false
## Names of the crews that wait for treatment as calm begins.
var _awaiting: Array[String] = []


func _ready() -> void:
	_camera.bounds = Rect2(Vector2.ZERO, _ground.size_in_metres())
	_camera.look_at_ground(_ground.position)
	_camera.ground_tapped.connect(_on_ground_tapped)
	_hud.start_pressed.connect(_on_start_pressed)
	_hud.check_pressed.connect(_on_check_pressed)
	_hud.copy_log_pressed.connect(_on_copy_log_pressed)
	_hud.play_again_pressed.connect(_play_log.note_play_again)
	_hud.pause_pressed.connect(_on_pause_pressed)
	_hud.speed_pressed.connect(_sim.set_speed)
	_hud.crew_pressed.connect(_orders.toggle_crew)
	_hud.shelter_pressed.connect(_orders.shelter)
	_hud.treat_pressed.connect(_orders.treat)
	_hud.repair_pad_pressed.connect(_orders.repair_pad)
	_hud.repair_shield_pressed.connect(_orders.repair_shield)
	_hud.cancel_pressed.connect(_orders.clear)
	_hud.setup_opened.connect(_orders.clear)
	_hud.build_shield_pressed.connect(_orders.toggle_new_shield)
	_orders.command_given.connect(_on_command_given)
	_orders.choice_changed.connect(_on_choice_changed)
	_orders.notice_wanted.connect(_hud.show_notice)
	_play_log.watch(_sim)
	_sim.pace_changed.connect(_on_pace_changed)
	_sim.started.connect(_on_started)
	_sim.advanced.connect(_on_advanced)
	_sim.frame_passed.connect(_region.draw)
	_sim.event_received.connect(_on_event)
	_hud.show_pace(false, true, _sim.speed)
	_hud.show_status("Press Start to begin.")


func _on_start_pressed(run_seed: int) -> void:
	var problem := _sim.start(run_seed)
	if not problem.is_empty():
		_hud.show_notice(problem)


func _on_started(_run_seed: int) -> void:
	_run_over = false
	_report.start_run()
	_ground.unmark()
	_ground.resize(_sim.snapshot().map_size)
	_camera.bounds = Rect2(Vector2.ZERO, _ground.size_in_metres())
	var pad: Dictionary = _sim.snapshot().pad
	_camera.go_to(Ground.to_world(pad.x, pad.y))
	_region.clear()
	_orders.clear()
	_hud.show_new_run()


func _on_check_pressed() -> void:
	var result := _sim.platform_check()
	if result.is_empty():
		_hud.show_notice(SimLink.NO_SIM)
		return
	_sim.set_paused(true)
	_hud.show_status("Every device must show this:\n" + result)


func _on_copy_log_pressed() -> void:
	var text := _play_log.text()
	if text.is_empty():
		_hud.show_notice("There is no play log yet. Play a run first.")
	elif DisplayServer.has_feature(DisplayServer.FEATURE_CLIPBOARD):
		DisplayServer.clipboard_set(text)
		_hud.show_notice("Copied the play log. Paste it wherever you want to share it.")
	else:
		_hud.show_notice("The play log is in " + ProjectSettings.globalize_path(_play_log.folder))


func _on_pause_pressed() -> void:
	if _run_over:
		_hud.show_notice("This run is over. Press Play again.")
	elif _sim.is_running():
		_sim.set_paused(not _sim.paused)
	else:
		_hud.show_notice("Nothing is running yet. Press Start first.")


func _on_pace_changed(paused: bool, speed: int) -> void:
	_hud.show_pace(_sim.is_running(), paused, speed)
	if _sim.is_running():
		_show_step(_sim.step())


func _on_advanced(step: int) -> void:
	_show_step(step)
	_show_snapshot()


func _show_step(step: int) -> void:
	_hud.show_status("Step %d%s   %s" % [step, ", paused" if _sim.paused else "", _sim.checksum()])


func _show_snapshot() -> void:
	var snapshot := _sim.snapshot()
	for crew: Dictionary in snapshot.crews:
		_crew_names[crew.id] = crew.name
	_orders.steps_per_second = _sim.steps_per_second()
	_orders.update(snapshot)
	_region.show_snapshot(snapshot, _sim.steps_per_second())
	_hud.show_snapshot(snapshot, _sim.steps_per_second())
	_on_choice_changed()


func _on_choice_changed() -> void:
	_region.choose(_orders.chosen_crew(), _orders.chosen_shield())
	_hud.show_choice(_orders.chosen_crew(), _orders.chosen_crew_is_down(),
			_orders.chosen_crew_can_be_treated(), _orders.chosen_shield(), _orders.choice == Orders.Choice.NEW_SHIELD)


func _on_event(event: Dictionary) -> void:
	_region.show_event(event)
	_report.add(event, _crew_names)
	match event.type:
		"order_refused":
			_hud.show_notice(REFUSED.get(event.reason, "That order could not be carried out."))
		"crew_awaits_treatment":
			_awaiting.append(_crew_names.get(event.crew, "A crew"))
			var who := "%s is down. Choose it to treat it for %d rare metal."
			if _awaiting.size() > 1:
				who = "%s are down. Choose one to treat it for %d rare metal."
			_hud.show_notice(who % [" and ".join(_awaiting), event.rare_metal_cost])
		"crew_finished":
			if event.reason in FINISHED:
				_hud.show_notice(FINISHED[event.reason] % _crew_names.get(event.crew, "A crew"))
		"phase_started":
			_on_phase_started(event)
		"run_ended":
			_on_run_ended(event)


func _on_phase_started(event: Dictionary) -> void:
	match event.phase:
		"calm":
			_awaiting.clear()
		"warning":
			_report.start_fall(event.fall)
			_hud.hide_report()
			_hud.show_notice("Slag will land in the striped rings, and usually hurts crews up to the dashed ones.")
		"salvage":
			_hud.show_report("Fall %d: %s" % [event.fall, _report.summary()], _report.text(), false)


func _on_run_ended(event: Dictionary) -> void:
	_run_over = true
	_hud.hide_notice()
	_orders.clear()
	_sim.set_paused(true)
	var won: bool = event.outcome == "survived"
	var title := "The pad survived every fall" if won else "The pad was lost in fall %d" % event.fall
	var score := "You kept %d rare metal, of %d gathered.\n" % [event.rare_metal, event.rare_metal_gathered]
	_hud.show_report(title, score + _report.run_text(), true)


func _on_ground_tapped(point: Vector3) -> void:
	if not _ground.has_point(point):
		_hud.show_notice(REFUSED.outside_map)
	elif not _orders.tap(point, _camera.unproject_position):
		_ground.mark(Ground.tile_at(point))
		if _sim.is_running():
			_hud.show_notice("Choose a crew first, then tap where to send it.")


func _on_command_given(command: Dictionary) -> void:
	_hud.hide_notice()
	_ground.unmark()
	_sim.send(command)
	# Shows the result even while paused.
	_show_snapshot()
