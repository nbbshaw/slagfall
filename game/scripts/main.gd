class_name Main
extends Node
## Shows one screen at a time. Add a new screen to SCREENS, and open it from another one
## with its `screen_wanted` signal.

const FIRST := &"region"
const SCREENS: Dictionary[StringName, String] = {
	&"region": "res://scenes/region/region_screen.tscn",
	&"globe": "res://scenes/globe/globe_screen.tscn",
}

var screen: Node


func _ready() -> void:
	show_screen(FIRST)


## Takes away the current screen and everything on it.
func show_screen(id: StringName) -> void:
	if screen != null:
		remove_child(screen)
		screen.queue_free()
	screen = (load(SCREENS[id]) as PackedScene).instantiate()
	if screen.has_signal(&"screen_wanted"):
		screen.connect(&"screen_wanted", show_screen, CONNECT_DEFERRED)
	add_child(screen)
