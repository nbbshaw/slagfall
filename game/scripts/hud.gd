class_name Hud
extends CanvasLayer
## The panels and buttons over the map. Shows what it is told and reports presses.

signal start_pressed(run_seed: int)
signal pause_pressed
signal speed_pressed(speed: int)
signal check_pressed
signal copy_log_pressed
signal play_again_pressed
signal crew_pressed(crew: int)
signal shelter_pressed
signal treat_pressed
signal repair_pad_pressed
signal repair_shield_pressed
signal build_shield_pressed
signal cancel_pressed
## Setting up a run has taken the place of the order buttons.
signal setup_opened

## How long a short message stays, in seconds.
const NOTICE_TIME := 5.0
## On screens lower than this, a report starts as one line, to leave the map in view.
const LOW_SCREEN := 480.0
const TASKS: Dictionary[String, String] = {
	"idle": "Waiting",
	"move": "Moving",
	"shelter": "To shelter",
	"gather": "Gathering",
	"repair_pad": "Repairing",
	"repair_shield": "Repairing",
}

var _running := false
var _run_over := false

@onready var _safe_area: MarginContainer = %SafeArea
@onready var _phase: Label = %Phase
@onready var _stores: Label = %Stores
@onready var _status: Label = %Status
@onready var _notice: Label = %Notice
@onready var _notice_timer: Timer = %NoticeTimer
@onready var _report: Control = %Report
@onready var _report_title: Label = %ReportTitle
@onready var _report_text: Label = %ReportText
@onready var _report_scroll: Control = %ReportScroll
@onready var _report_button: Button = %ReportButton
@onready var _order_row: Control = %OrderRow
@onready var _crews: Container = %Crews
@onready var _shelter: Button = %Shelter
@onready var _treat: Button = %Treat
@onready var _repair_pad: Button = %RepairPad
@onready var _repair_shield: Button = %RepairShield
@onready var _build_shield: Button = %BuildShield
@onready var _cancel: Button = %Cancel
@onready var _pause: Button = %Pause
@onready var _more: Button = %More
@onready var _setup: Control = %Setup
@onready var _seed: LineEdit = %Seed
@onready var _start: Button = %Start
@onready var _speeds: Dictionary[int, Button] = {1: %Speed1, 2: %Speed2, 4: %Speed4}


func _ready() -> void:
	_start.pressed.connect(_press_start)
	(%Check as Button).pressed.connect(check_pressed.emit)
	(%CopyLog as Button).pressed.connect(copy_log_pressed.emit)
	_pause.pressed.connect(pause_pressed.emit)
	_shelter.pressed.connect(shelter_pressed.emit)
	_treat.pressed.connect(treat_pressed.emit)
	_repair_pad.pressed.connect(repair_pad_pressed.emit)
	_repair_shield.pressed.connect(repair_shield_pressed.emit)
	_build_shield.pressed.connect(build_shield_pressed.emit)
	_cancel.pressed.connect(cancel_pressed.emit)
	_report_button.pressed.connect(_press_report_button)
	_more.toggled.connect(_show_setup)
	for speed in _speeds:
		_speeds[speed].pressed.connect(speed_pressed.emit.bind(speed))
	_seed.text_submitted.connect(func(_text: String) -> void: _seed.release_focus())
	_notice_timer.timeout.connect(_notice.hide)
	get_window().size_changed.connect(_fit_screen)
	_more.button_pressed = true
	_fit_screen()


## Clears away the last run and the choices for starting one.
func show_new_run() -> void:
	_run_over = false
	_notice.hide()
	_report.hide()
	_running = true
	_more.button_pressed = false
	_show_setup(false)


func show_status(text: String) -> void:
	_status.text = text


## Answers an action that has no other visible result. Stays up while a run is paused.
func show_notice(text: String) -> void:
	_notice.text = text
	_notice.show()
	_notice_timer.start(NOTICE_TIME)


func hide_notice() -> void:
	_notice.hide()


## Shows what the fall is doing, what is in store, and how the crews are.
func show_snapshot(snapshot: Dictionary, steps_per_second: int) -> void:
	var steps_left: int = snapshot.phase_ends_at_step - snapshot.step
	_show_phase(snapshot, ceili(float(steps_left) / steps_per_second))
	_stores.text = "Metal %d   Rare %d   Pad %d/%d" % [
			snapshot.metal, snapshot.rare_metal, snapshot.pad.health, snapshot.pad.max_health]
	_stores.show()
	_build_shield.text = "New shield\n%d + %d rare" % [snapshot.shield_metal_cost, snapshot.shield_rare_metal_cost]
	_treat.text = "Treat\n%d rare" % snapshot.treatment_cost
	_show_crews(snapshot.crews)


## A crew that is down can only be treated, and only at times. New shield comes first, so
## that it stays in place whatever is chosen.
func show_choice(crew: int, crew_down: bool, can_be_treated: bool, shield: int, building: bool) -> void:
	for button: Button in _crews.get_children():
		button.set_pressed_no_signal(button.get_meta("crew") == crew)
	_build_shield.set_pressed_no_signal(building)
	_cancel.visible = shield != 0 or building
	_treat.visible = can_be_treated
	for order: Button in [_shelter, _repair_pad, _repair_shield]:
		order.visible = crew != 0 and not crew_down


