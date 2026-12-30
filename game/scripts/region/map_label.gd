class_name MapLabel
extends Label3D
## Text on the map that keeps the size of the interface's text at any zoom and on any screen.

## Godot measures a fixed size label against the screen's height, so it must be undone.
const SCALE := 0.5


## `behind` puts it under labels that matter more where they overlap.
func _init(words: String, height: float, behind := false) -> void:
	render_priority = 0 if behind else 2
	outline_render_priority = render_priority - 1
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
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(fit_text)
	fit_text()


func fit_text() -> void:
	pixel_size = SCALE * TextSize.factor / get_viewport().get_visible_rect().size.y
