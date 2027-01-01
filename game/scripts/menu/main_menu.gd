class_name MainMenu
extends Control
## The first screen, unless `Main.with_menu` is off.

signal screen_wanted(id: StringName, details: Dictionary)
signal settings_wanted

const CREDITS := "res://scenes/menu/credits_screen.tscn"
const REPLACE := "res://scenes/menu/replace_screen.tscn"

## Only looks at the saved run. The region screen has its own, which opens it.
var saves := SimLink.new()

## The map that New run starts, or 0 while every map is as long as the others. Then nothing
## about it needs saying, and the region screen picks one.
var _map := 0

## What lies on top of the menu: the credits or a question.
var _page: OverlayScreen
## The button that opened a page, which takes the focus back.
var _last: Button

@onready var _continue: Button = %Continue
@onready var _save_problem: Label = %SaveProblem
@onready var _new_run: Button = %NewRun
@onready var _other_map: Button = %OtherMap
@onready var _settings: Button = %Settings
@onready var _credits_button: Button = %Credits
@onready var _quit: Button = %Quit


func _ready() -> void:
	_new_run.pressed.connect(_on_new_run_pressed)
	_other_map.pressed.connect(pick_map)
	_continue.pressed.connect(func() -> void: screen_wanted.emit(&"region", {"continue": true}))
	_settings.pressed.connect(func() -> void:
		_last = _settings
		settings_wanted.emit())
	_credits_button.pressed.connect(func() -> void: _open_page(CREDITS, _credits_button))
	_quit.pressed.connect(func() -> void: get_tree().quit())
	# Phones have a way of their own to leave a game.
	_quit.visible = not OS.has_feature("mobile")
	FitScroll.let_buttons_scroll(self)
	look_for_save()
	pick_map()


func _notification(what: int) -> void:
	if what == NOTIFICATION_PREDELETE:
		saves.free()


## Offers to go on with the saved run, or says why that is not possible.
func look_for_save() -> void:
	var problem := saves.check_save()
	_continue.visible = problem.is_empty()
	_save_problem.visible = problem not in ["", "no_save"]
	if _save_problem.visible:
		_save_problem.text = "menu.save." + problem
	(_continue if _continue.visible else _new_run).grab_focus()


## Picks the map of the next run, and says how long it is.
func pick_map() -> void:
	var trial := saves.trial_map()
	var map := trial if trial != 0 else SetupPanel.random_map()
	var length := RunLength.words(saves.run_length(map))
	_map = 0 if length.is_empty() else map
	_other_map.visible = _map != 0 and trial == 0
	_new_run.text = "menu.new_run" if length.is_empty() else tr("menu.new_run") + "\n" + length


## Hides the menu while something lies on top, so that keys cannot reach it.
func cover(on: bool) -> void:
	visible = not on
	if not on and _last != null:
		_last.grab_focus()


## Lets Main draw fewer frames, because nothing here moves by itself.
func is_still() -> bool:
	return true


func _on_new_run_pressed() -> void:
	if not _continue.visible:
		_start_new_run()
		return
	_open_page(REPLACE, _new_run)
	(_page as ReplaceScreen).agreed.connect(_start_new_run)


func _start_new_run() -> void:
	screen_wanted.emit(&"region", {"new": true} if _map == 0 else {"new": true, "seed": _map})


func _open_page(path: String, button: Button) -> void:
	_last = button
	cover(true)
	_page = (load(path) as PackedScene).instantiate()
	_page.closed.connect(_close_page, CONNECT_DEFERRED)
	add_child(_page)


func _close_page() -> void:
	if _page == null:
		return
	_page.free()
	_page = null
	cover(false)
