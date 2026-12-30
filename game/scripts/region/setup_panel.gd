class_name SetupPanel
extends HFlowContainer
## Starts a run from a seed, and holds the tools for testers.

signal start_pressed(run_seed: int)
signal continue_pressed
signal check_pressed
signal copy_log_pressed

@onready var _seed: LineEdit = %Seed
@onready var _start: Button = %Start


func _ready() -> void:
	_start.pressed.connect(press_start)
	(%Continue as Button).pressed.connect(continue_pressed.emit)
	(%Check as Button).pressed.connect(check_pressed.emit)
	(%CopyLog as Button).pressed.connect(copy_log_pressed.emit)
	_seed.text_submitted.connect(func(_text: String) -> void: _seed.release_focus())


func show_running(running: bool) -> void:
	_start.text = tr("screen.setup.restart" if running else "screen.setup.start")


func offer_continue(on: bool) -> void:
	(%Continue as Button).visible = on


## So that playing again uses the seed of a run that was opened from a save.
func show_seed(run_seed: int) -> void:
	_seed.text = str(run_seed)


func press_start() -> void:
	start_pressed.emit(_seed_value())


## Any text works as a seed: whole numbers are used as they are, words are hashed.
func _seed_value() -> int:
	_seed.release_focus()
	var text := _seed.text.strip_edges()
	return text.to_int() if text.is_valid_int() else text.hash()
