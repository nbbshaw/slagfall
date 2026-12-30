class_name SetupPanel
extends HFlowContainer
## Starts a run from a seed, and holds the tools for testers.

signal start_pressed(run_seed: int)
signal check_pressed
signal copy_log_pressed

@onready var _seed: LineEdit = %Seed
@onready var _start: Button = %Start


func _ready() -> void:
	_start.pressed.connect(press_start)
	(%Check as Button).pressed.connect(check_pressed.emit)
	(%CopyLog as Button).pressed.connect(copy_log_pressed.emit)
	for button: Button in [_start, %Check, %CopyLog]:
		# Tab reaches these. A pressed one must not keep the keys that play the game.
		button.pressed.connect(button.release_focus)
	_seed.text_submitted.connect(func(_text: String) -> void: _seed.release_focus())


func show_running(running: bool) -> void:
	_start.text = tr("screen.setup.restart" if running else "screen.setup.start")


func focus_seed() -> void:
	_seed.grab_focus()


func press_start() -> void:
	start_pressed.emit(_seed_value())


## Any text works as a seed: whole numbers are used as they are, words are hashed.
func _seed_value() -> int:
	_seed.release_focus()
	var text := _seed.text.strip_edges()
	return text.to_int() if text.is_valid_int() else text.hash()
