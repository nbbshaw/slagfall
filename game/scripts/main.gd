class_name Main
extends Node
## Shows one screen at a time. Add a new screen to SCREENS, and open it from another one
## with its `screen_wanted` signal. The settings lie on top, when a screen sends `settings_wanted`.

const SCREENS: Dictionary[StringName, String] = {
	&"menu": "res://scenes/menu/main_menu.tscn",
	&"region": "res://scenes/region/region_screen.tscn",
	&"globe": "res://scenes/globe/globe_screen.tscn",
}
const SETTINGS := "res://scenes/menu/settings_screen.tscn"

## Has the symbols that stand in the game's words, such as ◆ for rare metal. The engine's font does
## not have them, and the fonts of each phone would show others.
const SYMBOLS := "res://art/fonts/symbols.ttf"

## Whether the game starts on the menu, and a run has buttons for the menu and the settings.
static var with_menu := true

var screen: Node
var settings: SettingsScreen
var frame_saver := FrameSaver.new()
var map_sharpness := MapSharpness.new()

var _menu_music: ThemeMusic


## Before any screen measures its words.
func _init() -> void:
	ThemeDB.fallback_font.fallbacks = [load(SYMBOLS)]
	# The engine's own font has the letters that ours lacks, such as Cyrillic ones.
	var theme := ThemeDB.get_project_theme()
	for font: Font in [theme.default_font, theme.get_font(&"font", &"TitleLabel")]:
		font.fallbacks = [load(SYMBOLS), ThemeDB.fallback_font]


func _ready() -> void:
	SoundSection.apply_saved(get_tree())
	AccessibilitySection.apply_saved(get_tree())
	KeyPanel.apply_saved(get_tree())
	frame_saver.is_still = _is_still
	add_child(frame_saver)
	map_sharpness.is_playing = func() -> bool: return screen is RegionScreen and not _is_still()
	map_sharpness.changed.connect(func(sharpness: float) -> void: screen.get_node("PlayLog").note_map_sharpness(sharpness))
	add_child(map_sharpness)
	if with_menu:
		add_child(ShaderRehearsal.new())
	show_screen(&"menu" if with_menu else &"region")


func _unhandled_key_input(event: InputEvent) -> void:
	if event.is_action_pressed(&"full_screen"):
		var filled := DisplayServer.window_get_mode() == DisplayServer.WINDOW_MODE_FULLSCREEN
		DisplayServer.window_set_mode(DisplayServer.WINDOW_MODE_WINDOWED if filled else DisplayServer.WINDOW_MODE_FULLSCREEN)
		get_viewport().set_input_as_handled()


## Takes away the current screen and everything on it. The new one gets `details` through its
## `open_with` method, if it has one, once it is ready.
func show_screen(id: StringName, details := {}) -> void:
	if screen != null:
		remove_child(screen)
		screen.queue_free()
	screen = _make_screen(id)
	if screen.has_signal(&"screen_wanted"):
		screen.connect(&"screen_wanted", show_screen, CONNECT_DEFERRED)
	if screen.has_signal(&"settings_wanted"):
		screen.connect(&"settings_wanted", open_settings)
	add_child(screen)
	if not details.is_empty() and screen.has_method(&"open_with"):
		screen.call(&"open_with", details)
	_play_menu_music(id == &"menu")


func _make_screen(id: StringName) -> Node:
	return (load(SCREENS[id]) as PackedScene).instantiate()


## The menu's music is kept here, so that it can fade out after the menu is gone.
func _play_menu_music(on: bool) -> void:
	if on and _menu_music == null:
		_menu_music = ThemeMusic.new()
		add_child(_menu_music)
		_menu_music.play_menu()
	elif not on and _menu_music != null:
		_menu_music.stop()
		get_tree().create_timer(GameSound.FADE_SECONDS).timeout.connect(_menu_music.queue_free)
		_menu_music = null


## Shows the settings. The screen beneath stays as it is, and waits if it has a `cover` method.
func open_settings() -> void:
	if settings != null:
		return
	_cover_screen(true)
	settings = (load(SETTINGS) as PackedScene).instantiate()
	settings.closed.connect(_close_settings, CONNECT_DEFERRED)
	add_child(settings)


func _close_settings() -> void:
	if settings == null:
		return
	remove_child(settings)
	settings.queue_free()
	settings = null
	_cover_screen(false)


## Whether nothing moves. A screen says so itself with an `is_still` method.
func _is_still() -> bool:
	return settings != null or (screen.has_method(&"is_still") and screen.call(&"is_still"))


func _cover_screen(on: bool) -> void:
	if screen.has_method(&"cover"):
		screen.call(&"cover", on)
