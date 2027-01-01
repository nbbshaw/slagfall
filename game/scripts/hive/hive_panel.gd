class_name HivePanel
extends PanelContainer
## Says what the hive remembers about the player, and how much harm each way to hurt it still does.

const WIDTH := 300.0

var _all := ""
var _short := ""

var _title := Label.new()
var _text := Label.new()


func _init() -> void:
	name = "HivePanel"
	size_flags_vertical = 0
	var lines := VBoxContainer.new()
	lines.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_title.name = "HiveTitle"
	_title.text = "hive.memory.title"
	_text.name = "HiveText"
	_text.theme_type_variation = &"SmallLabel"
	for label: Label in [_title, _text]:
		lines.add_child(label)
	add_child(lines)
	hide()


func _ready() -> void:
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(_show)


func fit_text() -> void:
	var room := SafeArea.room(self).x - get_theme_stylebox(&"panel").get_minimum_size().x
	for label: Label in [_title, _text]:
		TextSize.wrap(label, minf(room, WIDTH * TextSize.factor))


## `short` is the one line that small screens have room for. Nothing hides it there.
func show_words(all: String, short: String) -> void:
	if all != _all or short != _short:
		_all = all
		_short = short
		_show()


func _show() -> void:
	var room := get_viewport_rect().size
	var small := minf(room.x, room.y) < WavesPanel.SMALL_SCREEN
	_title.visible = not small
	_text.text = _short if small else _all
	visible = not _text.text.is_empty()
	fit_text()
