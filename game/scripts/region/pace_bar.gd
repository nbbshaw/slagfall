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


## Its width with the longest word for pause, so that nothing beside it moves when that changes.
func most_width() -> float:
	var gap := get_theme_constant(&"h_separation")
	var width := -float(gap)
	for button: Button in get_children():
		width += button.get_combined_minimum_size().x + gap
	var longest := 0.0
	for key: String in ["begin", "resume", "pause"]:
		longest = maxf(longest, TextSize.button_width(_pause, tr("screen.pace." + key)))
	return width + maxf(longest - _pause.get_combined_minimum_size().x, 0.0)


func toggle_more() -> void:
	_more.button_pressed = not _more.button_pressed


## `can_resume` is true while a run is paused, and `waiting` until a new run has begun.
func show_pace(can_resume: bool, speed: int, waiting := false) -> void:
	_pause.text = tr("screen.pace.begin" if waiting else "screen.pace.resume" if can_resume else "screen.pace.pause")
	for option in _speeds:
		_speeds[option].set_pressed_no_signal(option == speed)
