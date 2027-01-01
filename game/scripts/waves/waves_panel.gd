class_name WavesPanel
extends PanelContainer
## Says how much of a wave is left, and which one comes next. Hidden while there is none.

## On screens smaller than this either way, the wave after the next fall is left out. The map
## shows its way, and the list of the map says the rest.
const SMALL_SCREEN := 500.0

var _all := ""
var _near := ""

## They stay in view while the row at the top scrolls.
@onready var words: Label = %WavesWords


func _ready() -> void:
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(_show)


func fit_text() -> void:
	TextSize.wrap(words, SafeArea.room(self).x - get_theme_stylebox(&"panel").get_minimum_size().x)


## `near` is the part of `all` that small screens have room for.
func show_words(all: String, near: String) -> void:
	if all != _all or near != _near:
		_all = all
		_near = near
		_show()


func _show() -> void:
	var room := get_viewport_rect().size
	var text := _near if minf(room.x, room.y) < SMALL_SCREEN else _all
	visible = not text.is_empty()
	words.text = text
	fit_text()
