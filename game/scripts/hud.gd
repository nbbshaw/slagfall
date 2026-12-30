class_name Hud
extends CanvasLayer
## The run controls: start, pause, speed, and the checksum used to compare devices.

signal start_pressed(run_seed: int)
signal pause_pressed
signal speed_pressed(speed: int)
signal check_pressed
signal crew_pressed(crew: int)

## How long a short message stays, in seconds.
const NOTICE_TIME := 4.0

@onready var _safe_area: MarginContainer = %SafeArea
@onready var _phase: Label = %Phase
@onready var _crews: Container = %Crews
@onready var _status: Label = %Status
@onready var _notice: Label = %Notice
@onready var _notice_timer: Timer = %NoticeTimer
@onready var _checksum: Label = %Checksum
@onready var _seed: LineEdit = %Seed
@onready var _start: Button = %Start
@onready var _pause: Button = %Pause
@onready var _check: Button = %Check
@onready var _speeds: Dictionary[int, Button] = {1: %Speed1, 2: %Speed2, 4: %Speed4}


func _ready() -> void:
	_start.pressed.connect(func() -> void: start_pressed.emit(_seed_value()))
	_check.pressed.connect(check_pressed.emit)
	_pause.pressed.connect(pause_pressed.emit)
	for speed in _speeds:
		_speeds[speed].pressed.connect(speed_pressed.emit.bind(speed))
	_seed.text_submitted.connect(func(_text: String) -> void: _seed.release_focus())
	_notice_timer.timeout.connect(_notice.hide)
	get_window().size_changed.connect(_fit_screen)
	_fit_screen()


func show_status(text: String) -> void:
	_status.text = text


## Answers an action that has no other visible result. Stays up while a run goes on.
func show_notice(text: String) -> void:
	_notice.text = text
	_notice.show()
	_notice_timer.start(NOTICE_TIME)


func hide_notice() -> void:
	_notice.hide()


## Says what the fall is doing now and how long until that changes.
func show_phase(phase: String, fall: int, seconds_left: int) -> void:
	var time := "%d:%02d" % [seconds_left / 60, seconds_left % 60]
	match phase:
		"calm":
			_phase.text = "Fall %d: warning in %s" % [fall, time]
		"warning":
			_phase.text = "Fall %d: slag lands in %s" % [fall, time]
		"fall":
			_phase.text = "Slag is landing: %s left" % time
		"salvage":
			_phase.text = "Fall %d is over: calm in %s" % [fall, time]
	_phase.add_theme_color_override(
			"font_color", Palette.DANGER if phase in ["warning", "fall"] else Palette.HULL_LIGHT)
	_phase.show()


## Shows one button for each crew, with the chosen one lit. 0 means none is chosen.
func show_crews(ids: Array[int], chosen: int) -> void:
	while _crews.get_child_count() > ids.size():
		var extra := _crews.get_child(-1)
		_crews.remove_child(extra)
		extra.queue_free()
	for index in ids.size():
		var button: Button
		if index < _crews.get_child_count():
			button = _crews.get_child(index)
		else:
			button = _speeds[1].duplicate(0)
			button.unique_name_in_owner = false
			button.button_group = null
			button.custom_minimum_size.x = 80
			button.pressed.connect(func() -> void: crew_pressed.emit(button.get_meta("crew")))
			_crews.add_child(button)
		button.name = "Crew%d" % ids[index]
		button.set_meta("crew", ids[index])
		button.text = "Crew %d" % ids[index]
		button.set_pressed_no_signal(ids[index] == chosen)


func show_checksum(text: String) -> void:
	_checksum.text = text


func show_pace(running: bool, paused: bool, speed: int) -> void:
	_start.text = "Restart" if running else "Start"
	_pause.text = "Resume" if running and paused else "Pause"
	for option in _speeds:
		_speeds[option].set_pressed_no_signal(option == speed)


func _unhandled_key_input(event: InputEvent) -> void:
	if not event.is_pressed() or event.is_echo():
		return
	match (event as InputEventKey).physical_keycode:
		KEY_SPACE:
			pause_pressed.emit()
		KEY_1:
			speed_pressed.emit(1)
		KEY_2:
			speed_pressed.emit(2)
		KEY_3:
			speed_pressed.emit(4)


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
