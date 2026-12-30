class_name MapLabel
extends Label3D
## Text on the map that keeps the size of the interface's text at any zoom and on any screen.

## Godot measures a fixed size label against the screen's height, so it must be undone.
const SCALE := 0.5
## How many places a label tries, up to four lines away. In a worse crowd, some overlap.
const TRIES := 17


## Where it goes when nothing else is there, in the label's own pixels.
var home := Vector2.ZERO:
	set(value):
		if home != value:
			home = value
			offset = value

var _measured := ""
var _size := Vector2.ZERO


## Moves labels that would cover each other up or down by half lines. Earlier ones go first
## and keep their places if they can.
static func spread(labels: Array, camera: Camera3D) -> void:
	var taken: Array[Rect2] = []
	for label: MapLabel in labels:
		if not label.is_visible_in_tree() or label.text.is_empty():
			continue
		var zoom := label._screen_units(camera)
		var size := label.font_size_on_map() * zoom
		var at := camera.unproject_position(label.global_position) + Vector2(label.home.x, -label.home.y) * zoom
		for try in TRIES:
			# Half a line down, half a line up, a whole line down, and so on.
			var lines := ceilf(try / 2.0) / 2.0 * (1.0 if try % 2 == 1 else -1.0)
			var rect := Rect2(at + Vector2(0, lines * size.y) - size / 2.0, size)
			if try == TRIES - 1 or not taken.any(func(other: Rect2) -> bool: return other.intersects(rect)):
				label.offset = label.home - Vector2(0, lines * size.y / zoom)
				taken.append(rect)
				break


## The size of its text, in the label's own pixels.
func font_size_on_map() -> Vector2:
	if _measured != text:
		_measured = text
		var drawn_with := font if font != null else ThemeDB.fallback_font
		_size = drawn_with.get_multiline_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, font_size)
	return _size


## How large one of the label's own pixels is on the screen, in layout units.
func _screen_units(camera: Camera3D) -> float:
	return pixel_size * get_viewport().get_visible_rect().size.y / (2.0 * tan(deg_to_rad(camera.fov) / 2.0))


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
