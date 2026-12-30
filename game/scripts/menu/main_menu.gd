class_name MainMenu
extends Control
## The first screen. It stays out of the first playtests: see `Main.with_menu`.

signal screen_wanted(id: StringName)
signal settings_wanted

const CREDITS := "res://scenes/menu/credits_screen.tscn"

var _credits: CreditsScreen
## The button that opened a page, which takes the focus back.
var _last: Button

@onready var _new_run: Button = %NewRun
@onready var _settings: Button = %Settings
@onready var _credits_button: Button = %Credits
@onready var _quit: Button = %Quit


func _ready() -> void:
	_new_run.pressed.connect(func() -> void: screen_wanted.emit(&"region"))
	_settings.pressed.connect(func() -> void:
		_last = _settings
		settings_wanted.emit())
	_credits_button.pressed.connect(_open_credits)
	_quit.pressed.connect(func() -> void: get_tree().quit())
	# Phones have a way of their own to leave a game.
	_quit.visible = not OS.has_feature("mobile")
	_new_run.grab_focus()


## Hides the menu while something lies on top, so that keys cannot reach it.
func cover(on: bool) -> void:
	visible = not on
	if not on and _last != null:
		_last.grab_focus()


## Lets Main draw fewer frames, because nothing here moves by itself.
func is_still() -> bool:
	return true


func _open_credits() -> void:
	_last = _credits_button
	cover(true)
	_credits = (load(CREDITS) as PackedScene).instantiate()
	_credits.closed.connect(_close_credits, CONNECT_DEFERRED)
	add_child(_credits)


func _close_credits() -> void:
	if _credits == null:
		return
	_credits.free()
	_credits = null
	cover(false)