func show_report(title: String, text: String, run_over: bool) -> void:
	_run_over = run_over
	if run_over:
		_notice_timer.paused = false
	_report_title.text = title
	_report_text.text = text
	var low := get_window().get_visible_rect().size.y < LOW_SCREEN
	_report_scroll.custom_minimum_size.y = 72.0 if low else 130.0
	_open_report(run_over or not low)
	_report.show()


func hide_report() -> void:
	_report.hide()


func show_pace(running: bool, paused: bool, speed: int) -> void:
	_notice_timer.paused = running and paused and not _run_over
	_start.text = "Restart" if running else "Start"
	_pause.text = "Resume" if running and paused else "Pause"
	for option in _speeds:
		_speeds[option].set_pressed_no_signal(option == speed)


func _open_report(open: bool) -> void:
	_report_scroll.visible = open
	_report_button.text = "Play again" if _run_over else "Close" if open else "Details"


func _unhandled_key_input(event: InputEvent) -> void:
	if not event.is_pressed() or event.is_echo():
		return
	match (event as InputEventKey).physical_keycode:
		KEY_ESCAPE:
			cancel_pressed.emit()
		KEY_SPACE:
			pause_pressed.emit()
		KEY_1:
			speed_pressed.emit(1)
		KEY_2:
			speed_pressed.emit(2)
		KEY_3:
			speed_pressed.emit(4)


func _show_phase(snapshot: Dictionary, seconds_left: int) -> void:
	var time := "%d:%02d" % [seconds_left / 60, seconds_left % 60]
	var fall := "Fall %d of %d" % [snapshot.fall, snapshot.last_fall]
	var phase: String = snapshot.phase
	if snapshot.outcome != null:
		_phase.text = "The run is over"
	elif phase == "calm":
		_phase.text = "%s: warning in %s" % [fall, time]
	elif phase == "warning":
		_phase.text = "%s: slag lands in %s" % [fall, time]
	elif phase == "fall":
		_phase.text = "Slag is landing: %s left" % time
	elif phase == "salvage":
		_phase.text = "Salvage before it cools: %s" % time
	_phase.add_theme_color_override(
			"font_color", Palette.DANGER if phase in ["warning", "fall"] else Palette.HULL_LIGHT)
	_phase.show()


## One button for each crew, with its health and what it is doing.
func _show_crews(crews: Array) -> void:
	while _crews.get_child_count() > crews.size():
		var extra := _crews.get_child(-1)
		_crews.remove_child(extra)
		extra.queue_free()
	for index in crews.size():
		var crew: Dictionary = crews[index]
		if index == _crews.get_child_count():
			_crews.add_child(_new_crew_button())
		var button: Button = _crews.get_child(index)
		button.name = "Crew%d" % crew.id
		button.set_meta("crew", crew.id)
		button.text = "%d %s %d\n%s" % [crew.id, crew.name, crew.health, _task(crew)]


func _new_crew_button() -> Button:
	var button: Button = _build_shield.duplicate(0)
	button.unique_name_in_owner = false
	button.button_pressed = false
	button.custom_minimum_size.x = 104
	button.add_theme_font_size_override("font_size", 13)
	button.clip_text = true
	button.pressed.connect(func() -> void: crew_pressed.emit(button.get_meta("crew")))
	return button


func _task(crew: Dictionary) -> String:
	if crew.health == 0:
		return "Down"
	if CrewShape.is_sheltered(crew):
		return "Safe"
	return TASKS.get(crew.task, "Busy")


## Setting up a run takes the place of giving orders, so that both fit on a phone.
func _show_setup(on: bool) -> void:
	_setup.visible = on
	_order_row.visible = _running and not on
	if on:
		setup_opened.emit()


func _press_start() -> void:
	start_pressed.emit(_seed_value())


func _press_report_button() -> void:
	if _run_over:
		play_again_pressed.emit()
		_press_start()
	elif _report_scroll.visible:
		_report.hide()
	else:
		_open_report(true)


## Any text works as a seed: whole numbers are used as they are, words are hashed.
func _seed_value() -> int:
	_seed.release_focus()
	var text := _seed.text.strip_edges()
	return text.to_int() if text.is_valid_int() else text.hash()


## Makes one layout unit about 1/160 inch on phones, so that a 48 unit button is
## finger sized on every screen, and keeps controls clear of notches.
func _fit_screen() -> void:
	var window := get_window()
	var scale := DisplayServer.screen_get_scale()
	if OS.has_feature("mobile"):
		scale = DisplayServer.screen_get_dpi() / 160.0
	window.content_scale_factor = maxf(scale, 1.0)

	var safe := Rect2(Vector2.ZERO, window.size)
	if OS.has_feature("mobile"):
		safe = safe.intersection(Rect2(DisplayServer.get_display_safe_area()))
	var margins := {
		"margin_left": safe.position.x,
		"margin_top": safe.position.y,
		"margin_right": window.size.x - safe.end.x,
		"margin_bottom": window.size.y - safe.end.y,
	}
	for side: String in margins:
		_safe_area.add_theme_constant_override(side, 12 + ceili(margins[side] / window.content_scale_factor))
