class_name PaceBar
extends WrapRow
## Pause, speed, and the button that opens everything else.

signal pause_pressed
signal speed_pressed(speed: int)
signal more_toggled(on: bool)

@onready var _pause: Button = %Pause
@onready var _more: Button = %More
@onready var _speeds: Dictionary[int, Button] = {1: %Speed1, 2: %Speed2, 4: %Speed4}


func _ready() -> void:
	super()
	_pause.pressed.connect(pause_pressed.emit)
	_more.toggled.connect(more_toggled.emit)
	for speed in _speeds:
		_speeds[speed].pressed.connect(speed_pressed.emit.bind(speed))


func open_more(open: bool) -> void:
	_more.button_pressed = open


func toggle_more() -> void:
	_more.button_pressed = not _more.button_pressed


## `can_resume` is true while a run is paused.
func show_pace(can_resume: bool, speed: int) -> void:
	_pause.text = tr("screen.pace.resume" if can_resume else "screen.pace.pause")
	for option in _speeds:
		_speeds[option].set_pressed_no_signal(option == speed)
