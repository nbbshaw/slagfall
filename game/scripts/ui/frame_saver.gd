class_name FrameSaver
extends Node
## Draws fewer frames while nothing on the screen moves, to save a phone's battery.
## Sees every input, and goes back to the full rate with the first one.

const SLOW_RATE := 15
## How long nothing may have happened before it slows down, in seconds.
const QUIET_TIME := 1.5

## True while it holds frames back. Slow frames then say nothing about the device.
static var saving := false

## Asked every frame: whether what is on the screen stands still. Set by whoever adds this.
var is_still: Callable = func() -> bool: return false

## Whether a key or finger is held down, which sends no new input. A test replaces it.
var is_held: Callable = Input.is_anything_pressed

var _quiet := 0.0
## From the project settings, which cap phones and leave computers free.
var _full_rate := Engine.max_fps


func _input(_event: InputEvent) -> void:
	wake()


func _process(delta: float) -> void:
	# Effects and words that began before a pause play to their end.
	var moving := not get_tree().get_processed_tweens().is_empty()
	if moving or is_held.call() or not is_still.call():
		wake()
		return
	_quiet += delta
	if _quiet >= QUIET_TIME and not saving:
		saving = true
		Engine.max_fps = SLOW_RATE


func wake() -> void:
	_quiet = 0.0
	if saving:
		saving = false
		Engine.max_fps = _full_rate


func _exit_tree() -> void:
	wake()
