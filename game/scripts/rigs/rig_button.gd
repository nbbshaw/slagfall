class_name RigButton
extends CrewButton
## A guard rig in the bar, or with `opens` the button that shows all of them: a picture of one
## beside a number, over what it does.

const ICON := preload("res://art/line_icons/rig.svg")
const ICON_SIZE := 16.0
const GAP := 4.0
## Smaller than this, the picture tells nothing, and the number stands alone.
const LEAST_ICON := 12.0

var opens := false
var _icon := TextureRect.new()


func _init(shows_all := false) -> void:
	super()
	opens = shows_all
	_icon.name = "Icon"
	_icon.texture = ICON
	_icon.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_icon.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT
	_icon.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_icon)
	resized.connect(_place_icon)


## With only a number, or with what it does in a second line.
func show_rig(number: int, task: String, all_words: String, health: int, max_health: int) -> void:
	show_crew({"health": health, "max_health": max_health}, str(number) if task.is_empty() else "%d\n%s" % [number, task], all_words, false)
	_health.visible = not opens
	_place_icon()


## With the whole picture. In less room it is smaller.
func width_for(says: String) -> float:
	var lines := says.split("\n")
	var width := _line_width(_first, lines[0]) + ICON_SIZE * TextSize.factor + GAP
	if lines.size() > 1:
		width = maxf(width, _line_width(_second, lines[1]))
	return ceilf(width + get_theme_stylebox(&"normal").get_minimum_size().x)


## What the number leaves, or nothing.
func _icon_width() -> float:
	var room := size.x - get_theme_stylebox(&"normal").get_minimum_size().x - _line_width(_first, _first.text) - GAP
	return minf(room, ICON_SIZE * TextSize.factor) if room >= LEAST_ICON else 0.0


## The picture and the number stand in the middle together.
func _place_icon() -> void:
	var side := _icon_width()
	var number := _line_width(_first, _first.text)
	_icon.visible = side > 0.0
	_first.offset_left = side + GAP if side > 0.0 else 0.0
	_icon.size = Vector2(side, side)
	_icon.position = Vector2((size.x - number - side - GAP) / 2.0, _first.offset_top + (size.y + _first.offset_bottom - side) / 2.0)
