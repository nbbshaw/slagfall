class_name Main
extends Node
## Shows one screen at a time. Add a new screen to SCREENS, and open it from another one
## with its `screen_wanted` signal. The settings lie on top, when a screen sends `settings_wanted`.

const FIRST := &"region"
const SCREENS: Dictionary[StringName, String] = {
	&"region": "res://scenes/region/region_screen.tscn",
	&"globe": "res://scenes/globe/globe_screen.tscn",
}
const SETTINGS := "res://scenes/menu/settings_screen.tscn"

var screen: Node
var settings: SettingsScreen


func _ready() -> void:
	SoundSection.apply_saved(get_tree())
	show_screen(FIRST)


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


func _make_screen(id: StringName) -> Node:
	return (load(SCREENS[id]) as PackedScene).instantiate()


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


func _cover_screen(on: bool) -> void:
	if screen.has_method(&"cover"):
		screen.call(&"cover", on)
