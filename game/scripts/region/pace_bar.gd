class_name PaceBar
extends Control
## Pause, speed, and the button that opens everything else. The bar around it places them.

signal pause_pressed
signal speed_pressed(speed: int)
signal more_toggled(on: bool)

const PAUSE := preload("res://art/line_icons/pause.svg")
const MORE := preload("res://art/line_icons/more.svg")
const PLAY := preload("res://art/line_icons/play.svg")
const WORDS: Array[String] = ["begin", "resume", "pause"]

var _word := "pause"
var _with_words := true

@onready var pause: Button = %Pause
@onready var more: Button = %More
@onready var _speeds: Dictionary[int, Button] = {1: %Speed1, 2: %Speed2, 4: %Speed4}


func _ready() -> void:
	pause.pressed.connect(pause_pressed.emit)
	more.toggled.connect(more_toggled.emit)
	for speed in _speeds:
		_speeds[speed].pressed.connect(speed_pressed.emit.bind(speed))


func speeds() -> Array:
	return _speeds.values()


func open_more(open: bool) -> void:
	more.button_pressed = open


func toggle_more() -> void:
	more.button_pressed = not more.button_pressed


## As wide as its longest word, so that nothing beside it moves when that changes, or as its sign.
func pause_width(with_words: bool) -> float:
	var longest := 0.0
	if with_words:
		for word in WORDS:
			longest = maxf(longest, ceilf(TextSize.button_width(pause, tr("screen.pace." + word))))
	return longest


func more_width(with_words: bool) -> float:
	return ceilf(TextSize.button_width(more, tr("screen.pace.more"))) if with_words else 0.0


## Whether pause and More have their words, or only signs.
func show_words(on: bool) -> void:
	_with_words = on
	pause.icon = null if on else PAUSE if _word == "pause" else PLAY
	pause.text = tr("screen.pace." + _word) if on else ""
	pause.accessibility_name = tr("screen.pace." + _word)
	more.icon = null if on else MORE
	more.text = "screen.pace.more" if on else ""
	more.accessibility_name = "screen.pace.more"


## `can_resume` is true while a run is paused, and `waiting` until a new run has begun.
func show_pace(can_resume: bool, speed: int, waiting := false) -> void:
	_word = "begin" if waiting else "resume" if can_resume else "pause"
	show_words(_with_words)
	for option in _speeds:
		_speeds[option].set_pressed_no_signal(option == speed)
