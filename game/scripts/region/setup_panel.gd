class_name SetupPanel
extends HFlowContainer
## Starts a run from a seed, and holds the tools for testers.

signal start_pressed(run_seed: int)
signal continue_pressed
signal settings_pressed
signal check_pressed
signal copy_log_pressed
signal menu_pressed
## Start was pressed once while that would end a run or replace a saved one, and waits to be pressed again.
signal restart_asked
## Restart no longer waits for a second press.
signal restart_dropped

## How long Restart waits for the second press, in seconds.
const ASK_TIME := 5.0
## Presses this soon after the first are the same hasty tap, in milliseconds.
const TOO_SOON := 500
## Of the button that starts, in layout units.
const LEAST_WIDTH := 72.0
## How many maps the menu chooses from. Few enough that a seed is easy to pass on.
const MAPS := 9999

## While true, starting would end a run or replace a saved one, so it takes two presses.
var ends_run := false:
	set(on):
		ends_run = on
		_stop_asking()

@onready var _seed: LineEdit = %Seed
@onready var _start: Button = %Start

var _running := false
var _asked_at := 0
var _ask_timer := Timer.new()


func _ready() -> void:
	_start.pressed.connect(press_start_button)
	_ask_timer.one_shot = true
	_ask_timer.timeout.connect(_stop_asking)
	add_child(_ask_timer)
	# Closing More also takes the question back.
	visibility_changed.connect(_stop_asking)
	(%Continue as Button).pressed.connect(continue_pressed.emit)
	(%Settings as Button).pressed.connect(settings_pressed.emit)
	(%Check as Button).pressed.connect(check_pressed.emit)
	(%CopyLog as Button).pressed.connect(copy_log_pressed.emit)
	for button: Button in [%Continue, _start, %Check, %CopyLog, %Settings, %Menu]:
		# Tab reaches these. Once let go, one must not keep the keys that play the game, also
		# when the finger or mouse slid off it.
		button.button_up.connect(button.release_focus, CONNECT_DEFERRED)
	(%Menu as Button).visible = Main.with_menu
	(%Menu as Button).pressed.connect(menu_pressed.emit)
	add_to_group(TextSize.GROUP)
	fit_text()
	_seed.text_submitted.connect(func(_text: String) -> void: _seed.release_focus())


func show_running(running: bool) -> void:
	_running = running
	_name_start_button()


## Starting would replace the saved run, so it takes two presses while this is on.
func offer_continue(on: bool) -> void:
	(%Continue as Button).visible = on
	ends_run = on or _running


## So that playing again uses the seed of a run that was opened from a save.
func show_seed(run_seed: int) -> void:
	_seed.text = str(run_seed)


## Starts a run on a map of its own. With a saved run, Start is left to the player, because it
## asks before it replaces that one.
func start_new() -> void:
	show_seed(randi_range(1, MAPS))
	if not ends_run:
		press_start()


## Gives the keys to the first control.
func focus_first() -> void:
	var first: Control = %Continue if (%Continue as Button).visible else _seed
	first.grab_focus()


## Starts a run, or asks first when that would end one or replace a saved one.
func press_start_button() -> void:
	if not ends_run:
		press_start()
	elif _ask_timer.is_stopped():
		_asked_at = Time.get_ticks_msec()
		_ask_timer.start(ASK_TIME)
		_name_start_button()
		restart_asked.emit()
	elif Time.get_ticks_msec() - _asked_at >= TOO_SOON:
		_stop_asking()
		press_start()


func _stop_asking() -> void:
	_ask_timer.stop()
	restart_dropped.emit()
	if is_node_ready():
		_name_start_button()


func _name_start_button() -> void:
	if _ask_timer.is_stopped():
		_start.text = tr("screen.setup.restart" if _running else "screen.setup.start")
	else:
		_start.text = tr("screen.setup.end_run" if _running else "screen.setup.replace_run")


## Makes the button wide enough for everything it can say. Otherwise its question could move
## it to another row, away from the second press.
func fit_text() -> void:
	var words := _start.text
	_start.custom_minimum_size.x = LEAST_WIDTH
	var widest := LEAST_WIDTH
	for key: String in ["screen.setup.start", "screen.setup.restart", "screen.setup.end_run"]:
		_start.text = tr(key)
		widest = maxf(widest, _start.get_combined_minimum_size().x)
	_start.text = words
	_start.custom_minimum_size.x = widest


## Starts at once, without asking.
func press_start() -> void:
	start_pressed.emit(_seed_value())


## Any text works as a seed: whole numbers are used as they are, words are hashed.
func _seed_value() -> int:
	_seed.release_focus()
	var text := _seed.text.strip_edges()
	return text.to_int() if text.is_valid_int() else text.hash()
