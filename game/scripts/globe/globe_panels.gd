class_name GlobePanels
extends Container
## Places the text and the list of regions so that both fit any screen: side by side on a wide
## one, one above the other on a tall one. Whatever is still too long scrolls.

## The widest a panel gets, at the normal text size.
const WIDEST := 360.0
const GAP := 8.0

@onready var _info: Control = %Info
@onready var _lines: Control = %Lines
@onready var _list: Control = %List


func _ready() -> void:
	# Text needs less height once it has its full width.
	_lines.minimum_size_changed.connect(queue_sort)


func _notification(what: int) -> void:
	if what == NOTIFICATION_SORT_CHILDREN and is_node_ready():
		_place()


func _place() -> void:
	var screen := get_viewport_rect().size
	var tall := screen.y > screen.x
	var large_text := get_theme_default_font_size() / float(ThemeDB.fallback_font_size)
	var width := size.x if tall else minf(WIDEST * maxf(large_text, 1.0), (size.x - GAP) / 2.0)
	var style := _info.get_theme_stylebox(&"panel")
	var height := _lines.get_combined_minimum_size().y + style.get_minimum_size().y
	var room := (size.y - GAP) / 2.0 if tall and _list.visible else size.y
	height = minf(height, room)
	fit_child_in_rect(_info, Rect2(0, 0, width, height))
	if tall:
		fit_child_in_rect(_list, Rect2(0, height + GAP, width, size.y - height - GAP))
	else:
		fit_child_in_rect(_list, Rect2(size.x - width, 0, width, size.y))
