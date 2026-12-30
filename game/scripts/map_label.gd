class_name MapLabel
extends Label3D
## Text on the map that keeps the size of the interface's text at any zoom and on any screen.

## Godot measures a fixed size label against the screen's height, so it must be undone.
const SCALE := 0.5


func _init(words: String, height: float) -> void:
	text = words
	position.y = height
	billboard = BaseMaterial3D.BILLBOARD_ENABLED
	no_depth_test = true
	fixed_size = true
	font_size = 32
	outline_size = 10
	modulate = Palette.HULL_LIGHT
	outline_modulate = Palette.ASH_DARK


func _ready() -> void:
	get_viewport().size_changed.connect(_fit_screen)
	_fit_screen()


func _fit_screen() -> void:
	pixel_size = SCALE / get_viewport().get_visible_rect().size.y
