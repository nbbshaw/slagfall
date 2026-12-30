class_name Hud
extends CanvasLayer
## Lays out the region screen's panels and decides which of them share the screen.
## Each panel has its own scene and script, and says when something on it is pressed.

signal cancel_pressed
signal pause_pressed
signal speed_pressed(speed: int)
## Setting up a run has taken the place of the order buttons.
signal setup_opened

const SPEED_ACTIONS: Dictionary[StringName, int] = {&"speed_1": 1, &"speed_2": 2, &"speed_4": 4}

@onready var status: StatusPanel = %StatusPanel
@onready var report: ReportPanel = %ReportPanel
@onready var orders: OrderBar = %OrderBar
@onready var pace: PaceBar = %PaceBar
@onready var setup: SetupPanel = %SetupPanel

var _running := false


func _ready() -> void:
	pace.pause_pressed.connect(pause_pressed.emit)
	pace.speed_pressed.connect(speed_pressed.emit)
	pace.more_toggled.connect(_show_setup)
	orders.cancel_pressed.connect(cancel_pressed.emit)
	pace.open_more(true)


## Clears away the last run and the choices for starting one.
func show_new_run() -> void:
	_running = true
	status.hide_notice()
	report.hide()
	pace.open_more(false)
	_show_setup(false)


func show_snapshot(snapshot: Dictionary, steps_per_second: int) -> void:
	status.show_snapshot(snapshot, steps_per_second)
	orders.show_snapshot(snapshot)


func show_pace(running: bool, paused: bool, speed: int) -> void:
	status.hold_notice(running and paused)
	setup.show_running(running)
	pace.show_pace(running and paused, speed)


func _unhandled_key_input(event: InputEvent) -> void:
	if event.is_action_pressed(&"cancel"):
		cancel_pressed.emit()
	elif event.is_action_pressed(&"pause"):
		pause_pressed.emit()
	else:
		for action in SPEED_ACTIONS:
			if event.is_action_pressed(action):
				speed_pressed.emit(SPEED_ACTIONS[action])


## Setting up a run takes the place of giving orders, so that both fit on a phone.
func _show_setup(on: bool) -> void:
	setup.visible = on
	orders.visible = _running and not on
	if on:
		setup_opened.emit()
